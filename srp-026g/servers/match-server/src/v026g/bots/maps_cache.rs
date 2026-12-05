//! [shared map cache] A pre-build ([`maps::prebuild`]) through the shared cache of built maps (`map_cache`,
//! `docs/notes/bot_map_cache.md`): every file the maps need is fetched into the built folder first, so the pre-build builds only
//! the files no tier has; then every file it built (and read back in a restart) is stored for the next machine. A tier that
//! fails or a file that is refused is a file to build, never a failed run.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use map_cache::{Fetched, MapCache, Stored};

use super::maps::{self, Maps, Prebuilt};

/// What a pre-build took from the cache and gave it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CacheReport {
    /// Files fetched, with the tier each came from.
    pub fetched: Vec<(String, usize)>,
    /// Files built here and stored (in at least one tier, or found there the same).
    pub stored: Vec<String>,
    /// Files built here that a tier holds other bytes of under the same name, or that a tier failed to take.
    pub not_stored: Vec<String>,
}

/// The claim notes of a file this pre-build made: a full build (`srp-build-maps` has no job memo), by which sources.
fn notes() -> [(&'static str, String); 3] {
    [
        ("made", "full".to_owned()),
        ("grid_src", mapdata::source::short(mapdata::source::SRC_GRID)),
        ("sight_src", mapdata::source::short(mapdata::source::SRC_SIGHT)),
    ]
}

/// [`maps::prebuild`] of `projects` into the built folder `built` (empty or absent, as `srp-build-maps` needs it), with `cache`
/// read first and written after when there is one. `store` makes the server's store on `built` (its keys name the files).
pub fn prebuild_through_cache(
    store: impl Fn() -> Arc<Maps>,
    projects: &[String],
    limit: std::time::Duration,
    cache: Option<&MapCache>,
    built: &Path,
) -> Result<(Vec<Prebuilt>, CacheReport), String> {
    let mut report = CacheReport::default();
    let Some(cache) = cache else {
        return Ok((maps::prebuild(store, projects, limit)?, report));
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
    // Each fetched file's bytes, to see whether the store kept it.
    let mut fetched_sha256 = std::collections::BTreeMap::new();
    for name in &names {
        if let Fetched::Hit { tier } = cache.fetch(&format!("built/{name}"), &built.join(name))? {
            report.fetched.push((name.clone(), tier));
            fetched_sha256.insert(name.clone(), map_cache::sha256_file(&built.join(name))?.0);
        }
    }
    let done = maps::prebuild(store, projects, limit)?;
    // Every file the pre-build wrote passed the restart's read-back. A fetched file the store refused (its own read: the
    // structure, the digest) was built again and written over: it is stored as built here, which the cache reports as a
    // conflict with the claim it was fetched under.
    let kept = |name: &String| {
        fetched_sha256.get(name).is_some_and(|sha256| map_cache::sha256_file(&built.join(name)).is_ok_and(|(now, _)| now == *sha256))
    };
    let notes = notes();
    let notes: Vec<(&str, &str)> = notes.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let mut written: Vec<String> = std::fs::read_dir(built)
        .map_err(|e| format!("{}: {e}", built.display()))?
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|name| !name.starts_with('.') && map_cache::Kind::of(&format!("built/{name}")).is_ok() && !kept(name))
        .collect();
    written.sort();
    for name in written {
        let outcomes = cache.store(&format!("built/{name}"), &built.join(&name), &notes)?;
        if outcomes.iter().all(|o| matches!(o, Stored::New | Stored::Had)) {
            report.stored.push(name);
        } else {
            report.not_stored.push(name);
        }
    }
    cache.record_uses()?;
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

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("srp-maps-cache-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// [shared map cache] The end to end of a local-folder cache: a first machine builds the map and stores its three files; a
    /// second machine (its own empty folder, the first's as the shared tier) fetches all three, builds nothing, and reads the
    /// map back with the first build's digests.
    #[test]
    fn a_second_build_fetches_the_first_builds_files_instead_of_building() {
        let dir = temp_dir("e2e");
        let project = "tiny/day_4";
        super::super::maps::tests::tiny_map(project).write(&dir.join(mapdata::format::file_name(project))).unwrap();
        let (shared, own_b) = (dir.join("shared"), dir.join("own-b"));
        let tier = |path: &Path, role| Tier { backend: Box::new(map_cache::local::Dir::new(path.into())), role };
        let run = |built: &Path, cache: &MapCache| {
            let store = || Maps::configured(Some(dir.clone()), KEEP, AT_ONCE, Some(built.into()), GridTuning::default());
            prebuild_through_cache(store, &[project.to_owned()], Duration::from_secs(30), Some(cache), built).unwrap()
        };

        // Machine A, a trusted builder: the shared tier is its only one, written.
        let a = MapCache::new(vec![tier(&shared, Role::Shared)], true, "a");
        let (first, report) = run(&dir.join("built-a"), &a);
        assert_eq!(first[0].made, Made { grid: Source::Built, sight: Source::Built, tactics: Source::Built });
        assert!(report.fetched.is_empty());
        assert_eq!(report.stored.len(), 3, "{report:?}");
        assert!(report.not_stored.is_empty());

        // Machine B: its own folder first (empty), then the shared one, not written.
        let b = MapCache::new(vec![tier(&own_b, Role::Own), tier(&shared, Role::Shared)], false, "b");
        let built_b = dir.join("built-b");
        let (second, report) = run(&built_b, &b);
        assert_eq!(second[0].made, Made { grid: Source::Read, sight: Source::Read, tactics: Source::Read });
        assert_eq!(report.fetched.iter().map(|(_, tier)| *tier).collect::<Vec<_>>(), [1, 1, 1], "{report:?}");
        assert!(report.stored.is_empty() && report.not_stored.is_empty(), "{report:?}");
        assert_eq!(second[0].digests, first[0].digests);
        // The files are the first build's, byte for byte, and B's own folder holds them now.
        for (name, _) in &report.fetched {
            assert_eq!(std::fs::read(built_b.join(name)).unwrap(), std::fs::read(dir.join("built-a").join(name)).unwrap());
            assert!(own_b.join("built").join(name).is_file());
        }
        // Nothing else in B's built folder: the server's folder holds only the map's files.
        assert_eq!(std::fs::read_dir(&built_b).unwrap().count(), 3);

        // A third run on B is served by its own folder.
        let (_, report) = run(&dir.join("built-b2"), &b);
        assert_eq!(report.fetched.iter().map(|(_, tier)| *tier).collect::<Vec<_>>(), [0, 0, 0]);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A file whose claim and header check but whose structure the store refuses (here: a grid's body that is no grid) is
    /// built again, and the build's file is reported as not stored: the cache holds other bytes under its name.
    #[test]
    fn a_fetched_file_the_store_refuses_is_built_and_reported() {
        let dir = temp_dir("refused");
        let project = "tiny/day_4";
        super::super::maps::tests::tiny_map(project).write(&dir.join(mapdata::format::file_name(project))).unwrap();
        let built = dir.join("built");
        let store = || Maps::configured(Some(dir.clone()), KEEP, AT_ONCE, Some(built.clone()), GridTuning::default());
        let [grid, _, _] = store().built_file_names(project).unwrap();
        let key = u64::from_str_radix(grid.trim_start_matches("grid-").trim_end_matches(".bin"), 16).unwrap();
        let bad = dir.join("bad.bin");
        mapdata::built::write(&bad, mapdata::built::GRID_MAGIC, key, 0, |out| out.bytes(b"no grid")).unwrap();
        let cache = MapCache::new(
            vec![Tier { backend: Box::new(map_cache::local::Dir::new(dir.join("shared"))), role: Role::Shared }],
            true,
            "test",
        );
        cache.store(&format!("built/{grid}"), &bad, &[]).unwrap();
        let (done, report) =
            prebuild_through_cache(store, &[project.to_owned()], Duration::from_secs(30), Some(&cache), &built).unwrap();
        assert_eq!(report.fetched, [(grid.clone(), 0)]);
        assert_eq!(done[0].made.grid, Source::Built);
        assert_eq!(report.not_stored, std::slice::from_ref(&grid), "{report:?}");
        assert_eq!(report.stored.len(), 2, "{report:?}");
        // The cache still holds the first claim's bytes: nothing is overwritten.
        assert_eq!(std::fs::read(dir.join("shared/built").join(&grid)).unwrap(), std::fs::read(&bad).unwrap());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// With no cache, the pre-build is as it was.
    #[test]
    fn no_cache_is_the_plain_prebuild() {
        let dir = temp_dir("none");
        let project = "tiny/day_4";
        super::super::maps::tests::tiny_map(project).write(&dir.join(mapdata::format::file_name(project))).unwrap();
        let built = dir.join("built");
        let store = || Maps::configured(Some(dir.clone()), KEEP, AT_ONCE, Some(built.clone()), GridTuning::default());
        let (done, report) = prebuild_through_cache(store, &[project.to_owned()], Duration::from_secs(30), None, &built).unwrap();
        assert_eq!(done[0].made, Made { grid: Source::Built, sight: Source::Built, tactics: Source::Built });
        assert_eq!(report, CacheReport::default());
        let _ = std::fs::remove_dir_all(dir);
    }
}
