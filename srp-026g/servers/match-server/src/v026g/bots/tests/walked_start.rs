//! [F3] A route's start floor, walked to from the feet (`WalkGrid::walked_start`), at the places of the rev-75 local test where bots
//! stood beside their route's first floor across a step or on a perch: the floors near the feet, the client's walk (`walk_share`,
//! the grid's walker) from the feet to each, and the floor chosen.
//!
//! ```text
//! SRP_MAPDATA_DIR=<dir> SRP_GAME_DATA=<server-game-data.db> SRP_BENCH_GRID_CACHE=/srv/bench-grid-cache cargo test -p match-server --release walked_start -- --ignored --nocapture
//! ```

use super::*;

use mapdata::grid::controlled::{StartWalk, set_pull_walk_budget};

/// The stuck notes' feet: name, project, feet, the route's first floor then.
const CASES: [(&str, &str, Vec3, Vec3); 5] = [
    ("VL generator perch", "level_07/day_2", Vec3::new(-65.92, 19.73, -0.41), Vec3::new(-66.0, 19.4, -0.5)),
    ("level_08 moss rock", "level_08/day_2", Vec3::new(3.26, 35.43, 32.26), Vec3::new(3.0, 35.7, 32.4)),
    ("Mamayev object_5", "level_06/day_2", Vec3::new(48.18, 37.26, 156.44), Vec3::new(48.4, 37.5, 156.6)),
    ("VL passage_02 step", "level_07/day_2", Vec3::new(26.97, 21.23, -4.02), Vec3::new(26.5, 21.9, -4.3)),
    ("MK hold B (7e0eb5b0 bot 10)", "level_06/day_2", Vec3::new(69.22, 36.37, 139.09), Vec3::new(66.4, 37.2, 135.9)),
];

pub(super) fn world_of(project: &str) -> Arc<World> {
    let dir = super::real_maps::dir().expect("SRP_MAPDATA_DIR");
    let t = Tuning::default();
    let bytes = std::fs::read(dir.join(mapdata::format::file_name(project))).unwrap();
    let map_file = {
        let mut digest = mapdata::digest::Digest::new();
        digest.bytes(&bytes);
        digest.finish()
    };
    let map = mapdata::MapData::from_bytes(&bytes).unwrap();
    let extras = mapdata::GridExtras {
        wall_clearance: t.needs_wall_clearance(),
        open_sides: t.needs_open_sides(),
        pull_hold: t.grid.wall_clear_pull.then_some(crate::v026g::bots::tuning::PULL_HOLD_M),
        pull_walk: t.grid.pull_walk,
        walker_shapes: t.grid.walker_shapes,
    };
    Arc::new(super::grid_cache::world(map, map_file, mapdata::CELL, t.grid_body(), t.off_mesh_links(), extras))
}

#[test]
#[ignore = "a lab; needs SRP_MAPDATA_DIR and SRP_GAME_DATA"]
fn walked_start_at_the_stuck_places() {
    if super::real_maps::dir().is_none() {
        eprintln!("skipping: SRP_MAPDATA_DIR is not set");
        return;
    }
    let _ = super::real_maps::game_data();
    let mut worlds: Vec<(&str, Arc<World>)> = Vec::new();
    // `SRP_WALKED_PROJECT=<level_07/day_2>`: that map's cases alone (each map's grid is built on a cache miss).
    let only = std::env::var("SRP_WALKED_PROJECT").ok();
    for (name, project, feet, first) in CASES.into_iter().filter(|case| only.as_deref().is_none_or(|p| p == case.1)) {
        if !worlds.iter().any(|(p, _)| *p == project) {
            worlds.push((project, world_of(project)));
        }
        let grid = &worlds.iter().find(|(p, _)| *p == project).unwrap().1.grid;
        set_pull_walk_budget(10_000);
        let nearest = grid.locate(feet, 1.5).map(|n| grid.position(n));
        let one = grid.locate(feet, 1.0).map(|n| (n, grid.position(n)));
        eprintln!("WALKED {name}: locate(feet, 1.0) {one:?}");
        eprintln!("WALKED {name} {project}: feet {feet:?}, the route's first floor then {first:?}, locate {nearest:?}");
        for (node, d) in grid.start_floors_near(feet, 1.5, 1.0, mapdata::grid::controlled::START_FLOORS) {
            let at = grid.position(node);
            let walks = grid.client_walk_share(feet, at);
            eprintln!("WALKED {name}   floor {node} at {at:?} {d:.2} m: walk share {walks:?}");
        }
        let start = grid.walked_start(feet, 1.5);
        eprintln!("WALKED {name} -> {start:?} at {:?}", start.map(|s| grid.position(s.node)));
        if let Some(start) = start {
            assert!(!matches!(start.how, StartWalk::Unchecked), "{name}: walked (the walk test on, the budget set)");
            // The start floor's links: where a route from it goes first, each link's kind and the walker from floor to floor.
            let from = grid.position(start.node);
            for (to, kind) in grid.links(start.node) {
                let at = grid.position(to);
                eprintln!(
                    "WALKED {name}   link {} -> {to} {kind:?} to {at:?} ({:+.2} m, {:.2} m across): walk share {:?}",
                    start.node,
                    at.y - from.y,
                    (at.x - from.x).hypot(at.z - from.z),
                    grid.client_walk_share(from, at)
                );
            }
        }
    }
}
