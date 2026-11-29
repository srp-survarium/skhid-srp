//! [F6] The jump links whose landing is at the places of the rev-75 local test where bots pushed at the face under a jump link's
//! landing (the next point 0.7-2.0 m higher): each link's kind, rise and the press the route stores for it (`path::Leap`), and the
//! motor's own reading of a plain ledge (a stand press, `WalkPress::Slow(0)`, up to the standing jump's top). Read only.
//!
//! ```text
//! SRP_MAPDATA_DIR=<dir> SRP_GAME_DATA=<server-game-data.db> SRP_BENCH_GRID_CACHE=/srv/bench-grid-cache cargo test -p match-server --release f6_links -- --ignored --nocapture
//! ```

use super::*;

use crate::v026g::bots::path::{GapPress, Leap, WalkPress};

/// The places: name, project, the route's next point there (the landing side).
const PLACES: [(&str, &str, Vec3); 6] = [
    ("VL (23.0, 22.0, -17.0)", "level_07/day_2", Vec3::new(23.0, 22.0, -17.0)),
    ("VL (57.5, 21.9, -4.5)", "level_07/day_2", Vec3::new(57.5, 21.9, -4.5)),
    ("VL (-10.0, 21.5, 3.5)", "level_07/day_2", Vec3::new(-10.0, 21.5, 3.5)),
    ("MK (38.1, 39.0, 137.6)", "level_06/day_2", Vec3::new(38.1, 39.0, 137.6)),
    ("MK (83.9, 31.4, 138.4)", "level_06/day_2", Vec3::new(83.9, 31.4, 138.4)),
    ("MK (66.4, 37.2, 135.9)", "level_06/day_2", Vec3::new(66.4, 37.2, 135.9)),
];

/// How near the point a link's landing is taken as the place's, m: flat and in height.
const NEAR_FLAT_M: f32 = 1.5;
const NEAR_HEIGHT_M: f32 = 0.8;

fn press_text(leap: Option<Leap>) -> String {
    match leap {
        Some(Leap::Gap(GapPress { lead, walk: WalkPress::Slow(k), .. })) => format!("Gap Slow({k}) lead {:.2}: #2864 re-asks", lead.metres()),
        Some(Leap::Gap(GapPress { lead, walk: WalkPress::Cap, .. })) => format!("Gap Cap lead {:.2}: not re-asked", lead.metres()),
        Some(other) => format!("{other:?}: not forecast"),
        None => "no press (walked off)".to_owned(),
    }
}

#[test]
#[ignore = "a lab; needs SRP_MAPDATA_DIR and SRP_GAME_DATA"]
fn f6_links_at_the_jump_feet() {
    if super::real_maps::dir().is_none() {
        eprintln!("skipping: SRP_MAPDATA_DIR is not set");
        return;
    }
    let _ = super::real_maps::game_data();
    let mut worlds: Vec<(&str, Arc<World>)> = Vec::new();
    // `SRP_F6_PROJECT=<level_06/day_2>`: that map's places alone (each map's grid is built on a cache miss).
    let only = std::env::var("SRP_F6_PROJECT").ok();
    for (name, project, point) in PLACES.into_iter().filter(|place| only.as_deref().is_none_or(|p| p == place.1)) {
        if !worlds.iter().any(|(p, _)| *p == project) {
            worlds.push((project, super::walked_start::world_of(project)));
        }
        let grid = &worlds.iter().find(|(p, _)| *p == project).unwrap().1.grid;
        let mut found = 0;
        for (from, _) in grid.start_floors_near(point, 3.0, 0.3, 4000) {
            let at = grid.position(from);
            for (to, kind) in grid.links(from) {
                let land = grid.position(to);
                let rise = land.y - at.y;
                if rise < if kind == mapdata::grid::LinkKind::Walk { 0.5 } else { 0.3 }
                    || land.distance_xz(point) > NEAR_FLAT_M
                    || (land.y - point.y).abs() > NEAR_HEIGHT_M
                {
                    continue;
                }
                found += 1;
                let leap = match kind {
                    mapdata::grid::LinkKind::Jump if rise > grid.body().max_jump => Some(Leap::SprintLedge),
                    mapdata::grid::LinkKind::Jump => Some(Leap::Ledge),
                    kind if kind.is_off_mesh() => grid.off_link(from, to).and_then(|l| Leap::of_link(&l)),
                    _ => None,
                };
                let reading = match leap {
                    _ if kind == mapdata::grid::LinkKind::Walk => format!("a Walk link up {rise:.2} m: walk share {:?}", grid.client_walk_share(at, land)),
                    None if kind.is_off_mesh() => format!("no press: the grid's link {:?}", grid.off_link(from, to)),
                    // The motor's own reading of a plain ledge (`motor.rs` `stand_ledge`, `LedgePress::Stand`).
                    Some(Leap::Ledge) if rise <= 0.998 => "plain ledge, the motor's stand press Slow(0) lead 0.25: #2864 re-asks".to_owned(),
                    other => press_text(other),
                };
                // [Slow(5)] The stored press's rest: `lead + blend_steps_m(cap, k)` back from the take-off along its way.
                if let Some(leap @ Leap::Gap(GapPress { lead, walk: WalkPress::Slow(k), .. })) = leap {
                    let way = leap.press_way(at, land).unwrap_or([1.0, 0.0]);
                    let back = lead.metres() + mapdata::controller::jump::blend_steps_m(mapdata::controller::jump::WALK_CAP_MS, k);
                    eprintln!(
                        "F6REST {name}: {from} -> {to} Slow({k}) way ({:.4}, {:.4}) rest ({:.3}, {:.3}) take-off ({:.3}, {:.3}, {:.3}) landing ({:.3}, {:.3}, {:.3})",
                        way[0], way[1], at.x - way[0] * back, at.z - way[1] * back, at.x, at.y, at.z, land.x, land.y, land.z
                    );
                }
                eprintln!(
                    "F6 {name}: {from} ({:.2}, {:.2}, {:.2}) -> {to} ({:.2}, {:.2}, {:.2}) {kind:?} rise {rise:.2}, {:.2} m across: {reading}",
                    at.x,
                    at.y,
                    at.z,
                    land.x,
                    land.y,
                    land.z,
                    at.distance_xz(land)
                );
            }
        }
        eprintln!("F6 {name}: {found} links");
        if found == 0 {
            // No link lands there: the floors near the point (any height within 1.5 m over it) and every link into them.
            for (node, d) in grid.start_floors_near(point, 1.5, 1.5, 12) {
                let at = grid.position(node);
                let into: Vec<String> = (0..grid.len() as mapdata::NodeId)
                    .filter(|&n| grid.position(n).distance_xz(at) <= 2.0)
                    .flat_map(|n| grid.links(n).filter(move |&(to, _)| to == node).map(move |(_, kind)| (n, kind)))
                    .map(|(n, kind)| format!("{n} {kind:?} {:+.2}", at.y - grid.position(n).y))
                    .collect();
                eprintln!("F6FLOOR {name}: floor {node} at ({:.2}, {:.2}, {:.2}) {d:.2} m from the point; links in: {}", at.x, at.y, at.z, into.join(", "));
            }
        }
    }
}
