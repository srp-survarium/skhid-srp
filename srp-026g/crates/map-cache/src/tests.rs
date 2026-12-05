use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::*;

pub(crate) fn temp_dir(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let dir = std::env::temp_dir().join(format!("srp-map-cache-{tag}-{}-{nanos:x}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A built file as `mapdata::built::write` writes one: the header for `key`, `body` bytes, the end mark.
pub(crate) fn built_file(path: &Path, magic: &[u8; 8], key: u64, body: &[u8]) {
    mapdata::built::write(path, magic, key, 0x1234, |out| out.bytes(body)).unwrap();
}

fn own(dir: &Path) -> Tier {
    Tier { backend: Box::new(local::Dir::new(dir.into())), role: Role::Own }
}

fn shared(dir: &Path) -> Tier {
    Tier { backend: Box::new(local::Dir::new(dir.into())), role: Role::Shared }
}

const KEY: u64 = 0x0123_4567_89ab_cdef;
const GRID: &str = "built/grid-0123456789abcdef.bin";

#[test]
fn a_claim_reads_back_as_written() {
    let claim = Claim { sha256: "ab".repeat(32), size: 42, notes: vec![("made".into(), "full".into()), ("writer".into(), "pc".into())] };
    assert_eq!(Claim::parse(&claim.text()).unwrap(), claim);
    assert!(Claim::parse("nothing").is_err());
    assert!(Claim::parse(&format!("{} x", "ab".repeat(32))).is_err());
}

#[test]
fn a_built_file_must_hold_the_kind_and_key_its_name_says() {
    let dir = temp_dir("header");
    let file = dir.join("f");
    built_file(&file, mapdata::built::GRID_MAGIC, KEY, b"body");
    Kind::of(GRID).unwrap().check(&file).unwrap();
    assert!(Kind::of("built/grid-0123456789abcdee.bin").unwrap().check(&file).unwrap_err().contains("built for key"));
    assert!(Kind::of("built/sight-0123456789abcdef.bin").unwrap().check(&file).unwrap_err().contains("another kind"));
    std::fs::write(&file, b"SRPGRID\0").unwrap();
    assert!(Kind::of(GRID).unwrap().check(&file).is_err());
    let _ = std::fs::remove_dir_all(dir);
}
#[test]
fn a_store_fills_every_tier_it_writes_and_a_fetch_fills_the_earlier_tiers() {
    let (a, b, c, work) = (temp_dir("a"), temp_dir("b"), temp_dir("c"), temp_dir("work"));
    let file = work.join("grid.bin");
    built_file(&file, mapdata::built::GRID_MAGIC, KEY, b"the grid");
    let writer = MapCache::new(vec![own(&a), shared(&b)], true, "builder pc");
    assert_eq!(writer.store(GRID, &file, &[("made", "full")]).unwrap(), vec![Stored::New, Stored::New]);
    let claim = Claim::parse(&std::fs::read_to_string(b.join(format!("{GRID}.sha256"))).unwrap()).unwrap();
    assert!(claim.notes.contains(&("made".into(), "full".into())));
    assert!(claim.notes.contains(&("writer".into(), "builder_pc".into())));
    // Stored again: had.
    assert_eq!(writer.store(GRID, &file, &[]).unwrap(), vec![Stored::Had, Stored::Had]);

    // Another machine: its own folder is empty, the shared one has it.
    let reader = MapCache::new(vec![own(&c), shared(&b)], false, "dev");
    let dest = work.join("out/grid-0123456789abcdef.bin");
    assert_eq!(reader.fetch(GRID, &dest).unwrap(), Fetched::Hit { tier: 1 });
    assert_eq!(std::fs::read(&dest).unwrap(), std::fs::read(&file).unwrap());
    assert!(c.join(GRID).is_file() && c.join(format!("{GRID}.sha256")).is_file());
    // The next fetch is from its own folder.
    std::fs::remove_file(&dest).unwrap();
    assert_eq!(reader.fetch(GRID, &dest).unwrap(), Fetched::Hit { tier: 0 });
    assert_eq!(reader.fetch("built/grid-0000000000000000.bin", &work.join("x")).unwrap(), Fetched::Miss);
    // No scratch files left beside the destination.
    let left: Vec<_> = std::fs::read_dir(work.join("out")).unwrap().filter_map(Result::ok).map(|e| e.file_name()).collect();
    assert_eq!(left.len(), 1, "{left:?}");
    for dir in [a, b, c, work] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn a_reader_without_push_writes_only_its_own_folder() {
    let (a, b, work) = (temp_dir("a"), temp_dir("b"), temp_dir("work"));
    let file = work.join("grid.bin");
    built_file(&file, mapdata::built::GRID_MAGIC, KEY, b"the grid");
    let cache = MapCache::new(vec![own(&a), shared(&b)], false, "dev");
    assert_eq!(cache.store(GRID, &file, &[]).unwrap(), vec![Stored::New]);
    assert!(a.join(GRID).is_file());
    assert!(!b.join(GRID).exists());
    for dir in [a, b, work] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn a_name_is_never_overwritten_and_other_bytes_are_a_conflict() {
    let (a, work) = (temp_dir("a"), temp_dir("work"));
    let (first, second) = (work.join("1"), work.join("2"));
    built_file(&first, mapdata::built::GRID_MAGIC, KEY, b"one build");
    built_file(&second, mapdata::built::GRID_MAGIC, KEY, b"another build");
    let cache = MapCache::new(vec![own(&a)], false, "pc");
    assert_eq!(cache.store(GRID, &first, &[]).unwrap(), vec![Stored::New]);
    let outcome = cache.store(GRID, &second, &[]).unwrap();
    assert!(matches!(&outcome[..], [Stored::Conflict(c)] if c.sha256 == sha256_file(&first).unwrap().0), "{outcome:?}");
    assert_eq!(std::fs::read(a.join(GRID)).unwrap(), std::fs::read(&first).unwrap());
    // A file whose header is not its name's is not stored at all.
    assert!(cache.store("built/grid-0000000000000001.bin", &first, &[]).is_err());
    for dir in [a, work] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn a_damaged_file_is_refused_and_the_next_tier_is_read() {
    let (a, b, work) = (temp_dir("a"), temp_dir("b"), temp_dir("work"));
    let file = work.join("grid.bin");
    built_file(&file, mapdata::built::GRID_MAGIC, KEY, b"the grid");
    MapCache::new(vec![own(&a), shared(&b)], true, "pc").store(GRID, &file, &[]).unwrap();
    // The own folder's copy damaged (same size): its bytes are not its claim's.
    let mut bytes = std::fs::read(a.join(GRID)).unwrap();
    let at = bytes.len() - 6;
    bytes[at] ^= 0xff;
    std::fs::remove_file(a.join(GRID)).unwrap();
    std::fs::write(a.join(GRID), &bytes).unwrap();
    let cache = MapCache::new(vec![own(&a), shared(&b)], false, "pc");
    let dest = work.join("dest.bin");
    assert_eq!(cache.fetch(GRID, &dest).unwrap(), Fetched::Hit { tier: 1 });
    assert_eq!(std::fs::read(&dest).unwrap(), std::fs::read(&file).unwrap());
    // The own copy was dropped and filled again from the shared tier.
    assert_eq!(std::fs::read(a.join(GRID)).unwrap(), std::fs::read(&file).unwrap());
    // A claim without its file is a miss.
    std::fs::remove_file(b.join(GRID)).unwrap();
    std::fs::remove_file(&dest).unwrap();
    assert_eq!(MapCache::new(vec![shared(&b)], false, "pc").fetch(GRID, &dest).unwrap(), Fetched::Miss);
    assert!(!dest.exists());
    for dir in [a, b, work] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn a_claim_without_the_required_notes_is_passed_over_and_kept() {
    let (a, work) = (temp_dir("a"), temp_dir("work"));
    let file = work.join("grid.bin");
    built_file(&file, mapdata::built::GRID_MAGIC, KEY, b"g");
    let cache = MapCache::new(vec![own(&a)], false, "pc");
    cache.store(GRID, &file, &[("sight_src", "aaaa")]).unwrap();
    let dest = work.join("dest.bin");
    assert_eq!(cache.fetch_with(GRID, &dest, &[("sight_src", "bbbb")]).unwrap(), Fetched::Miss);
    assert!(!dest.exists() && a.join(GRID).is_file());
    assert_eq!(cache.fetch_with(GRID, &dest, &[("sight_src", "aaaa")]).unwrap(), Fetched::Hit { tier: 0 });
    for dir in [a, work] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// A claim whose file is not there (yet: a store writes the claim first) is a miss that drops nothing, in this machine's own
/// folder too; a copy whose bytes are not its claim's is dropped there.
#[test]
fn only_a_bad_own_copy_is_dropped() {
    let (a, work) = (temp_dir("a"), temp_dir("work"));
    let file = work.join("grid.bin");
    built_file(&file, mapdata::built::GRID_MAGIC, KEY, b"g");
    let cache = MapCache::new(vec![own(&a)], false, "pc");
    cache.store(GRID, &file, &[]).unwrap();
    std::fs::remove_file(a.join(GRID)).unwrap();
    assert_eq!(cache.fetch(GRID, &work.join("dest.bin")).unwrap(), Fetched::Miss);
    assert!(a.join(format!("{GRID}.sha256")).is_file(), "a write under way keeps its claim");
    // The file in place, with other bytes: dropped with its claim.
    std::fs::write(a.join(GRID), b"other").unwrap();
    assert_eq!(cache.fetch(GRID, &work.join("dest.bin")).unwrap(), Fetched::Miss);
    assert!(!a.join(GRID).exists() && !a.join(format!("{GRID}.sha256")).exists());
    // A consumer's refusal drops this machine's copy only.
    let b = temp_dir("b");
    let both = MapCache::new(vec![own(&a), shared(&b)], true, "pc");
    both.store(GRID, &file, &[]).unwrap();
    both.forget_own(GRID);
    assert!(!a.join(GRID).exists() && b.join(GRID).is_file() && b.join(format!("{GRID}.sha256")).is_file());
    for dir in [a, b, work] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn paths_name_their_kind_and_only_built_grids_sight_trees_releases_and_uses_are_kept() {
    assert_eq!(Kind::of(GRID).unwrap(), Kind::Built { magic: mapdata::built::GRID_MAGIC, key: KEY });
    assert_eq!(
        Kind::of("built/sight-0000000000000001.bin").unwrap(),
        Kind::Built { magic: mapdata::built::SIGHT_MAGIC, key: 1 }
    );
    let sha = "ab".repeat(32);
    assert_eq!(Kind::of(&format!("release/{sha}.bin")).unwrap(), Kind::Release { sha256: sha.clone() });
    assert_eq!(
        Kind::of("release/lists/20261205T201500Z-0123456789abcdef.tsv").unwrap(),
        Kind::ReleaseList { sha16: "0123456789abcdef".into() }
    );
    assert_eq!(Kind::of("uses/2026-12-05/pc-1-2.tsv").unwrap(), Kind::Uses);
    for bad in [
        "",
        "/built/x",
        "built/../x",
        "built//x",
        "built/a b.bin",
        "built/grid-12.bin",
        "built/grid-0123456789abcdeg.bin",
        "built/map-0123456789abcdef.bin",
        // Tactics, the bench's files and memo segments are not shared.
        "built/tactics-00000000000000ff.bin",
        "bench/bench-grid-memo-02bfb28caaaa3ffa-219b5a550bc17be5.bin",
        "memo/0011223344556677/press.scan.c0123456789abcdef0123456789abcdef.seg",
        "release/AB.bin",
        "release/lists/x.tsv",
        "probe/1.txt",
    ] {
        assert!(Kind::of(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn a_release_file_must_hold_the_bytes_its_name_says() {
    let dir = temp_dir("release-kind");
    let file = dir.join("f");
    std::fs::write(&file, b"tactics bytes").unwrap();
    let (sha256, _) = sha256_file(&file).unwrap();
    Kind::of(&format!("release/{sha256}.bin")).unwrap().check(&file).unwrap();
    assert!(Kind::of(&format!("release/{}.bin", "0".repeat(64))).unwrap().check(&file).is_err());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_run_records_what_it_used() {
    let (a, work) = (temp_dir("a"), temp_dir("work"));
    let file = work.join("grid.bin");
    built_file(&file, mapdata::built::GRID_MAGIC, KEY, b"g");
    let cache = MapCache::new(vec![own(&a)], false, "pc");
    cache.store(GRID, &file, &[]).unwrap();
    cache.record_uses().unwrap();
    let lists = local::Dir::new(a.clone()).list("uses/").unwrap();
    assert_eq!(lists.len(), 1);
    assert!(lists[0].path.starts_with(&format!("uses/{}/pc-", date_of(now_s()))));
    let text = std::fs::read_to_string(a.join(&lists[0].path)).unwrap();
    assert_eq!(text, format!("{GRID}\n"));
    // Nothing more used: nothing stored.
    cache.record_uses().unwrap();
    assert_eq!(local::Dir::new(a.clone()).list("uses/").unwrap().len(), 1);
    for dir in [a, work] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn eviction_keeps_releases_then_the_newest_uses_within_the_budget() {
    let day = 86_400;
    let now = 100 * day;
    let object = |path: &str, size: u64, modified: u64| Listed { path: path.into(), size, modified };
    let sha = "ab".repeat(32);
    let release = format!("release/{sha}.bin");
    let listed = vec![
        object("built/grid-0000000000000001.bin", 100, 10 * day),
        object("built/grid-0000000000000001.bin.sha256", 1, 10 * day),
        object("built/grid-0000000000000002.bin", 100, 98 * day),
        object("built/grid-0000000000000002.bin.sha256", 1, 98 * day),
        object("built/grid-0000000000000003.bin", 100, 50 * day),
        object("built/grid-0000000000000003.bin.sha256", 1, 50 * day),
        object("built/sight-0000000000000004.bin", 300, 97 * day),
        object("built/sight-0000000000000004.bin.sha256", 1, 97 * day),
        object(&release, 100, 5 * day),
        object(&format!("{release}.sha256"), 1, 5 * day),
        object("uses/2026-01-01/pc-1-1.tsv", 10, 30 * day),
    ];
    // Grid 3 was used on day 99.
    let uses = vec![(99 * day, vec!["built/grid-0000000000000003.bin".to_owned()])];
    let protected: BTreeSet<String> = gc::release_units(&format!(
        "# a comment\nmapdata/built/grid-0000000000000001.bin\t{sha}\t100\nmapdata/foo.mapdata\tsha\t1\n"
    ))
    .unwrap();
    assert_eq!(protected, BTreeSet::from(["built/grid-0000000000000001.bin".to_owned(), release.clone()]));
    let names = |units: &[gc::Unit]| units.iter().map(|u| u.name.clone()).collect::<Vec<_>>();
    // No age limit, a budget for all: everything kept, the release's files first.
    let plan = gc::plan(&listed, &uses, &protected, now, u64::MAX, 1000);
    assert_eq!(plan.keep.len(), 6);
    assert!(plan.drop.is_empty());
    // Kept: the release's grid and file (old but protected), then by last use: grid 3 (day 99), grid 2 (day 98), the sight
    // tree (day 97); the use list is 70 days old.
    let plan = gc::plan(&listed, &uses, &protected, now, 30 * day, 1000);
    assert_eq!(
        names(&plan.keep),
        [
            "built/grid-0000000000000001.bin",
            release.as_str(),
            "built/grid-0000000000000003.bin",
            "built/grid-0000000000000002.bin",
            "built/sight-0000000000000004.bin"
        ]
    );
    assert_eq!(plan.keep[0].paths.len(), 2);
    assert_eq!(names(&plan.drop), ["uses/2026-01-01/pc-1-1.tsv"]);
    // A smaller budget drops the sight tree, and keeps the protected files whatever the budget.
    let plan = gc::plan(&listed, &uses, &protected, now, 30 * day, 450);
    assert_eq!(names(&plan.drop), ["built/sight-0000000000000004.bin", "uses/2026-01-01/pc-1-1.tsv"]);
    let plan = gc::plan(&listed, &uses, &protected, now, 30 * day, 0);
    assert_eq!(names(&plan.keep), ["built/grid-0000000000000001.bin", release.as_str()]);
    // Oldest first: a newer unit over the budget goes, and an older small one that would fit goes with it.
    let listed = vec![object("built/grid-0000000000000004.bin", 500, 99 * day), object("built/grid-0000000000000005.bin", 10, 98 * day)];
    let plan = gc::plan(&listed, &[], &BTreeSet::new(), now, 30 * day, 100);
    assert!(plan.keep.is_empty());
    assert_eq!(names(&plan.drop), ["built/grid-0000000000000004.bin", "built/grid-0000000000000005.bin"]);
}

#[test]
fn the_settings_name_the_tiers_and_who_writes() {
    let vars = |pairs: &'static [(&'static str, &'static str)]| move |name: &str| pairs.iter().find(|(k, _)| *k == name).map(|(_, v)| (*v).to_owned());
    assert!(MapCache::from_vars(vars(&[])).unwrap().is_none());
    let cache = MapCache::from_vars(vars(&[
        (CACHE_ENV, "dir:/tmp/own, ssh:box:/srv/c, share:/mnt/team,s3:https://example.invalid/bucket"),
        (PUSH_ENV, "on"),
        (WRITER_ENV, "release pc"),
    ]))
    .unwrap()
    .unwrap();
    assert_eq!(cache.tiers().iter().map(|t| t.role).collect::<Vec<_>>(), [Role::Own, Role::Shared, Role::Shared, Role::Shared]);
    let line = cache.describe();
    assert!(line.contains("dir:/tmp/own (read, write)") && line.contains("ssh:box:/srv/c (read, write)"), "{line}");
    assert!(line.contains("s3:https://example.invalid/bucket (anonymous) (read, write)"), "{line}");
    assert!(line.contains("writer release_pc"), "{line}");
    // `on`: this machine's folder under the home folder, then the host's.
    let usual = MapCache::from_vars(vars(&[(CACHE_ENV, "on"), ("HOME", "/home/dev/")])).unwrap().unwrap();
    let line = usual.describe();
    assert!(
        line.contains(&format!("dir:/home/dev/{DEFAULT_OWN} (read, write), then ssh:{}:{} (read)", ssh::DEFAULT_HOST, ssh::DEFAULT_ROOT)),
        "{line}"
    );
    assert!(MapCache::from_vars(vars(&[(CACHE_ENV, "on")])).is_err());
    let reader = MapCache::from_vars(vars(&[(CACHE_ENV, "dir:/tmp/own,share:/mnt/team")])).unwrap().unwrap();
    let line = reader.describe();
    assert!(line.contains("dir:/tmp/own (read, write)") && line.contains("dir:/mnt/team (read)"), "{line}");
    assert!(MapCache::from_vars(vars(&[(CACHE_ENV, "ftp://x")])).is_err());
    assert!(MapCache::from_vars(vars(&[(CACHE_ENV, "ssh:box")])).is_err());
    assert!(MapCache::from_vars(vars(&[(CACHE_ENV, "dir:/x"), (PUSH_ENV, "yes")])).is_err());
}

/// The release PC stores a release's files by their bytes and its list; whoever deploys fetches them by the list into a
/// folder laid out as the data volume, tactics too, each file taken only with the list's sha256 and size. Eviction keeps the
/// newest lists' files.
#[test]
fn a_release_goes_in_by_its_list_and_comes_out_by_it() {
    let (shared_dir, release_pc, deploy, work) = (temp_dir("shared"), temp_dir("release-pc"), temp_dir("deploy"), temp_dir("work"));
    let built = release_pc.join("mapdata/built");
    std::fs::create_dir_all(&built).unwrap();
    built_file(&built.join("grid-0123456789abcdef.bin"), mapdata::built::GRID_MAGIC, KEY, b"grid");
    built_file(&built.join("tactics-00000000000000ff.bin"), mapdata::built::TACTICS_MAGIC, 0xff, b"tactics");
    let row = |name: &str| {
        let (sha256, size) = sha256_file(&built.join(name)).unwrap();
        format!("mapdata/built/{name}\t{sha256}\t{size}\n")
    };
    let list = format!(
        "# the list\nmapdata/level_01_day_4.mapdata\t{}\t1\n{}{}",
        "0".repeat(64),
        row("grid-0123456789abcdef.bin"),
        row("tactics-00000000000000ff.bin")
    );
    let rows = release::release_files(&list).unwrap();
    assert_eq!(rows.len(), 2);

    let release = MapCache::new(vec![shared(&shared_dir)], true, "release");
    let stored = release.put_release(&rows, &release_pc);
    assert_eq!((stored.moved, stored.had, stored.missing.len()), (2, 0, 0), "{stored:?}");
    assert_eq!(release.put_release(&rows, &release_pc).had, 2);
    assert_eq!(release.put_release_list(&list).unwrap(), [Stored::New]);
    // The same list again, at another time: had.
    assert_eq!(release.put_release_list(&list).unwrap(), [Stored::Had]);
    assert!(release.put_release_list("# no rows\n").is_err());

    let deployer = MapCache::new(vec![shared(&shared_dir)], false, "deploy");
    let fetched = deployer.fetch_release(&rows, &deploy);
    assert_eq!((fetched.moved, fetched.missing.len()), (2, 0), "{fetched:?}");
    for row in &rows {
        assert_eq!(std::fs::read(deploy.join(&row.path)).unwrap(), std::fs::read(release_pc.join(&row.path)).unwrap());
    }
    assert_eq!(deployer.fetch_release(&rows, &deploy).had, 2);
    // A list naming other bytes: nothing taken.
    let mut other = rows.clone();
    other[0].sha256 = "1".repeat(64);
    let fetched = deployer.fetch_release(&other[..1], &work);
    assert_eq!(fetched.missing.len(), 1, "{fetched:?}");
    assert!(!work.join(&other[0].path).exists());
    assert!(release::release_files("mapdata/built/x.bin\tnot-a-sha\t1\n").is_err());

    // The newest list keeps its files, the list itself, and the built/ names of its rows.
    let dir = local::Dir::new(shared_dir.clone());
    let kept = gc::newest_release_units(&dir, 2).unwrap();
    let lists = dir.list(release::LISTS).unwrap();
    assert_eq!(lists.len(), 2, "the list and its claim: {lists:?}");
    assert!(kept.contains(&lists[0].path));
    for row in &rows {
        assert!(kept.contains(&row.cache_path()) && kept.contains(&format!("built/{}", row.name())));
    }
    assert!(gc::newest_release_units(&dir, 0).unwrap().is_empty());
    for dir in [shared_dir, release_pc, deploy, work] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn dates_are_utc_days() {
    assert_eq!(date_of(0), "1970-01-01");
    assert_eq!(date_of(1_796_428_800), "2026-12-05");
    assert_eq!(stamp_of(1_796_428_800 + 20 * 3600 + 15 * 60 + 7), "20261205T201507Z");
    assert_eq!(days_from_civil(2026, 12, 5) * 86_400, 1_796_428_800);
    assert_eq!(s3::parse_time("2026-12-05T18:30:15.123Z"), Some(1_796_428_800 + 18 * 3600 + 30 * 60 + 15));
}
