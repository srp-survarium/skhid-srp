//! [NV3] The map's dead links across matches on the real Mamayev Kurgan Batteries map (`level_06/day_2`), as the live hunt of
//! 2026-12-04 played it: match 1 is 18f76552 (07:33Z), match 2 is 0dd29c5c (11:09Z), both on revision 83's code. The links are
//! the ones the server's log shut in match 1 (`dead link on map 6 (Batteries): ...`, its 17), at the ends the log printed, each
//! matched to the grid's own link (the bench's grid, which is live's: `plan/nv4-queries.md`, How).
//!
//! Live made the map's base again for match 2 (a new "ready" line before it: the store keeps one map, `maps::KEEP`), so here
//! each match gets a base of its own, built anew, with the list the store keeps for the map handed to it
//! (`TacticsBase::keep_dead_links`, as `maps::build` does); each takes the list at its start through `Bots::tactics_ready`. The
//! failures are told to the match as the commander tells them (`DeadLinks::learn`, by the players the log names). Only jump
//! links are carried (`MapDeadLinks::died`): of match 1's 17, its 11 jumps; its 6 walks need two failures again.
//!
//! `SRP_MAPDATA_DIR=<maps> SRP_GAME_DATA=<db> SRP_BENCH_GRID_CACHE=<cache> SRP_BENCH_GRID_MEMO=use cargo test -p match-server
//! --release dead_links_carry -- --ignored --nocapture` (with the bench's `offered.env`, so the grid is the bench's).

use super::dead_links::{DeadLinks, FailedKind, FailedLink};
use super::*;
use survarium::v026g::maps::Sides;

/// A link of the live log: its kind, take-off and landing as printed (0.1 m), and the players that failed it.
type Logged = (FailedKind, [f32; 3], [f32; 3], [usize; 2]);

/// The 17 links the server shut in match 1 (18f76552).
const MATCH_1_DEAD: [Logged; 17] = [
    (FailedKind::Jump, [-0.9, 39.0, 154.4], [-0.9, 40.9, 153.6], [12, 5]),
    (FailedKind::Jump, [-23.1, 30.8, 121.1], [-23.1, 32.2, 120.9], [13, 5]),
    (FailedKind::Jump, [-24.1, 31.9, 129.9], [-23.6, 32.9, 129.9], [3, 5]),
    (FailedKind::Jump, [11.6, 36.3, 147.4], [11.9, 38.8, 145.1], [5, 6]),
    (FailedKind::Jump, [34.6, 29.8, 123.4], [36.6, 31.6, 122.6], [6, 6]),
    (FailedKind::Jump, [34.9, 30.2, 125.6], [34.4, 31.2, 125.6], [6, 6]),
    (FailedKind::Jump, [35.1, 29.4, 123.4], [35.1, 31.6, 122.9], [6, 6]),
    (FailedKind::Jump, [49.9, 37.4, 165.4], [52.1, 36.5, 167.6], [12, 7]),
    (FailedKind::Jump, [54.6, 27.7, 100.1], [52.4, 28.5, 96.9], [4, 10]),
    (FailedKind::Jump, [55.4, 28.0, 100.6], [52.9, 29.0, 98.4], [4, 10]),
    (FailedKind::Jump, [70.6, 31.9, 121.1], [67.6, 32.7, 118.4], [10, 4]),
    (FailedKind::Walk, [-8.6, 28.4, 80.4], [-8.4, 27.9, 80.1], [7, 3]),
    (FailedKind::Walk, [-8.9, 28.3, 80.4], [-8.6, 28.4, 80.4], [3, 15]),
    (FailedKind::Walk, [5.1, 28.3, 91.1], [5.1, 28.2, 91.4], [9, 9]),
    (FailedKind::Walk, [51.6, 20.7, 63.4], [51.4, 21.5, 63.1], [1, 1]),
    (FailedKind::Walk, [68.6, 29.9, 109.4], [68.6, 30.2, 109.1], [14, 14]),
    (FailedKind::Walk, [91.9, 34.9, 144.1], [91.6, 35.3, 144.1], [6, 12]),
];

/// Links the server shut in match 2 (0dd29c5c) that match 1 never shut: still two failures there.
const MATCH_2_ONLY: [Logged; 3] = [
    (FailedKind::Jump, [46.6, 39.0, 153.9], [48.1, 39.8, 150.4], [8, 14]),
    (FailedKind::Jump, [15.1, 28.3, 111.4], [15.9, 29.5, 110.9], [5, 13]),
    (FailedKind::Walk, [43.9, 30.5, 118.4], [43.6, 30.9, 118.1], [14, 6]),
];

/// The grid's own link that the log's line names: of its kind, [`FailedLink::same`] as the printed ends, the nearest; its ends
/// are the floors' places, as the drive tells a failure. A failed jump is any route link the motor presses or leaves a floor by
/// (a Jump, a GapJump, a GapDrop: the 49.9 / 165.4 link is a GapDrop, `plan/nv4-queries.md`); a failed walk is a Walk.
fn grid_link(grid: &mapdata::WalkGrid, (kind, from, to, _): &Logged) -> Option<FailedLink> {
    let printed = FailedLink { kind: *kind, take_off: Vec3::from_array(*from), landing: Vec3::from_array(*to) };
    let wanted = |k: mapdata::LinkKind| match kind {
        FailedKind::Jump | FailedKind::Drop => k != mapdata::LinkKind::Walk,
        FailedKind::Walk => k == mapdata::LinkKind::Walk,
    };
    let t = printed.take_off;
    grid.floors_in([t.x - 1.0, t.z - 1.0, t.x + 1.0, t.z + 1.0])
        .flat_map(|a| grid.links(a).filter(|&(_, k)| wanted(k)).map(move |(b, _)| (a, b)))
        .map(|(a, b)| FailedLink { kind: *kind, take_off: grid.position(a), landing: grid.position(b) })
        .filter(|link| printed.same(link))
        .min_by(|x, y| {
            let off = |l: &FailedLink| (l.take_off - printed.take_off).length() + (l.landing - printed.landing).length();
            off(x).total_cmp(&off(y))
        })
}

/// One match's bots on `base`, the map given as the server gives it ([`Bots::tactics_ready`]).
fn a_match(id: u32, base: &Arc<tactics::TacticsBase>, tuning: &tuning::Tuning) -> Bots {
    let teams: Vec<u8> = (0..16).map(|place| (place % 2) as u8).collect();
    let mut bots = Bots::new(
        id,
        survarium::v026g::maps::RuleMode::Batteries,
        6,
        &Side::of_bytes(&teams),
        &[true; 16],
        &[None; 16],
        Arc::new(tuning.clone()),
        Trace::none(id),
    );
    bots.tactics_ready(base.clone());
    bots
}

/// The live hunt's two Mamayev matches, each on a base made anew with the store's list for the map: every jump match 1 shut
/// starts match 2 one failure from shut (nothing shut, no cost to a search before it) and its first failure in match 2 shuts
/// it, written with its earlier match; a walk, or a link match 1 never shut, needs its two failures in match 2, as it did live.
/// Before NV3 match 2 learned each again (live: 2 of the 17 were failed twice again, the jump `(49.9, 37.4, 165.4) -> (52.1,
/// 36.5, 167.6)` and the walk `(-8.6, 28.4, 80.4) -> (-8.4, 27.9, 80.1)`; with NV3 the jump is shut at its first failure).
#[test]
#[ignore = "needs SRP_MAPDATA_DIR, SRP_GAME_DATA and the bench's grid cache"]
fn dead_links_carry_to_the_next_match_on_mamayev() {
    let Some(dir) = super::real_maps::dir() else {
        panic!("SRP_MAPDATA_DIR is not set");
    };
    let project = "level_06/day_2";
    let t = super::bench::bench_tuning();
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
        pull_hold: None,
        pull_walk: true,
        walker_shapes: true,
    };
    let world = Arc::new(super::grid_cache::world(map, map_file, mapdata::CELL, t.grid_body(), extras));
    let grid = &world.grid;
    // The map's list as the store keeps it, and the base of match 1 made with it.
    let store: super::dead_links::MapList = Default::default();
    let made = || {
        let mut base = tactics::TacticsBase::build(world.clone(), hazards::Marking::of(&t.hazard));
        base.keep_dead_links(store.clone());
        Arc::new(base)
    };
    let base = made();
    let after = t.unstick.dead_links.unwrap_or_default();
    assert_eq!(after.after, 2, "the live rule: two failures shut a link");

    let first: Vec<(FailedLink, [usize; 2])> = MATCH_1_DEAD
        .iter()
        .map(|logged| (grid_link(grid, logged).unwrap_or_else(|| panic!("the grid's link of {logged:?}")), logged.3))
        .collect();
    let second_only: Vec<(FailedLink, [usize; 2])> = MATCH_2_ONLY
        .iter()
        .map(|logged| (grid_link(grid, logged).unwrap_or_else(|| panic!("the grid's link of {logged:?}")), logged.3))
        .collect();

    // Match 1 (18f76552): its 17 links shut by two failures each, as live; the map's list starts empty.
    let mut match_1 = a_match(0x18f7_6552, &base, &t);
    let dead_1: &mut DeadLinks = &mut match_1.features.dead_links;
    assert!(dead_1.shut().is_empty());
    for (i, (link, by)) in first.iter().enumerate() {
        let at = 60_000 + i as u32 * 10_000;
        assert!(dead_1.learn(at, by[0], &[*link], &after).is_empty(), "match 1, first failure: {link:?}");
        assert_eq!(dead_1.learn(at + 5_000, by[1], &[*link], &after).len(), 1, "match 1, second failure: {link:?}");
    }
    let jumps = first.iter().filter(|(link, _)| link.kind == FailedKind::Jump).count();
    assert_eq!(jumps, 11);
    let known = base_list(&base);
    assert_eq!(known.len(), jumps, "every jump match 1 shut is on the map's list, no walk");
    assert!(known.iter().all(|k| k.matches == 1 && k.link.kind == FailedKind::Jump));

    // Match 1 over: its base is dropped, and match 2 (0dd29c5c) gets one made again, with the store's list.
    let gone = Arc::downgrade(&base);
    drop((match_1, base));
    assert!(gone.upgrade().is_none(), "match 1's base is dropped");
    let base = made();
    let mut match_2 = a_match(0x0dd2_9c5c, &base, &t);
    let dead_2: &mut DeadLinks = &mut match_2.features.dead_links;
    assert!(dead_2.shut().is_empty() && dead_2.shut_walks(grid).is_empty() && dead_2.failing_landings().is_empty());
    println!("CARRY {project}: the map's list at match 2's start: {} links", known.len());
    for (i, (link, by)) in first.iter().enumerate() {
        let at = 60_000 + i as u32 * 10_000;
        let dead = dead_2.learn(at, by[0], &[*link], &after);
        if link.kind == FailedKind::Jump {
            assert_eq!(dead.len(), 1, "match 2: its first failure shuts {link:?}");
            assert_eq!(dead[0].by, vec![by[0]]);
            println!("  shut at its first failure in match 2: {}", super::dead_links::ends(link));
        } else {
            assert!(dead.is_empty(), "a walk is not carried: {link:?}");
            assert_eq!(dead_2.learn(at + 5_000, by[1], &[*link], &after).len(), 1, "two failures, as live");
            println!("  a walk, not carried: shut at its second failure: {}", super::dead_links::ends(link));
        }
    }
    let list = dead_2.list();
    assert_eq!(list.matches("(known from 1 earlier matches on this map)").count(), jumps, "{list}");
    for (link, by) in &second_only {
        assert!(dead_2.learn(300_000, by[0], &[*link], &after).is_empty(), "never shut in match 1: one failure is not enough");
        assert_eq!(dead_2.learn(305_000, by[1], &[*link], &after).len(), 1, "two failures, as live");
        println!("  not on the list, shut at its second failure: {}", super::dead_links::ends(link));
    }
    assert_eq!(base_list(&base).iter().filter(|k| k.matches == 2).count(), jumps);
    let second_jumps = second_only.iter().filter(|(link, _)| link.kind == FailedKind::Jump).count();
    assert_eq!(base_list(&base).len(), jumps + second_jumps);
}

/// The map base's dead-link list now.
fn base_list(base: &Arc<tactics::TacticsBase>) -> Vec<super::dead_links::KnownDead> {
    let tactics = tactics::Tactics::of(base.clone(), Sides::Teams);
    let list = tactics.dead_links_known();
    list.lock().unwrap().known().to_vec()
}
