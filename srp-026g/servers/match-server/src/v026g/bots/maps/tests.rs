use std::time::{Duration, Instant};

use mapdata::{Library, MapData, Placement, Spawn, Vec3, WalkerBehaviour};

use super::prebuilt::groups_by_shared_name;
use super::relabel::key_of_name;
use super::*;

/// A 20 × 20 m floor that walkers and bullets both meet, with a spawn
/// for each team.
pub(crate) fn tiny_map(project: &str) -> MapData {
    let floor = Library {
        name: "floor".into(),
        vertices: vec![
            Vec3::new(-10.0, 0.0, -10.0),
            Vec3::new(10.0, 0.0, -10.0),
            Vec3::new(10.0, 0.0, 10.0),
            Vec3::new(-10.0, 0.0, 10.0),
        ],
        faces: vec![
            mapdata::library::Face::unknown([0, 2, 1], WalkerBehaviour::Walk),
            mapdata::library::Face::unknown([0, 3, 2], WalkerBehaviour::Walk),
        ],
        primitives: 0,
    };
    let spawn = |team: i32, x: f32| Spawn {
        position: Vec3::new(x, 0.0, 0.0),
        rotation: Vec3::ZERO,
        team,
        priority: 0,
        point_id: team,
        layer: "default".into(),
    };
    MapData {
        project: project.into(),
        levelmap_min: Vec3::new(-10.0, 0.0, -10.0),
        levelmap_max: Vec3::new(10.0, 1.0, 10.0),
        spawns: vec![spawn(0, -5.0), spawn(1, 5.0)],
        libraries: vec![floor],
        placements: vec![Placement {
            library: 0,
            position: Vec3::ZERO,
            rotation: Vec3::ZERO,
            cgroup: 10,
            cmask: 20,
        }],
        ..MapData::default()
    }
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("srp-maps-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// What the build thread of `project` is doing, for a build that does not finish in time: whether it ended
/// (and with what panic), else the step it is in and for how long.
fn build_report(maps: &Maps, project: &str) -> String {
    let mut builders = maps.builders.lock().unwrap_or_else(|p| p.into_inner());
    let Some(handle) = builders.remove(project) else {
        return "no build thread was started for it".to_owned();
    };
    let id = handle.thread().id();
    let at = stage::of(id).map_or_else(
        || "no step recorded".to_owned(),
        |(step, detail, since)| format!("step \"{step}\" {detail} for {since:?}"),
    );
    if handle.is_finished() {
        return match handle.join() {
            Ok(()) => format!("the build thread ended without a result in the store ({at})"),
            Err(payload) => {
                let why = payload
                    .downcast_ref::<&str>()
                    .map(|s| (*s).to_owned())
                    .or_else(|| payload.downcast_ref::<String>().cloned())
                    .unwrap_or_else(|| "a payload that is no text".to_owned());
                format!("the build thread panicked: {why} ({at})")
            }
        };
    }
    let report = format!("the build thread is still running: {at}");
    builders.insert(project.to_owned(), handle);
    report
}

fn wait_ready(maps: &Maps, project: &str, limit: Duration) -> Arc<TacticsBase> {
    let started = Instant::now();
    loop {
        match maps.get(project) {
            MapState::Ready(base) => return base,
            MapState::Loading if started.elapsed() < limit => {
                std::thread::sleep(Duration::from_millis(5))
            }
            other => panic!(
                "{project}: {other:?} after {:?}; {}",
                started.elapsed(),
                build_report(maps, project)
            ),
        }
    }
}

/// The diagnosis of a build that does not finish names its thread and step.
#[test]
fn a_build_that_does_not_finish_in_time_is_reported_with_its_step() {
    let dir = temp_dir("report");
    let project = "tiny/day_4";
    tiny_map(project)
        .write(&dir.join(mapdata::format::file_name(project)))
        .unwrap();
    let maps = Maps::new(Some(dir.clone()));
    // Holding the build turn keeps the thread from reading the map: it waits for its turn.
    let turn = maps.builds.lock().unwrap();
    assert!(matches!(maps.get(project), MapState::Loading));
    let waits = "step \"waiting for its turn to be read\"";
    let until = Instant::now() + Duration::from_secs(10);
    let mut report = build_report(&maps, project);
    while !report.contains(waits) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(5));
        report = build_report(&maps, project);
    }
    assert!(report.contains("still running") && report.contains(waits), "{report}");
    drop(turn);
    let _ = wait_ready(&maps, project, Duration::from_secs(10));
    // In the store: the thread ends cleanly (a moment after the map is there, longer on a busy machine), and takes the record of
    // its step with it.
    let until = Instant::now() + Duration::from_secs(10);
    let mut report = build_report(&maps, project);
    while report.contains("still running") && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(5));
        report = build_report(&maps, project);
    }
    assert!(report.contains("ended without a result"), "{report}");
    assert!(report.contains("no step recorded"), "{report}");
    assert_eq!(maps.reading(project), None);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn no_directory_means_no_map() {
    let maps = Maps::new(None);
    maps.request("level_01/day_4");
    assert!(matches!(maps.get("level_01/day_4"), MapState::Absent(_)));
}

#[test]
fn a_missing_file_is_absent_with_its_name() {
    let dir = temp_dir("missing");
    let maps = Maps::new(Some(dir.clone()));
    let MapState::Absent(reason) = maps.get("level_09/day_4") else {
        panic!("a missing file must be absent");
    };
    assert!(reason.contains("level_09_day_4.mapdata"), "{reason}");
    // Remembered: still absent, nothing started.
    assert!(matches!(maps.get("level_09/day_4"), MapState::Absent(_)));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_damaged_file_is_absent() {
    let dir = temp_dir("damaged");
    std::fs::write(dir.join("broken_day_4.mapdata"), b"SRPMAPD\0nonsense").unwrap();
    let maps = Maps::new(Some(dir.clone()));
    let started = Instant::now();
    let reason = loop {
        match maps.get("broken/day_4") {
            MapState::Absent(reason) => break reason,
            MapState::Loading if started.elapsed() < Duration::from_secs(10) => {
                std::thread::sleep(Duration::from_millis(5))
            }
            other => panic!("{other:?}"),
        }
    };
    assert!(reason.contains("broken_day_4.mapdata"), "{reason}");
    let _ = std::fs::remove_dir_all(dir);
}

/// A load that panics ends as one that fails, wherever it does: before the build, in it, and as the map is put in the store,
/// with its lock held. The map is absent with the panic's text, not "loading" for good, and the next one loads.
#[test]
fn a_load_that_panics_is_absent_and_the_next_map_loads() {
    let dir = temp_dir("panics");
    for project in ["a/day_4", "b/day_4"] {
        tiny_map(project).write(&dir.join(mapdata::format::file_name(project))).unwrap();
    }
    for step in ["reading the map file", "the grid", "putting the map in the store", "the map's entry in the store"] {
        let maps = Maps::configured(Some(dir.clone()), 1, 1, None, GridTuning::default());
        maps.panic_in_the_next_load(step);
        let started = Instant::now();
        let reason = loop {
            match maps.get("a/day_4") {
                MapState::Absent(reason) => break reason,
                MapState::Loading if started.elapsed() < Duration::from_secs(10) => std::thread::sleep(Duration::from_millis(5)),
                other => panic!("{step}: {other:?}"),
            }
        };
        assert!(reason.contains("panicked") && reason.contains(step), "{step}: {reason}");
        assert!(matches!(maps.get("a/day_4"), MapState::Absent(_)), "{step}: it stays so");
        let _ = wait_ready(&maps, "b/day_4", Duration::from_secs(10));
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// What a load has put in the store before it panics stays there; so does what a later load of the map does.
#[test]
fn a_panic_after_the_map_is_in_the_store_leaves_it_there() {
    let dir = temp_dir("panics-late");
    let project = "tiny/day_4";
    tiny_map(project).write(&dir.join(mapdata::format::file_name(project))).unwrap();
    let maps = Maps::new(Some(dir.clone()));
    maps.panic_in_the_next_load("handing back the memory");
    maps.request(project);
    let thread = maps.builders.lock().unwrap().remove(project).expect("its thread");
    thread.join().expect("the panic is caught");
    assert!(matches!(maps.get(project), MapState::Ready(_)));

    let entry = LoadingEntry { cache: maps.cache.clone(), name: project.to_owned(), since: 1 };
    lock(&maps.cache).entries.insert(project.to_owned(), Entry::Loading { since: 2 });
    entry.filled_by(|| panic!("the load before this one"));
    assert!(matches!(maps.get(project), MapState::Loading), "another load's entry");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_map_loads_in_the_background_and_is_shared() {
    let dir = temp_dir("tiny");
    let project = "tiny/day_4";
    tiny_map(project)
        .write(&dir.join(mapdata::format::file_name(project)))
        .unwrap();
    let maps = Maps::new(Some(dir.clone()));
    maps.request(project);
    // The build is on its own thread: the first look finds it loading
    // or (on a fast machine, rarely) done.
    assert!(matches!(
        maps.get(project),
        MapState::Loading | MapState::Ready(_)
    ));
    let base = wait_ready(&maps, project, Duration::from_secs(10));
    let world = base.world.clone();
    assert_eq!(world.map.project, project);
    assert_eq!(base.marking(), Maps::marking());
    // The meshes went once the grid and the tree were built.
    assert!(world.map.libraries.is_empty() && world.map.placements.is_empty());
    let a = world.grid.locate(Vec3::new(-5.0, 0.0, 0.0), 1.0).unwrap();
    let b = world.grid.locate(Vec3::new(5.0, 0.0, 0.0), 1.0).unwrap();
    assert!(world.grid.path(a, b).is_some());
    let MapState::Ready(again) = maps.get(project) else {
        panic!("a built world stays ready");
    };
    assert!(Arc::ptr_eq(&base, &again));
    assert!(format!("{maps:?}").contains(project));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_built_grid_and_tree_are_written_and_read_by_the_next_store() {
    let dir = temp_dir("built");
    let project = "tiny/day_4";
    tiny_map(project)
        .write(&dir.join(mapdata::format::file_name(project)))
        .unwrap();
    let wait = Duration::from_secs(10);
    let first = wait_ready(&Maps::new(Some(dir.clone())), project, wait);
    let files: Vec<String> = std::fs::read_dir(dir.join(BUILT_DIR))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(files.len(), 3, "{files:?}");
    assert!(files.iter().any(|name| name.starts_with("grid-")));
    assert!(files.iter().any(|name| name.starts_with("sight-")));
    assert!(files.iter().any(|name| name.starts_with("tactics-")));
    // The names a release checks for (`srp-build-maps --files`) are the files the build wrote, nothing built.
    let mut named = Maps::new(Some(dir.clone())).built_file_names(project).unwrap().to_vec();
    let mut written = files.clone();
    named.sort();
    written.sort();
    assert_eq!(named, written);
    // A new store (a restart) reads them: the same grid and tree.
    let second = wait_ready(&Maps::new(Some(dir.clone())), project, wait);
    assert!(!Arc::ptr_eq(&first.world.grid, &second.world.grid));
    assert_eq!(first.world.grid.digest(), second.world.grid.digest());
    assert_eq!(first.world.sight.digest(), second.world.sight.digest());
    assert_eq!(first.digest(), second.digest());
    // A damaged file is built again and written over.
    for name in &files {
        let path = dir.join(BUILT_DIR).join(name);
        let mut bytes = std::fs::read(&path).unwrap();
        let middle = bytes.len() / 2;
        bytes[middle] ^= 0x55;
        std::fs::write(&path, bytes).unwrap();
    }
    let third = wait_ready(&Maps::new(Some(dir.clone())), project, wait);
    assert_eq!(first.digest(), third.digest());
    for name in &files {
        let path = dir.join(BUILT_DIR).join(name);
        let key = u64::from_str_radix(&name[name.len() - 20..name.len() - 4], 16).unwrap();
        let fine = if name.starts_with("grid-") {
            WalkGrid::read(&path, key, GridTuning::default().body()).is_ok()
        } else if name.starts_with("sight-") {
            RayTree::read(&path, key).is_ok()
        } else {
            TacticsBase::read(&path, key, third.world.clone(), Maps::marking()).is_ok()
        };
        assert!(fine, "{name} written over");
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// [maps in parallel] Projects are grouped by a shared built file, also through a third project.
#[test]
fn projects_that_share_a_built_file_are_one_group() {
    let names = |rows: &[[&str; 3]]| rows.iter().map(|row| row.map(str::to_owned)).collect::<Vec<_>>();
    let apart = names(&[["g1", "s1", "t1"], ["g2", "s2", "t2"], ["g3", "s3", "t3"]]);
    assert_eq!(groups_by_shared_name(&apart), vec![vec![0], vec![1], vec![2]]);
    // 0 and 2 share a sight tree; 1 and 3 a grid; 4 joins 3 by its sight tree, so 1, 3 and 4 are one group.
    let shared = names(&[["g1", "s1", "t1"], ["g2", "s2", "t2"], ["g3", "s1", "t3"], ["g2", "s4", "t4"], ["g5", "s4", "t5"], ["g6", "s6", "t6"]]);
    assert_eq!(groups_by_shared_name(&shared), vec![vec![0, 2], vec![1, 3, 4], vec![5]]);
    // A later project joins two groups made before it.
    let joined = names(&[["g1", "s1", "t1"], ["g2", "s2", "t2"], ["g1", "s2", "t3"]]);
    assert_eq!(groups_by_shared_name(&joined), vec![vec![0, 1, 2]]);
}

/// [maps in parallel] Maps pre-built three at a time are the maps pre-built one at a time: the same files, byte for byte,
/// the same digests, in the projects' order; two projects of one geometry (one grid and sight tree) are built on one store,
/// the second sharing them; and a project with no map file fails the pre-build by its name.
#[test]
fn maps_prebuilt_at_once_are_the_maps_prebuilt_one_by_one() {
    let dir = temp_dir("prebuilt-at-once");
    let projects: Vec<String> = ["tiny_a/day_4", "tiny_b/day_4", "tiny_c/day_4", "tiny_a/day_2", "tiny_d/day_4"].map(str::to_owned).to_vec();
    for project in &projects {
        // Each level its own geometry (a floor of its own size); tiny_a's two weathers the same.
        let mut map = tiny_map(project);
        let grow = match project.split('/').next().unwrap() {
            "tiny_a" => 0.0,
            "tiny_b" => 1.0,
            "tiny_c" => 2.0,
            _ => 3.0,
        };
        for library in &mut map.libraries {
            for v in &mut library.vertices {
                v.x *= 1.0 + 0.125 * grow;
            }
        }
        map.write(&dir.join(mapdata::format::file_name(project))).unwrap();
    }
    let tuning = crate::v026g::bots::tuning::Tuning::default();
    let files = |built: &Path| {
        let mut files: Vec<(String, Vec<u8>)> = std::fs::read_dir(built)
            .unwrap()
            .map(|entry| entry.unwrap())
            .map(|entry| (entry.file_name().into_string().unwrap(), std::fs::read(entry.path()).unwrap()))
            .collect();
        files.sort();
        files
    };
    let (one, three) = (dir.join("built-one"), dir.join("built-three"));
    let store_one = || crate::v026g::bot_maps(dir.clone(), KEEP, AT_ONCE, Some(one.clone()), &tuning, AtLoad::Build);
    let store_three = || crate::v026g::bot_maps(dir.clone(), KEEP, AT_ONCE, Some(three.clone()), &tuning, AtLoad::Build);
    let by_one = prebuild(store_one, &projects, Duration::from_secs(120)).unwrap();
    let at_once = prebuild_at_once(store_three, &projects, Duration::from_secs(120), 3).unwrap();
    assert_eq!(by_one.len(), projects.len());
    for (a, b) in by_one.iter().zip(&at_once) {
        assert_eq!((&a.project, a.digests), (&b.project, b.digests));
    }
    let (files_one, files_three) = (files(&one), files(&three));
    assert!(files_one.len() >= 3 * 4, "{} files", files_one.len());
    assert_eq!(files_one.iter().map(|(name, _)| name).collect::<Vec<_>>(), files_three.iter().map(|(name, _)| name).collect::<Vec<_>>());
    assert!(files_one == files_three, "the files differ");
    // A project with no map file: the pre-build fails by its name.
    let missing: Vec<String> = projects.iter().cloned().chain(["none/day_4".to_owned()]).collect();
    let four = dir.join("built-missing");
    let store_missing = || crate::v026g::bot_maps(dir.clone(), KEEP, AT_ONCE, Some(four.clone()), &tuning, AtLoad::Build);
    let why = prebuild_at_once(store_missing, &missing, Duration::from_secs(120), 3).unwrap_err();
    assert!(why.contains("none/day_4"), "{why}");
    let _ = std::fs::remove_dir_all(dir);
}

/// A197: the maps built ahead of a release (`srp-build-maps`: [`prebuild`] through [`crate::v026g::bot_maps`]) are what
/// the server's own store (`parse_mapdata_dir`, as the server makes it from its settings) reads at load, grid, sight
/// tree and tactics alike, with the same digests: their keys are the server's.
#[test]
fn a_prebuilt_map_is_read_by_the_servers_store() {
    let dir = temp_dir("prebuilt");
    let built = dir.join("built");
    let project = "tiny/day_4";
    tiny_map(project).write(&dir.join(mapdata::format::file_name(project))).unwrap();
    let tuning = crate::v026g::bots::tuning::Tuning::default();
    let store = || crate::v026g::bot_maps(dir.clone(), KEEP, AT_ONCE, Some(built.clone()), &tuning, AtLoad::Build);
    let done = prebuild(store, &[project.to_owned()], Duration::from_secs(10)).unwrap();
    assert_eq!(done.len(), 1);
    assert!(done[0].made.grid == Source::Built && done[0].made.sight == Source::Built && done[0].made.tactics == Source::Built);
    let mapdata = crate::v026g::Mapdata { dir: dir.clone(), built: Some(built.clone()) };
    let server = crate::v026g::parse_mapdata_dir(
        Some(mapdata),
        KEEP as u32,
        AT_ONCE as u32,
        &tuning,
        AtLoad::Refuse,
    )
    .unwrap();
    let base = wait_ready(&server, project, Duration::from_secs(10));
    assert_eq!(server.made(project), Some(Made { grid: Source::Read, sight: Source::Read, tactics: Source::Read }));
    assert_eq!([base.world.grid.digest(), base.world.sight.digest(), base.digest()], done[0].digests);
    let _ = std::fs::remove_dir_all(dir);
}

/// A pre-build a restart would not read back fails the run (here: a store that keeps no files), naming the map.
#[test]
fn a_prebuild_whose_files_a_restart_does_not_find_fails() {
    let dir = temp_dir("prebuilt-none");
    let project = "tiny/day_4";
    tiny_map(project).write(&dir.join(mapdata::format::file_name(project))).unwrap();
    let store = || Maps::configured(Some(dir.clone()), KEEP, AT_ONCE, None, GridTuning::default());
    let why = prebuild(store, &[project.to_owned()], Duration::from_secs(10)).unwrap_err();
    assert!(why.starts_with("tiny/day_4: a restart built it again"), "{why}");
    let _ = std::fs::remove_dir_all(dir);
}

/// [incremental grids] A 12 × 8 m map of a floor and a 1.30 m top beside it, over a wall: rim jumps for the grid's memo
/// sites to fly. Both spawns on the floor.
fn step_map(project: &str) -> MapData {
    use mapdata::library::Face;
    let top = 1.30;
    let v = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
    let vertices = vec![
        // The floor, x -6..1.
        v(-6.0, 0.0, -4.0),
        v(1.0, 0.0, -4.0),
        v(1.0, 0.0, 4.0),
        v(-6.0, 0.0, 4.0),
        // The top, x 1..6.
        v(1.0, top, -4.0),
        v(6.0, top, -4.0),
        v(6.0, top, 4.0),
        v(1.0, top, 4.0),
    ];
    let faces = vec![
        Face::unknown([0, 2, 1], WalkerBehaviour::Walk),
        Face::unknown([0, 3, 2], WalkerBehaviour::Walk),
        Face::unknown([4, 6, 5], WalkerBehaviour::Walk),
        Face::unknown([4, 7, 6], WalkerBehaviour::Walk),
        // The wall at x 1, facing the floor.
        Face::unknown([1, 2, 7], WalkerBehaviour::BySlope),
        Face::unknown([1, 7, 4], WalkerBehaviour::BySlope),
    ];
    let mut map = tiny_map(project);
    (map.levelmap_min, map.levelmap_max) = (Vec3::new(-6.0, 0.0, -4.0), Vec3::new(6.0, 3.0, 4.0));
    map.libraries = vec![Library { name: "step".into(), vertices, faces, primitives: 0 }];
    for (spawn, x) in map.spawns.iter_mut().zip([-5.0, -3.0]) {
        spawn.position = Vec3::new(x, 0.0, 0.0);
    }
    map
}

/// [incremental grids] A pre-build through the grid's job memo ([`GridMemo`], `srp-build-maps` with `SRP_GRID_MEMO`) writes
/// the full build's files, byte for byte: a memo filled by one pre-build (`write-only`: every job runs and is stored) and
/// taken whole by the next (`use`: every job a hit), each beside a pre-build with no memo, on the server's tuning.
#[test]
fn a_prebuild_through_the_grid_memo_writes_the_full_builds_files() {
    let dir = temp_dir("prebuilt-memo");
    let project = "step/day_4";
    step_map(project).write(&dir.join(mapdata::format::file_name(project))).unwrap();
    let tuning = crate::v026g::bots::tuning::Tuning::default();
    let memo_dir = dir.join("memo");
    let prebuilt = |name: &str, grid_memo: Option<GridMemo>| {
        let built = dir.join(name);
        let store = || {
            crate::v026g::bot_maps_with_memo(
                dir.clone(),
                KEEP,
                AT_ONCE,
                Some(built.clone()),
                &tuning,
                AtLoad::Build,
                grid_memo.clone(),
            )
        };
        let done = prebuild(store, &[project.to_owned()], Duration::from_secs(600)).unwrap().remove(0);
        let mut files: Vec<(String, Vec<u8>)> = std::fs::read_dir(&built)
            .unwrap()
            .map(|e| {
                let e = e.unwrap();
                (e.file_name().into_string().unwrap(), std::fs::read(e.path()).unwrap())
            })
            .collect();
        files.sort();
        (done, files)
    };
    let (full, full_files) = prebuilt("built-off", None);
    assert!(full.memo.is_none(), "no memo, no memo counts");
    assert_eq!(full_files.len(), 3, "grid, sight tree, tactics");
    let same = |files: &[(String, Vec<u8>)], what: &str| {
        assert_eq!(files.len(), full_files.len(), "{what}");
        for ((name, bytes), (full_name, full_bytes)) in files.iter().zip(&full_files) {
            assert_eq!(name, full_name, "{what}: the same keys");
            assert!(bytes == full_bytes, "{what}: {name} is not the full build's");
        }
    };
    let (written, written_files) = prebuilt("built-write-only", GridMemo::new(Mode::WriteOnly, memo_dir.clone()));
    let w = written.memo.clone().expect("the memo's counts");
    assert!(w.items > 0 && w.hits == 0 && w.misses == w.items && w.errors == 0, "write-only: {w:?}");
    assert!(w.table.contains("rim.line"), "the rim sites ran: {}", w.table);
    assert_eq!(written.digests, full.digests, "write-only");
    same(&written_files, "write-only");
    let (used, used_files) = prebuilt("built-use", GridMemo::new(Mode::Use, memo_dir.clone()));
    let u = used.memo.clone().expect("the memo's counts");
    // Every job a hit: a job's read set holds whatever it queried, so write-only stored every result.
    assert!(
        u.items == w.items && u.misses == 0 && u.hits == u.items && u.errors == 0,
        "use: every job a hit: {u:?}"
    );
    assert_eq!(u.folder, w.folder, "the world's folder");
    assert_eq!(used.digests, full.digests, "use");
    same(&used_files, "use");
    let _ = std::fs::remove_dir_all(dir);
}

/// [A197] The keys carry the tuning's grid: a server tuned otherwise than the pre-build does not find its grid. It builds
/// nothing at load (the server's default): the map is not pre-built, its ERROR line names the file it wanted, and the
/// match's bots run the stage 0 script (`game/driven.rs`). Asked to (`SRP_BOT_MAPS_BUILD_AT_LOAD=on`), it builds it.
#[test]
fn a_server_tuned_otherwise_builds_nothing_and_its_bots_run_the_script() {
    let dir = temp_dir("prebuilt-other");
    let built = dir.join("built");
    let project = "tiny/day_4";
    tiny_map(project).write(&dir.join(mapdata::format::file_name(project))).unwrap();
    let tuning = crate::v026g::bots::tuning::Tuning::default();
    let store = || crate::v026g::bot_maps(dir.clone(), KEEP, AT_ONCE, Some(built.clone()), &tuning, AtLoad::Build);
    prebuild(store, &[project.to_owned()], Duration::from_secs(10)).unwrap();
    // The exe's jump cap (1.05 m) for the clients' 0.998: another body, so other keys.
    let exe_cap = crate::v026g::bots::tuning::Positive::of(mapdata::Body::default().max_jump);
    let other = crate::v026g::bots::tuning::Tuning {
        grid: GridTuning { jump_cap_m: exe_cap, ..GridTuning::default() },
        ..Default::default()
    };
    let server =
        crate::v026g::parse_mapdata_dir(
            Some(crate::v026g::Mapdata { dir: dir.clone(), built: Some(built.clone()) }),
            KEEP as u32,
            AT_ONCE as u32,
            &other,
            AtLoad::Refuse,
        )
        .unwrap();
    let started = Instant::now();
    let reason = loop {
        match server.get(project) {
            MapState::NotPrebuilt(reason) => break reason,
            MapState::Loading if started.elapsed() < Duration::from_secs(10) => std::thread::sleep(Duration::from_millis(5)),
            other => panic!("{other:?}"),
        }
    };
    let [wanted, _, _] = server.built_file_names(project).unwrap();
    assert!(matches!(reason, Unbuilt::Missing { .. }) && reason.to_string().contains(&wanted), "{reason}");
    assert_eq!(reason.after_the_lobby(), "files removed after the lobby check");
    let line = not_prebuilt_line(project, &reason);
    assert!(line.contains("stage 0 script") && line.contains(AtLoad::ENV) && line.contains(&wanted), "{line}");
    assert_eq!(server.made(project), None, "nothing built");
    // Not kept: the next ask reads again (files put in since are found), and is told so again.
    let started = Instant::now();
    loop {
        match server.get(project) {
            MapState::NotPrebuilt(_) => break,
            MapState::Loading if started.elapsed() < Duration::from_secs(10) => std::thread::sleep(Duration::from_millis(5)),
            other => panic!("asked again: {other:?}"),
        }
    }
    let local =
        crate::v026g::parse_mapdata_dir(
            Some(crate::v026g::Mapdata { dir: dir.clone(), built: Some(built.clone()) }),
            KEEP as u32,
            AT_ONCE as u32,
            &other,
            AtLoad::Build,
        )
        .unwrap();
    wait_ready(&local, project, Duration::from_secs(10));
    assert_eq!(local.made(project).map(|made| made.grid), Some(Source::Built));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn projects_of_one_geometry_share_their_grid_and_tree() {
    let dir = temp_dir("shared");
    let write = |project: &str, map: MapData| {
        map.write(&dir.join(mapdata::format::file_name(project)))
            .unwrap();
    };
    write("tiny/day_4", tiny_map("tiny/day_4"));
    write("tiny/rain_4", tiny_map("tiny/rain_4"));
    // Another floor height: another grid and tree.
    let mut raised = tiny_map("tiny/evening_4");
    raised.placements[0].position = Vec3::new(0.0, 0.5, 0.0);
    write("tiny/evening_4", raised);
    let maps = Maps::with_keep(Some(dir.clone()), 3);
    let wait = Duration::from_secs(10);
    let day = wait_ready(&maps, "tiny/day_4", wait);
    let rain = wait_ready(&maps, "tiny/rain_4", wait);
    let evening = wait_ready(&maps, "tiny/evening_4", wait);
    assert!(
        !Arc::ptr_eq(&day, &rain),
        "each project has its own tactics"
    );
    assert_eq!(rain.world.map.project, "tiny/rain_4");
    assert!(Arc::ptr_eq(&day.world.grid, &rain.world.grid));
    assert!(Arc::ptr_eq(&day.world.sight, &rain.world.sight));
    assert!(!Arc::ptr_eq(&day.world.grid, &evening.world.grid));
    assert!(!Arc::ptr_eq(&day.world.sight, &evening.world.sight));
    // A shared grid is the grid the project builds on its own.
    let defaults = crate::v026g::bots::tuning::Tuning::default();
    let alone = World::build(
        tiny_map("tiny/rain_4"),
        mapdata::CELL,
        defaults.grid_body(),
    );
    assert_eq!(rain.world.grid.digest(), alone.grid.digest());
    assert_eq!(rain.world.sight.digest(), alone.sight.digest());
    let _ = std::fs::remove_dir_all(dir);
}

/// A tuning file's `grid` keys reach the server's grids (A137): the maps are built as the loaded tuning says, not
/// as the code's defaults.
#[test]
fn the_grids_are_built_as_the_servers_tuning_says() {
    let dir = temp_dir("tuned-grid");
    tiny_map("tiny/day_4").write(&dir.join(mapdata::format::file_name("tiny/day_4"))).unwrap();
    // The exe's jump cap (1.05 m) for the clients' 0.998: another body, so another grid.
    let exe_cap = crate::v026g::bots::tuning::Positive::of(mapdata::Body::default().max_jump);
    let grid_tuning = GridTuning { jump_cap_m: exe_cap, ..GridTuning::default() };
    assert_ne!(grid_tuning, GridTuning::default());
    let wait = Duration::from_secs(10);
    let tuned = wait_ready(
        &Maps::configured(Some(dir.clone()), KEEP, AT_ONCE, None, grid_tuning.clone()),
        "tiny/day_4",
        wait,
    );
    let alone = World::build(
        tiny_map("tiny/day_4"),
        mapdata::CELL,
        grid_tuning.body(),
    );
    assert_eq!(tuned.world.grid.digest(), alone.grid.digest());
    let default = wait_ready(&Maps::configured(Some(dir.clone()), KEEP, AT_ONCE, None, GridTuning::default()), "tiny/day_4", wait);
    assert_ne!(tuned.world.grid.digest(), default.world.grid.digest(), "the body is in the grid");
    let _ = std::fs::remove_dir_all(dir);
}

/// [A346] A world built as the bench and the tests build theirs (`World::build_with`, from the tuning's grid body, links and
/// tables) is the server's: the same grid digest and the same derived tables (`mapdata::GridExtras`), built here or read back
/// from the store's built file, with the tables off and on. The bench was blind twice to a table only the store added.
#[test]
fn a_bench_world_is_the_map_stores_world() {
    let dir = temp_dir("bench-world");
    let built = temp_dir("bench-world-built");
    tiny_map("tiny/day_4").write(&dir.join(mapdata::format::file_name("tiny/day_4"))).unwrap();
    let wait = Duration::from_secs(10);
    let tuning = crate::v026g::bots::tuning::Tuning::default();
    let (wall_clearance, open_sides) = (tuning.needs_wall_clearance(), tuning.needs_open_sides());
    let bench =
        World::build_with_extras(tiny_map("tiny/day_4"), mapdata::CELL, tuning.grid_body(), tuning.grid_extras());
    // Built by the store, then read back from its built file by a second store.
    for _ in 0..2 {
        let store = Maps::configured_for(
            Some(dir.clone()),
            KEEP,
            AT_ONCE,
            Some(built.clone()),
            GridRules::of(&tuning),
            AtLoad::Build,
        );
        let served = wait_ready(&store, "tiny/day_4", wait);
        assert_eq!(served.world.grid.digest(), bench.grid.digest());
        assert_eq!(mapdata::GridExtras::held_by(&served.world.grid), mapdata::GridExtras::held_by(&bench.grid));
    }
    let (clearances, sides, walker, hold, pull_walk) = mapdata::GridExtras::held_by(&bench.grid);
    assert_eq!((clearances, sides), (wall_clearance, open_sides.is_some()));
    assert!(hold.is_none());
    assert!(pull_walk);
    assert!(walker > 0, "the client's walker is always kept");
    let _ = std::fs::remove_dir_all(dir);
    let _ = std::fs::remove_dir_all(built);
}

/// [A346] [`a_bench_world_is_the_map_stores_world`] on real maps: `SRP_MAPDATA_DIR` (the map files), `SRP_A346_PROJECTS`
/// (comma-separated projects), the tuning `SRP_BENCH_TUNING` (JSON over the defaults, `{}` if unset). Prints each map's
/// digests and tables both ways.
#[test]
#[ignore = "real maps; minutes a map"]
fn bench_worlds_are_the_stores_on_real_maps() {
    let dir = crate::v026g::bots::tests::real_maps::dir().expect("SRP_MAPDATA_DIR");
    let projects = std::env::var("SRP_A346_PROJECTS").expect("SRP_A346_PROJECTS");
    let tuning: crate::v026g::bots::tuning::Tuning =
        serde_json::from_str(&std::env::var("SRP_BENCH_TUNING").unwrap_or_else(|_| "{}".into())).expect("SRP_BENCH_TUNING");
    for project in projects.split(',').filter(|p| !p.is_empty()) {
        let path = dir.join(mapdata::format::file_name(project));
        let map = MapData::from_bytes(&std::fs::read(&path).expect("map file")).expect("map");
        let bench = World::build_with_extras(map, mapdata::CELL, tuning.grid_body(), tuning.grid_extras());
        let store = Maps::configured_for(Some(dir.clone()), KEEP, AT_ONCE, None, GridRules::of(&tuning), AtLoad::Build);
        let served = wait_ready(&store, project, Duration::from_secs(1800));
        let (a, b) = (bench.grid.digest(), served.world.grid.digest());
        let (ta, tb) = (mapdata::GridExtras::held_by(&bench.grid), mapdata::GridExtras::held_by(&served.world.grid));
        println!("A346 {project}: bench {a:?} {ta:?} store {b:?} {tb:?} {}", if a == b && ta == tb { "EQUAL" } else { "DIFFER" });
        assert_eq!((a, ta), (b, tb), "{project}");
    }
}

#[test]
fn the_least_recently_used_world_is_dropped_but_kept_while_held() {
    let dir = temp_dir("lru");
    let projects = ["a/day_4", "b/day_4", "c/day_4"];
    for project in projects {
        tiny_map(project)
            .write(&dir.join(mapdata::format::file_name(project)))
            .unwrap();
    }
    let maps = Maps::with_keep(Some(dir.clone()), 2);
    let wait = Duration::from_secs(10);
    let a = wait_ready(&maps, "a/day_4", wait);
    let b = wait_ready(&maps, "b/day_4", wait);
    drop(b);
    // a used again after b: b is the oldest when c comes.
    wait_ready(&maps, "a/day_4", wait);
    wait_ready(&maps, "c/day_4", wait);
    let cache = lock(&maps.cache);
    assert!(matches!(cache.entries["a/day_4"], Entry::Ready { .. }));
    assert!(matches!(cache.entries["c/day_4"], Entry::Ready { .. }));
    let Entry::Dropped(b, _) = &cache.entries["b/day_4"] else {
        panic!("b must be dropped");
    };
    assert!(b.upgrade().is_none(), "nothing holds b");
    drop(cache);
    // a dropped while held comes back without a build.
    wait_ready(&maps, "b/day_4", wait);
    let cache = lock(&maps.cache);
    let Entry::Dropped(dropped, _) = &cache.entries["a/day_4"] else {
        panic!("a must be dropped now");
    };
    assert!(Arc::ptr_eq(&dropped.upgrade().unwrap(), &a));
    drop(cache);
    let MapState::Ready(back) = maps.get("a/day_4") else {
        panic!("a is held, so it is ready at once");
    };
    assert!(Arc::ptr_eq(&back, &a));
    let _ = std::fs::remove_dir_all(dir);
}

/// One map in memory at a time: a match on another map waits while
/// one holds the first (its tactics or only its world), and the map
/// no match holds any more is dropped to make room; a match on the map
/// in memory has it at once.
#[test]
fn one_map_at_a_time_waits_for_room_and_drops_the_idle_one() {
    let dir = temp_dir("at-once");
    for project in ["a/day_4", "b/day_4", "c/day_4"] {
        tiny_map(project)
            .write(&dir.join(mapdata::format::file_name(project)))
            .unwrap();
    }
    let maps = Maps::configured(Some(dir.clone()), 1, 1, None, GridTuning::default());
    let wait = Duration::from_secs(10);
    let a = wait_ready(&maps, "a/day_4", wait);
    // A match holds a: b waits, and so does it again.
    for _ in 0..2 {
        let MapState::Waiting(why) = maps.get("b/day_4") else {
            panic!("b must wait while a is held");
        };
        assert!(why.contains("a/day_4"), "{why}");
    }
    // Another match on a has it at once.
    let MapState::Ready(again) = maps.get("a/day_4") else {
        panic!("a is in memory");
    };
    assert!(Arc::ptr_eq(&again, &a));
    drop(again);
    // Held by its world only (tactics of a match's own margin): still
    // held.
    let world = a.world.clone();
    drop(a);
    assert!(matches!(maps.get("b/day_4"), MapState::Waiting(_)));
    drop(world);
    // a is free: dropped for b, and nothing holds it.
    let b = wait_ready(&maps, "b/day_4", wait);
    {
        let cache = lock(&maps.cache);
        let Entry::Dropped(a, world) = &cache.entries["a/day_4"] else {
            panic!("a must be dropped for b");
        };
        assert!(a.upgrade().is_none() && world.upgrade().is_none());
    }
    // b is kept after its match: c drops it, it is not waited for.
    drop(b);
    wait_ready(&maps, "c/day_4", wait);
    let cache = lock(&maps.cache);
    assert!(matches!(cache.entries["b/day_4"], Entry::Dropped(..)));
    assert!(matches!(cache.entries["c/day_4"], Entry::Ready { .. }));
    drop(cache);
    let _ = std::fs::remove_dir_all(dir);
}

/// [NV3] The map's list of dead links outlives its base, as live runs it (one map in memory): a match on map a learns a jump
/// dead, map b's match drops a's base, and the next match on a, on a base made again, takes the jump from the store's list
/// and shuts it at its first failure. Map b's list is its own.
#[test]
fn the_dead_links_outlive_the_maps_base() {
    use super::super::dead_links::{DeadLinks, FailedKind, FailedLink};
    use super::super::tactics::Tactics;
    use super::super::tuning::DeadLinksTuning;
    use survarium::v026g::maps::Sides;
    let dir = temp_dir("dead-links");
    for project in ["a/day_4", "b/day_4"] {
        tiny_map(project).write(&dir.join(mapdata::format::file_name(project))).unwrap();
    }
    let maps = Maps::configured(Some(dir.clone()), 1, 1, None, GridTuning::default());
    let wait = Duration::from_secs(10);
    let tuning = DeadLinksTuning::default();
    let jump = FailedLink { kind: FailedKind::Jump, take_off: Vec3::new(1.0, 0.0, 1.0), landing: Vec3::new(2.0, 1.0, 1.0) };
    let first_base = wait_ready(&maps, "a/day_4", wait);
    let gone = Arc::downgrade(&first_base);
    let mut first = DeadLinks::default();
    assert_eq!(first.attach_map(Tactics::of(first_base, Sides::Teams).dead_links_known(), "map a".into()), 0);
    first.learn(1_000, 1, &[jump], &tuning);
    assert_eq!(first.learn(2_000, 2, &[jump], &tuning).len(), 1);
    drop(first);
    let b = wait_ready(&maps, "b/day_4", wait);
    assert!(gone.upgrade().is_none(), "a's base is dropped for b");
    let mut on_b = DeadLinks::default();
    assert_eq!(on_b.attach_map(Tactics::of(b.clone(), Sides::Teams).dead_links_known(), "map b".into()), 0, "b's list is its own");
    drop((on_b, b));
    let again = wait_ready(&maps, "a/day_4", wait);
    let mut second = DeadLinks::default();
    assert_eq!(second.attach_map(Tactics::of(again, Sides::Teams).dead_links_known(), "map a".into()), 1, "a base made again has a's list");
    assert_eq!(second.learn(3_000, 3, &[jump], &tuning).len(), 1, "its first failure here shuts it");
    let _ = std::fs::remove_dir_all(dir);
}

/// "Player vs Bots" (`SRP_PVB=on`): as many maps in memory as matches
/// against bots may run (`SRP_PVB_MAX_MATCHES`, 5): five matches on five
/// maps each have theirs at once, a sixth map waits, and gets in once a
/// match lets its map go.
#[test]
fn five_matches_against_bots_hold_five_maps_at_once() {
    let dir = temp_dir("pvb-five");
    let projects = [
        "a/day_4", "b/day_4", "c/day_4", "d/day_4", "e/day_4", "f/day_4",
    ];
    for project in projects {
        tiny_map(project)
            .write(&dir.join(mapdata::format::file_name(project)))
            .unwrap();
    }
    let at_once = session::v026g::pvb::maps_at_once(AT_ONCE, true, 5);
    assert_eq!(at_once, 5);
    let maps = Maps::configured(Some(dir.clone()), KEEP, at_once, None, GridTuning::default());
    let wait = Duration::from_secs(10);
    let mut held: Vec<Arc<TacticsBase>> = projects[..5]
        .iter()
        .map(|project| wait_ready(&maps, project, wait))
        .collect();
    // All five still there, each its own.
    for (project, base) in projects.iter().zip(&held) {
        let MapState::Ready(again) = maps.get(project) else {
            panic!("{project} is in memory");
        };
        assert!(Arc::ptr_eq(&again, base));
    }
    let MapState::Waiting(why) = maps.get("f/day_4") else {
        panic!("a sixth map waits while five are held");
    };
    assert!(why.contains("at most 5"), "{why}");
    // One match is over: the sixth gets its map.
    held.remove(0);
    wait_ready(&maps, "f/day_4", wait);
    drop(held);
    let _ = std::fs::remove_dir_all(dir);
}

/// The memory of the bots' maps of "Player vs Bots" held at once, as
/// matches on as many maps hold them (the owner's 2 GB host; all eight
/// levels, of which five at most at once with `SRP_PVB_MAX_MATCHES` 5):
/// `SRP_MAPDATA_DIR=<dir> cargo test -p match-server --release
/// pvb_maps_held_at_once -- --ignored --nocapture` (the built files of
/// `<dir>/built` are read, as the server reads them). Each map's world
/// and tactics as counted, and on Linux the process's resident memory.
#[test]
#[ignore = "a measurement; needs SRP_MAPDATA_DIR"]
fn pvb_maps_held_at_once() {
    let Some(dir) = real_dir() else { return };
    let built = Some(dir.join(BUILT_DIR));
    let mb = |bytes: usize| bytes as f64 / f64::from(1 << 20);
    let resident = || {
        let status = std::fs::read_to_string("/proc/self/status").ok()?;
        let line = status.lines().find(|line| line.starts_with("VmRSS:"))?;
        let kb: f64 = line.split_whitespace().nth(1)?.parse().ok()?;
        Some(kb / 1024.0)
    };
    let show = |value: Option<f64>| value.map_or("-".to_owned(), |mb| format!("{mb:.0} MB"));
    // The battery day of each level: what the lobby offers (its TDM
    // days are the same projects).
    let mut projects: Vec<&str> = [61, 67, 73, 79, 85, 91, 97, 103].map(survarium::v026g::maps::MapId::new)
        .iter()
        .filter_map(|&id| survarium::v026g::maps::map_mode(id))
        .map(|map| map.project)
        .collect();
    projects.dedup();
    let maps = Maps::configured(
        Some(dir),
        KEEP,
        session::v026g::pvb::maps_at_once(AT_ONCE, true, projects.len()),
        built,
        GridTuning::default(),
    );
    let before = resident();
    eprintln!("before any map: {}", show(before));
    let mut held = Vec::new();
    let mut counted = 0;
    for project in &projects {
        let base = wait_ready(&maps, project, Duration::from_secs(300));
        mapdata::trim_freed_memory();
        let bytes = world_bytes(&base.world) + base.memory_bytes();
        counted += bytes;
        held.push(base);
        eprintln!(
            "{project}: {:.0} MB counted (world and tactics); held {}: {:.0} MB counted, \
                 resident {}",
            mb(bytes),
            held.len(),
            mb(counted),
            show(resident())
        );
    }
    if let (Some(before), Some(after)) = (before, resident()) {
        eprintln!(
            "{} maps held: {:.0} MB resident more, {:.0} MB a map",
            held.len(),
            after - before,
            (after - before) / held.len() as f64
        );
    }
    assert_eq!(held.len(), projects.len());
}

/// The directory of real maps, if the environment names one.
fn real_dir() -> Option<PathBuf> {
    let dir = crate::v026g::bots::tests::real_maps::dir();
    if dir.is_none() {
        eprintln!("skipping: SRP_MAPDATA_DIR is not set");
    }
    dir
}

/// How long [`a_real_map_loads`] waits for its map, seconds: a full live grid build (see the test).
const REAL_MAP_BUILD_LIMIT_S: u64 = 3600;

/// One real map, only with `SRP_MAPDATA_DIR=<dir of mapdata-dump files>`.
#[test]
fn a_real_map_loads() {
    let Some(dir) = real_dir() else { return };
    // The server's own tuning: a `built` folder of the shipped grids holds this body's grid under its key, and the store
    // reads it; with none there the store builds it, rim jumps and all (the shipped grids' flights, the 2f package), and the
    // wait covers that full build. Measured without the rim jumps at 1140 s and 1181 s on 2026-11-21 (two clean runs); the
    // rim pass adds its flights to that.
    let built = dir.join(BUILT_DIR);
    let maps = Maps::configured(Some(dir), KEEP, AT_ONCE, Some(built), GridTuning::default());
    let world = wait_ready(&maps, "level_01/day_4", Duration::from_secs(REAL_MAP_BUILD_LIMIT_S))
        .world
        .clone();
    assert_eq!(world.map.project, "level_01/day_4");
    for spawn in &world.map.spawns {
        assert!(world.grid.locate(spawn.position, 1.0).is_some());
    }
}

/// Every real map through two stores, only with `SRP_MAPDATA_DIR` and
/// `SRP_BUILT_DIR` (an empty folder): the first builds and writes the
/// grids, trees and tactics, the second (a restart) reads them; each
/// map's digests are the same both ways, and the second never builds.
#[test]
#[ignore = "a measurement; needs SRP_MAPDATA_DIR and SRP_BUILT_DIR"]
fn real_maps_read_back_through_the_store() {
    let (Some(dir), Some(built)) = (
        real_dir(),
        std::env::var_os("SRP_BUILT_DIR").map(PathBuf::from),
    ) else {
        return;
    };
    let mut projects: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|entry| {
            let name = entry.unwrap().file_name().into_string().unwrap();
            let stem = name.strip_suffix(".mapdata")?;
            let (level, weather) = stem.split_at(stem.find('_').unwrap() + 3);
            Some(format!("{level}/{}", &weather[1..]))
        })
        .collect();
    projects.sort();
    let wait = Duration::from_secs(300);
    let digests = |maps: &Maps, project: &str| {
        let base = wait_ready(maps, project, wait);
        (
            base.world.grid.digest(),
            base.world.sight.digest(),
            base.digest(),
        )
    };
    let first = Maps::configured(Some(dir.clone()), 1, AT_ONCE, Some(built.clone()), GridTuning::default());
    let started = Instant::now();
    let written: Vec<_> = projects.iter().map(|p| digests(&first, p)).collect();
    let build_s = started.elapsed().as_secs_f32();
    let second = Maps::configured(Some(dir.clone()), 1, AT_ONCE, Some(built.clone()), GridTuning::default());
    let started = Instant::now();
    for (project, written) in projects.iter().zip(&written) {
        assert_eq!(&digests(&second, project), written, "{project}");
    }
    let read_s = started.elapsed().as_secs_f32();
    let on_disk: u64 = std::fs::read_dir(&built)
        .unwrap()
        .map(|entry| entry.unwrap().metadata().unwrap().len())
        .sum();
    eprintln!(
        "{} projects: built and written in {build_s:.1} s, read in {read_s:.1} s; {} files, {} MB",
        projects.len(),
        std::fs::read_dir(&built).unwrap().count(),
        on_disk >> 20
    );
}

/// Build time and memory of a few real maps (the numbers in the notes):
/// `SRP_MAPDATA_DIR=<dir> cargo test -p match-server --release real_map_sizes
/// -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement; needs SRP_MAPDATA_DIR"]
fn real_map_sizes() {
    let Some(dir) = real_dir() else { return };
    let maps = Maps::with_keep(Some(dir), 1);
    for project in [
        "level_01/day_4",
        "level_02/day_4",
        "level_03/day_4",
        "level_04/day_4",
        "level_05/day_4",
        "level_06/day_4",
        "level_07/day_4",
        "level_08/day_4",
    ] {
        let started = Instant::now();
        let base = wait_ready(&maps, project, Duration::from_secs(300));
        let world = &base.world;
        let spawns = world.map.spawns.len();
        let located = world
            .map
            .spawns
            .iter()
            .filter(|s| world.grid.locate(s.position, 1.0).is_some())
            .count();
        eprintln!(
            "{project}: ready in {:.2} s; grid {} MB, tree {} MB, world {} MB, tactics {} MB; \
                 {located}/{spawns} spawns on a floor",
            started.elapsed().as_secs_f32(),
            world.grid.memory_bytes() >> 20,
            world.sight.memory_bytes() >> 20,
            world_bytes(world) >> 20,
            base.memory_bytes() >> 20,
        );
        assert_eq!(located, spawns);
    }
}

/// [grid-key-inputs] A pre-build from the previous build's folder ([`reuse_built`]) reads the grid whose name it asks for,
/// builds a missing one, builds a refused (damaged) one again without touching the previous folder's copy, builds the sight
/// tree and the tactics every time, and takes no file no map asks for; every file reads back with the first build's
/// digests.
#[test]
fn a_prebuild_reuses_present_files_builds_missing_ones_and_refuses_a_stale_one() {
    let dir = temp_dir("prebuilt-reuse");
    let project = "tiny/day_4";
    tiny_map(project).write(&dir.join(mapdata::format::file_name(project))).unwrap();
    let tuning = crate::v026g::bots::tuning::Tuning::default();
    let prebuild_into = |built: &Path| {
        let built = built.to_path_buf();
        let store = || crate::v026g::bot_maps(dir.clone(), KEEP, AT_ONCE, Some(built.clone()), &tuning, AtLoad::Build);
        prebuild(store, &[project.to_owned()], Duration::from_secs(10)).unwrap()
    };
    let first = dir.join("built-1");
    let done = prebuild_into(&first);
    let store = crate::v026g::bot_maps(dir.clone(), KEEP, AT_ONCE, None, &tuning, AtLoad::Refuse);
    let files = store.built_file_names(project).unwrap();
    let names: HashMap<String, [String; 3]> = [(project.to_owned(), files.clone())].into();
    let [grid, sight, tactics] = files.clone();
    std::fs::write(first.join("grid-0000000000000000.bin"), b"an old key's file").unwrap();
    let reuse = |from: &Path, name: &str| {
        let into = dir.join(name);
        std::fs::create_dir_all(&into).unwrap();
        let reused = reuse_built(from, &into, &files).unwrap();
        let again = prebuild_into(&into);
        assert_eq!(again[0].digests, done[0].digests, "{name}: read back as the first build");
        let mut there: Vec<String> =
            std::fs::read_dir(&into).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        there.sort();
        let mut wanted = files.to_vec();
        wanted.sort();
        assert_eq!(there, wanted, "{name}: the asked names only");
        let count = ReuseCount::of(&again, &names, &reused);
        (reused, again[0].made, count)
    };

    // Every file there: the grid read; the sight tree and the tactics built (never taken).
    let (reused, made, count) = reuse(&first, "built-2");
    assert_eq!(reused.taken.iter().collect::<Vec<_>>(), vec![&grid]);
    assert!(reused.missing.is_empty());
    assert_eq!(made, Made { grid: Source::Read, sight: Source::Built, tactics: Source::Built });
    assert_eq!(count, ReuseCount { read: 1, built: 2, refused: vec![] });

    // The grid missing (the sight tree and the tactics there): all built.
    let partial = dir.join("built-partial");
    std::fs::create_dir_all(&partial).unwrap();
    for name in [&sight, &tactics] {
        std::fs::copy(first.join(name), partial.join(name)).unwrap();
    }
    let (reused, made, count) = reuse(&partial, "built-3");
    assert_eq!(reused.missing, vec![grid.clone()]);
    assert!(reused.taken.is_empty());
    assert_eq!(made, Made { grid: Source::Built, sight: Source::Built, tactics: Source::Built });
    assert_eq!(count, ReuseCount { read: 0, built: 3, refused: vec![] });

    // A stale grid (a byte of its body changed): refused, built again; the previous folder's copy stays as it was.
    let stale = dir.join("built-stale");
    std::fs::create_dir_all(&stale).unwrap();
    for name in &files {
        std::fs::copy(first.join(name), stale.join(name)).unwrap();
    }
    let mut bytes = std::fs::read(stale.join(&grid)).unwrap();
    let at = bytes.len() / 2;
    bytes[at] ^= 0x5a;
    std::fs::write(stale.join(&grid), &bytes).unwrap();
    let (reused, made, count) = reuse(&stale, "built-4");
    assert_eq!(reused.taken.len(), 1);
    assert_eq!(made.grid, Source::Built, "the stale grid is refused and built again");
    assert_eq!(count, ReuseCount { read: 0, built: 2, refused: vec![grid.clone()] });
    assert_eq!(std::fs::read(stale.join(&grid)).unwrap(), bytes, "the previous folder's file is not written over");
    let _ = std::fs::remove_dir_all(dir);
}

/// [map keys] A map's built files relabelled to other keys are the same bytes but the 8-byte key; relabelled back to the
/// keys this build computes, a server store that builds nothing reads every part with the first build's digests; a file
/// whose header holds another key than its old name says is refused.
#[test]
fn relabelled_files_differ_only_in_the_key_and_read_back() {
    let dir = temp_dir("relabel");
    let project = "tiny/day_4";
    tiny_map(project).write(&dir.join(mapdata::format::file_name(project))).unwrap();
    let tuning = crate::v026g::bots::tuning::Tuning::default();
    let first = dir.join("built-1");
    let store = || crate::v026g::bot_maps(dir.clone(), KEEP, AT_ONCE, Some(first.clone()), &tuning, AtLoad::Build);
    let done = prebuild(store, &[project.to_owned()], Duration::from_secs(10)).unwrap();
    let names = crate::v026g::bot_maps(dir.clone(), KEEP, AT_ONCE, None, &tuning, AtLoad::Refuse).built_file_names(project).unwrap();
    // Other keys, as an earlier build's names would be.
    let other: [String; 3] = names.clone().map(|name| {
        let (key, _) = key_of_name(&name).unwrap();
        let kind = name.split_once('-').unwrap().0;
        format!("{kind}-{:016x}.bin", key ^ 0x5a5a_0000_0000_a5a5)
    });
    let old = dir.join("built-old");
    std::fs::create_dir_all(&old).unwrap();
    assert_eq!(relabel_built(&first, &names, &old, &other).unwrap(), [Relabel::Relabelled; 3]);
    for (name, moved) in names.iter().zip(&other) {
        let (a, b) = (std::fs::read(first.join(name)).unwrap(), std::fs::read(old.join(moved)).unwrap());
        assert_eq!(a.len(), b.len(), "{name}");
        let key = mapdata::built::KEY_AT..mapdata::built::KEY_AT + 8;
        let differ: Vec<usize> = (0..a.len()).filter(|&i| a[i] != b[i]).collect();
        assert!(!differ.is_empty() && differ.iter().all(|i| key.contains(i)), "{name}: bytes {differ:?} differ");
        assert_eq!(b[key].to_vec(), key_of_name(moved).unwrap().0.to_le_bytes().to_vec());
    }
    // Back to this build's names, checked (`relabel_checked`, the grid and the sight tree): read back by their keys, the
    // first build's digests, into a folder that exists and is empty (the staging folder takes its place); the tactics are
    // left to the build.
    let keys = crate::v026g::bot_maps(dir.clone(), KEEP, AT_ONCE, None, &tuning, AtLoad::Refuse);
    let back = RelabelMap {
        project: project.to_owned(),
        old: [other[0].clone(), other[1].clone()],
        new: [names[0].clone(), names[1].clone()],
    };
    let new = dir.join("built-new");
    std::fs::create_dir_all(&new).unwrap();
    let checked = relabel_checked(std::slice::from_ref(&back), &old, &new, &keys).unwrap();
    let grid_sight = [done[0].digests[0], done[0].digests[1]];
    assert_eq!(checked, vec![Relabelled { files: [Relabel::Relabelled; 2], digests: grid_sight }]);
    assert!(!dir.join("built-new.relabel-staging").exists(), "the staging folder is removed");
    assert_eq!(keys.read_built_grid_sight(project, &new).unwrap(), grid_sight);
    for name in &names[..2] {
        assert_eq!(std::fs::read(first.join(name)).unwrap(), std::fs::read(new.join(name)).unwrap(), "{name}: the same bytes");
    }
    assert!(!new.join(&names[2]).exists(), "the tactics are not relabelled");
    // A name that does not move is linked as it is; a header of another key than the old name says is refused.
    let same = dir.join("built-same");
    std::fs::create_dir_all(&same).unwrap();
    assert_eq!(relabel_built(&first, &names, &same, &names).unwrap(), [Relabel::Same; 3]);
    let wrong = dir.join("built-wrong");
    std::fs::create_dir_all(&wrong).unwrap();
    let liar = [other[0].clone(), names[1].clone(), names[2].clone()];
    std::fs::copy(first.join(&names[0]), first.join(&other[0])).unwrap();
    let why = relabel_built(&first, &liar, &wrong, &names).unwrap_err();
    assert!(why.contains("built for key"), "{why}");
    assert!(!wrong.join(&names[0]).exists());
    // A file whose header is right but whose body is damaged (a byte of its body changed: its digest check fails): the
    // checked relabel puts nothing in the folder.
    let damaged = dir.join("built-damaged-old");
    std::fs::create_dir_all(&damaged).unwrap();
    for moved in &other {
        std::fs::copy(old.join(moved), damaged.join(moved)).unwrap();
    }
    let mut bytes = std::fs::read(damaged.join(&other[0])).unwrap();
    let at = bytes.len() / 2;
    bytes[at] ^= 0x5a;
    std::fs::write(damaged.join(&other[0]), &bytes).unwrap();
    let out = dir.join("built-damaged-new");
    let why = relabel_checked(std::slice::from_ref(&back), &damaged, &out, &keys).unwrap_err();
    assert!(why.contains("nothing put in"), "{why}");
    assert_eq!(FolderAt::of(&out), Ok(FolderAt::Absent), "nothing put in {}", out.display());
    let kept = dir.join("built-damaged-new.relabel-staging");
    assert_eq!(FolderAt::of(&kept), Ok(FolderAt::NotEmpty), "the staging folder is kept for a look");
    let _ = std::fs::remove_dir_all(dir);
}

/// [map keys] `relabel_checked` refuses before it writes a file: a non-empty built dir (no staging folder made), a
/// staging folder a stopped run left (its message says what it holds), and a built dir or a staging path that is a
/// file (not taken for an empty folder: the run would copy everything and fail, or replace the file, only at the
/// rename).
#[test]
fn relabel_checked_refuses_before_writing() {
    let dir = temp_dir("relabel-refuse");
    let tuning = crate::v026g::bots::tuning::Tuning::default();
    let keys = crate::v026g::bot_maps(dir.clone(), KEEP, AT_ONCE, None, &tuning, AtLoad::Refuse);
    let from = dir.join("built-old");
    std::fs::create_dir_all(&from).unwrap();
    let name = |kind: &str| format!("{kind}-{:016x}.bin", 1);
    let names = [name("grid"), name("sight")];
    let map = RelabelMap { project: "tiny/day_4".to_owned(), old: names.clone(), new: names };
    let relabel = |into: &Path| relabel_checked(std::slice::from_ref(&map), &from, into, &keys).unwrap_err();
    // A built dir with a file in it: refused, no staging folder made.
    let full = dir.join("full");
    std::fs::create_dir_all(&full).unwrap();
    std::fs::write(full.join("other.bin"), b"x").unwrap();
    let why = relabel(&full);
    assert!(why.contains("is not empty: every file there must be this run's"), "{why}");
    assert_eq!(FolderAt::of(&dir.join("full.relabel-staging")), Ok(FolderAt::Absent), "no staging folder made");
    // A staging folder a stopped run left: refused, kept as it is, the message saying what it holds.
    let left = dir.join("left");
    std::fs::create_dir_all(dir.join("left.relabel-staging")).unwrap();
    std::fs::write(dir.join("left.relabel-staging").join(name("grid")), b"x").unwrap();
    let why = relabel(&left);
    assert!(why.contains("a relabel stopped there before it put anything in"), "{why}");
    assert!(why.contains("copies or links of the old folder's") && why.contains("look, then remove it"), "{why}");
    assert_eq!(std::fs::read(dir.join("left.relabel-staging").join(name("grid"))).unwrap(), b"x");
    assert_eq!(FolderAt::of(&left), Ok(FolderAt::Absent));
    // A built dir that is a file: refused, the file as it was, no staging folder made.
    let file = dir.join("file");
    std::fs::write(&file, b"x").unwrap();
    let why = relabel(&file);
    assert!(why.contains("is not a folder"), "{why}");
    assert_eq!(std::fs::read(&file).unwrap(), b"x");
    assert_eq!(FolderAt::of(&dir.join("file.relabel-staging")), Ok(FolderAt::Absent));
    // A staging path that is a file: refused, nothing made.
    std::fs::write(dir.join("staged.relabel-staging"), b"x").unwrap();
    let why = relabel(&dir.join("staged"));
    assert!(why.contains("is not a folder"), "{why}");
    assert_eq!(FolderAt::of(&dir.join("staged")), Ok(FolderAt::Absent));
    let _ = std::fs::remove_dir_all(dir);
}

/// [map keys] A link at a relabel's built dir or staging path is refused before a file is written: rename(2) would
/// move or replace the link, not fill what it points at (a link to an empty folder, a link to nothing, with a
/// trailing slash too). A build writes through a link to a folder, but a link to nothing is refused (creating the
/// folder would fail there, after the whole build).
#[cfg(unix)]
#[test]
fn links_are_refused_where_a_rename_or_a_create_would_fail() {
    use std::os::unix::fs::symlink;
    let dir = temp_dir("relabel-links");
    let tuning = crate::v026g::bots::tuning::Tuning::default();
    let keys = crate::v026g::bot_maps(dir.clone(), KEEP, AT_ONCE, None, &tuning, AtLoad::Refuse);
    let from = dir.join("built-old");
    std::fs::create_dir_all(&from).unwrap();
    let names = [format!("grid-{:016x}.bin", 1), format!("sight-{:016x}.bin", 1)];
    let map = RelabelMap { project: "tiny/day_4".to_owned(), old: names.clone(), new: names };
    let relabel = |into: &Path| relabel_checked(std::slice::from_ref(&map), &from, into, &keys).unwrap_err();
    let empty = dir.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let to_empty = dir.join("to-empty");
    symlink(&empty, &to_empty).unwrap();
    let dangling = dir.join("dangling");
    symlink(dir.join("nothing"), &dangling).unwrap();
    for into in [to_empty.clone(), dangling.clone(), dir.join("to-empty/"), dir.join("dangling/")] {
        let why = relabel(&into);
        assert!(why.contains("is a link"), "{}: {why}", into.display());
    }
    assert_eq!(FolderAt::of_own(&empty), Ok(FolderAt::Empty), "the link's folder is as it was");
    assert_eq!(FolderAt::of(&dir.join("to-empty.relabel-staging")), Ok(FolderAt::Absent), "no staging folder made");
    assert_eq!(FolderAt::of(&dir.join("dangling.relabel-staging")), Ok(FolderAt::Absent));
    assert_eq!(FolderAt::of(&dir.join("nothing")), Ok(FolderAt::Absent));
    // A link at the staging path: refused, nothing made at the built dir.
    symlink(&empty, dir.join("staged.relabel-staging")).unwrap();
    assert!(relabel(&dir.join("staged")).contains("is a link"));
    assert_eq!(FolderAt::of(&dir.join("staged")), Ok(FolderAt::Absent));
    assert_eq!(FolderAt::of_own(&empty), Ok(FolderAt::Empty));
    // A build's check: a link to a folder is that folder; a link to nothing is refused.
    assert_eq!(FolderAt::of(&to_empty), Ok(FolderAt::Empty));
    for path in [dangling.clone(), dir.join("dangling/")] {
        let why = FolderAt::of(&path).unwrap_err();
        assert!(why.contains("is a link to nothing"), "{}: {why}", path.display());
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// [map keys] The change-over's plan (`relabel_plan`) takes a map's old names only when the earlier build's `SRC_GRID`
/// is this binary's and the names are the ones this build's inputs gave with it at `MAP_GRID_KEY_ALGO` 2: a folder named
/// so relabels its grid and sight tree and reads them back with the first build's digests (into `built/`, absent, with a
/// trailing slash: one rename, the staging folder its sibling); another `SRC_GRID` (a builder changed since), another
/// tuning (a grid switch flipped: what a bumped `*_ALGO` or a switched body rule does to the key) or a listing row of other
/// names is refused before any file is read.
#[test]
fn relabel_plan_takes_only_this_sources_names() {
    let dir = temp_dir("relabel-plan");
    let project = "tiny/day_4";
    tiny_map(project).write(&dir.join(mapdata::format::file_name(project))).unwrap();
    let tuning = crate::v026g::bots::tuning::Tuning::default();
    let first = dir.join("built-1");
    let store = || crate::v026g::bot_maps(dir.clone(), KEEP, AT_ONCE, Some(first.clone()), &tuning, AtLoad::Build);
    let done = prebuild(store, &[project.to_owned()], Duration::from_secs(10)).unwrap();
    let names_store = crate::v026g::bot_maps(dir.clone(), KEEP, AT_ONCE, None, &tuning, AtLoad::Refuse);
    let names = names_store.built_file_names(project).unwrap();
    // The earlier build's folder: this build's files under the names this source digest gave at MAP_GRID_KEY_ALGO 2.
    let src_grid = mapdata::source::SRC_GRID;
    let then = names_store.built_file_names_algo2(project, src_grid).unwrap();
    assert_ne!(then[0], names[0], "the grid's name moves");
    assert_eq!(then[1], names[1], "the sight tree's name stays");
    let old = dir.join("built-old");
    std::fs::create_dir_all(&old).unwrap();
    relabel_built(&first, &names, &old, &then).unwrap();
    let listing = std::collections::BTreeMap::from([(project.to_owned(), then.clone())]);
    let projects = [project.to_owned()];
    let plan = relabel_plan(&names_store, &listing, &projects, src_grid).unwrap();
    let new = dir.join("built");
    let checked = relabel_checked(&plan, &old, Path::new(&format!("{}/", new.display())), &names_store).unwrap();
    assert_eq!(checked[0].files, [Relabel::Relabelled, Relabel::Same]);
    assert_eq!(checked[0].digests, [done[0].digests[0], done[0].digests[1]], "read back with the first build's digests");
    assert!(!dir.join("built.relabel-staging").exists() && !new.join(".relabel-staging").exists());
    for name in &names[..2] {
        assert_eq!(std::fs::read(first.join(name)).unwrap(), std::fs::read(new.join(name)).unwrap(), "{name}");
    }
    assert!(!new.join(&names[2]).exists(), "the tactics are left to the build");
    // Another SRC_GRID (the grid builder's source changed since the old build): refused, whatever the names.
    let why = relabel_plan(&names_store, &listing, &projects, src_grid ^ 1).unwrap_err();
    assert!(why.contains("is not this binary's"), "{why}");
    let them = names_store.built_file_names_algo2(project, src_grid ^ 1).unwrap();
    let theirs = std::collections::BTreeMap::from([(project.to_owned(), them)]);
    let why = relabel_plan(&names_store, &theirs, &projects, src_grid ^ 1).unwrap_err();
    assert!(why.contains("is not this binary's"), "names that match that SRC_GRID are refused too: {why}");
    // Another tuning (a grid switch flipped): refused.
    let mut other = tuning.clone();
    other.grid.jump_window_cut = !other.grid.jump_window_cut;
    let other_store = crate::v026g::bot_maps(dir.clone(), KEEP, AT_ONCE, None, &other, AtLoad::Refuse);
    assert_ne!(other_store.built_file_names_algo2(project, src_grid).unwrap()[0], then[0], "the switch is in the key");
    let why = relabel_plan(&other_store, &listing, &projects, src_grid).unwrap_err();
    assert!(why.contains("not the ones this build's inputs give"), "{why}");
    // A row of other names (another map's, a wrong row): refused; a map the listing lacks: refused.
    let wrong = std::collections::BTreeMap::from([(project.to_owned(), [names[0].clone(), then[1].clone(), then[2].clone()])]);
    assert!(relabel_plan(&names_store, &wrong, &projects, src_grid).is_err());
    assert!(relabel_plan(&names_store, &std::collections::BTreeMap::new(), &projects, src_grid).is_err());
    let _ = std::fs::remove_dir_all(dir);
}
