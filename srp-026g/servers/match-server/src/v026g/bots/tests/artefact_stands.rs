//! Every place of Catch the Artifact's artefact on the real maps has a stand a bot can walk to: the config's places are proven only
//! to be taken from by a player (`scripts/mode-maps/pickup.py`), who may climb where the bots' grid has no way.
//!
//! `SRP_MAPDATA_DIR=<the lone modes' dumps> SRP_GAME_DATA=<db> SRP_BENCH_GRID_CACHE=<cache> SRP_BENCH_GRID_MEMO=use cargo test
//! -p match-server --release every_artefacts_place -- --ignored --nocapture` (with the bench's `offered.env`, so the grids are the
//! bench's).

use survarium::v026g::maps::{self, GameMode, SOLO_TEAM};

use super::super::plays::grab;
use super::*;

/// A place is reached from a spawn point when a way leads there past the zones that are on all match; from this share of a map's points at
/// least.
const POINTS_SHARE: f32 = 0.9;

#[test]
#[ignore = "needs SRP_MAPDATA_DIR, SRP_GAME_DATA and the bench's grid cache"]
fn every_artefacts_place_has_a_stand_bots_walk_to() {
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
        let tactics = tactics::Tactics::new(world, 1.0);
        let grid = &tactics.world.grid;
        let points: Vec<_> = points.iter().filter_map(|&at| grid.locate(at, 1.5)).collect();
        let rule = map.catch_battery.expect("the mode's config");
        for place in rule.spawners() {
            let at = Vec3::from_array(place.metres());
            let stands = grab::stands(&tactics, rule, at);
            // The most points one stand is walked to from.
            let reached = |stand: &grab::Stand| {
                let floor = grid.locate(stand.feet, 0.1).expect("a floor's own place");
                points.iter().filter(|&&from| tactics.reach(from, None, false).way(floor) == tactics::WayTo::Plain).count()
            };
            let most = stands.iter().map(reached).max().unwrap_or(0);
            let (project, stands, of) = (map.project, stands.len(), points.len());
            println!("{project}: ({:.1}, {:.1}, {:.1}): {stands} stands, the best from {most} of {of} points", at.x, at.y, at.z);
            places += 1;
            if (most as f32) < POINTS_SHARE * points.len() as f32 {
                without.push((map.project, at));
            }
        }
    }
    assert!(places > 0, "no map of the mode in {}", dir.display());
    assert!(without.is_empty(), "{} of {places} places no bot walks to: {without:?}", without.len());
}
