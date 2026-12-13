//! [shared map cache] A pre-build ([`maps::prebuild`]) through the shared cache of built maps (`map_cache`,
//! `docs/notes/bot_map_cache.md`): every file the maps need is fetched into the built folder first, so the pre-build builds only
//! the files no tier has; then every file it built (and read back in a restart) is stored for the next machine. A tier that
//! fails or a file that is refused is a file to build, never a failed run.
//!
//! What a file's name says of the code that made it decides what is shared (`map_cache::built_path`):
//! - a grid: its key holds the grid builder's source digest (`World::map_grid_key`, `SRC_GRID`): kept by its name;
//! - a sight tree: its key holds only `SIGHT_ALGO`, which an edit of the builder may leave as it was, so the cache keeps it
//!   under its name and this binary's sight builder's source (`built/sight-<key>-<SRC_SIGHT>.bin`): a new sight builder
//!   fetches only its own, and builds and stores the rest under its own names;
//! - tactics: their key holds `TACTICS_ALGO` and the grid's key, and no digest of the tactics code: never fetched, never
//!   stored (a map's tactics build in seconds).

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use map_cache::{Fetched, MapCache, Push, Stored};
use mapdata::grid::memo::Mode;

use super::maps::{self, Maps, Prebuilt};

/// How a pre-build makes its grids (the grid job memo, `SRP_GRID_MEMO`): what their claims say, and whether they may leave
/// this machine. The memo's results are the full build's byte for byte by design; a wrong one would still be a well-formed
/// grid under the right key, which no reader's check catches, so a grid with results taken unchecked is shared only on
/// request (`SRP_MAP_CACHE_PUSH_MEMO`, [`Push::WithMemo`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GridBuild {
    /// Every job runs: no memo (`None`), `write-only`, or `verify=1` (every hit run again and compared).
    Full(Option<Mode>),
    /// Some jobs' results are taken from the memo unchecked: `use`, or `verify=` below 1.
    Memo(Mode),
}

impl GridBuild {
    /// The build of a memo in `mode` (none: no memo).
    pub fn of(mode: Option<Mode>) -> Self {
        match mode {
            None | Some(Mode::Off) => GridBuild::Full(None),
            Some(Mode::WriteOnly) => GridBuild::Full(mode),
            Some(Mode::Verify { per_million }) if per_million >= 1_000_000 => GridBuild::Full(mode),
            Some(mode @ (Mode::Use | Mode::Verify { .. })) => GridBuild::Memo(mode),
        }
    }

    /// The claims' `made` note.
    pub fn made(&self) -> String {
        match self {
            GridBuild::Full(None) => "full".to_owned(),
            GridBuild::Full(Some(mode)) => format!("full (grid memo {mode:?})"),
            GridBuild::Memo(mode) => format!("grid memo {mode:?}"),
        }
    }
}

/// What a pre-build took from the cache and gave it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CacheReport {
    /// Files fetched, with the tier each came from.
    pub fetched: Vec<(String, usize)>,
    /// Files built here and stored (in every tier this machine writes, or found there the same).
    pub stored: Vec<String>,
    /// Grids built here with unchecked memo results ([`GridBuild::Memo`]) by a machine that uploads: stored in its own tiers
    /// only, as `SRP_MAP_CACHE_PUSH_MEMO` is off.
    pub kept_here: Vec<String>,
    /// Files built here that a tier holds other bytes of under the same name, or that a tier failed to take.
    pub not_stored: Vec<String>,
    /// Files built here that no tier takes: none is written by this machine (a reader's shared tiers only).
    pub unwritten: Vec<String>,
}

/// Whether the cache shares a built file of this name ([`maps_cache`](self)'s list): grids and sight trees, not tactics.
fn shared(name: &str) -> bool {
    name.starts_with("grid-") || name.starts_with("sight-")
}

/// The claim notes of a file this pre-build made: how (`made`: `full`, or the grid job memo's mode), by which sources.
fn notes(made: &str) -> [(&'static str, String); 3] {
    [
        ("made", made.to_owned()),
        ("grid_src", mapdata::source::short(mapdata::source::SRC_GRID)),
        ("sight_src", mapdata::source::short(mapdata::source::SRC_SIGHT)),
    ]
}

/// [`maps::prebuild`] of `projects` into the built folder `built` (empty or absent, as `srp-build-maps` needs it), with `cache`
/// read first and written after when there is one. `store` makes the server's store on `built` (its keys name the files);
/// `grids` says how it builds its grids (for the claims, and where they may be stored); `at_once` maps are built at a time
/// ([`maps::prebuild_at_once`]).
pub fn prebuild_through_cache(
    store: impl Fn() -> Arc<Maps>,
    projects: &[String],
    limit: std::time::Duration,
    cache: Option<&MapCache>,
    built: &Path,
    grids: GridBuild,
    at_once: usize,
) -> Result<(Vec<Prebuilt>, CacheReport), String> {
    let mut report = CacheReport::default();
    let Some(cache) = cache else {
        return Ok((maps::prebuild_at_once(store, projects, limit, at_once)?, report));
    };
    // Every file the maps are read from, once (projects of one geometry share a grid and a sight tree).
    let names: BTreeSet<String> = {
        let maps = store();
        let mut names = BTreeSet::new();
        for project in projects {
            names.extend(maps.built_file_names(project).map_err(|why| format!("{project}: {why}"))?);
        }
        names
    };
    let notes = notes(&grids.made());
    // Where the cache keeps a file of the built folder.
    let cache_path = |name: &str| map_cache::built_path(name, &notes[2].1);
    // Each fetched file's bytes, to see whether the store kept it.
    let mut fetched_sha256 = std::collections::BTreeMap::new();
    for name in names.iter().filter(|name| shared(name)) {
        let path = match cache_path(name) {
            Ok(path) => path,
            Err(why) => {
                eprintln!("map cache: {name} not fetched: {why}");
                continue;
            }
        };
        match cache.fetch(&path, &built.join(name)) {
            Ok(Fetched::Hit { tier }) => {
                report.fetched.push((name.clone(), tier));
                if let Ok((sha256, _)) = map_cache::sha256_file(&built.join(name)) {
                    fetched_sha256.insert(name.clone(), sha256);
                }
            }
            Ok(Fetched::Miss) => {}
            Err(why) => eprintln!("map cache: {name} not fetched: {why}"),
        }
    }
    let done = maps::prebuild_at_once(store, projects, limit, at_once)?;
    // Every file the pre-build wrote passed the restart's read-back. A fetched file the store refused (its own read: the
    // structure, the digest) was built again and written over: it is dropped from this machine's own tiers (else fetched
    // and refused again at every run) and stored as built here, which the cache reports as a conflict with the claim it was
    // fetched under.
    let kept = |name: &String| {
        fetched_sha256.get(name).is_some_and(|sha256| map_cache::sha256_file(&built.join(name)).is_ok_and(|(now, _)| now == *sha256))
    };
    for name in fetched_sha256.keys().filter(|name| !kept(name)) {
        eprintln!("map cache: {name} was fetched, but the map store refused it and built it again");
        if let Ok(path) = cache_path(name) {
            cache.forget_own(&path);
        }
    }
    let mut written: Vec<(String, String)> = std::fs::read_dir(built)
        .map_err(|e| format!("{}: {e}", built.display()))?
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|name| shared(name) && !kept(name))
        .filter_map(|name| Some((cache_path(&name).ok()?, name)))
        .collect();
    written.sort();
    let notes: Vec<(&str, &str)> = notes.iter().map(|(k, v)| (*k, v.as_str())).collect();
    for (path, name) in written {
        // A grid of unchecked memo results stays on this machine unless sharing it was asked for.
        let here_only = name.starts_with("grid-") && matches!(grids, GridBuild::Memo(_)) && cache.push() == Push::Checked;
        let stored = if here_only { cache.store_own(&path, &built.join(&name), &notes) } else { cache.store(&path, &built.join(&name), &notes) };
        // A file the cache does not take is reported; the build stands.
        match stored {
            Ok(outcomes) if outcomes.is_empty() => report.unwritten.push(name),
            Ok(outcomes) if outcomes.iter().all(|o| matches!(o, Stored::New | Stored::Had)) => {
                if here_only { report.kept_here.push(name) } else { report.stored.push(name) }
            }
            Ok(_) => report.not_stored.push(name),
            Err(why) => {
                eprintln!("map cache: {name}: {why}");
                report.not_stored.push(name);
            }
        }
    }
    if let Err(why) = cache.record_uses() {
        eprintln!("map cache: the use list not stored: {why}");
    }
    Ok((done, report))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::Duration;

    use map_cache::{Role, Tier};

    use super::super::maps::{AT_ONCE, KEEP, Made, Source};
    use super::super::tuning::GridTuning;
    use super::*;

    const PROJECT: &str = "tiny/day_4";

    /// A folder with the tiny map's file.
    fn map_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("srp-maps-cache-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        super::super::maps::tests::tiny_map(PROJECT).write(&dir.join(mapdata::format::file_name(PROJECT))).unwrap();
        dir
    }

    fn tier(path: &Path, role: Role) -> Tier {
        Tier { backend: Box::new(map_cache::local::Dir::new(path.into())), role }
    }

    /// The pre-build of the tiny map from `dir` into `built`, through `cache`.
    fn run(dir: &Path, built: &Path, cache: Option<&MapCache>) -> (Vec<Prebuilt>, CacheReport) {
        run_as(dir, built, cache, GridBuild::Full(None))
    }

    /// [`run`], its grids said to be built as `grids`.
    fn run_as(dir: &Path, built: &Path, cache: Option<&MapCache>, grids: GridBuild) -> (Vec<Prebuilt>, CacheReport) {
        let store = || Maps::configured(Some(dir.into()), KEEP, AT_ONCE, Some(built.into()), GridTuning::default());
        prebuild_through_cache(store, &[PROJECT.to_owned()], Duration::from_secs(30), cache, built, grids, 1).unwrap()
    }

    /// The names of the tiny map's grid, sight tree and tactics.
    fn names(dir: &Path) -> [String; 3] {
        Maps::configured(Some(dir.into()), KEEP, AT_ONCE, None, GridTuning::default()).built_file_names(PROJECT).unwrap()
    }

    /// Where the cache keeps a built file of this binary's builders.
    fn cache_path(name: &str) -> String {
        map_cache::built_path(name, &notes("full")[2].1).unwrap()
    }

    /// [shared map cache] The end to end of a local-folder cache: a first machine builds the map and stores its grid and sight
    /// tree; a second machine (its own empty folder, the first's as the shared tier) fetches both, builds only the tactics
    /// (never shared: their key holds no digest of their code), and reads the map back with the first build's digests.
    #[test]
    fn a_second_build_fetches_the_first_builds_files_instead_of_building() {
        let dir = map_dir("e2e");
        let (shared, own_b) = (dir.join("shared"), dir.join("own-b"));
        let [grid, sight, _] = names(&dir);

        // Machine A, a trusted builder: the shared tier is its only one, written.
        let a = MapCache::new(vec![tier(&shared, Role::Shared)], true, "a");
        let (first, report) = run(&dir, &dir.join("built-a"), Some(&a));
        assert_eq!(first[0].made, Made { grid: Source::Built, sight: Source::Built, tactics: Source::Built });
        assert!(report.fetched.is_empty());
        assert_eq!(report.stored, [grid.clone(), sight.clone()], "{report:?}");
        assert!(report.not_stored.is_empty() && report.unwritten.is_empty());

        // Machine B: its own folder first (empty), then the shared one, not written.
        let b = MapCache::new(vec![tier(&own_b, Role::Own), tier(&shared, Role::Shared)], false, "b");
        let built_b = dir.join("built-b");
        let (second, report) = run(&dir, &built_b, Some(&b));
        assert_eq!(second[0].made, Made { grid: Source::Read, sight: Source::Read, tactics: Source::Built });
        assert_eq!(report.fetched, [(grid.clone(), 1), (sight.clone(), 1)], "{report:?}");
        assert!(report.stored.is_empty() && report.not_stored.is_empty() && report.unwritten.is_empty(), "{report:?}");
        assert_eq!(second[0].digests, first[0].digests);
        // The files are the first build's, byte for byte, and B's own folder holds them now.
        for (name, _) in &report.fetched {
            assert_eq!(std::fs::read(built_b.join(name)).unwrap(), std::fs::read(dir.join("built-a").join(name)).unwrap());
            assert!(own_b.join(cache_path(name)).is_file());
        }
        assert_eq!(cache_path(&sight), format!("built/{}-{}.bin", sight.trim_end_matches(".bin"), notes("full")[2].1));
        // Nothing else in B's built folder: the server's folder holds only the map's three files.
        assert_eq!(std::fs::read_dir(&built_b).unwrap().count(), 3);

        // A third run on B is served by its own folder.
        let (_, report) = run(&dir, &dir.join("built-b2"), Some(&b));
        assert_eq!(report.fetched, [(grid, 0), (sight, 0)]);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A sight tree's key names no source, so the cache keeps it under its builder's source too. A sight tree another sight
    /// builder stored (another `sight_src`, both tiers holding it) is never fetched: this build makes its own, stores it under
    /// its own name beside the other, and the next run fetches it. Before, the other's copy held the name: every run built
    /// the sight tree again and could never store it.
    #[test]
    fn a_sight_tree_of_another_builder_is_built_once_and_then_fetched() {
        let dir = map_dir("sight-src");
        let (own, shared) = (dir.join("own"), dir.join("shared"));
        let [grid, sight, _] = names(&dir);
        let a = MapCache::new(vec![tier(&own, Role::Own), tier(&shared, Role::Shared)], true, "a");
        run(&dir, &dir.join("built-a"), Some(&a));
        // The sight tree moved, in both tiers, to the name another sight builder's would have.
        let other = format!("built/{}-0000000000000000.bin", sight.trim_end_matches(".bin"));
        for folder in [&own, &shared] {
            for suffix in ["", ".sha256"] {
                std::fs::rename(folder.join(format!("{}{suffix}", cache_path(&sight))), folder.join(format!("{other}{suffix}"))).unwrap();
            }
        }
        let (done, report) = run(&dir, &dir.join("built-b"), Some(&a));
        assert_eq!(report.fetched, [(grid.clone(), 0)]);
        assert_eq!(done[0].made, Made { grid: Source::Read, sight: Source::Built, tactics: Source::Built });
        assert_eq!(report.stored, std::slice::from_ref(&sight), "{report:?}");
        assert!(report.not_stored.is_empty(), "{report:?}");
        for folder in [&own, &shared] {
            assert!(folder.join(cache_path(&sight)).is_file() && folder.join(&other).is_file());
        }
        // The next run, here or on a reader of the shared tier, fetches this builder's sight tree.
        let (done, report) = run(&dir, &dir.join("built-c"), Some(&a));
        assert_eq!(report.fetched, [(grid.clone(), 0), (sight.clone(), 0)]);
        assert_eq!(done[0].made.sight, Source::Read);
        let reader = MapCache::new(vec![tier(&shared, Role::Shared)], false, "reader");
        let (_, report) = run(&dir, &dir.join("built-d"), Some(&reader));
        assert_eq!(report.fetched, [(grid, 0), (sight, 0)]);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A file whose claim and header check but whose structure the store refuses (here: a grid's body that is no grid) is
    /// built again; the copy in this machine's own folder is dropped and replaced by the build's file; the shared tier keeps
    /// what it holds, and the build's file is reported as not stored there.
    #[test]
    fn a_fetched_file_the_store_refuses_is_built_dropped_and_reported() {
        let dir = map_dir("refused");
        let (own, shared) = (dir.join("own"), dir.join("shared"));
        let [grid, sight, _] = names(&dir);
        let key = u64::from_str_radix(grid.trim_start_matches("grid-").trim_end_matches(".bin"), 16).unwrap();
        let bad = dir.join("bad.bin");
        mapdata::built::write(&bad, mapdata::built::GRID_MAGIC, key, 0, |out| out.bytes(b"no grid")).unwrap();
        MapCache::new(vec![tier(&shared, Role::Shared)], true, "bad writer").store(&format!("built/{grid}"), &bad, &[]).unwrap();

        let cache = MapCache::new(vec![tier(&own, Role::Own), tier(&shared, Role::Shared)], true, "test");
        let built = dir.join("built");
        let (done, report) = run(&dir, &built, Some(&cache));
        assert_eq!(report.fetched, [(grid.clone(), 1)]);
        assert_eq!(done[0].made.grid, Source::Built);
        assert_eq!(report.not_stored, std::slice::from_ref(&grid), "{report:?}");
        assert_eq!(report.stored, [sight], "{report:?}");
        // This machine's own copy is the build's now; the shared tier still holds the first claim's bytes.
        assert_eq!(std::fs::read(own.join("built").join(&grid)).unwrap(), std::fs::read(built.join(&grid)).unwrap());
        assert_eq!(std::fs::read(shared.join("built").join(&grid)).unwrap(), std::fs::read(&bad).unwrap());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Which memo modes take results unchecked, and what the claims say.
    #[test]
    fn a_grid_build_with_unchecked_memo_results_is_named_so() {
        assert_eq!(GridBuild::of(None), GridBuild::Full(None));
        assert_eq!(GridBuild::of(Some(Mode::Off)), GridBuild::Full(None));
        assert_eq!(GridBuild::of(Some(Mode::WriteOnly)), GridBuild::Full(Some(Mode::WriteOnly)));
        let all = Mode::Verify { per_million: 1_000_000 };
        assert_eq!(GridBuild::of(Some(all)), GridBuild::Full(Some(all)));
        assert_eq!(GridBuild::of(Some(Mode::Use)), GridBuild::Memo(Mode::Use));
        let some = Mode::Verify { per_million: 999_999 };
        assert_eq!(GridBuild::of(Some(some)), GridBuild::Memo(some));
        assert_eq!(GridBuild::Full(None).made(), "full");
        assert_eq!(GridBuild::Full(Some(Mode::WriteOnly)).made(), "full (grid memo WriteOnly)");
        assert_eq!(GridBuild::Memo(Mode::Use).made(), "grid memo Use");
    }

    /// A grid built with unchecked memo results stays in an uploading machine's own folder (its sight tree is shared as
    /// usual), unless sharing it was asked for ([`Push::WithMemo`]); its claim says how it was made.
    #[test]
    fn a_grid_of_unchecked_memo_results_is_shared_only_on_request() {
        let dir = map_dir("memo-push");
        let [grid, sight, _] = names(&dir);
        let grid_path = cache_path(&grid);
        let (own, shared) = (dir.join("own"), dir.join("shared"));
        let writer = MapCache::new(vec![tier(&own, Role::Own), tier(&shared, Role::Shared)], Push::Checked, "w");
        let (_, report) = run_as(&dir, &dir.join("built-a"), Some(&writer), GridBuild::Memo(Mode::Use));
        assert_eq!(report.kept_here, std::slice::from_ref(&grid), "{report:?}");
        assert_eq!(report.stored, std::slice::from_ref(&sight), "{report:?}");
        assert!(own.join(&grid_path).is_file() && !shared.join(&grid_path).exists());
        assert!(shared.join(cache_path(&sight)).is_file());
        let claim = std::fs::read_to_string(own.join(format!("{grid_path}.sha256"))).unwrap();
        assert!(claim.contains("made=grid memo Use"), "{claim}");
        // Asked for: shared too.
        let (own, shared) = (dir.join("own-2"), dir.join("shared-2"));
        let with_memo = MapCache::new(vec![tier(&own, Role::Own), tier(&shared, Role::Shared)], Push::WithMemo, "w");
        let (_, report) = run_as(&dir, &dir.join("built-b"), Some(&with_memo), GridBuild::Memo(Mode::Use));
        assert!(report.kept_here.is_empty(), "{report:?}");
        assert_eq!(report.stored, [grid.clone(), sight.clone()], "{report:?}");
        assert!(shared.join(&grid_path).is_file());
        // A memo build that checks every hit is a full one: shared as usual.
        let (own, shared) = (dir.join("own-3"), dir.join("shared-3"));
        let checked = MapCache::new(vec![tier(&own, Role::Own), tier(&shared, Role::Shared)], Push::Checked, "w");
        let full = GridBuild::of(Some(Mode::Verify { per_million: 1_000_000 }));
        let (_, report) = run_as(&dir, &dir.join("built-c"), Some(&checked), full);
        assert_eq!(report.stored, [grid, sight], "{report:?}");
        assert!(shared.join(&grid_path).is_file());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// With no cache, the pre-build is as it was.
    #[test]
    fn no_cache_is_the_plain_prebuild() {
        let dir = map_dir("none");
        let (done, report) = run(&dir, &dir.join("built"), None);
        assert_eq!(done[0].made, Made { grid: Source::Built, sight: Source::Built, tactics: Source::Built });
        assert_eq!(report, CacheReport::default());
        let _ = std::fs::remove_dir_all(dir);
    }
}
