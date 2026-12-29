use super::watches::{CROSSING_AHEAD_M, CROSSING_COS, HELD_BREAK_MS, HELD_FAIL_TICKS, HeldEnd, Hold, held_fail_fast, held_leg_text};
use super::*;
use crate::v026g::bots::side::Side;

/// A ground at 0 (x 0-10) and a step 0.3 m up beside it (x 10-20): walk links up and down across x 10.
fn step_grid() -> mapdata::WalkGrid {
    use crate::v026g::bots::body::tests::floor;
    let mut tris = floor(0.0, 0.0, 10.0, 10.0, 0.0).to_vec();
    tris.extend(floor(10.0, 0.0, 20.0, 10.0, 0.3));
    mapdata::WalkGrid::build(&tris, [0.0, 0.0, 20.0, 10.0], 0.25, mapdata::Body::client())
}

/// [held fail-fast] A body held at the step's foot on its way up: the steps it pushes across are walk links out of the floors
/// under its capsule heading up the step (within 45 degrees), the most aligned first; none heads back down, none comes from a
/// floor out of its reach; a way of no length has none.
#[test]
fn the_steps_a_held_body_crosses_head_its_way() {
    let grid = step_grid();
    let feet = Vec3::new(9.875, 0.0, 5.125);
    let next = Vec3::new(10.375, 0.3, 5.125);
    let steps = crossing_steps(&grid, feet, next);
    assert!(!steps.is_empty(), "the walk links up the step");
    let r = grid.body().radius;
    for &(a, b) in &steps {
        let (p, q) = (grid.position(a), grid.position(b));
        assert!(p.distance_xz(feet) <= r, "from a floor under the capsule: {p:?}");
        assert!(q.x > p.x, "up the step's way: {p:?} -> {q:?}");
        let cos = (q.x - p.x) / p.distance_xz(q);
        assert!(cos >= CROSSING_COS - 1e-4, "within 45 degrees: {p:?} -> {q:?}");
    }
    let first = steps[0];
    let (p, q) = (grid.position(first.0), grid.position(first.1));
    assert!((q.z - p.z).abs() < 1e-3, "the most aligned first: straight across");
    assert!(crossing_steps(&grid, feet, feet).is_empty(), "no way, no step");
    // [held link] None lands under the feet or behind them: the steps the body crossed to get there.
    assert!(steps.iter().all(|&(_, b)| grid.position(b).x > feet.x + CROSSING_AHEAD_M), "{steps:?}");
    let past = Vec3::new(9.95, 0.0, 5.125);
    assert!(crossing_steps(&grid, past, next).iter().all(|&(_, b)| grid.position(b).x > past.x), "a body past a floor's centre");
    // The same body heading back west crosses none of them.
    let back = crossing_steps(&grid, feet, Vec3::new(8.0, 0.0, 5.125));
    assert!(back.iter().all(|&(a, b)| grid.position(b).x < grid.position(a).x));
}

/// [held fail-fast] A world after the body crossed a step shut to it (from its start floor's height to its end floor's) opens the
/// step and tells it made; a way that stayed on the start floor, or went past it elsewhere, opens nothing.
#[test]
fn a_world_past_a_shut_step_opens_it() {
    let grid = step_grid();
    let feet = Vec3::new(9.875, 0.0, 5.125);
    let steps = crossing_steps(&grid, feet, Vec3::new(10.375, 0.3, 5.125));
    let (a, b) = steps[0];
    let mut stuck = super::super::stuck::Stuck::default();
    stuck.held_walk(1_000, feet, &[(a, b)]);
    assert_eq!(stuck.walk_passed(&grid, u32::MAX, Vec3::new(8.0, 0.0, 5.125), Vec3::new(9.5, 0.0, 5.125)), 0, "still below");
    assert_eq!(stuck.walk_passed(&grid, u32::MAX, Vec3::new(8.0, 0.0, 1.0), Vec3::new(12.0, 0.3, 1.0)), 0, "up elsewhere");
    let (p, q) = (grid.position(a), grid.position(b));
    // [held link] From a world before the shut (1,000 ms): the walk up to the hold, not a way past the shut step.
    assert_eq!(stuck.walk_passed(&grid, 900, p - Vec3::new(1.0, 0.0, 0.0), q + Vec3::new(1.0, 0.0, 0.0)), 0, "seen before the shut");
    assert_eq!(stuck.walk_passed(&grid, 1_000, p - Vec3::new(1.0, 0.0, 0.0), q + Vec3::new(1.0, 0.0, 0.0)), 1, "across it");
    assert!(stuck.shut_walks(1_500).is_none(), "its shut lifted");
    assert_eq!(stuck.tell_made_links().len(), 1);
}

fn run(ticks: u32, at: Vec3) -> body::HeldRun {
    body::HeldRun { ticks, feet: (ticks > 0).then_some(at) }
}

/// [held watch] The line names the leg's link: a route jump by its stored press, a single grid link by its kind, a walk over
/// several floors as such.
#[test]
fn the_held_line_names_the_legs_link() {
    use super::super::path::{GapPress, Leap, PressAim, WalkPress, Waypoint};
    use crate::v026g::bots::body::tests::floor;
    let triangles: Vec<mapdata::Triangle> = floor(0.0, 0.0, 4.0, 4.0, 0.0).to_vec();
    let grid = mapdata::WalkGrid::build(&triangles, [0.0, 0.0, 4.0, 4.0], 0.25, mapdata::Body::default());
    let a = grid.locate(Vec3::new(1.0, 0.0, 1.0), 0.5).unwrap();
    let (b, kind) = grid.links(a).next().unwrap();
    let far = grid.locate(Vec3::new(3.0, 0.0, 3.0), 0.5).unwrap();
    let p = |node, jump| Waypoint { at: grid.position(node), node, jump, low: false };
    let slow = Leap::Gap(GapPress { lead: mapdata::PressLead::from_metres(0.3), walk: WalkPress::Slow(2), share: mapdata::Share::UNFLOWN, aim: PressAim::STRAIGHT, way: None });
    assert_eq!(held_leg_text(&grid, &p(a, None), &p(b, Some(slow))), format!("jump {a}->{b} gap Slow(2) lead 0.30"));
    assert_eq!(held_leg_text(&grid, &p(a, None), &p(b, None)), format!("link {a}->{b} {kind:?}"));
    assert_eq!(held_leg_text(&grid, &p(a, None), &p(far, None)), format!("walk leg {a}->{far}"));
}

/// [held watch] A hold of 4+ ticks is noted when it ends: moved on with the same keys, the keys changed, or a break; one of
/// 3 ticks is not; its first tick and its length are the reckoning's.
#[test]
fn a_hold_is_noted_when_it_ends() {
    let at = Vec3::new(-65.9, 19.7, -0.2);
    let corner = |at: Vec3| super::super::path::Waypoint { at, node: 0, jump: None, low: false };
    let leg = Some((corner(Vec3::new(-64.0, 19.7, 1.0)), corner(Vec3::new(-66.0, 19.4, -0.5))));
    let (fw, side) = (key::FORWARD, key::FORWARD | key::LEFT);
    let steer = Some((Vec3::new(-65.5, 19.5, -0.4), "aim_clear_step_cap"));
    let mut held = Held::Free;
    for (k, t) in (1_000..).step_by(50).take(6).enumerate() {
        let done;
        (held, done) = held.next(t, run(k as u32 + 1, at), fw, leg, steer);
        assert!(done.is_none());
    }
    let Held::Holding(hold) = held else { panic!("holding") };
    assert_eq!((hold.since, hold.ticks, hold.keys, hold.leg, hold.steer), (950, 6, fw, leg, steer));
    let (mut held, mut done) = held.next(1_300, run(0, at), fw, leg, steer);
    assert_eq!(held, Held::Free);
    assert_eq!(done.map(|d| (d.end, d.hold.ticks, d.hold.steer)), Some((HeldEnd::MovedOn, 6, steer)));
    // Three ticks: no note.
    for (k, t) in (2_000..).step_by(50).take(3).enumerate() {
        (held, _) = held.next(t, run(k as u32 + 1, at), fw, leg, None);
    }
    (_, done) = held.next(2_150, run(0, at), side, leg, None);
    assert!(done.is_none(), "under the note's ticks");
    // Keys changed.
    held = Held::Free;
    for (k, t) in (3_000..).step_by(50).take(5).enumerate() {
        (held, _) = held.next(t, run(k as u32 + 1, at), fw, leg, None);
    }
    (_, done) = held.next(3_250, run(0, at), side, leg, None);
    assert_eq!(done.map(|d| d.end), Some(HeldEnd::KeysChanged));
    // A break (no decided tick for over HELD_BREAK_MS), then a new hold begins.
    held = Held::Free;
    for (k, t) in (4_000..).step_by(50).take(4).enumerate() {
        (held, _) = held.next(t, run(k as u32 + 1, at), fw, leg, None);
    }
    (held, done) = held.next(4_150 + HELD_BREAK_MS + 50, run(1, at), fw, None, None);
    assert_eq!(done.map(|d| d.end), Some(HeldEnd::Break));
    assert!(matches!(held, Held::Holding(Hold { ticks: 1, leg: None, .. })));
}

/// [held fail-fast] A bot stuck on an earlier Walk leg while `Motor::lining_up` has already turned on for an upcoming
/// jump must still trigger `held_fail_fast`; once actually on the jump's straight line (`on_jump_line`) or holding at a
/// take-off rest (`at_takeoff_rest`), `held_fail_fast` still skips.
#[test]
fn held_fail_fast_fires_during_early_lining_up_but_skips_on_jump_line_or_takeoff_rest() {
    let grid = step_grid();
    let tuning = crate::v026g::bots::tuning::Tuning::default();
    let feet = Vec3::new(9.875, 0.0, 5.125);
    let a = grid.locate(feet, 0.5).unwrap();
    let b = grid.locate(Vec3::new(10.375, 0.3, 5.125), 0.5).unwrap();
    let c = grid.locate(Vec3::new(13.0, 0.3, 5.125), 0.5).unwrap();
    let wp = |node, jump| super::super::path::Waypoint { at: grid.position(node), node, jump, low: false };
    let route = super::super::path::Route::new(vec![
        wp(a, None),
        wp(b, None),
        wp(c, Some(super::super::path::Leap::Ledge)),
    ]);
    let make_bot = || {
        let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
        bot.routing.route = Some((route.clone(), route.end()));
        bot.walking.held = Held::Holding(Hold {
            since: 1_000,
            last: 1_400,
            ticks: HELD_FAIL_TICKS,
            at: feet,
            keys: key::FORWARD,
            leg: Some((wp(a, None), wp(b, None))),
            steer: None,
            failed: None,
        });
        bot
    };

    // Early `lining_up()` on a Walk leg (NOT `on_jump_line`, NOT `at_takeoff_rest`): MUST fire.
    let mut bot = make_bot();
    bot.motor.test_line_up();
    assert!(bot.motor.lining_up() && !bot.motor.on_jump_line() && !bot.motor.at_takeoff_rest());
    held_fail_fast(&mut bot, &grid, 1_400);
    assert!(bot.routing.route.is_none(), "held_fail_fast must drop the route when only lining_up() is set");
    assert!(matches!(bot.walking.held, Held::Holding(Hold { failed: Some(_), .. })));
    assert!(bot.stuck.shut_walks(1_400).is_some(), "crossing walk steps must be shut");

    // On the jump's straight line (`on_jump_line()`): MUST skip.
    let mut bot = make_bot();
    bot.motor.test_line_up();
    bot.motor.test_on_jump_line();
    assert!(bot.motor.on_jump_line());
    held_fail_fast(&mut bot, &grid, 1_400);
    assert!(bot.routing.route.is_some(), "held_fail_fast must skip when on_jump_line()");
    assert!(matches!(bot.walking.held, Held::Holding(Hold { failed: None, .. })));

    // Holding at a take-off rest (`at_takeoff_rest()`): MUST skip.
    let mut bot = make_bot();
    bot.motor.test_line_up();
    bot.motor.test_at_takeoff_rest();
    assert!(bot.motor.at_takeoff_rest());
    held_fail_fast(&mut bot, &grid, 1_400);
    assert!(bot.routing.route.is_some(), "held_fail_fast must skip when at_takeoff_rest()");
    assert!(matches!(bot.walking.held, Held::Holding(Hold { failed: None, .. })));
}
