//! [bench speed] The bench's worlds from a cache of built grids and sight trees (`SRP_BENCH_GRID_CACHE=<dir>`): most of a bench
//! match's wall time was building its map's world (the grid's build, 31-1043 s a match against 8-40 s of play in 60 rev56 and v6
//! bench logs), the same world for every seed, arm and session. With the variable set, [`world`] reads the map's grid and sight
//! tree from `<dir>` by their keys and builds (and writes) a part only on a miss; unset, it is `World::build_with_extras`.
//!
//! What a file's key covers:
//! - the grid: the server's own key (`mapdata::grid_key_with_links`: the walker triangles as placed, the play area, the cell, the
//!   grid body, the seeds, the off-mesh links and the build's algorithm numbers), the spawns (`WalkGrid::build_kept_with_links`
//!   keeps their pockets; the server's key leaves them out because its maps share a grid only between projects of one geometry),
//!   and, when the grid body flies the rim jumps (`Body::rim_jumps`), the map file's digest: the jumps fly on the game's shapes
//!   (`Collision::build_exe`: the map's objects, placements and library meshes), which the walker triangles do not hold;
//! - the sight tree: the server's own key (`mapdata::sight_key`: the bullet triangles and their armor);
//! - each: its builder's source, baked into the binary at compile time (its file names carry it, so the files of another builder
//!   are never read): [incremental grids] `mapdata::source::SRC_GRID` for a grid, `SRC_SIGHT` for a sight tree, the digests of
//!   the tokens each build and its file reach (`mapdata-srchash`: no comments, docs, tests or `src/bin`; the lock's entries of
//!   the dependencies, the profiles, the toolchain). A comment edit renames no file, and a grid pass's edit no sight tree.
//!
//! The tables `mapdata::GridExtras` adds are not cached: they are made from the read grid as the server's map store makes them
//! (`bots::maps`), by the one `GridExtras::apply`. A file is written to a name of its own and renamed in, so a reader never sees
//! half of one and two sessions writing the same key never mix; the runs that miss a key together build it once (its lock file); a
//! file that does not read back (the key, the digest) is built again.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Instant;

use mapdata::digest::Digest;
use mapdata::grid::memo::{Memo, Mode};
use mapdata::{Body, GridExtras, MapData, OffMeshLinks, RayTree, WalkGrid, World};

use super::settings::bench_settings;

/// The cache of this run (`SRP_BENCH_GRID_CACHE`), or none.
struct Cache {
    dir: PathBuf,
    /// [shared map cache] The shared cache of built maps (`SRP_MAP_CACHE`, `docs/notes/bot_map_cache.md`), or none: a file this
    /// folder lacks is fetched from it (under `bench/<file name>`) before it is built, and a file built here is stored there;
    /// a memo build pulls its world's segments first and pushes its new ones after.
    shared: Option<map_cache::MapCache>,
}

fn cache() -> Option<&'static Cache> {
    static CACHE: OnceLock<Option<Cache>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            let dir = PathBuf::from(bench_settings().var_os("SRP_BENCH_GRID_CACHE").filter(|d| !d.is_empty())?);
            make_shared_dir(&dir).unwrap_or_else(|why| panic!("SRP_BENCH_GRID_CACHE={}: {why}", dir.display()));
            eprintln!(
                "  grid cache: {} (grid source {}, sight source {})",
                dir.display(),
                mapdata::source::short(mapdata::source::SRC_GRID),
                mapdata::source::short(mapdata::source::SRC_SIGHT)
            );
            let shared = map_cache::MapCache::from_vars(|name| bench_settings().var(name).ok())
                .unwrap_or_else(|why| panic!("{why}"));
            if let Some(shared) = &shared {
                eprintln!("  grid cache: {}", shared.describe());
            }
            Some(Cache { dir, shared })
        })
        .as_ref()
}

/// `dir`, made when missing, writable by every user (with the sticky bit: each user's files are only that user's to replace) so
/// the sessions' benches share one cache.
fn make_shared_dir(dir: &Path) -> std::io::Result<()> {
    if dir.is_dir() {
        return Ok(());
    }
    std::fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o1777))?;
    }
    Ok(())
}

/// [incremental grids PR 5] The grid build's job memo mode (`SRP_BENCH_GRID_MEMO`, [`Mode::parse`]); unset or empty: off.
fn memo_mode() -> Mode {
    bench_settings()
        .var("SRP_BENCH_GRID_MEMO")
        .ok()
        .filter(|v| !v.is_empty())
        .map_or(Mode::Off, |v| Mode::parse(&v).unwrap_or_else(|why| panic!("{why}")))
}

/// How a part of the world came.
#[derive(Clone, Copy, Debug)]
enum Made {
    Read,
    /// [shared map cache] From the shared cache, then read here.
    Fetched,
    Built,
}

/// [`World::build_with_extras`] of `map` (`map_file`: the digest of its file's bytes, as the server's map store takes it), its
/// grid and sight tree read from the run's cache when it has them (and written there when built); with no cache,
/// `World::build_with_extras` itself.
pub(crate) fn world(
    map: MapData,
    map_file: u64,
    cell: f32,
    body: Body,
    links: OffMeshLinks,
    extras: GridExtras,
) -> World {
    let Some(cache) = cache() else {
        return World::build_with_extras(map, cell, body, links, extras);
    };
    // As `World::build_with_extras`, each part by its key.
    let started = Instant::now();
    let spawns: Vec<mapdata::Vec3> = map.spawns.iter().map(|s| s.position).collect();
    let walker = map.walker_triangles();
    let (area, seeds) = (map.play_area(mapdata::AREA_MARGIN), map.grid_seeds());
    let grid_key = {
        let mut digest = Digest::new();
        digest.u64(mapdata::grid_key_with_links(
            &walker, area, cell, body, &seeds, links,
        ));
        digest.len(spawns.len());
        for spawn in &spawns {
            [spawn.x, spawn.y, spawn.z]
                .into_iter()
                .for_each(|v| digest.f32(v));
        }
        if body.rim_jumps {
            digest.u64(map_file);
        }
        digest.finish()
    };
    // [incremental grids PR 5] The job memo (`SRP_BENCH_GRID_MEMO`, off by default): its segments under the cache's `memo/`, a
    // folder a world ([`World::memo_global`]). A grid that read the memo (`use`, `verify`) is named apart (`bench-grid-memo-`)
    // until the memo's byte proof passes: a memo build never lands under a full build's name. A `write-only` build reads none of
    // it (every job runs, the memo only stores): it is a full build and keeps the full build's name, so a round built
    // write-only fills the memo and is read by every later run.
    let memo_mode = memo_mode();
    let named = match memo_mode {
        Mode::Off | Mode::WriteOnly => "bench-grid",
        Mode::Use | Mode::Verify { .. } => "bench-grid-memo",
    };
    // [shared map cache] How the grid is made, in its claim when stored in the shared cache.
    let grid_made_as = match memo_mode {
        Mode::Off => "full".to_owned(),
        Mode::WriteOnly => "full (memo write-only)".to_owned(),
        Mode::Use => "memo-use".to_owned(),
        Mode::Verify { per_million } => format!("memo-verify={per_million}/1000000"),
    };
    let (grid, grid_made) = cache.read_or_build(
        format!("{named}-{}-{grid_key:016x}.bin", mapdata::source::short(mapdata::source::SRC_GRID)),
        &grid_made_as,
        |path| WalkGrid::read(path, grid_key, body),
        || {
            let global = World::memo_global(&map, &walker, map_file, cell, body, links);
            let world = mapdata::source::short(global);
            let memo_dir = cache.dir.join("memo").join(&world);
            // [shared map cache] A build that reads the memo first takes the segments other machines stored for this world.
            if let (Some(shared), Mode::Use | Mode::Verify { .. }) = (&cache.shared, memo_mode) {
                match shared.pull_memo(&world, &memo_dir) {
                    Ok(sync) => eprintln!(
                        "  grid cache: memo world {world}: {} segments here, {} fetched ({} MB)",
                        sync.local,
                        sync.moved,
                        sync.bytes >> 20
                    ),
                    Err(why) => eprintln!("  grid cache: memo world {world} not pulled: {why}"),
                }
            }
            let mut memo = Memo::new(memo_mode, memo_dir.clone(), global);
            let (grid, stats) = World::map_grid_memo(&map, &walker, cell, body, links, &mut memo);
            if let (Some(shared), true) = (&cache.shared, memo_mode != Mode::Off) {
                match shared.push_memo(&world, &memo_dir) {
                    Ok(sync) => eprintln!(
                        "  grid cache: memo world {world}: {} segments stored in the shared cache ({} MB)",
                        sync.moved,
                        sync.bytes >> 20
                    ),
                    Err(why) => eprintln!("  grid cache: memo world {world} not pushed: {why}"),
                }
            }
            if memo_mode != Mode::Off {
                eprintln!("  grid cache: memo {memo_mode:?} in {}", cache.dir.join("memo").join(mapdata::source::short(global)).display());
                for line in memo.table().lines() {
                    eprintln!("  grid cache: memo: {line}");
                }
            }
            // [incremental grids] Where the build's time went: per pass and per `parallel` call (`mapdata::grid::timing`).
            // [body physics S5b] R1's counts and the stored run-ins' replays, a line a build; each press whose run-up did not replay.
            let (r1, run_ins) = (stats.r1, &stats.run_ins);
            eprintln!(
                "  grid cache: R1 across {} walk_kept {} re_pressed {} dropped {}; run-ins replayed {} not {}",
                r1.across, r1.walk_kept, r1.re_pressed, r1.dropped, run_ins.replayed, run_ins.not_replayed
            );
            for (from, to, walk) in &run_ins.not_replayed_links {
                eprintln!("  grid cache: run-in not replayed: {from:?} -> {to:?} walk {walk}");
            }
            // [nav-pocket] The pocket exits flown and the narrow jump links (`mapdata::grid::narrow`): counts, then each pocket the
            // flights shut and each link cut.
            let (exits, narrow) = (&stats.exits, &stats.narrow);
            eprintln!(
                "  grid cache: exits flown {} no press {} narrow {} pockets shut by the flights {} ({} floors); narrow jumps {} re-pressed {} retargeted {} kept {} cut {} left {}",
                exits.flown,
                exits.no_press,
                exits.narrow,
                exits.shut_by_flights,
                exits.shut_floors,
                narrow.narrow,
                narrow.re_pressed,
                narrow.retargeted,
                narrow.kept_off_top,
                narrow.cut,
                narrow.left
            );
            eprintln!("  grid cache: pockets shut with no exit to fly {} ({} floors)", exits.shut_unflown, exits.shut_unflown_floors);
            for at in &exits.shut_unflown_at {
                eprintln!("  grid cache: pocket shut with no exit to fly at {at:?}");
            }
            for (at, judged) in &exits.shut {
                eprintln!("  grid cache: pocket shut by the flights at {at:?}: exits {judged:?}");
            }
            let drops = &stats.drops;
            eprintln!(
                "  grid cache: drop landings judged {} re-pressed {} moved {} cut {}",
                drops.judged, drops.re_pressed, drops.moved, drops.cut
            );
            let fin = stats.off_finalized;
            eprintln!(
                "  grid cache: off-links finalized: reordered {} self_loops {} duplicates {} in_cap_trimmed {}",
                fin.reordered, fin.self_loops, fin.duplicates, fin.in_cap_trimmed
            );
            // [landing walk-on] What only the walk-on lands: exits, drop landings, narrow jumps.
            eprintln!(
                "  grid cache: walk-on exits {} drop landings {} narrow jumps {}",
                exits.walked_on.len(),
                drops.walked_on_links.len(),
                narrow.walked_on
            );
            for (from, to, keys) in &exits.walked_on {
                eprintln!("  grid cache: exit walked on: {from:?} -> {to:?} keys {keys:#x}");
            }
            for (from, to, press, keys) in &drops.walked_on_links {
                eprintln!("  grid cache: drop landing walked on: {from:?} -> {to:?} {press:?} keys {keys:#x}");
            }
            for (from, to, moved, press) in &drops.moved_links {
                eprintln!("  grid cache: drop landing moved: {from:?} -> {to:?} now {moved:?} {press:?}");
            }
            for (from, to, rest, press) in &drops.cut_links {
                eprintln!("  grid cache: drop landing cut: {from:?} -> {to:?} {press:?} rests on {rest:?}");
            }
            eprintln!("  grid cache: window leads judged {} trimmed {}", stats.windows.judged, stats.windows.trimmed);
            // [press rest] The scorer's choices the rest and centre rules changed.
            eprintln!("  grid cache: press choices: rest off the take-off floor passed over {}, centred {}", stats.press_choice.0, stats.press_choice.1);
            let (settled, hits, settling) = stats.press_rests;
            eprintln!("  grid cache: press rests settled {settled}, from the cache {hits}, {settling:.1} s settling (summed over threads)");
            for (from, to, press, before, after) in &stats.windows.trimmed_links {
                eprintln!("  grid cache: window trimmed: {from:?} -> {to:?} {press:?} mask {before:#06x} -> {after:#06x}");
            }
            for (from, to, press, bits) in &narrow.cut_links {
                eprintln!("  grid cache: narrow jump cut: {from:?} -> {to:?} {press:?} mask {bits:#06x}");
            }
            for line in stats.timing.table().lines() {
                eprintln!("  grid cache: build time: {line}");
            }
            // A grid its own file's read would refuse: an error naming the link (it would be built again at every run).
            if let Some(problem) = grid.off_links_problem() {
                eprintln!("  grid cache: ERROR: the grid breaks the off-mesh links' rule: {problem}");
            }
            if let Some(problem) = grid.line_tops_problem() {
                eprintln!("  grid cache: ERROR: the grid breaks the line tops' rule: {problem}");
            }
            grid
        },
        |grid, path| grid.write(path, grid_key),
    );
    let grid_s = started.elapsed().as_secs_f32();
    let grid = extras.apply(grid, &walker, &map);
    drop(walker);
    let extras_s = started.elapsed().as_secs_f32() - grid_s;
    let bullet = map.bullet_mesh();
    let sight_key = bullet.key();
    let (sight, sight_made) = cache.read_or_build(
        format!("bench-sight-{}-{sight_key:016x}.bin", mapdata::source::short(mapdata::source::SRC_SIGHT)),
        "full",
        |path| RayTree::read(path, sight_key),
        || bullet.build_tree(),
        |sight, path| sight.write(path, sight_key),
    );
    drop(bullet);
    let sight_s = started.elapsed().as_secs_f32() - grid_s - extras_s;
    eprintln!(
        "  grid cache: grid {grid_made:?} {grid_s:.2} s (key {grid_key:016x}), its tables {extras_s:.2} s, sight tree {sight_made:?} {sight_s:.2} s (key {sight_key:016x})"
    );
    if let Some(shared) = &cache.shared
        && let Err(why) = shared.record_uses()
    {
        eprintln!("  grid cache: the shared cache's use list not stored: {why}");
    }
    World::assemble(map, grid.into(), sight.into())
}

impl Cache {
    /// The part in `file_name` if it reads back, else built by `build` and written there (to a name of its own, renamed in). On a
    /// miss the run holds the key's lock file (`<file_name>.lock`, the system's lock, let go when the run ends however it ends)
    /// and looks again: the jobs of one map started together build it once, the others read what it wrote.
    /// [shared map cache] Under the lock, a miss is fetched from the shared cache first (`bench/<file_name>`); a part built here
    /// is stored there, its claim saying `made_as`.
    fn read_or_build<T>(
        &self,
        file_name: String,
        made_as: &str,
        read: impl Fn(&Path) -> Result<T, mapdata::Error>,
        build: impl FnOnce() -> T,
        write: impl FnOnce(&T, &Path) -> Result<(), mapdata::Error>,
    ) -> (T, Made) {
        let path = self.dir.join(&file_name);
        let read_back = || match path.is_file().then(|| read(&path)) {
            Some(Ok(value)) => Some(value),
            Some(Err(why)) => {
                eprintln!("  grid cache: {file_name} refused ({why})");
                None
            }
            None => None,
        };
        if let Some(value) = read_back() {
            return (value, Made::Read);
        }
        let lock_path = self.dir.join(format!("{file_name}.lock"));
        // Another user's lock file opens for reading only (the folder's sticky bit); the lock works on either.
        let lock = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(&lock_path)
            .or_else(|_| std::fs::File::open(&lock_path))
            .and_then(|file| file.lock().map(|()| file));
        match &lock {
            Ok(_) => {
                if let Some(value) = read_back() {
                    return (value, Made::Read);
                }
            }
            Err(why) => eprintln!(
                "  grid cache: {} not locked ({why}); built without the lock",
                lock_path.display()
            ),
        }
        let shared_path = format!("bench/{file_name}");
        if let Some(shared) = &self.shared {
            match shared.fetch(&shared_path, &path) {
                Ok(map_cache::Fetched::Hit { tier }) => {
                    if let Some(value) = read_back() {
                        eprintln!("  grid cache: {file_name} fetched from the shared cache's tier {tier}");
                        return (value, Made::Fetched);
                    }
                    // Refused by its own read: not fetched from this machine's own tiers again; built and written over.
                    shared.forget_own(&shared_path);
                }
                Ok(map_cache::Fetched::Miss) => {}
                Err(why) => eprintln!("  grid cache: {file_name} not fetched: {why}"),
            }
        }
        let value = build();
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let own = self
            .dir
            .join(format!(".part-{}-{nanos}-{file_name}", std::process::id()));
        let written = write(&value, &own)
            .map_err(|e| format!("write failed: {e}"))
            .and_then(|()| {
                read(&own)
                    .map(|_| ())
                    .map_err(|e| format!("read-back refused ({e})"))
            })
            .and_then(|()| {
                std::fs::rename(&own, &path).map_err(|e| format!("{}: {e}", path.display()))
            });
        match written {
            Err(why) => {
                let _ = std::fs::remove_file(&own);
                eprintln!("  grid cache: ERROR: {file_name} not written: {why}; this run built it");
            }
            Ok(()) => {
                if let Some(shared) = &self.shared {
                    let grid_src = mapdata::source::short(mapdata::source::SRC_GRID);
                    let sight_src = mapdata::source::short(mapdata::source::SRC_SIGHT);
                    let notes = [("made", made_as), ("grid_src", &grid_src), ("sight_src", &sight_src), ("tool", "bench")];
                    if let Err(why) = shared.store(&shared_path, &path, &notes) {
                        eprintln!("  grid cache: {file_name} not stored in the shared cache: {why}");
                    }
                }
            }
        }
        (value, Made::Built)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let dir = std::env::temp_dir().join(format!("srp-grid-cache-{tag}-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn read_or_build_does_not_rename_when_read_back_refuses() {
        let dir = temp_dir("refuse");
        let cache = Cache { dir: dir.clone(), shared: None };
        let (val, made) = cache.read_or_build(
            "bad.bin".to_owned(),
            "full",
            |_| Err(mapdata::Error("bad off-mesh links".to_owned())),
            || 42u32,
            |_, p| std::fs::write(p, b"corrupt").map_err(|e| mapdata::Error(e.to_string())),
        );
        assert_eq!(val, 42);
        assert!(matches!(made, Made::Built));
        assert!(!dir.join("bad.bin").exists(), "bad file must not be renamed into cache");
        let leftover: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().starts_with(".part-"))
            .collect();
        assert!(leftover.is_empty(), "temp part file must be cleaned up");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn read_or_build_renames_after_clean_read_back() {
        let dir = temp_dir("ok");
        let cache = Cache { dir: dir.clone(), shared: None };
        let (val, made) = cache.read_or_build(
            "good.bin".to_owned(),
            "full",
            |p| {
                let s = std::fs::read_to_string(p).map_err(|e| mapdata::Error(e.to_string()))?;
                s.parse::<u32>().map_err(|e| mapdata::Error(e.to_string()))
            },
            || 7u32,
            |v, p| std::fs::write(p, v.to_string()).map_err(|e| mapdata::Error(e.to_string())),
        );
        assert_eq!(val, 7);
        assert!(matches!(made, Made::Built));
        assert!(dir.join("good.bin").is_file());
        let (val2, made2) = cache.read_or_build(
            "good.bin".to_owned(),
            "full",
            |p| {
                let s = std::fs::read_to_string(p).map_err(|e| mapdata::Error(e.to_string()))?;
                s.parse::<u32>().map_err(|e| mapdata::Error(e.to_string()))
            },
            || panic!("should read cached file"),
            |_, _| panic!("should not rewrite cached file"),
        );
        assert_eq!(val2, 7);
        assert!(matches!(made2, Made::Read));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// [shared map cache] Two benches' folders sharing one cache: what the first builds, the second fetches and reads, building
    /// nothing; its claim says how the first made it.
    #[test]
    fn a_second_bench_fetches_what_the_first_built_from_the_shared_cache() {
        let (dir_a, dir_b, shared) = (temp_dir("bench-a"), temp_dir("bench-b"), temp_dir("bench-shared"));
        let tier = |push: bool| {
            map_cache::MapCache::new(
                vec![map_cache::Tier {
                    backend: Box::new(map_cache::local::Dir::new(shared.clone())),
                    role: map_cache::Role::Shared,
                }],
                push,
                "bench",
            )
        };
        let key = 0x0123_4567_89ab_cdef_u64;
        let name = format!("bench-grid-memo-0000000000000001-{key:016x}.bin");
        let read = |p: &Path| mapdata::built::read(p, mapdata::built::GRID_MAGIC, key, |input| input.u64(), |v| *v);
        let write = |v: &u64, p: &Path| mapdata::built::write(p, mapdata::built::GRID_MAGIC, key, *v, |out| out.u64(*v));
        let a = Cache { dir: dir_a.clone(), shared: Some(tier(true)) };
        let (value, made) = a.read_or_build(name.clone(), "memo-use", read, || 99u64, write);
        assert_eq!(value, 99);
        assert!(matches!(made, Made::Built));
        let claim = std::fs::read_to_string(shared.join(format!("bench/{name}.sha256"))).unwrap();
        assert!(claim.contains("made=memo-use") && claim.contains("tool=bench"), "{claim}");

        let b = Cache { dir: dir_b.clone(), shared: Some(tier(false)) };
        let (value, made) = b.read_or_build(name.clone(), "memo-use", read, || panic!("fetched, not built"), |_, _| panic!("not written"));
        assert_eq!(value, 99);
        assert!(matches!(made, Made::Fetched));
        assert_eq!(std::fs::read(dir_b.join(&name)).unwrap(), std::fs::read(dir_a.join(&name)).unwrap());
        for dir in [dir_a, dir_b, shared] {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}
