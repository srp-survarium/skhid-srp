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
    let sight = "built/sight-0123456789abcdef-00000000000000aa.bin";
    assert!(Kind::of(sight).unwrap().check(&file).unwrap_err().contains("another kind"));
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

/// A grid is kept by its name; a sight tree by its name and its sight builder's source, so two sight builders' trees of one
/// key never share a name.
#[test]
fn a_sight_tree_is_kept_under_its_builders_source() {
    assert_eq!(built_path("grid-0123456789abcdef.bin", "00000000000000aa").unwrap(), GRID);
    assert_eq!(
        built_path("sight-0123456789abcdef.bin", "00000000000000aa").unwrap(),
        "built/sight-0123456789abcdef-00000000000000aa.bin"
    );
    assert_ne!(built_path("sight-0123456789abcdef.bin", "00000000000000aa"), built_path("sight-0123456789abcdef.bin", "00000000000000bb"));
    assert!(built_path("sight-0123456789abcdef.bin", "aa").is_err());
    assert!(built_path("tactics-0123456789abcdef.bin", "00000000000000aa").is_err());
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
        Kind::of("built/sight-0000000000000001-00000000000000aa.bin").unwrap(),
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
        // A sight tree without its builder's source, or with a short one.
        "built/sight-0000000000000001.bin",
        "built/sight-0000000000000001-aa.bin",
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

const SIGHT_4: &str = "built/sight-0000000000000004-00000000000000aa.bin";
const OLD_SIGHT: &str = "built/sight-0000000000000004.bin";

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
        object(SIGHT_4, 300, 97 * day),
        object(&format!("{SIGHT_4}.sha256"), 1, 97 * day),
        object(&release, 100, 5 * day),
        object(&format!("{release}.sha256"), 1, 5 * day),
        object("uses/2026-01-01/pc-1-1.tsv", 10, 30 * day),
        // An older cache's sight tree, without its builder's source: the cache's own, never read again, dropped by age.
        object(OLD_SIGHT, 5, day),
        // Not the cache's: never an entry, never dropped.
        object("notes/readme.txt", 5, day),
        object("built/sight-00000000000004.bin", 5, day),
        object("probe/x.txt", 5, day),
    ];
    // Grid 3 was used on day 99.
    let uses = vec![(99 * day, vec!["built/grid-0000000000000003.bin".to_owned()])];
    let protected = BTreeSet::from(["built/grid-0000000000000001.bin".to_owned(), release.clone()]);
    let names = |units: &[gc::Unit]| units.iter().map(|u| u.name.clone()).collect::<Vec<_>>();
    // No age limit, a budget for all: everything kept, the release's files first.
    let plan = gc::plan(&listed, &uses, &protected, now, u64::MAX, 1000);
    assert_eq!(plan.keep.len(), 7);
    assert!(plan.drop.is_empty());
    // Kept: the release's grid and file (old but protected), then by last use: grid 3 (day 99), grid 2 (day 98), the sight
    // tree (day 97); the use list is 70 days old, the old-format sight tree 99.
    let plan = gc::plan(&listed, &uses, &protected, now, 30 * day, 1000);
    assert_eq!(
        names(&plan.keep),
        [
            "built/grid-0000000000000001.bin",
            release.as_str(),
            "built/grid-0000000000000003.bin",
            "built/grid-0000000000000002.bin",
            SIGHT_4
        ]
    );
    assert_eq!(plan.keep[0].paths.len(), 2);
    assert_eq!(names(&plan.drop), ["uses/2026-01-01/pc-1-1.tsv", OLD_SIGHT]);
    // A smaller budget drops the sight tree, and keeps the protected files whatever the budget.
    let plan = gc::plan(&listed, &uses, &protected, now, 30 * day, 450);
    assert_eq!(names(&plan.drop), [SIGHT_4, "uses/2026-01-01/pc-1-1.tsv", OLD_SIGHT]);
    let plan = gc::plan(&listed, &uses, &protected, now, 30 * day, 0);
    assert_eq!(names(&plan.keep), ["built/grid-0000000000000001.bin", release.as_str()]);
    // Nothing else of the folder goes, even with no budget at all.
    let dropped: Vec<&String> = plan.drop.iter().flat_map(|u| &u.paths).collect();
    assert_eq!(dropped.len(), 8, "{dropped:?}");
    assert!(
        dropped.iter().all(|p| Kind::of(p.strip_suffix(".sha256").unwrap_or(p)).is_ok() || p.as_str() == OLD_SIGHT),
        "{dropped:?}"
    );
    assert!(gc::old_format(OLD_SIGHT) && !gc::old_format(SIGHT_4) && !gc::old_format("built/sight-00000000000004.bin"));
    // The old format is never fetched or stored.
    assert!(Kind::of(OLD_SIGHT).is_err());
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
    // Push: on or 1 writes the shared tiers; off, 0 or unset reads them only.
    for (value, writes) in [("on", true), ("1", true), ("off", false), ("0", false), ("", false)] {
        let pairs: &'static [(&'static str, &'static str)] = Box::leak(Box::new([(CACHE_ENV, "share:/mnt/team"), (PUSH_ENV, value)]));
        let line = MapCache::from_vars(vars(pairs)).unwrap().unwrap().describe();
        assert_eq!(line.contains("(read, write)"), writes, "{value}: {line}");
    }
    // Pushing grids of unchecked memo results needs pushing at all; values as for push.
    let push = |push: &'static str, memo: &'static str| {
        MapCache::from_vars(vars(Box::leak(Box::new([(CACHE_ENV, "share:/mnt/team"), (PUSH_ENV, push), (PUSH_MEMO_ENV, memo)]))))
            .map(|cache| cache.unwrap().push())
    };
    assert_eq!(push("", ""), Ok(Push::Off));
    assert_eq!(push("on", ""), Ok(Push::Checked));
    assert_eq!(push("on", "off"), Ok(Push::Checked));
    assert_eq!(push("1", "1"), Ok(Push::WithMemo));
    assert_eq!(push("on", "on"), Ok(Push::WithMemo));
    assert!(push("", "on").unwrap_err().contains("without SRP_MAP_CACHE_PUSH=on"));
    assert!(push("on", "yes").is_err());
    // An ssh store's folder must be a folder below / (an empty one is the login's home folder).
    for spec in ["ssh:box:/", "ssh:box:", "ssh:box:cache", "ssh:box:/srv/./x"] {
        assert!(MapCache::from_vars(vars(Box::leak(Box::new([(CACHE_ENV, spec)])))).is_err(), "{spec}");
    }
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
    // The same list again while it is the newest: had.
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

/// A list released again (bot data that did not change) is stored again under its new time, so it is among the newest
/// releases; a list stored twice counts once.
#[test]
fn a_list_released_again_is_among_the_newest() {
    let shared_dir = temp_dir("relist");
    let release = MapCache::new(vec![shared(&shared_dir)], true, "release");
    let list = |n: u8| format!("mapdata/built/grid-000000000000000{n}.bin\t{}\t1\n", format!("{n:02x}").repeat(32));
    let day = 86_400;
    let at = 1_796_428_800;
    assert_eq!(release.put_release_list_at(&list(1), at).unwrap(), [Stored::New]);
    assert_eq!(release.put_release_list_at(&list(2), at + day).unwrap(), [Stored::New]);
    assert_eq!(release.put_release_list_at(&list(3), at + 2 * day).unwrap(), [Stored::New]);
    // List 1 again: stored under the new time.
    assert_eq!(release.put_release_list_at(&list(1), at + 3 * day).unwrap(), [Stored::New]);
    let dir = local::Dir::new(shared_dir.clone());
    let newest = release::newest_lists(&dir, 2).unwrap();
    assert_eq!(newest.iter().map(|(_, text)| text.clone()).collect::<Vec<_>>(), [list(1), list(3)]);
    assert!(newest[0].0.starts_with(&format!("{}{}", release::LISTS, stamp_of(at + 3 * day))), "{newest:?}");
    // Three releases: list 1 counts once.
    assert_eq!(release::newest_lists(&dir, 3).unwrap().iter().map(|(_, t)| t.clone()).collect::<Vec<_>>(), [list(1), list(3), list(2)]);
    let _ = std::fs::remove_dir_all(shared_dir);
}

/// A release keeps the sight trees whose claim names its bytes, of every sight builder that stored that key; others of the
/// key, and other keys, are not kept by it.
#[test]
fn a_release_keeps_the_sight_trees_with_its_bytes() {
    let (shared_dir, work) = (temp_dir("release-sight"), temp_dir("work"));
    let writer = MapCache::new(vec![shared(&shared_dir)], true, "builder");
    let (old, new) = (work.join("old"), work.join("new"));
    built_file(&old, mapdata::built::SIGHT_MAGIC, KEY, b"an old builder's");
    built_file(&new, mapdata::built::SIGHT_MAGIC, KEY, b"a new builder's");
    let (old_path, new_path) = (built_path("sight-0123456789abcdef.bin", "00000000000000aa").unwrap(), built_path("sight-0123456789abcdef.bin", "00000000000000bb").unwrap());
    writer.store(&old_path, &old, &[]).unwrap();
    writer.store(&new_path, &new, &[]).unwrap();
    let (sha256, size) = sha256_file(&new).unwrap();
    let list = format!("mapdata/built/sight-0123456789abcdef.bin\t{sha256}\t{size}\nmapdata/built/grid-0000000000000001.bin\t{}\t1\n", "0".repeat(64));
    let dir = local::Dir::new(shared_dir.clone());
    let units = gc::Releases::of(&dir).unwrap().units(&list).unwrap();
    assert!(units.contains(&new_path) && !units.contains(&old_path), "{units:?}");
    assert!(units.contains("built/grid-0000000000000001.bin") && units.contains(&format!("release/{sha256}.bin")));
    for dir in [shared_dir, work] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// A tier whose reads of claims fail (a host that drops the connection, a claim cut short), its other calls as `inner`'s.
struct ClaimsFail {
    inner: local::Dir,
    garbled: bool,
}

impl Backend for ClaimsFail {
    fn describe(&self) -> String {
        "claims-fail".into()
    }
    fn get(&self, path: &str, dest: &Path) -> Result<bool, String> {
        match (path.ends_with(".sha256"), self.garbled) {
            (true, false) => Err("connection reset".into()),
            (true, true) => std::fs::write(dest, "no claim").map(|_| true).map_err(|e| e.to_string()),
            (false, _) => self.inner.get(path, dest),
        }
    }
    fn put_new(&self, path: &str, src: &Path) -> Result<Put, String> {
        self.inner.put_new(path, src)
    }
    fn list(&self, prefix: &str) -> Result<Vec<Listed>, String> {
        self.inner.list(prefix)
    }
    fn delete(&self, path: &str) -> Result<(), String> {
        self.inner.delete(path)
    }
}

/// gc cannot tell whether a kept release needs a sight tree whose claim it cannot read: it stops, and drops nothing. A sight
/// tree with no claim at all (a store under way) is simply not the release's.
#[test]
fn a_release_sight_tree_whose_claim_cannot_be_read_stops_gc() {
    let (shared_dir, work) = (temp_dir("claims-fail"), temp_dir("work"));
    let writer = MapCache::new(vec![shared(&shared_dir)], true, "builder");
    let tree = work.join("sight");
    built_file(&tree, mapdata::built::SIGHT_MAGIC, KEY, b"a sight tree");
    let path = built_path("sight-0123456789abcdef.bin", "00000000000000aa").unwrap();
    writer.store(&path, &tree, &[]).unwrap();
    let (sha256, size) = sha256_file(&tree).unwrap();
    let list = format!("mapdata/built/sight-0123456789abcdef.bin\t{sha256}\t{size}\n");
    assert_eq!(writer.put_release_list(&list).unwrap(), [Stored::New]);
    // Read, the claim keeps the tree.
    let dir = local::Dir::new(shared_dir.clone());
    assert!(gc::newest_release_units(&dir, 2).unwrap().contains(&path));
    // Unread (a failed read, or a text that is no claim): an error naming the claim, not a release without its tree.
    for garbled in [false, true] {
        let failing = ClaimsFail { inner: local::Dir::new(shared_dir.clone()), garbled };
        let why = gc::newest_release_units(&failing, 2).unwrap_err();
        assert!(why.contains(&format!("{path}.sha256")) && why.contains("gc stops"), "{why}");
        assert!(gc::Releases::of(&failing).unwrap().units(&list).is_err());
    }
    // No claim at all: not the release's, no error.
    std::fs::remove_file(shared_dir.join(format!("{path}.sha256"))).unwrap();
    let units = gc::newest_release_units(&dir, 2).unwrap();
    assert!(!units.contains(&path), "{units:?}");
    for dir in [shared_dir, work] {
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
