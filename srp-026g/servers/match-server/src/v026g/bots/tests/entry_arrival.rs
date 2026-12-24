//! [OB2 pit entry] Collect's walk to a zone take's entry on the stand-in: the bot is given the fetch's own intent
//! ([`zone_take::fetch_intent`], of its feet) every tick, the motor walks it and ends it by its own arrival, and the fetch's own begin test
//! ([`zone_take::fetch_begins`]) is asked of the feet after every step. A walk whose end and begin test disagree stands short of
//! the entry for good: the fetch sends the same intent again and the motor has already arrived. The walk as it was before
//! (`Intent::to(entry).within(0.0)`, ended where every walk ends, 0.6 m, with [`zone_take::begins_from`] alone) is run beside
//! it.
//!
//! ```text
//! cargo test -p match-server --release entry_arrival
//! SRP_MAPDATA_DIR=<dir> SRP_GAME_DATA=<server-game-data.db> SRP_BENCH_GRID_CACHE=<dir> SRP_BENCH_GRID_MEMO=use \
//!   cargo test -p match-server --release entry_arrival -- --ignored --nocapture
//! ```

use super::*;

use crate::v026g::bots::plays::zone_take::{self, ENTRY_ARRIVE_M};
use crate::v026g::bots::plays::{Intent, Pace};

/// Collect's `reach_m` (its default): the fetch's reach of a take's entry.
const REACH_M: f32 = 1.5;

/// What one walk to the entry came to.
#[derive(Debug)]
struct Walk {
    /// The clock and feet when the begin test first held.
    begun: Option<(u32, Vec3)>,
    /// The first game tick the begin test held at the feet (asked after every game step, whatever the thinks).
    first_hold: Option<u32>,
    /// The feet every 500 ms (printed by the tests).
    trail: Vec<(u32, Vec3)>,
    /// The longest stretch, ms, the body stood (under 0.3 m/s) within 1 m across of the entry with the begin test refusing.
    stood_short_ms: u32,
}

/// A bot on the stand-in walks to the entry floor `entry` from `start` with `intent` (of the entry's position) for at most
/// `until` ms, `begins` asked of its feet after every game step; ended at the first begin.
fn walk(
    world: &Arc<World>,
    start: Vec3,
    entry: NodeId,
    intent: impl Fn(&mapdata::WalkGrid, Vec3, Vec3) -> Intent,
    begins: impl Fn(&mapdata::WalkGrid, Vec3, NodeId) -> bool,
    until: u32,
) -> Walk {
    walk_thinking(world, start, entry, intent, begins, until, None)
}

/// [`walk`] on a play's thinks: with `think_ms`, the intent is made and the begin test asked only every `think_ms` (a match's
/// plays think every 200-400 ms; the drive walks the last intent between), and the walk ends at the first think the test
/// holds. [`Walk::first_hold`] is still the first game tick it would have held.
fn walk_thinking(
    world: &Arc<World>,
    start: Vec3,
    entry: NodeId,
    intent: impl Fn(&mapdata::WalkGrid, Vec3, Vec3) -> Intent,
    begins: impl Fn(&mapdata::WalkGrid, Vec3, NodeId) -> bool,
    until: u32,
    think_ms: Option<u32>,
) -> Walk {
    let teams = [0u8, 1];
    let mut bots = Bots::new(0x0B2E, survarium::v026g::maps::RuleMode::TeamDeathmatch, 0, &Side::of_bytes(&teams), &[true, false], &[None, None], Arc::new(Tuning::default()), Trace::none(0));
    bots.map_ready(world.clone());
    let mut game = Game::new(world.clone(), &teams, 3, None, None);
    game.use_ray_m = bots.match_wide_tuning().sense.use_ray_m;
    game.bodies[0].node = world.grid.locate(start, 1.0);
    game.bodies[0].feet = start;
    game.bodies[1].alive = false;
    bots.entered(0, true, 0);
    let at = world.grid.position(entry);
    let (mut clock, mut next_world) = (0, 1_000);
    let (mut last, mut standing, mut stood_short_ms) = (start, 0u32, 0u32);
    let mut trail = Vec::new();
    let mut first_hold = None;
    let (mut next_think, mut thought) = (0, None);
    while clock < until {
        clock += 25;
        while game.tick + TICK_MS <= clock {
            game.step();
            let feet = game.bodies[0].feet;
            if begins(&world.grid, feet, entry) {
                first_hold = first_hold.or(Some(game.tick));
                if think_ms.is_none() {
                    return Walk { begun: Some((game.tick, feet)), first_hold, trail, stood_short_ms };
                }
            }
            if game.tick.is_multiple_of(500) {
                trail.push((game.tick, feet));
            }
            let speed = feet.distance_xz(last) / (TICK_MS as f32 / 1000.0);
            last = feet;
            standing = if speed < 0.3 && feet.distance_xz(at) <= 1.0 { standing + TICK_MS } else { 0 };
            stood_short_ms = stood_short_ms.max(standing);
        }
        if clock >= next_world {
            next_world += 1_000;
            if let Some((_, fixes, health, facts)) = game.world_at(clock / TICK_MS * TICK_MS - 300) {
                for (place, (fix, health)) in fixes.into_iter().zip(health).enumerate() {
                    bots.fixed(place, fix, Some(health));
                }
                bots.facts(facts);
            }
        }
        let clock_now = Clock { clock, time_left_s: 600.0, total_s: 900.0, match_runs: true };
        let view = bots.tracker.view(&clock_now, &bots.match_wide_tuning().kin, Some(world));
        bots.features.searching.new_poll(
            bots.match_wide_tuning().think.search_floors_per_poll as usize,
            &crate::v026g::bots::search::living(&bots.bots, &bots.sides, &view),
        );
        bots.go_on_searching();
        let feet = game.bodies[0].feet;
        let now = match think_ms {
            None => intent(&world.grid, at, feet),
            Some(every) if clock >= next_think => {
                next_think = clock + every;
                if begins(&world.grid, feet, entry) {
                    return Walk { begun: Some((clock, feet)), first_hold, trail, stood_short_ms };
                }
                *thought.insert(intent(&world.grid, at, feet))
            }
            Some(_) => thought.unwrap_or_else(|| intent(&world.grid, at, feet)),
        };
        if let Some(bot) = bots.bots[0].as_mut() {
            bot.playing.intent = now;
        }
        let mut made = Vec::new();
        bots.ticks(0, PlayNow::On, &view, &mut made);
        for made in made {
            let r = made.input.rotation;
            let turn = (half_value(u16::from_le_bytes([r[0], r[1]])), half_value(u16::from_le_bytes([r[2], r[3]])));
            let gun = Arms::fallback().primary.0;
            game.inputs[made.place].push_back((made.time, made.input.actions, turn, None, gun));
        }
    }
    Walk { begun: None, first_hold, trail, stood_short_ms }
}

/// The fetch's walk as it was before this fix: to the exact spot, ended where every walk ends.
fn old_intent(_grid: &mapdata::WalkGrid, at: Vec3, _feet: Vec3) -> Intent {
    Intent::to(at, Pace::Run).within(0.0)
}

/// The fetch's walk now.
fn new_intent(grid: &mapdata::WalkGrid, at: Vec3, feet: Vec3) -> Intent {
    zone_take::fetch_intent(grid, feet, at, Pace::Run, REACH_M)
}

/// A 0.58 m riser (the field's walk grid: over [`mapdata::Body::walked_step`], 0.56 m, under its step, 0.6 m: a Walk link only a
/// sprint or a jump climbs, `WalkGait::SprintOrJump`) with the take's entry on its top at the rim, walked to from 4 m off on the
/// field below: begun on the top. (The walk as it was got there too: the motor walks on to an end more than 0.5 m over the
/// feet, `motor::ARRIVE_BELOW_M`; printed.)
#[test]
fn a_walk_to_an_entry_up_a_riser_ends_on_the_entry_and_begins() {
    let solids = crate::v026g::bots::body::tests::floor(30.0, 10.0, 34.0, 14.0, 0.58);
    let world = crate::v026g::bots::tactics::tests::field_with_solids(&solids, |_| {});
    let grid = &world.grid;
    let entry = grid.locate(Vec3::new(30.125, 0.58, 12.125), 0.2).expect("the entry on the riser's top");
    let under = grid.locate(Vec3::new(29.875, 0.0, 12.125), 0.2).expect("the floor under the rim");
    assert!((grid.position(entry).y - 0.58).abs() < 0.05, "{:?}", grid.position(entry));
    assert_eq!(grid.link_gait(under, entry), Some(mapdata::grid::WalkGait::SprintOrJump), "a riser");
    assert!(zone_take::fetch_begins(grid, grid.position(under), &[entry], REACH_M).is_err(), "the floor under the rim does not begin");
    let start = Vec3::new(26.0, 0.0, 12.125);
    let before = walk(&world, start, entry, old_intent, |g, f, e| matches!(zone_take::fetch_begins(g, f, &[e], REACH_M), Ok(zone_take::Begun::OnEntry | zone_take::Begun::Line)), 8_000);
    eprintln!("before: {before:?}");
    let now = walk(&world, start, entry, new_intent, |g, f, e| zone_take::fetch_begins(g, f, &[e], REACH_M).is_ok(), 8_000);
    eprintln!("now: {now:?}");
    let (_, feet) = now.begun.expect("begun");
    assert!(feet.distance_xz(grid.position(entry)) <= 1.2 && feet.y > 0.4, "begun on the riser's top: {now:?}");
    assert!(now.stood_short_ms < 1_000, "{now:?}");
}

/// An entry on a lip (`WalkGrid::is_lip` / `near_lip`): a slab 1.2 m up on the field (a drop of 1 m and more off its rims; a
/// ramp up its west side),
/// the entry on its east rim and at its north-east corner, walked to on the slab (the corner from a diagonal start). A plain
/// walk's goal there is moved inward (`path::off_lip`, up to 1.5 m): the walk ends near that point, the fetch counts it near
/// the entry ([`zone_take::fetch_near`]) and walks on to the entry itself (the drive keeps an exact spot on its lip). Begun on
/// the slab, never standing short, never off it.
#[test]
fn a_walk_to_an_entry_on_a_lip_ends_on_the_entry_and_begins() {
    // The slab, and a ramp up its west side (x 26-30, 17 degrees) that joins it to the field: a slab no walk reaches is an
    // island the drive walks the body off.
    let mut solids = crate::v026g::bots::body::tests::floor(30.0, 10.0, 34.0, 14.0, 1.2).to_vec();
    let (a, b, c, d) = (Vec3::new(26.0, 0.0, 10.0), Vec3::new(30.0, 1.2, 10.0), Vec3::new(30.0, 1.2, 14.0), Vec3::new(26.0, 0.0, 14.0));
    let walker = solids[0].walker;
    solids.push(mapdata::Triangle { v: [a, b, c], walker });
    solids.push(mapdata::Triangle { v: [a, c, d], walker });
    let world = crate::v026g::bots::tactics::tests::field_with_solids(&solids, |_| {});
    let grid = &world.grid;
    // The rim floors: the slab's floors farthest east on z 12.1, and farthest north-east.
    let top: Vec<NodeId> = grid.floors_in([30.0, 10.0, 34.0, 14.0]).filter(|&n| grid.position(n).y > 1.0).collect();
    let rim = *top.iter().filter(|&&n| (grid.position(n).z - 12.125).abs() < 0.13).max_by(|&&a, &&b| grid.position(a).x.total_cmp(&grid.position(b).x)).unwrap();
    let corner = *top.iter().max_by(|&&a, &&b| (grid.position(a).x + grid.position(a).z).total_cmp(&(grid.position(b).x + grid.position(b).z))).unwrap();
    for (entry, start) in [(rim, Vec3::new(30.625, 1.2, 12.125)), (corner, Vec3::new(31.125, 1.2, 11.125))] {
        let at = grid.position(entry);
        let moved = crate::v026g::bots::path::off_lip(grid, at);
        eprintln!("entry {at:?}: lip {} near lip {}, a plain walk's goal moved to {moved:?}", grid.is_lip(entry), grid.near_lip(entry));
        assert!(moved.is_some(), "an entry the drive would move off its lip");
        let before = walk(&world, start, entry, old_intent, |g, f, e| matches!(zone_take::fetch_begins(g, f, &[e], REACH_M), Ok(zone_take::Begun::OnEntry | zone_take::Begun::Line)), 8_000);
        eprintln!("  before {before:?}");
        let now = walk(&world, start, entry, new_intent, |g, f, e| zone_take::fetch_begins(g, f, &[e], REACH_M).is_ok(), 8_000);
        eprintln!("  now {now:?}");
        let (_, feet) = now.begun.unwrap_or_else(|| panic!("begun at {at:?}: trail {:?}", now.trail));
        assert!(feet.y > 1.0, "on the slab: {now:?}");
        assert!(now.stood_short_ms < 1_000, "{now:?}");
    }
}

/// [S1] The riser entry (as `a_walk_to_an_entry_up_a_riser_ends_on_the_entry_and_begins`: the floor under the rim does not
/// begin, so the begin waits for the exact walk's end) on a play's thinks every 300 ms: the take begins within two thinks of
/// the first tick the begin test held. The exact walk at a run all the way, printed beside it: its stop slid past the entry.
#[test]
fn on_the_thinks_the_take_begins_within_two_thinks_of_the_walk_s_end() {
    let solids = crate::v026g::bots::body::tests::floor(30.0, 10.0, 34.0, 14.0, 0.58);
    let world = crate::v026g::bots::tactics::tests::field_with_solids(&solids, |_| {});
    let grid = &world.grid;
    let entry = grid.locate(Vec3::new(30.125, 0.58, 12.125), 0.2).expect("the entry on the riser's top");
    let start = Vec3::new(26.0, 0.0, 12.125);
    let begins = |g: &mapdata::WalkGrid, f: Vec3, e: NodeId| zone_take::fetch_begins(g, f, &[e], REACH_M).is_ok();
    let run_all_the_way = |g: &mapdata::WalkGrid, at: Vec3, feet: Vec3| {
        let walk = Intent::to(at, Pace::Run).within(0.0);
        if zone_take::fetch_near(g, feet, at, REACH_M) { Intent { exact_arrive_m: Some(ENTRY_ARRIVE_M), ..walk } } else { walk }
    };
    let ran = walk_thinking(&world, start, entry, run_all_the_way, begins, 10_000, Some(300));
    eprintln!("run all the way: begun {:?}, first held {:?}, trail {:?}", ran.begun, ran.first_hold, ran.trail);
    let now = walk_thinking(&world, start, entry, new_intent, begins, 10_000, Some(300));
    eprintln!("now: begun {:?}, first held {:?}, trail {:?}", now.begun, now.first_hold, now.trail);
    let (begun, _) = now.begun.expect("begun");
    let held = now.first_hold.expect("held");
    assert!(begun <= held + 600, "begun at {begun} ms, the test first held at {held} ms");
}

/// The intent the fetch sends is the exact spot walked on to [`ENTRY_ARRIVE_M`], and its begin test holds wherever the motor
/// ends that walk (within it across, the entry no more than 0.5 m over the feet and 0.6 m under them).
#[test]
fn the_fetch_begins_wherever_its_walk_ends() {
    let solids = crate::v026g::bots::body::tests::floor(30.0, 10.0, 34.0, 14.0, 0.58);
    let world = crate::v026g::bots::tactics::tests::field_with_solids(&solids, |_| {});
    let grid = &world.grid;
    let entry = grid.locate(Vec3::new(30.125, 0.58, 12.125), 0.2).unwrap();
    let at = grid.position(entry);
    // Beside the entry: walked on to it; farther off: ended where every walk ends (within 0.6 m, so beside it).
    let beside = zone_take::fetch_intent(grid, Vec3::new(at.x - 1.0, 0.0, at.z), at, Pace::Run, REACH_M);
    assert_eq!(beside.exact_arrive_m, Some(ENTRY_ARRIVE_M));
    assert!(matches!(beside.go, crate::v026g::bots::plays::Go::To { at: to, within_m } if to == at && within_m == 0.0));
    let far = zone_take::fetch_intent(grid, Vec3::new(at.x - 4.0, 0.0, at.z), at, Pace::Run, REACH_M);
    assert_eq!(far.exact_arrive_m, None);
    assert!(matches!(far.go, crate::v026g::bots::plays::Go::To { at: to, within_m } if to == at && within_m == 0.0));
    for (dx, dy) in [(0.0, 0.0), (0.09, 0.0), (-0.09, -0.45), (0.05, 0.55)] {
        assert!(zone_take::fetch_begins(grid, Vec3::new(at.x + dx, at.y + dy, at.z), &[entry], REACH_M).is_ok(), "({dx}, {dy})");
    }
    // Under the rim, 0.375 m across and 0.58 m down: the motor walks on (not within 0.1 m), and the test refuses.
    assert!(zone_take::fetch_begins(grid, grid.position(grid.locate(Vec3::new(29.75, 0.0, 12.125), 0.2).unwrap()), &[entry], REACH_M).is_err());
}

/// School's pit stair (`level_02_day_2`, the bench's grid): the stair's top floor at (0.45, 16.3, 140.7), the entry of the pit
/// battery's way under #3250's way rule, walked to from the corridor beside it (1.6, 16.7, 140.0), over the rail, and from 4 m
/// along the corridor. Now: begun on the stair; before: printed.
#[test]
#[ignore = "needs SRP_MAPDATA_DIR, SRP_GAME_DATA and the bench's grid cache"]
fn school_pit_stair_entry_is_walked_onto_and_begun() {
    let Some(dir) = super::real_maps::dir() else {
        eprintln!("skipping: SRP_MAPDATA_DIR is not set");
        return;
    };
    let t = Tuning::default();
    let bytes = std::fs::read(dir.join(mapdata::format::file_name("level_02/day_2"))).unwrap();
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
    let entry = grid.locate(Vec3::new(0.45, 16.32, 140.72), 0.3).expect("the stair's top floor");
    eprintln!("entry {:?}", grid.position(entry));
    for start in [Vec3::new(1.6, 16.7, 140.0), Vec3::new(1.8, 16.7, 136.0)] {
        let Some(node) = grid.locate(start, 0.5) else {
            eprintln!("start {start:?}: no floor");
            continue;
        };
        let start = grid.position(node);
        // The corridor beside the stair is across the rail: its line to the entry is not walked, it does not begin.
        assert!(zone_take::fetch_begins(grid, start, &[entry], REACH_M).is_err(), "{start:?}: across the rail");
        let before = walk(&world, start, entry, old_intent, |g, f, e| matches!(zone_take::fetch_begins(g, f, &[e], REACH_M), Ok(zone_take::Begun::OnEntry | zone_take::Begun::Line)), 15_000);
        let now = walk(&world, start, entry, new_intent, |g, f, e| zone_take::fetch_begins(g, f, &[e], REACH_M).is_ok(), 15_000);
        eprintln!("start {start:?}:\n  before {before:?}\n  now {now:?}");
        let (_, feet) = now.begun.unwrap_or_else(|| panic!("begun from {start:?}: {now:?}"));
        assert!(zone_take::fetch_begins(grid, feet, &[entry], REACH_M).is_ok() || feet.distance_xz(grid.position(entry)) <= ENTRY_ARRIVE_M, "{now:?}");
        assert!(now.stood_short_ms < 2_000, "{now:?}");
        assert!(feet.x < 1.4, "begun on the stair's side of the rail (x 0.45-0.95), not on the corridor (x 1.70-1.95): {now:?}");
    }
}
