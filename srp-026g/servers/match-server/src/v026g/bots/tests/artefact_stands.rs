//! Which places of Catch the Artifact's artefact on the real maps have a stand a bot can walk to: the config's places are proven only
//! to be taken from by a player (`scripts/mode-maps/pickup.py`), who may climb where the bots' grid has no way, and walk into a zone
//! that hurts him. An artefact drawn at a place no bot goes to lies there till it returns elsewhere, unless a player fetches it.
//!
//! `SRP_MAPDATA_DIR=<the lone modes' dumps> SRP_GAME_DATA=<db> SRP_BENCH_GRID_CACHE=<cache> SRP_BENCH_GRID_MEMO=use cargo test
//! -p match-server --release every_artefacts_place -- --ignored --nocapture` (with the bench's `offered.env`, so the grids are the
//! bench's).

use survarium::v026g::maps::{self, GameMode, SOLO_TEAM};

use super::super::anomalies::Anomalies;
use super::super::plays::grab;
use super::*;

/// A place is reached from a spawn point when a way leads there past the zones that are on all match or that whoever enters puts on
/// (`Hazard::switches` tells them from the others); from this share of a map's points at least.
const POINTS_SHARE: f32 = 0.9;

/// The places no bot goes to, metres rounded. All but two lie in a zone that is on all match; level_02's second in the fruit cloud, which
/// whoever enters puts on; level_08's has no stand. level_03's [-45, 6, 20] is none of them: its electric core is on for a second in every 21.
const SHUT: [(&str, [i32; 3]); 9] = [
    ("level_01/day_8", [-16, 14, -12]),
    ("level_01/day_8", [-6, 13, 11]),
    ("level_02/day_8", [-2, 25, 106]),
    ("level_02/day_8", [15, 10, 106]),
    ("level_03/day_8", [42, -3, -62]),
    ("level_04/day_8", [15, 3, -13]),
    ("level_05/day_8", [-1, 3, -9]),
    ("level_06/day_8", [22, 30, 126]),
    ("level_08/day_8", [3, 36, 59]),
];

#[test]
#[ignore = "needs SRP_MAPDATA_DIR, SRP_GAME_DATA and the bench's grid cache"]
fn every_artefacts_place_but_the_known_ones_has_a_stand_bots_walk_to() {
    let dir = super::real_maps::dir().expect("SRP_MAPDATA_DIR");
    let t = super::bench::bench_tuning();
    let (mut places, mut without) = (0, Vec::new());
    for map in maps::playable_in(GameMode::CatchTheBattery) {
        let Ok(bytes) = std::fs::read(dir.join(mapdata::format::file_name(map.project))) else { continue };
        let map_file = {
            let mut digest = mapdata::digest::Digest::new();
            digest.bytes(&bytes);
            digest.finish()
        };
        let extras = mapdata::GridExtras {
            wall_clearance: t.needs_wall_clearance(),
            open_sides: t.needs_open_sides(),
            pull_hold: None,
            pull_walk: true,
            walker_shapes: true,
        };
        let data = mapdata::MapData::from_bytes(&bytes).unwrap();
        let points: Vec<Vec3> = data.spawns.iter().filter(|spawn| spawn.team == SOLO_TEAM).map(|spawn| spawn.position).collect();
        let world = Arc::new(super::grid_cache::world(data, map_file, mapdata::CELL, t.grid_body(), extras));
        let cores = Anomalies::new(&world.map, 0x8000_0042);
        let mut tactics = tactics::Tactics::new(world, 1.0);
        // Which zones ever switch off is known from their cores alone.
        tactics.hazards.attach(cores);
        let grid = &tactics.world.grid;
        let points: Vec<_> = points.iter().filter_map(|&at| grid.locate(at, 1.5)).collect();
        let rule = map.catch_battery.expect("the mode's config");
        for place in rule.spawners() {
            let at = Vec3::from_array(place.metres());
            let stands = grab::stands(&tactics, rule, at);
            let floors: Vec<_> = stands.iter().map(|stand| grid.locate(stand.feet, 0.1).expect("a floor's own place")).collect();
            // The most points one stand is walked to from, by the ways that count.
            let from = |counts: fn(tactics::WayTo) -> bool| {
                let points_of = |&floor: &_| points.iter().filter(|&&from| counts(tactics.reach(from, None, false).way(floor))).count();
                floors.iter().map(points_of).max().unwrap_or(0)
            };
            let most = from(|way| way == tactics::WayTo::Plain);
            // A body that walks through every zone: a player's.
            let through = from(|way| way != tactics::WayTo::Never);
            let zones: std::collections::BTreeSet<_> = floors
                .iter()
                .flat_map(|&floor| tactics.hazards.zones_at(floor))
                .map(|zone| format!("{}{}", zone.name.rsplit('/').next().unwrap_or(&zone.name), if zone.switches() { " (switches)" } else { "" }))
                .collect();
            let (project, stands, of) = (map.project, stands.len(), points.len());
            println!(
                "{project}: ({:.1}, {:.1}, {:.1}): {stands} stands, the best from {most} of {of} points, through zones {through}; {zones:?}",
                at.x, at.y, at.z
            );
            places += 1;
            if (most as f32) < POINTS_SHARE * points.len() as f32 {
                without.push((map.project, place.metres().map(|m| m.round() as i32)));
            }
        }
    }
    assert!(places > 0, "no map of the mode in {}", dir.display());
    without.sort_unstable();
    let mut known = SHUT.to_vec();
    known.sort_unstable();
    assert_eq!(without, known, "of {places} places");
}
