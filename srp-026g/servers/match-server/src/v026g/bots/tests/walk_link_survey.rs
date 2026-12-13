//! [held link] A measurement: the walk links the built grids hand the planner as plain walks (`LinkKind::Walk`, gait `Any`,
//! not marked) near the spots bots use, each walked twice:
//! - the builder's own walk test of a link (`mapdata::grid::controlled::walk_share`, the client's body on the game's shapes, as
//!   the walk check walks a link's centre line);
//! - a bot of the J0 runner's kind on the stand-in ([`super::held_link_walk::walk`]), from a floor a metre or so before the link
//!   to one past it, its planned route through the link.
//!
//! Only links near a face are walked (a floor missing within [`NEAR_FACE_M`] of either end): open ground walks at once. The
//! spots: the spawns, the containers and battery spots, the stations, and the humans' route points of the map's mode.
//!
//! ```text
//! SRP_MAPDATA_DIR=<dir> SRP_GAME_DATA=<db> SRP_BENCH_GRID_CACHE=<seeded cache> [SRP_SURVEY_MAPS="level_03/day_2 ..."]
//!   [SRP_SURVEY_PER_MAP=120] cargo test -p match-server --release walk_link_survey -- --ignored --nocapture
//! ```
//!
//! Prints `SURVEYLINK` per walked link and `SURVEYMAP` per map.

use super::*;

use crate::v026g::bots::path;

/// A link is walked when either end has a floorless point of the lattice this near (`door_walk::wall_distance`), m.
const NEAR_FACE_M: f32 = 0.45;
/// A link's take-off this near a spot bots use is sampled, m.
const SPOT_REACH_M: f32 = 8.0;
/// How long a walk may take, ms: a 2-4 m walk takes 1-2 s.
const WALK_MS: u32 = 15_000;
/// The walk has arrived within this of its goal, m.
const ARRIVE_M: f32 = 0.5;

/// The 16 offered maps.
const PROJECTS: [&str; 16] = [
    "level_01/day_2",
    "level_01/day_4",
    "level_02/day_2",
    "level_02/day_4",
    "level_03/day_2",
    "level_03/day_4",
    "level_04/day_2",
    "level_04/day_4",
    "level_05/day_2",
    "level_05/day_4",
    "level_06/day_2",
    "level_06/day_4",
    "level_07/day_2",
    "level_07/day_4",
    "level_08/day_2",
    "level_08/day_4",
];

#[test]
#[ignore = "a measurement; needs SRP_MAPDATA_DIR, SRP_GAME_DATA and a seeded SRP_BENCH_GRID_CACHE"]
fn walk_link_survey() {
    let Some(dir) = super::real_maps::dir() else {
        eprintln!("skipping: SRP_MAPDATA_DIR is not set");
        return;
    };
    let wanted: Vec<String> = std::env::var("SRP_SURVEY_MAPS").map_or_else(|_| PROJECTS.iter().map(|p| p.to_string()).collect(), |v| v.split_whitespace().map(str::to_owned).collect());
    let per_map: usize = std::env::var("SRP_SURVEY_PER_MAP").ok().and_then(|v| v.parse().ok()).unwrap_or(120);
    let routes = crate::v026g::bots::routes::RouteTable::load(&std::env::var_os("SRP_BOT_ROUTES").map_or_else(|| dir.join("bot-routes.json"), std::path::PathBuf::from)).ok();
    let t = Tuning::default();
    for project in &wanted {
        let file = dir.join(mapdata::format::file_name(project));
        let Ok(bytes) = std::fs::read(&file) else {
            println!("SURVEYMAP {project}: no file {}", file.display());
            continue;
        };
        let map_file = {
            let mut digest = mapdata::digest::Digest::new();
            digest.bytes(&bytes);
            digest.finish()
        };
        let map = mapdata::MapData::from_bytes(&bytes).unwrap();
        let shapes = mapdata::controller::Collision::build_exe(&map);
        let level: u8 = project[6..8].parse().unwrap();
        let mode = if project.ends_with("day_4") { survarium::v026g::maps::RuleMode::TeamDeathmatch } else { survarium::v026g::maps::RuleMode::Batteries };
        let mut spots: Vec<(&'static str, Vec3)> = Vec::new();
        spots.extend(map.spawns.iter().map(|s| ("spawn", s.position)));
        spots.extend(map.containers.iter().map(|c| ("container", c.position)));
        spots.extend(map.battery_spawners.iter().map(|b| ("battery", b.position)));
        spots.extend(map.stations.iter().map(|s| ("station", s.position)));
        let extras = mapdata::GridExtras {
            wall_clearance: t.needs_wall_clearance(),
            open_sides: t.needs_open_sides(),
            pull_hold: None,
            pull_walk: true,
            walker_shapes: true,
        };
        let world = Arc::new(super::grid_cache::world(map, map_file, mapdata::CELL, t.grid_body(), t.off_mesh_links(), extras));
        let grid = &world.grid;
        if let Some(routes) = &routes {
            for route in routes.for_map(level, mode) {
                spots.extend(route.on_floors(grid).points.into_iter().map(|p| ("route", p)));
            }
        }
        // The candidate links: plain walks out of floors near a spot, near a face at either end.
        let mut seen = std::collections::HashSet::new();
        let mut candidates: Vec<(NodeId, NodeId, &'static str)> = Vec::new();
        let (mut plain, mut open) = (0usize, 0usize);
        for &(kind, spot) in &spots {
            let r = SPOT_REACH_M;
            for a in grid.floors_in([spot.x - r, spot.z - r, spot.x + r, spot.z + r]) {
                let pa = grid.position(a);
                if pa.distance_xz(spot) > r || (pa.y - spot.y).abs() > 3.0 {
                    continue;
                }
                for (b, link) in grid.links(a) {
                    if link != mapdata::LinkKind::Walk
                        || grid.walk_marked(a, b)
                        || grid.link_gait(a, b) != Some(mapdata::grid::WalkGait::Any)
                        || !seen.insert((a, b))
                    {
                        continue;
                    }
                    plain += 1;
                    let pb = grid.position(b);
                    if super::door_walk::wall_distance(grid, pa) > NEAR_FACE_M && super::door_walk::wall_distance(grid, pb) > NEAR_FACE_M {
                        open += 1;
                        continue;
                    }
                    candidates.push((a, b, kind));
                }
            }
        }
        candidates.sort_unstable();
        let stride = (candidates.len() / per_map.max(1)).max(1);
        let sample: Vec<_> = candidates.iter().step_by(stride).take(per_map).copied().collect();
        let (mut walked, mut held, mut off_route, mut builder_fails, mut both_fail, mut builder_only) = (0, 0, 0, 0, 0, 0);
        let (_, settings) = grid.body().controller();
        for (a, b, kind) in sample {
            let (pa, pb) = (grid.position(a), grid.position(b));
            let builder = shapes.as_ref().map(|shapes| mapdata::grid::controlled::walk_share(shapes, &settings, grid.body().walk_start(), pa, pb));
            let builder_walks = builder.is_none_or(|(_, at)| at);
            // A start a metre or so before the link and a goal past it, by walk links, whose planned route takes the link.
            let Some((start, goal)) = ends(grid, a, b) else {
                off_route += 1;
                println!("SURVEYLINK {project} {kind} ({:.2}, {:.2}, {:.2}) -> ({:.2}, {:.2}, {:.2}): no start and goal whose route takes it; builder {builder:?}", pa.x, pa.y, pa.z, pb.x, pb.y, pb.z);
                continue;
            };
            let w = super::held_link_walk::walk(&world, Tuning::default(), grid.position(start), grid.position(goal), WALK_MS, ARRIVE_M);
            walked += 1;
            let ok = w.reached.is_some();
            if !ok {
                held += 1;
            }
            if !builder_walks {
                builder_fails += 1;
                if !ok {
                    both_fail += 1;
                }
            } else if !ok {
                builder_only += 1;
            }
            let (s, g) = (grid.position(start), grid.position(goal));
            println!(
                "SURVEYLINK {project} {kind} ({:.2}, {:.2}, {:.2}) -> ({:.2}, {:.2}, {:.2}) rise {:+.2} walls {:.2}/{:.2}: builder {} {:?}; bot from ({:.2}, {:.2}, {:.2}) to ({:.2}, {:.2}, {:.2}) {} (stuck notes {}, held lines {}, ends at ({:.2}, {:.2}, {:.2}))",
                pa.x,
                pa.y,
                pa.z,
                pb.x,
                pb.y,
                pb.z,
                pb.y - pa.y,
                super::door_walk::wall_distance(grid, pa),
                super::door_walk::wall_distance(grid, pb),
                if builder_walks { "walks" } else { "FAILS" },
                builder,
                s.x,
                s.y,
                s.z,
                g.x,
                g.y,
                g.z,
                w.reached.map_or("HELD".to_owned(), |t| format!("arrived {t} ms")),
                w.count("is stuck at"),
                w.count("held "),
                w.feet.x,
                w.feet.y,
                w.feet.z
            );
        }
        println!(
            "SURVEYMAP {project}: spots {}, plain walk links near them {plain} (open ground {open}), near a face {}, walked {walked} (no route through {off_route}); bot held {held}; builder test fails {builder_fails} (bot held too {both_fail}); bot held where the builder test walks {builder_only}",
            spots.len(),
            candidates.len()
        );
    }
}

/// A start before the link `a` -> `b` and a goal past it, each the first floor reached by walk links from its end 1-1.5 m from
/// the link's middle on its own side, whose planned route passes within 0.3 m of the middle.
fn ends(grid: &mapdata::WalkGrid, a: NodeId, b: NodeId) -> Option<(NodeId, NodeId)> {
    let mid = (grid.position(a) + grid.position(b)) * 0.5;
    let outside = |from: NodeId, other: NodeId, out: f32| {
        let mut seen = std::collections::HashSet::from([from]);
        let mut queue = std::collections::VecDeque::from([from]);
        while let Some(n) = queue.pop_front() {
            let p = grid.position(n);
            if p.distance_xz(mid) >= out && p.distance_xz(grid.position(other)) > p.distance_xz(grid.position(from)) {
                return Some(n);
            }
            if seen.len() > 400 {
                return None;
            }
            for (m, kind) in grid.links(n) {
                if kind == mapdata::LinkKind::Walk && m != other && seen.insert(m) {
                    queue.push_back(m);
                }
            }
        }
        None
    };
    let passes = |from: NodeId, to: NodeId| {
        path::plan(grid, from, to).is_some_and(|route| {
            route.points().windows(2).any(|w| {
                let (p, q) = (w[0].at, w[1].at);
                let (dx, dz) = (q.x - p.x, q.z - p.z);
                let len2 = dx * dx + dz * dz;
                let t = if len2 > 0.0 { (((mid.x - p.x) * dx + (mid.z - p.z) * dz) / len2).clamp(0.0, 1.0) } else { 0.0 };
                (p.x + dx * t - mid.x).hypot(p.z + dz * t - mid.z) <= 0.3 && (p.y - mid.y).abs() < 1.0
            })
        })
    };
    for out in [1.5f32, 1.0] {
        if let (Some(x), Some(y)) = (outside(a, b, out), outside(b, a, out))
            && passes(x, y)
        {
            return Some((x, y));
        }
    }
    None
}
