use mapdata::grid::{SPRINT_JUMP_LOW_M, STANDING_JUMP_M};
use super::super::body::{Estimate, LinkLearned, PressOutcome, WalkIn, is_up};
use super::super::encode::Decision;
use super::super::kin::{wrap, yaw_of};
use super::super::path::{AfterLanding, GapPress, Leap, PressAim, Route, RouteHeight, SprintPress, WalkPress};
use super::super::pools::LimbMax;
use super::super::press_plan::CastGait;
use super::counters::slow_rests;
use super::forecast::{CastLink, CastState, CastWatch, IMPOSSIBLE_RISE_M, Sizing, WatchPhase};
use super::jump_ahead::{
    Ahead, Approach, FlownWindow, LEDGE_STAND_LEAD_M, LINE_UP_FROM_M, LINE_UP_GO, RUN_UP_M, SPRINT_PASS_ZONE,
    SPRINT_RUN_UP_M, STRAIGHT_JUMP_M, aimed_line, let_go_travel_m, rest_in_window,
};
use super::keys::{KEY_BAND_RAD, KEY_HOLD_OPEN_TICKS, KEY_HOLD_TICKS, KeyHold};
use super::landing::{LandingFrom, LandingWatch, StayLanding};
use super::press::{
    DueHeld, FlownOff, JUMP_AGAIN_S, NO_PRESS_TRIES, PRESS_WAIT_S, SPRINT_PRESS_SPEED_MS, SprintGate, WalkUp,
    flown_press_off, lead_off, press_aligned, walk_jump_lands,
};
use super::steer::{Aim, LaneAim, MIN_AHEAD_M, STEP_AIM_PAST_M};
use super::walk::unit;
use crate::v026g::drive::key;
use super::*;
use crate::v026g::bots::kin::Kinematics;

/// [walk lane] The walk steers a lane link's side line ([`Route::lane_aim`]): from the foot's centre and on the line, at
/// the line past the feet by the walk check's aim (0.5 m), not at the look-ahead's point on the deck; off the lane walk,
/// at the look-ahead's. The keys walk forward, no jump.
#[test]
fn the_walk_steers_the_lane_links_side_line() {
    let (grid, route) = crate::v026g::bots::path::lane_step_route(true);
    let (foot, top, lane) = route.lane_walks()[0];
    let (start, end) = lane.line(grid.position(foot), grid.position(top));
    let aim_of = |feet: Vec3| {
        let mut route = route.clone();
        let (s, _) = route.progress(feet);
        let mut rng = Rng::new(5);
        let motor = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
        match motor.aim_point(&route, s, feet, motor.feel.look_ahead_m, &|_| true) {
            Aim::Clear(p) => p,
            other => panic!("{other:?}"),
        }
    };
    // On the side step (halfway onto the line), at the line's start, and along it.
    let step = Vec3::new(grid.position(foot).x, 0.0, (grid.position(foot).z + start.z) / 2.0);
    for feet in [step, start, Vec3::new(start.x + 0.1, start.y, start.z)] {
        let aim = aim_of(feet);
        assert!((aim.z - start.z).abs() < 1e-4, "{feet:?}: {aim:?} off the line z {}", start.z);
        let past = feet.x.max(start.x) + mapdata::grid::controlled::AIM_PAST_M;
        assert!((aim.x - past.min(end.x + mapdata::grid::controlled::AIM_PAST_M)).abs() < 1e-3, "{feet:?}: {aim:?}");
    }
    // Back on the ground before the foot, the look-ahead's point.
    let before = Vec3::new(grid.position(foot).x - 3.0, 0.0, grid.position(foot).z);
    assert!((aim_of(before).z - grid.position(foot).z).abs() < 1e-3, "{:?}", aim_of(before));
    // The keys from the foot: forward, no jump.
    let mut walked = route.clone();
    let mut rng = Rng::new(5);
    let mut motor = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
    let pose = Pose { feet: start, yaw: yaw_of([1.0, 0.0]), pitch: 0.0, speed: 3.0, ..Default::default() };
    let (decision, how) = motor.walk(&mut walked, &pose, 5.0, |_| true);
    assert_eq!(how, Walked::OnTheWay);
    assert_eq!(decision.keys & key::JUMP, 0);
    assert_ne!(decision.keys & key::FORWARD, 0, "{:#x}", decision.keys);
}

/// [A387] Up a route jump judged on the top's floors: a world's feet anywhere on the top within a sprint's reach of the landing
/// since the press are up, though [`is_up`]'s projection (past half the link, within 1.5 m of the landing) said no; feet on
/// the ground under it, or on another top at the same height not joined to it, are not.
#[test]
fn up_is_judged_on_the_tops_floors() {
    use crate::v026g::bots::body::tests::{floor, wall_x};
    use mapdata::{Triangle, WalkGrid};
    let mut triangles: Vec<Triangle> = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
    // A top 1.1 m up over x 10-14, z 0-10 (wide along the face), and another at the same height over x 16-20, apart.
    for (x0, x1) in [(10.0, 14.0), (16.0, 20.0)] {
        triangles.extend(floor(x0, 0.0, x1, 10.0, 1.1));
        for x in [x0, x1] {
            triangles.extend(wall_x(x, 0.0, 10.0).map(|mut t| {
                t.v.iter_mut().for_each(|v| v.y = v.y.min(1.1));
                t
            }));
        }
    }
    let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, mapdata::Body::default());
    let (take_off, landing) = (Vec3::new(9.6, 0.0, 5.0), Vec3::new(10.6, 1.1, 5.0));
    // On the top, 3 m along the face from the landing: the projection said no, the top's floors say up.
    let along = Vec3::new(10.6, 1.1, 8.0);
    assert!(!is_up(along, take_off, landing));
    assert!(on_top(&grid, along, take_off, landing, 1.0));
    // Not yet that far: a sprint for 0.3 s goes 1.49 m (the judge's least reach is 1.5 m).
    assert!(!on_top(&grid, along, take_off, landing, 0.3));
    // On the ground under the face, and on the other top: not up.
    assert!(!on_top(&grid, Vec3::new(9.6, 0.0, 6.0), take_off, landing, 1.0));
    assert!(!on_top(&grid, Vec3::new(16.6, 1.1, 5.0), take_off, landing, 2.0));
}

/// [A387] The tries at a link are kept for the match: a link pressed again long after counts on, and a world that shows the
/// body up starts them again.
#[test]
fn a_links_tries_are_kept_for_the_match() {
    let mut tries = LinkTries::default();
    let (a, b) = (Vec3::new(1.0, 0.0, 1.0), Vec3::new(2.0, 1.0, 1.0));
    assert_eq!(tries.of(a, b), 0);
    tries.set(a, b, 2);
    assert_eq!(tries.of(a + Vec3::new(0.1, 0.0, 0.0), b), 2, "the same link within 0.3 m");
    assert_eq!(tries.of(a, b + Vec3::new(0.0, 0.0, 0.5)), 0, "another link");
    let mut rng = Rng::new(1);
    let mut motor = Motor::new(Feel::default(), &mut rng);
    motor.route_jump.link_tries = tries;
    motor.link_up_seen(a, b);
    assert_eq!(motor.route_jump.link_tries.of(a, b), 0);
}

/// The label the planner gives a jump link up to height `y` from a take-off at 0: a sprint jump over the exe body's top.
fn ledge_to(y: f32) -> Leap {
    if y > mapdata::Body::default().max_jump { Leap::SprintLedge } else { Leap::Ledge }
}

fn walk_ledges() -> Feel {
    Feel::default()
}

fn feel_off() -> Feel {
    crate::v026g::bots::tuning::Tuning::all_off().feel
}

#[test]
fn the_eight_ways_match_the_movement_model() {
    let kin = Kinematics::default();
    for k in -8..8 {
        let relative = k as f32 * 0.4;
        let keys = keys_toward(relative);
        let [x, z] = kin.target_velocity(keys, 0.0, 1.0);
        // The way the keys go is within 22.5 degrees of the asked one.
        let went = yaw_of([x, z]);
        assert!(
            wrap(went - relative).abs() <= std::f32::consts::FRAC_PI_8 + 1e-3,
            "{relative} -> {keys:#x}"
        );
    }
}
use crate::v026g::bots::path::Waypoint;

fn route(points: &[(f32, f32)]) -> Route {
    Route::new(
        points
            .iter()
            .map(|&(x, z)| Waypoint {
                at: Vec3::new(x, 0.0, z),
                node: 0,
                jump: None,
                low: false,
            })
            .collect(),
    )
}

/// A route along x with waypoint 1 (at x = 5) up a ledge, and the leg
/// to waypoint 2 low (from x = 5 to 10).
fn ledge_then_low() -> Route {
    let p = |x: f32, jump: bool, low| Waypoint {
        at: Vec3::new(x, 0.0, 0.0),
        node: 0,
        jump: jump.then_some(Leap::Ledge),
        low,
    };
    Route::new(vec![
        p(0.0, false, false),
        p(5.0, true, false),
        p(10.0, false, true),
        p(20.0, false, false),
    ])
}

/// The keys of `ticks` ticks for a way to go `relative` to the facing,
/// as the walk asks for them: the sets (as key bits).
fn keys_for(motor: &mut Motor, relative: f32, ticks: usize) -> Vec<u32> {
    (0..ticks)
        .map(|_| {
            motor.next_tick();
            motor.pick_keys(relative, Floor::Edge)
        })
        .collect()
}

/// The walk keys point where the way goes: the nearest of the eight
/// sets (the way is within 22.5 degrees of it), held and not changed
/// for a steady way, so a set changes far less than the humans' 2.4 a
/// second.
#[test]
fn steady_ways_are_followed_by_the_nearest_set() {
    let kin = Kinematics::default();
    for degrees in [0.0_f32, 3.0, 10.0, 17.0, 22.0, 34.0, 50.0, 80.0, -25.0] {
        let relative = degrees.to_radians();
        let mut rng = Rng::new(3);
        let mut motor = Motor::new(Feel::default(), &mut rng);
        let sets = keys_for(&mut motor, relative, 320);
        assert!(sets.windows(2).all(|w| w[0] == w[1]), "{degrees} deg: {sets:?}");
        let [x, z] = kin.target_velocity(sets[0], 0.0, 1.0);
        assert!(
            wrap(yaw_of([x, z]) - relative).abs() <= 24.0_f32.to_radians(),
            "{degrees} deg: the keys went {} deg",
            yaw_of([x, z]).to_degrees()
        );
    }
    // Straight ahead is forward alone, with no change at all.
    let mut rng = Rng::new(3);
    let mut motor = Motor::new(Feel::default(), &mut rng);
    assert!(keys_for(&mut motor, 0.0, 100).iter().all(|&k| k == key::FORWARD));
}

/// A way wobbling over the boundary between two sets does not make the
/// keys chatter: a set is held two ticks or more (a human holds 100 ms
/// or more in 92 % of his holds), and the set changes at most as often
/// as the humans' 2.4 a second while the way is steady.
#[test]
fn a_way_at_a_boundary_does_not_chatter() {
    let mut rng = Rng::new(3);
    let mut motor = Motor::new(Feel::default(), &mut rng);
    let boundary = std::f32::consts::FRAC_PI_8;
    let sets: Vec<u32> = (0..400)
        .map(|k| {
            motor.next_tick();
            // 2 degrees either side of the boundary, every tick.
            let wobble = if k % 2 == 0 { 0.035 } else { -0.035 };
            motor.pick_keys(boundary + wobble, Floor::Edge)
        })
        .collect();
    let mut holds = Vec::new();
    let mut run = 1;
    for w in sets.windows(2) {
        if w[0] == w[1] {
            run += 1;
        } else {
            holds.push(run);
            run = 1;
        }
    }
    assert!(
        holds.iter().skip(1).all(|&hold| hold >= KEY_HOLD_TICKS),
        "holds {holds:?}"
    );
}

/// [keys] On an open floor a way that hovers at a boundary keeps one set (the band past its sector's edge), and a way past the
/// band changes it after the open hold.
#[test]
fn on_an_open_floor_a_boundary_keeps_its_set() {
    let mut rng = Rng::new(3);
    let mut motor = Motor::new(Feel::default(), &mut rng);
    let boundary = std::f32::consts::FRAC_PI_8;
    let sets: Vec<u32> = (0..400)
        .map(|k| {
            motor.next_tick();
            let wobble = if k % 2 == 0 { 0.035 } else { -0.035 };
            motor.pick_keys(boundary + wobble, Floor::Open)
        })
        .collect();
    assert!(sets.windows(2).all(|w| w[0] == w[1]), "one set held");
    // Past the band: the nearest set, once the open hold is over.
    let past = boundary + KEY_BAND_RAD + 0.05;
    let mut motor = Motor::new(Feel::default(), &mut rng);
    motor.next_tick();
    assert_eq!(motor.pick_keys(0.0, Floor::Open), key::FORWARD);
    let next: Vec<u32> = (0..KEY_HOLD_OPEN_TICKS)
        .map(|_| {
            motor.next_tick();
            motor.pick_keys(past, Floor::Open)
        })
        .collect();
    assert_eq!(next[..KEY_HOLD_OPEN_TICKS as usize - 1], vec![key::FORWARD; KEY_HOLD_OPEN_TICKS as usize - 1][..]);
    assert_eq!(next[KEY_HOLD_OPEN_TICKS as usize - 1], key::FORWARD | key::LEFT);
}

/// A way that swings round (the facing turned a long way) changes the
/// set at once, not after the two ticks' hold.
#[test]
fn a_swing_changes_the_set_at_once() {
    let mut rng = Rng::new(3);
    let mut motor = Motor::new(Feel::default(), &mut rng);
    assert_eq!(keys_for(&mut motor, 0.0, 3), [key::FORWARD; 3]);
    let after = keys_for(&mut motor, 1.57, 1)[0];
    assert_eq!(after, key::LEFT, "a quarter turn to the left at once");
    let after = keys_for(&mut motor, -1.57, 1)[0];
    assert_eq!(after, key::RIGHT);
}

fn facing_x(feet: Vec3) -> Pose {
    Pose {
        feet,
        yaw: yaw_of([1.0, 0.0]),
        pitch: 0.0,
        speed: 0.0,
        ..Default::default()
    }
}

/// A ledge 0.9 m high whose face is `face` m along the jump's way from
/// `take_off`, as the client has one: a body walks into its face and
/// stops, and gets up only by a jump pressed within `reach` m of the
/// face whose move crosses it along the jump's way (within 0.4 rad:
/// the client's jump goes the way the body faces and its keys push) in
/// [`body::JUMP_AIR_MS`](crate::v026g::bots::body::JUMP_AIR_MS); none
/// if not `gets_up`.
struct Ledge {
    take_off: Vec3,
    way: [f32; 2],
    face: f32,
    reach: f32,
    gets_up: bool,
    /// The client lifts a body that runs into the face at a sprint (not from a stand) and is held there with the
    /// sprint and forward keys for 0.3 s: up with no jump.
    lifts: bool,
}

/// What a body walked by the motor at a [`Ledge`] did.
struct Climb {
    /// The pose at each press of the jump key, and the tick.
    presses: Vec<(usize, Pose)>,
    /// [owner-5] Each press's sprint gate for the log (`RoutePress::sprint_gate`).
    gates: Vec<Option<SprintGate>>,
    decisions: Vec<Decision>,
    poses: Vec<Pose>,
    walked: Walked,
    up: bool,
    /// The tick it got up.
    up_at: Option<usize>,
}

/// Walks a body that does what the keys and turns say (the movement
/// model) by the motor along `route`, up to `ledge`; aiming at the way
/// it faces at the start if `aiming`. Until it arrives, gives up or
/// `ticks` pass.
fn climb_ledge(
    route: &mut Route,
    ledge: &Ledge,
    start: Vec3,
    yaw: f32,
    ticks: usize,
    aiming: bool,
) -> Climb {
    climb_ledge_hurt(route, ledge, start, yaw, ticks, aiming, 0)
}

/// [`climb_ledge`], hurt so it does not jump for the first `hurt_ticks`.
fn climb_ledge_hurt(
    route: &mut Route,
    ledge: &Ledge,
    start: Vec3,
    yaw: f32,
    ticks: usize,
    aiming: bool,
    hurt_ticks: usize,
) -> Climb {
    climb_ledge_feel(route, ledge, start, yaw, ticks, aiming, hurt_ticks, walk_ledges())
}

/// [`climb_ledge_hurt`] with the motor's `feel`.
#[allow(clippy::too_many_arguments, reason = "a test's case, written out at each call")]
fn climb_ledge_feel(
    route: &mut Route,
    ledge: &Ledge,
    start: Vec3,
    yaw: f32,
    ticks: usize,
    aiming: bool,
    hurt_ticks: usize,
    feel: Feel,
) -> Climb {
    climb_ledge_urgent(route, ledge, start, yaw, ticks, aiming, hurt_ticks, feel, false)
}

/// [`climb_ledge_feel`] with the pose's `urgent` flag (a fight or a rush).
#[allow(clippy::too_many_arguments, reason = "a test's case, written out at each call")]
fn climb_ledge_urgent(
    route: &mut Route,
    ledge: &Ledge,
    start: Vec3,
    yaw: f32,
    ticks: usize,
    aiming: bool,
    hurt_ticks: usize,
    feel: Feel,
    urgent: bool,
) -> Climb {
    let kin = Kinematics::default();
    let mut rng = Rng::new(17);
    let mut motor = Motor::new(feel, &mut rng);
    let mut pose = Pose {
        feet: start,
        yaw,
        pitch: 0.0,
        speed: 0.0,
        ..Default::default()
    };
    let mut blend = crate::v026g::bots::kin::Blend::default();
    let air_ticks = (crate::v026g::bots::body::JUMP_AIR_MS as f32 / 1000.0 / TICK_S) as usize;
    let landing_y = ledge.take_off.y + 0.9;
    let along = |at: Vec3| {
        (at.x - ledge.take_off.x) * ledge.way[0] + (at.z - ledge.take_off.z) * ledge.way[1]
    };
    let mut climb = Climb {
        presses: Vec::new(),
        gates: Vec::new(),
        decisions: Vec::new(),
        poses: Vec::new(),
        walked: Walked::OnTheWay,
        up: false,
        up_at: None,
    };
    let mut air: Option<usize> = None;
    // The ticks held against the face with the sprint and forward keys, and whether the body came to it at a sprint.
    let (mut held, mut came_fast) = (0usize, false);
    for tick in 0..ticks {
        pose.no_jump = tick < hurt_ticks;
        pose.urgent = urgent;
        pose.gait = Gait::Run;
        let (decision, walked) = if aiming {
            motor.walk_aiming(route, &pose, 5.0, |_| true, (yaw, 0.0))
        } else {
            motor.walk(route, &pose, 5.0, |_| true)
        };
        assert!(!matches!(walked, Walked::Off(_)), "{tick}: {pose:?}");
        assert_eq!(motor.jumped().is_some(), decision.keys & key::JUMP != 0);
        climb.decisions.push(decision);
        climb.poses.push(pose);
        climb.walked = walked;
        if walked != Walked::OnTheWay {
            break;
        }
        if decision.keys & key::JUMP != 0 {
            assert_eq!(motor.jumped(), Some(JumpBy::Route));
            climb.presses.push((tick, pose));
            climb.gates.push(motor.route_press().and_then(|press| press.sprint_gate));
            if ledge.face - along(pose.feet) <= ledge.reach {
                air = Some(tick);
            }
        }
        pose.yaw = wrap(pose.yaw + decision.turn.0);
        pose.pitch += decision.turn.1;
        let local = blend.tick(kin.target_local(decision.keys, 1.0), kin.blend_ticks);
        let velocity = crate::v026g::bots::kin::to_world(local, pose.yaw);
        let mut to = Vec3::new(
            pose.feet.x + velocity[0] * TICK_S,
            pose.feet.y,
            pose.feet.z + velocity[1] * TICK_S,
        );
        if !climb.up && along(to) > ledge.face {
            let across = unit(velocity[0], velocity[1])
                .is_some_and(|v| v[0] * ledge.way[0] + v[1] * ledge.way[1] >= 0.4_f32.cos());
            if ledge.gets_up && across && air.is_some_and(|at| tick - at <= air_ticks) {
                climb.up = true;
                climb.up_at = Some(tick);
                to.y = landing_y;
            } else {
                // Against the face.
                let back = along(to) - ledge.face;
                to.x -= ledge.way[0] * back;
                to.z -= ledge.way[1] * back;
                if held == 0 {
                    came_fast = pose.speed >= mapdata::controller::jump::WALK_CAP_MS;
                }
                let pushing = decision.keys & key::SPRINT != 0 && decision.keys & key::FORWARD != 0;
                held = if pushing { held + 1 } else { 0 };
                if ledge.lifts && came_fast && held as f32 * TICK_S >= 0.3 {
                    climb.up = true;
                    climb.up_at = Some(tick);
                    to.y = landing_y;
                    to.x += ledge.way[0] * 0.3;
                    to.z += ledge.way[1] * 0.3;
                }
            }
        }
        pose.speed = (to - pose.feet).length() / TICK_S;
        pose.velocity = [(to.x - pose.feet.x) / TICK_S, (to.z - pose.feet.z) / TICK_S];
        pose.feet = to;
    }
    climb
}

/// A route along x to a take-off at x 4.6, up a 0.9 m ledge to x 5,
/// and on along x up there; with the take-off at `(x, z)` and the
/// jump's way turned to +z if `turned`.
fn up_a_ledge(turned: bool) -> (Route, Ledge) {
    let p = |x: f32, y: f32, z: f32, jump: bool| Waypoint {
        at: Vec3::new(x, y, z),
        node: 0,
        jump: jump.then_some(ledge_to(y)),
        low: false,
    };
    let (points, way) = if turned {
        (
            vec![
                p(0.0, 0.0, 0.0, false),
                p(5.0, 0.0, 0.0, false),
                p(5.0, 0.9, 0.4, true),
                p(5.0, 0.9, 6.0, false),
            ],
            [0.0, 1.0],
        )
    } else {
        (
            vec![
                p(0.0, 0.0, 0.0, false),
                p(4.6, 0.0, 0.0, false),
                p(5.0, 0.9, 0.0, true),
                p(10.0, 0.9, 0.0, false),
            ],
            [1.0, 0.0],
        )
    };
    let take_off = points[1].at;
    let ledge = Ledge {
        take_off,
        way,
        face: 0.2,
        reach: 1.2,
        gets_up: true,
        lifts: false,
    };
    (Route::new(points), ledge)
}

/// A route whose last leg is a jump 0.5 m off and 0.3 m up (a pocket's
/// rim, `escape.rs`) is not walked until the body is up on it: the
/// motor presses the jump and gets up. The same end by a walk (no jump)
/// is arrived at as before.
#[test]
fn a_near_low_jump_at_a_routes_end_is_pressed() {
    let p = |x: f32, y: f32, jump: bool| Waypoint {
        at: Vec3::new(x, y, 0.0),
        node: 0,
        jump: jump.then_some(ledge_to(y)),
        low: false,
    };
    let ledge = Ledge {
        take_off: Vec3::ZERO,
        way: [1.0, 0.0],
        face: 0.25,
        reach: 1.2,
        gets_up: true,
        lifts: false,
    };
    let mut route = Route::new(vec![p(0.0, 0.0, false), p(0.5, 0.3, true)]);
    let climb = climb_ledge(
        &mut route,
        &ledge,
        Vec3::ZERO,
        yaw_of([1.0, 0.0]),
        300,
        false,
    );
    assert!(!climb.presses.is_empty(), "{:?}", climb.poses.last());
    assert!(climb.up, "{:?}", climb.poses.last());
    assert_eq!(climb.walked, Walked::Arrived);
    let mut walk = Route::new(vec![p(0.0, 0.0, false), p(0.5, 0.3, false)]);
    let mut rng = Rng::new(17);
    let mut motor = Motor::new(Feel::default(), &mut rng);
    let (decision, walked) = motor.walk(&mut walk, &facing_x(Vec3::ZERO), 5.0, |_| true);
    assert_eq!(walked, Walked::Arrived);
    assert_eq!(decision.keys & key::JUMP, 0);
}

/// A cap on the look-ahead (on a lip's floors) keeps the walk to the leg it is on: a corner 0.5 m on is
/// turned at, not cut by a heading to a point past it.
#[test]
fn a_capped_look_ahead_turns_at_the_corner_not_across_it() {
    let p = |x, z| Waypoint { at: Vec3::new(x, 0.0, z), node: 0, jump: None, low: false };
    let corner = || Route::new(vec![p(0.0, 0.0), p(3.0, 0.0), p(3.0, 4.0)]);
    let pose = Pose { feet: Vec3::new(2.5, 0.0, 0.0), yaw: yaw_of([1.0, 0.0]), pitch: 0.0, speed: 3.0, ..Default::default() };
    let heading = |cap: Option<f32>| {
        let mut rng = Rng::new(3);
        let mut motor = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
        motor.steering.ahead_cap = cap;
        let (decision, walked) = motor.walk(&mut corner(), &pose, 5.0, |_| true);
        assert_eq!(walked, Walked::OnTheWay);
        decision.turn.0.abs()
    };
    // Uncapped it heads for a point round the corner (a turn to the side); capped at 0.5 m the point is
    // the corner's, straight ahead.
    assert!(heading(Some(0.5)) < heading(None) * 0.5, "{} {}", heading(Some(0.5)), heading(None));
}

/// A door gate on the way (`Route::door_centred`) is steered at, not past: with the corner a gate the walk heads for it
/// from 2 m, where the look-ahead would take it to a point round the corner; once the body is at the gate the aim goes
/// on to the leg after it.
#[test]
fn the_walk_steers_at_a_door_gate_not_past_it() {
    let p = |x, z| Waypoint { at: Vec3::new(x, 0.0, z), node: 0, jump: None, low: false };
    let corner = |gate: bool| {
        let route = Route::new(vec![p(0.0, 0.0), p(3.0, 0.0), p(3.0, 4.0)]);
        if gate { route.with_gate(Vec3::new(3.0, 0.0, 0.0)) } else { route }
    };
    let heading = |gate: bool, x: f32| {
        let pose = Pose { feet: Vec3::new(x, 0.0, 0.0), yaw: yaw_of([1.0, 0.0]), pitch: 0.0, speed: 3.0, ..Default::default() };
        let mut rng = Rng::new(3);
        let mut motor = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
        let (decision, walked) = motor.walk(&mut corner(gate), &pose, 5.0, |_| true);
        assert_eq!(walked, Walked::OnTheWay);
        decision.turn.0.abs()
    };
    // 2 m short of the corner the look-ahead (2.65 m) reaches round it; with the gate the aim is the corner, dead ahead.
    assert!(heading(true, 1.0) < heading(false, 1.0) * 0.5, "{} {}", heading(true, 1.0), heading(false, 1.0));
    // At the gate it is reached: the aim is as without one.
    assert_eq!(heading(true, 2.9), heading(false, 2.9));
}

/// A lane (A175) moves the steering point sideways on a plain stretch of the route, and keeps the route's own point where the shifted one is no room, is not the route's floor, or the
/// route has its end, a gate or a jump near; each with its reason.
#[test]
fn a_lane_moves_the_steering_point_over_only_where_the_route_is_plain_and_the_ground_is_the_routes() {
    use super::super::apart::{LaneUse, Unsafe};
    let p = |x, z| Waypoint { at: Vec3::new(x, 0.0, z), node: 0, jump: None, low: false };
    let line = || Route::new(vec![p(0.0, 0.0), p(30.0, 0.0)]);
    let pose = Pose { feet: Vec3::new(1.0, 0.0, 0.0), yaw: yaw_of([1.0, 0.0]), pitch: 0.0, speed: 3.0, ..Default::default() };
    let walk = |route: &mut Route, pose: &Pose, lane: Option<(f32, bool, bool)>, clear: bool| {
        // `clear` false: the points off the route's line (across it by more than half a metre) are no room.
        let mut rng = Rng::new(3);
        let mut motor = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
        let safe_floor = lane.is_some_and(|(_, _, safe)| safe);
        let safe = move |_: Vec3, _: Vec3| if safe_floor { Ok(()) } else { Err(Unsafe::OtherFloor) };
        let aim = lane.map(|(offset_m, body_ok, _)| LaneAim { offset_m, body: if body_ok { Ok(()) } else { Err(Unsafe::BodyAtEdge) }, safe: &safe });
        let (decision, walked) = motor.walk_in_lane(route, pose, 5.0, |p: Vec3| clear || p.z.abs() < 0.5, aim);
        assert_eq!(walked, Walked::OnTheWay);
        (decision.turn.0, motor.steering.lane_use)
    };
    // Without a lane the point is dead ahead (no turn); with one it is 0.9 m to the left of the route's point, 2.6 m on: a turn to the left, and the other way for the right.
    let (straight, idle) = walk(&mut line(), &pose, None, true);
    assert_eq!((straight.abs() < 1e-4, idle), (true, LaneUse::Idle));
    let (left, used) = walk(&mut line(), &pose, Some((0.9, true, true)), true);
    let (right, _) = walk(&mut line(), &pose, Some((-0.9, true, true)), true);
    assert_eq!(used, LaneUse::Applied);
    assert!(left.abs() > 0.05 && right.abs() > 0.05 && left * right < 0.0, "{left} {right}");
    // The shifted point is not one the body walks to in a line: the route's own point, counted.
    assert_eq!(walk(&mut line(), &pose, Some((0.9, true, true)), false), (straight, LaneUse::NoRoom));
    // Not the route's floor, or the body itself at a lip: the route's own point.
    assert_eq!(walk(&mut line(), &pose, Some((0.9, true, false)), true), (straight, LaneUse::UnsafeFloor(Unsafe::OtherFloor)));
    assert_eq!(walk(&mut line(), &pose, Some((0.9, false, true)), true), (straight, LaneUse::UnsafeFloor(Unsafe::BodyAtEdge)));
    // The route's last stretch (6 m): its own line.
    let near_end = Pose { feet: Vec3::new(26.0, 0.0, 0.0), yaw: yaw_of([1.0, 0.0]), pitch: 0.0, speed: 3.0, ..Default::default() };
    assert_eq!(walk(&mut line(), &near_end, Some((0.9, true, true)), true).1, LaneUse::RouteBusy);
    // A gate within reach: its own line.
    let gated = || Route::new(vec![p(0.0, 0.0), p(5.0, 0.0), p(30.0, 0.0)]).with_gate(Vec3::new(5.0, 0.0, 0.0));
    assert_eq!(walk(&mut gated(), &pose, Some((0.9, true, true)), true).1, LaneUse::RouteBusy);
}

/// B8 (Vector Laboratory, match 223ad08c bot 3, 138-200 s): a Drop of 3.58 m over 0.35 m across whose later legs come
/// back under the way in (the route is a hairpin on one line). The route's distance is across the ground, so at the
/// take-off the look-ahead (about 2.5 m, even 0.8 m under the lip cap) reaches the lower legs, horizontally the way the
/// bot came from: it turns 115-173 degrees and walks back along the upper floor instead of off the edge.
/// `Feel::drop_aim` cuts the look-ahead to the landing.
#[test]
fn at_a_hairpin_drops_take_off_the_walk_aims_at_the_landing_only_with_drop_aim() {
    let p = |x, y, z| Waypoint { at: Vec3::new(x, y, z), node: 0, jump: None, low: false };
    let hairpin = || {
        Route::new(vec![
            p(10.01, 21.0, -22.04),
            p(6.51, 21.03, -22.54),
            p(6.01, 21.07, -23.04),
            p(5.76, 17.49, -23.29),
            p(6.0, 17.47, -22.8),
            p(6.51, 17.45, -22.29),
            p(8.76, 17.45, -21.54),
        ])
    };
    let landing = Vec3::new(5.76, 17.49, -23.29);
    // The body at the take-off, walking.
    let feet = Vec3::new(6.01, 21.07, -23.04);
    let yaw = yaw_of([landing.x - feet.x, landing.z - feet.z]);
    let pose = Pose { feet, yaw: yaw + std::f32::consts::PI, pitch: 0.0, speed: 2.5, ..Default::default() };
    let turn = |feel: Feel, cap: Option<f32>, pose: &Pose| {
        let mut rng = Rng::new(3);
        let mut motor = Motor::new(Feel { sway: 0.0, ..feel }, &mut rng);
        motor.steering.ahead_cap = cap;
        let (decision, walked) = motor.walk(&mut hairpin(), pose, 5.0, |_| true);
        assert_eq!(walked, Walked::OnTheWay);
        decision.turn.0
    };
    // Facing the landing already: with drop_aim always on, it stays on the landing.
    let facing = Pose { yaw, ..pose };
    let on = turn(feel_off(), None, &facing).abs();
    let capped = turn(feel_off(), Some(0.8), &facing).abs();
    assert!(on < 0.05 && capped < 0.05, "stays on the landing: {on} {capped}");
}

/// A doorway in a thin wall (School's spawn room exit, x 24.04-25.91 in the wall strip z 182.62-183.07): the route goes
/// through it and turns west along the wall's far side. A body on the near side, level with the far leg, has no
/// route point ahead it walks to in a line: steering at the unclear one walks it into the wall; with
/// `Feel::unclear_aim` it steers back to the doorway's near point.
fn doorway() -> (Route, impl Fn(Vec3) -> bool + Copy) {
    let p = |x, z| Waypoint { at: Vec3::new(x, 0.0, z), node: 0, jump: None, low: false };
    let route = Route::new(vec![
        p(22.45, 179.72),
        p(24.45, 182.72),
        p(24.45, 182.97),
        p(23.95, 183.47),
        p(19.2, 183.72),
        p(16.2, 180.47),
    ]);
    // A line from `a` to `b` crosses the wall strip unless it does so in the doorway.
    let crosses = |a: Vec3, b: Vec3| {
        let (lo, hi) = (182.62, 183.07);
        if (a.z < lo) == (b.z < lo) && (a.z > hi) == (b.z > hi) && (a.z < lo || a.z > hi) {
            return false;
        }
        if (a.z - b.z).abs() < 1e-4 {
            return a.z > lo && a.z < hi;
        }
        [lo, hi].iter().any(|&z| {
            let t = (z - a.z) / (b.z - a.z);
            (0.0..=1.0).contains(&t) && {
                let x = a.x + (b.x - a.x) * t;
                !(24.04..=25.91).contains(&x)
            }
        })
    };
    (route, move |point: Vec3| !crosses(Vec3::new(21.5, 0.0, 182.3), point))
}

/// [step aim] A route up a 0.22 m step that turns 45 degrees past its top: below the top the look-ahead ends just past it
/// (on the step's line); once the body is up, it is not cut.
#[test]
fn below_an_up_step_the_look_ahead_ends_just_past_its_top() {
    let point = |x: f32, y: f32, z: f32| Waypoint { at: Vec3::new(x, y, z), node: 0, jump: None, low: false };
    let route = Route::new(vec![point(0.0, 0.0, 0.0), point(1.0, 0.0, 0.0), point(1.25, 0.22, 0.0), point(3.25, 0.22, -2.0)]);
    let s = 0.9;
    let cut = Motor::step_cap(&route, s, Vec3::new(0.9, 0.0, 0.0), 3.0);
    assert!((0.35 + STEP_AIM_PAST_M - 0.13..1.0).contains(&cut), "cut to just past the top: {cut}");
    let aim = route.at(s + cut, RouteHeight::Floor);
    assert!(aim.z.abs() < 0.2, "on the step's line, not across its side: {aim:?}");
    assert_eq!(Motor::step_cap(&route, 1.3, Vec3::new(1.3, 0.22, 0.0), 3.0), 3.0, "up: no cut");
}

/// [step aim] A flat route or one with small rises (a ramp under STEP_RISE_M a scan) is not cut.
#[test]
fn a_flat_or_gently_rising_route_keeps_its_look_ahead() {
    let point = |x: f32, y: f32| Waypoint { at: Vec3::new(x, y, 0.0), node: 0, jump: None, low: false };
    let flat = Route::new(vec![point(0.0, 0.0), point(5.0, 0.0)]);
    assert_eq!(Motor::step_cap(&flat, 0.0, Vec3::ZERO, 3.0), 3.0);
    let ramp = Route::new(vec![point(0.0, 0.0), point(5.0, 1.0)]);
    assert_eq!(Motor::step_cap(&ramp, 0.0, Vec3::ZERO, 3.0), 3.0, "0.05 m a scan");
}

#[test]
fn with_no_clear_point_ahead_the_walk_steers_back_to_the_doorway_not_into_the_wall() {
    let (mut route, clear) = doorway();
    let feet = Vec3::new(21.5, 0.0, 182.3);
    let (s, off) = route.progress(feet);
    assert!(off < 2.0, "{off}");
    let mut rng = Rng::new(3);
    let motor = Motor::new(Feel { sway: 0.0, ..feel_off() }, &mut rng);
    // The body is on the far leg's nearest segment: past the doorway by the progress.
    assert!(s > 5.0, "{s}");
    // A clear point of the route, back of the progress.
    match motor.aim_point(&route, s, Vec3::ZERO, 2.4, &clear) {
        Aim::Clear(point) => assert!(clear(point) && point.z < 183.0, "{point:?}"),
        Aim::None => {}
        other => panic!("{other:?}"),
    }
}

/// Cologne's deck: one long leg between two low ends over a floor 1.6 m higher in the middle. The line between the
/// leg's ends lies under the floor, and the grid finds no floor under a point more than a metre under one
/// (`line_ends`): the test of a point at that height says "not clear" where the body walks.
fn hump() -> (Route, impl Fn(Vec3) -> bool + Copy) {
    let p = |x, y| Waypoint { at: Vec3::new(x, y, 0.0), node: 0, jump: None, low: false };
    let route = Route::over_floors(vec![p(0.0, 0.0), p(20.0, 0.0)], vec![(0.0, 0.0), (8.0, 1.6), (12.0, 1.6), (20.0, 0.0)]);
    let floor = |x: f32| (x.min(20.0 - x) * 0.2).clamp(0.0, 1.6);
    (route, move |point: Vec3| floor(point.x) - point.y <= 1.0)
}

#[test]
fn a_hump_in_a_long_leg_is_not_a_wall_with_the_floor_heights() {
    let (route, clear) = hump();
    let motor = |feel: Feel| Motor::new(Feel { sway: 0.0, ..feel }, &mut Rng::new(3));
    let s = 9.0;
    // The floor heights: clear at once, at the look-ahead's full length.
    match motor(feel_off()).aim_point(&route, s, Vec3::ZERO, 3.0, &clear) {
        Aim::Clear(point) => assert!((point.x - 12.0).abs() < 1e-3 && (point.y - 1.6).abs() < 1e-3, "{point:?}"),
        other => panic!("{other:?}"),
    }
    let flat = |feel| motor(feel).aim_point(&route, 2.0, Vec3::ZERO, 1.0, &|_| true);
    assert_ne!(flat(feel_off()), Aim::None);
}

/// The Mamayev Kurgan spawn exits (smoke 2, `exit_on_grid`): the platform's lip cell has only a Drop link toward the
/// route's next points, so `clear` is false for them and right to be; the route itself goes over the ledge. The
/// unclear look-ahead steers on (not back along the route, not off it) while a planned jump or drop is within reach,
/// and keeps its answers where the unclear point is a wall.
#[test]
fn an_unclear_look_ahead_is_no_wall_at_a_planned_drop() {
    let p = |x, y, z| Waypoint { at: Vec3::new(x, y, z), node: 0, jump: None, low: false };
    let aim = |feel: Feel, route: &Route, s: f32, clear: &dyn Fn(Vec3) -> bool| {
        Motor::new(Feel { sway: 0.0, ..feel }, &mut Rng::new(3)).aim_point(route, s, Vec3::ZERO, 0.8, &clear)
    };
    let ua = Feel::default;
    // Team 1's exit: the platform (y 29.14) to the next floor 0.95 m down, then on down; a body on the platform walks
    // in a line to the platform's points only.
    let team1 = Route::new(vec![
        p(98.6, 29.88, 136.1),
        p(97.9, 29.14, 136.1),
        p(97.4, 28.19, 136.6),
        p(97.1, 28.08, 136.9),
        p(96.9, 27.97, 136.9),
        p(96.4, 27.83, 137.4),
    ]);
    let platform = |q: Vec3| q.y > 28.9;
    assert!(team1.link_ahead(0.9, 1.3, 0.8));
    assert!(matches!(aim(ua(), &team1, 0.9, &platform), Aim::Unclear(_)), "steers on at the edge");
    // Team 0's exit: a 3.9 m drop in the second leg after the lip.
    let team0 = Route::new(vec![p(-25.1, 39.0, 142.6), p(-22.6, 37.4, 143.4), p(-22.1, 33.5, 143.4), p(-20.1, 33.8, 145.4)]);
    let top = |q: Vec3| q.y > 36.0;
    assert!(matches!(aim(ua(), &team0, 2.5, &top), Aim::Unclear(_)));
    // The rule off answers the same.
    assert_eq!(aim(Feel::default(), &team1, 0.9, &platform), aim(ua(), &team1, 0.9, &platform));
    // No drop within reach: the walls of before. The same heights without the drop (a flat way, a wall at x > 97.5):
    // steered back to the clear point behind, or off the route when none is.
    let flat = Route::new(vec![p(98.6, 29.1, 136.1), p(97.9, 29.1, 136.1), p(97.4, 29.1, 136.6), p(97.1, 29.1, 136.9)]);
    let wall = |q: Vec3| q.x > 97.6;
    assert!(!flat.link_ahead(0.9, 1.3, 0.8));
    assert!(matches!(aim(ua(), &flat, 0.9, &wall), Aim::Clear(_)), "steered back");
    assert_eq!(aim(ua(), &flat, 0.9, &|_| false), Aim::None);
    // A drop further than the look-ahead reaches is not one in reach.
    let far = Route::new(vec![p(0.0, 5.0, 0.0), p(20.0, 5.0, 0.0), p(21.0, 3.0, 0.0)]);
    assert!(!far.link_ahead(0.0, 2.0, 0.8));
    assert!(far.link_ahead(0.0, 20.5, 0.8));
    // A jump is a planned link as well.
    let leap = Waypoint { jump: Some(Leap::Ledge), ..p(2.0, 6.0, 0.0) };
    let hop = Route::new(vec![p(0.0, 5.0, 0.0), leap]);
    assert!(hop.link_ahead(0.0, 2.5, 0.8));
}

#[test]
fn an_unclear_look_ahead_steers_forward_on_a_stranded_route() {
    let p = |x, y, z| Waypoint { at: Vec3::new(x, y, z), node: 0, jump: None, low: false };
    let base = Route::new(vec![p(10.0, 0.0, 10.0), p(15.0, 0.0, 10.0), p(20.0, 0.0, 10.0)]);
    let stand = Vec3::new(10.0, 4.2, 10.0);
    let stranded = base.starting_at_stand(stand);
    let non_stranded = Route::new(stranded.points().to_vec());

    // Past along[1] (0.0) while still 4.2 m over the floor and with no walkable straight line (`clear == false`).
    let feet = Vec3::new(10.5, 4.2, 10.0);
    let s = 0.5;
    let feel = Feel { sway: 0.0, ..Feel::default() };
    let reach = 0.8_f32.max(feel.look_ahead_m) + MIN_AHEAD_M;
    assert!(!stranded.link_ahead(s, reach, mapdata::Body::client().step));

    let motor = Motor::new(feel, &mut Rng::new(3));
    match motor.aim_point(&stranded, s, feet, 0.8, &|_| false) {
        Aim::Unclear(target) => assert!(target.x > feet.x, "steers forward off prop: {target:?}"),
        other => panic!("expected Aim::Unclear on stranded route, got {other:?}"),
    }
    assert_eq!(
        motor.aim_point(&non_stranded, s, feet, 0.8, &|_| false),
        Aim::None,
        "non-stranded route keeps existing behavior"
    );
}

/// [fix-move S004] The Vector Laboratory team 0 spawn exit: a Walk link 1.1 m up a face (a riser, sprinted into). At the face
/// the body walks in a line to no point up the riser, so the look-ahead is cut to the body; the steps back took the route
/// under its own feet and the body turned about at the face. With the riser within reach the walk steers on up its way and
/// holds the forward key into the face; with no riser on the route the same walls answer as before.
#[test]
fn an_unclear_look_ahead_is_no_wall_at_a_route_riser() {
    let p = |x, y, z| Waypoint { at: Vec3::new(x, y, z), node: 0, jump: None, low: false };
    let climb = || Route::new(vec![p(0.0, 5.0, 0.0), p(1.0, 5.0, 0.0), p(1.5, 6.1, 0.0), p(3.0, 6.1, 0.0)]);
    let riser = crate::v026g::bots::path::RiserUp {
        top: Vec3::new(1.5, 6.1, 0.0),
        take_off: Vec3::new(1.0, 5.0, 0.0),
        press: crate::v026g::bots::path::RiserPress::Unflown,
    };
    // The lower floor only: the face holds a walk in a line.
    let below = |q: Vec3| q.y < 5.5;
    // At the face, a few centimetres off the route's line.
    let feet = Vec3::new(1.12, 5.0, 0.06);
    let ua = || Feel { sway: 0.0, ..Feel::default() };
    let (s, _) = climb().progress(feet);
    let aim = |route: &Route| Motor::new(ua(), &mut Rng::new(3)).aim_point(route, s, feet, 0.8, &below);
    match aim(&climb().with_riser(riser)) {
        Aim::Unclear(target) => assert!(target.x > feet.x + 0.1, "up the riser's way: {target:?}"),
        other => panic!("steered on up the riser, not {other:?}"),
    }
    // No riser on the route: steered back to the route under the feet, as before.
    match aim(&climb()) {
        Aim::Clear(target) => assert!(target.x <= feet.x + 0.05, "back: {target:?}"),
        other => panic!("steered back, not {other:?}"),
    }
    // A riser that is climbed (its top under half a metre over the feet) is none ahead.
    let up = Vec3::new(1.6, 6.1, 0.0);
    assert!(climb().with_riser(riser).riser_ahead(up, 1.3).is_none());
    // The walk at the face, facing the riser's way: the forward key with the riser, turned about without it.
    let pose = Pose { feet, yaw: yaw_of([1.0, 0.0]), pitch: 0.0, speed: 0.5, ..Default::default() };
    let keys = |mut route: Route| {
        let mut motor = Motor::new(ua(), &mut Rng::new(3));
        let (decision, walked) = motor.walk(&mut route, &pose, 5.0, below);
        assert_eq!(walked, Walked::OnTheWay);
        decision.keys
    };
    assert_ne!(keys(climb().with_riser(riser)) & key::FORWARD, 0);
    assert_eq!(keys(climb()) & key::FORWARD, 0);
}

/// The walk reports the route lost (off it) when no route point back of the progress is clear either, so the drive
/// plans again from where the body stands; where the look-ahead is clear it stays on the way.
#[test]
fn an_unclear_route_is_reported_off_and_a_clear_route_stays_on_the_way() {
    let p = |x, z| Waypoint { at: Vec3::new(x, 0.0, z), node: 0, jump: None, low: false };
    let pose = Pose { feet: Vec3::new(1.0, 0.0, 0.0), yaw: yaw_of([1.0, 0.0]), pitch: 0.0, speed: 3.0, ..Default::default() };
    let mut rng = Rng::new(3);
    let mut motor = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
    let mut route = Route::new(vec![p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0)]);
    assert_eq!(motor.walk(&mut route, &pose, 5.0, |_| true).1, Walked::OnTheWay);
    let mut rng = Rng::new(3);
    let mut motor = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
    let mut route = Route::new(vec![p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0)]);
    assert!(matches!(motor.walk(&mut route, &pose, 5.0, |_| false).1, Walked::Off(_)));
}

/// Hurt so it does not jump (a broken leg: about 8 s) as it comes to a
/// jump of its route, the body presses nothing and spends no try; once
/// it may jump it makes the jump at the first try, walking or aiming.
#[test]
fn a_hurt_body_presses_no_jump_and_spends_no_try() {
    let hurt_ticks = (8.0 / TICK_S) as usize;
    for aiming in [false, true] {
        let (mut route, ledge) = up_a_ledge(false);
        let climb = climb_ledge_hurt(
            &mut route,
            &ledge,
            Vec3::ZERO,
            yaw_of([1.0, 0.0]),
            hurt_ticks + 300,
            aiming,
            hurt_ticks,
        );
        let label = format!("aiming {aiming}");
        assert!(
            climb.presses.iter().all(|&(tick, _)| tick >= hurt_ticks),
            "{label}: {:?}",
            climb.presses
        );
        assert!(climb.up, "{label}: {:?}", climb.poses.last());
        assert_eq!(climb.presses.len(), 1, "{label}: {:?}", climb.presses);
        assert_eq!(climb.walked, Walked::Arrived, "{label}");
    }
}

/// A leg's `leg_damage` affect, or a hit within the bots' hold, holds the jump; a leg pool at 0 alone does not (A364 P11: the
/// client's gate is the affect, 8 s from the breaking hit); a hit time of 0 or after the world's is none.
#[test]
fn a_broken_leg_or_a_fresh_hit_holds_the_jump() {
    let now = 10_000;
    assert!(Hurt::default().may_jump(now));
    assert!(Hurt::of([Some(0.5), Some(0.2)], LimbMax::NATIVE, 0, now).may_jump(now));
    assert!(Hurt::of([Some(0.5), Some(0.0)], LimbMax::NATIVE, 0, now).may_jump(now));
    assert!(Hurt::of([Some(0.0), None], LimbMax::NATIVE, 0, now).leg_broken);
    assert!(Hurt::of([None, None], LimbMax::NATIVE, 0, now).may_jump(now));
    // [A325f] A `leg_damage` affect shuts the jump until it ends, whatever the pools show.
    let legs = super::super::legs::LegDamage::One { until: now + 1_000 };
    assert!(!Hurt::of([Some(0.5); 2], LimbMax::NATIVE, 0, now).with_leg_damage(legs).may_jump(now));
    assert!(Hurt::of([Some(0.5); 2], LimbMax::NATIVE, 0, now).with_leg_damage(legs).may_jump(now + 1_000));
    let hit = Hurt::of([Some(0.5); 2], LimbMax::NATIVE, now - 200, now);
    assert!(!hit.may_jump(now));
    assert!(hit.may_jump(now - 200 + HIT_JUMP_HOLD_MS));
    assert_eq!(Hurt::of([Some(0.5); 2], LimbMax::NATIVE, now + 50, now).last_hit_ms, None);
}

/// [A313] The legs' speed term: -0.1 a leg under 20 % of its 0.5 pool, -0.2 a leg at 0, nothing for a leg not shown.
#[test]
fn the_legs_factor_is_the_clients() {
    let f = |legs: [Option<f32>; 2]| Hurt::of(legs, LimbMax::NATIVE, 0, 1_000).legs_factor();
    assert_eq!(Hurt::default().legs_factor(), 1.0);
    assert_eq!(f([Some(0.5), Some(0.1)]), 1.0);
    assert!((f([Some(0.5), Some(0.09)]) - 0.9).abs() < 1e-6);
    assert!((f([Some(0.0), Some(0.5)]) - 0.8).abs() < 1e-6);
    assert!((f([Some(0.0), Some(0.05)]) - 0.7).abs() < 1e-6);
    assert!((f([Some(0.0), Some(0.0)]) - 0.6).abs() < 1e-6);
    assert_eq!(f([None, Some(0.5)]), 1.0);
}

/// [Strong Bones] The legs' 20 % is of the leg's own most (0x32A9C0 multiplies the pool's +9Ch, which Strong Bones scales): at
/// five ranks (0.75) a leg at 0.14 slows the body and one at 0.16 does not; at 0 it is -0.2 whatever the most.
#[test]
fn a_strong_legs_slowing_threshold_is_a_share_of_its_own_most() {
    let bones = LimbMax::of_bones(5);
    let f = |legs: [Option<f32>; 2]| Hurt::of(legs, bones, 0, 1_000).legs_factor();
    assert!((f([Some(0.75), Some(0.14)]) - 0.9).abs() < 1e-6);
    assert_eq!(f([Some(0.75), Some(0.16)]), 1.0);
    assert!((f([Some(0.0), Some(0.75)]) - 0.8).abs() < 1e-6);
    // The native most keeps the 0.10.
    assert_eq!(Hurt::of([Some(0.5), Some(0.14)], LimbMax::NATIVE, 0, 1_000).legs_factor(), 1.0);
}

/// A jump whose way turns from the approach (Cologne's battery 6) is
/// lined up: the body walks to the run-up, stands and turns to the
/// jump's way, and presses at the take-off facing it; the jump gets it
/// up at the first try, walking or aiming. No sprint lining up.
#[test]
fn a_turned_jump_is_lined_up_and_made_at_the_first_try() {
    for aiming in [false, true] {
        for turned in [false, true] {
            let (mut route, ledge) = up_a_ledge(turned);
            let climb = climb_ledge(
                &mut route,
                &ledge,
                Vec3::ZERO,
                yaw_of([1.0, 0.0]),
                300,
                aiming,
            );
            let label = format!("aiming {aiming}, turned {turned}");
            assert!(climb.up, "{label}: {:?}", climb.poses.last());
            assert_eq!(
                climb.presses.len(),
                1,
                "{label}: {:?}, up at {:?}",
                climb.presses,
                climb.up_at
            );
            assert_eq!(climb.walked, Walked::Arrived, "{label}");
            let (_, at) = climb.presses[0];
            let way = yaw_of(ledge.way);
            assert!(
                wrap(at.yaw - way).abs() <= LINE_UP_GO + 1e-3,
                "{label}: {at:?}"
            );
            let (dx, dz) = (at.feet.x - ledge.take_off.x, at.feet.z - ledge.take_off.z);
            let side = (dx * ledge.way[1] - dz * ledge.way[0]).abs();
            assert!(
                side <= 0.3 && at.feet.distance_xz(ledge.take_off) <= 0.9,
                "{label}: {at:?}"
            );
            // No sprint from 2.5 m before the take-off up to the press (after the landing the walk on the top may sprint:
            // `feel.sprint_turns`).
            let pressed_at = climb.presses[0].0;
            for (pose, decision) in climb.poses.iter().zip(&climb.decisions).take(pressed_at + 1) {
                if pose.feet.distance_xz(ledge.take_off) <= LINE_UP_FROM_M {
                    assert_eq!(decision.keys & key::SPRINT, 0, "{label}: {pose:?}");
                }
            }
        }
    }
}

/// A landing run carried across the route's way and the goal is braked by the keys against it once the feel
/// says so (`landing_cancel_deg`); one along the way is not; one into a wall (nothing clear within its coast) is;
/// off, the walk's keys are the route's as always. Counted either way.
#[test]
fn a_landing_run_against_the_way_is_braked_only_when_the_feel_says_so() {
    let p = |x: f32| Waypoint { at: Vec3::new(x, 0.0, 0.0), node: 0, jump: None, low: false };
    let keys_of = |deg: f32, velocity: [f32; 2], open: bool| {
        let mut rng = Rng::new(3);
        let mut motor = Motor::new(Feel { sway: 0.0, landing_cancel_deg: deg, ..feel_off() }, &mut rng);
        let at = motor.decision.clock.wrapping_sub((0.8 / TICK_S) as u32);
        motor.landing.last_press = Some(LandingWatch { at, counted: false, from: LandingFrom::Jump });
        let mut route = Route::new(vec![p(0.0), p(10.0)]);
        let pose = Pose {
            feet: Vec3::new(3.0, 0.0, 0.0),
            yaw: yaw_of([1.0, 0.0]),
            speed: velocity[0].hypot(velocity[1]),
            velocity,
            ..Default::default()
        };
        motor.walk(&mut route, &pose, 5.0, |q| open || q.x > 4.2).0.keys
    };
    let before = landings::counts();
    // Across the way (z+ while the route goes x+): braked with the keys toward z-, no forward.
    let keys = keys_of(60.0, [0.0, 4.0], true);
    assert_eq!(keys & key::FORWARD, 0, "{keys:#x}");
    assert_ne!(keys & (key::LEFT | key::RIGHT), 0, "{keys:#x}");
    // Off: the route's keys.
    assert_ne!(keys_of(0.0, [0.0, 4.0], true) & key::FORWARD, 0);
    // Along the way: forward as ever.
    assert_ne!(keys_of(60.0, [4.0, 0.0], true) & key::FORWARD, 0);
    // Along the way but into a wall: braked, back.
    let keys = keys_of(60.0, [4.0, 0.0], false);
    assert_ne!(keys & key::BACK, 0, "{keys:#x}");
    assert_eq!(keys & key::FORWARD, 0, "{keys:#x}");
    // Too slow to be a run: no brake.
    assert_ne!(keys_of(60.0, [0.0, 1.0], true) & key::FORWARD, 0);
    let after = landings::counts();
    assert!(after[0].iter().sum::<u64>() >= before[0].iter().sum::<u64>() + 4);
    assert!(after[1].iter().sum::<u64>() >= before[1].iter().sum::<u64>() + 2);
}

/// The landing of a planned drop is watched from the take-off, counted either way, and braked like a jump's only
/// with `landing_cancel_drops`: a run carried across the way (z while the route goes x) is braked, off the
/// route's keys stay.
#[test]
fn a_drop_landing_run_against_the_way_is_braked() {
    let p = |x: f32, y: f32| Waypoint { at: Vec3::new(x, y, 0.0), node: 0, jump: None, low: false };
    let keys_of = |deg: f32| {
        let mut rng = Rng::new(3);
        let feel = Feel { sway: 0.0, landing_cancel_deg: deg, ..Feel::default() };
        let mut motor = Motor::new(feel, &mut rng);
        let mut route = Route::new(vec![p(0.0, 0.0), p(5.0, 0.0), p(5.4, -2.0), p(12.0, -2.0)]);
        let at = |x: f32, y: f32, velocity: [f32; 2]| Pose {
            feet: Vec3::new(x, y, 0.0),
            yaw: yaw_of([1.0, 0.0]),
            speed: velocity[0].hypot(velocity[1]),
            velocity,
            ..Default::default()
        };
        // On the floor before the edge, then over it: the watch starts.
        motor.walk(&mut route, &at(4.9, 0.0, [2.0, 0.0]), 5.0, |_| true);
        motor.walk(&mut route, &at(5.1, 0.0, [2.0, 0.0]), 5.0, |_| true);
        assert!(motor.landing.last_press.is_some_and(|w| w.from == LandingFrom::Drop));
        let mut keys = 0;
        for _ in 0..(0.8 / TICK_S) as u32 {
            keys = motor.walk(&mut route, &at(5.3, -1.5, [0.0, 4.0]), 5.0, |_| true).0.keys;
        }
        keys
    };
    let before = landings::drop_counts();
    let braked = keys_of(60.0);
    assert_eq!(braked & key::FORWARD, 0, "{braked:#x}");
    assert_ne!(braked & (key::LEFT | key::RIGHT), 0, "{braked:#x}");
    assert_ne!(keys_of(0.0) & key::FORWARD, 0);
    let after = landings::drop_counts();
    assert!(after[0].iter().sum::<u64>() >= before[0].iter().sum::<u64>() + 2);
    assert!(after[1].iter().sum::<u64>() > before[1].iter().sum::<u64>());
}

/// A jump link of 1.2 m (a sprint jump, only the clients' grid makes
/// one) is lined up from further back, walked into at a sprint, and
/// pressed only at speed; the press is counted.
#[test]
fn a_sprint_jump_is_walked_into_at_a_sprint_and_pressed_at_speed() {
    let p = |x: f32, y: f32, jump: bool| Waypoint {
        at: Vec3::new(x, y, 0.0),
        node: 0,
        jump: jump.then_some(ledge_to(y)),
        low: false,
    };
    let mut route = Route::new(vec![
        p(0.0, 0.0, false),
        p(8.0, 0.0, false),
        p(8.4, 1.2, true),
        p(14.0, 1.2, false),
    ]);
    let ledge = Ledge {
        take_off: Vec3::new(8.0, 0.0, 0.0),
        way: [1.0, 0.0],
        face: 0.2,
        reach: 1.5,
        gets_up: true,
        lifts: false,
    };
    let before = sprint_jumps::counts();
    let climb = climb_ledge(&mut route, &ledge, Vec3::ZERO, yaw_of([1.0, 0.0]), 400, false);
    assert!(climb.up, "{:?}", climb.poses.last());
    assert_eq!(climb.presses.len(), 1, "{:?}", climb.presses);
    let (_, at) = climb.presses[0];
    assert!(at.speed >= SPRINT_PRESS_SPEED_MS, "{at:?}");
    let sprinting = climb
        .poses
        .iter()
        .zip(&climb.decisions)
        .filter(|(pose, d)| {
            pose.feet.distance_xz(ledge.take_off) <= SPRINT_RUN_UP_M && d.keys & key::SPRINT != 0
        })
        .count();
    assert!(sprinting > 0, "sprint held on the run-up");
    let after = sprint_jumps::counts();
    assert!(after[0].iter().sum::<u64>() > before[0].iter().sum::<u64>(), "press counted");
}

/// The lift tests' route: a ledge 1.0 m high (the client's step is 0.8, the lift's ceiling 1.11), 0.6 m deep.
fn lift_route() -> (Route, Ledge) {
    let p = |x: f32, y: f32, jump: bool| Waypoint {
        at: Vec3::new(x, y, 0.0),
        node: 0,
        jump: jump.then_some(ledge_to(y)),
        low: false,
    };
    let route = Route::new(vec![p(0.0, 0.0, false), p(8.0, 0.0, false), p(8.4, 1.0, true), p(14.0, 1.0, false)])
        .with_ledge_top(Vec3::new(8.4, 1.0, 0.0), 0.6);
    let ledge = Ledge { take_off: Vec3::new(8.0, 0.0, 0.0), way: [1.0, 0.0], face: 0.2, reach: 1.2, gets_up: true, lifts: true };
    (route, ledge)
}

/// A trace (not a check): a running body on a long straight to a 1.0 m ledge, speed and keys by tick, `--nocapture`.
#[test]
#[ignore = "a trace for reading, not a check"]
fn trace_a_walking_jump_from_a_sprint() {
    let p = |x: f32, y: f32, jump: bool| Waypoint { at: Vec3::new(x, y, 0.0), node: 0, jump: jump.then_some(ledge_to(y)), low: false };
    let mut route = Route::new(vec![p(0.0, 0.0, false), p(20.0, 0.0, false), p(20.4, 1.0, true), p(40.0, 1.0, false)])
        .with_ledge_top(Vec3::new(20.4, 1.0, 0.0), 1.0);
    let ledge = Ledge { take_off: Vec3::new(20.0, 0.0, 0.0), way: [1.0, 0.0], face: 0.2, reach: 1.6, gets_up: true, lifts: false };
    let feel = Feel::default();
    let climb = climb_ledge_urgent(&mut route, &ledge, Vec3::ZERO, yaw_of([1.0, 0.0]), 700, false, 0, feel, false);
    for (t, (pose, d)) in climb.poses.iter().zip(&climb.decisions).enumerate() {
        if pose.feet.x > 12.0 {
            eprintln!("t {t:3} x {:6.2} y {:4.2} speed {:4.2} sprint {} jump {} fwd {}", pose.feet.x, pose.feet.y, pose.speed,
                u8::from(d.keys & key::SPRINT != 0), u8::from(d.keys & key::JUMP != 0), u8::from(d.keys & key::FORWARD != 0));
        }
    }
}

/// A running body keeps its sprint into a walking jump up a deep top and presses it on the move, at speed, 0.6 m or more
/// before the face; a shallow top is lined up at a walk as before.
#[test]
fn a_running_body_jumps_a_deep_top_at_a_sprint() {
    let (route, ledge) = lift_route();
    let pressed_at = |top: f32| {
        let mut route = Route::new(route.points().to_vec()).with_ledge_top(Vec3::new(8.4, 1.0, 0.0), top);
        let feel = Feel::default();
        let mut ledge = Ledge { lifts: false, ..ledge_copy(&ledge) };
        ledge.reach = 1.6;
        let climb = climb_ledge_urgent(&mut route, &ledge, Vec3::ZERO, yaw_of([1.0, 0.0]), 500, false, 0, feel, false);
        assert!(climb.up, "top {top}: {:?}", climb.poses.last());
        climb.presses.first().map(|&(_, at)| (at.speed, ledge.take_off.x - at.feet.x))
    };
    let (speed, before) = pressed_at(3.5).expect("pressed");
    assert!(speed >= SPRINT_PRESS_SPEED_MS && before >= 0.6, "speed {speed} before {before}");
    let (shallow, _) = pressed_at(1.0).expect("pressed");
    assert!(shallow < SPRINT_PRESS_SPEED_MS, "a shallow top is walked into: {shallow}");
}

fn ledge_copy(l: &Ledge) -> Ledge {
    Ledge { take_off: l.take_off, way: l.way, face: l.face, reach: l.reach, gets_up: l.gets_up, lifts: l.lifts }
}

/// A calm body jumps the same top as it always has, pressed before the face, and tries no lift.
#[test]
fn a_calm_body_jumps_a_low_top() {
    let (mut route, ledge) = lift_route();
    let before = lifts::counts();
    let climb = climb_ledge_urgent(&mut route, &ledge, Vec3::ZERO, yaw_of([1.0, 0.0]), 400, false, 0, Feel::default(), false);
    assert_eq!(climb.presses.len(), 1, "{:?}", climb.presses);
    let (_, at) = climb.presses[0];
    assert!(ledge.take_off.x - at.feet.x >= 0.6, "pressed at least 0.6 m before the face: {at:?}");
    assert!(climb.up);
    let after = lifts::counts();
    assert!(after[3][2] > before[3][2], "a calm jump");
}

/// A body in a fight jumps too.
#[test]
fn a_fight_lift_switched_off_is_a_jump() {
    let (mut route, ledge) = lift_route();
    let climb = climb_ledge_urgent(&mut route, &ledge, Vec3::ZERO, yaw_of([1.0, 0.0]), 400, false, 0, Feel::default(), true);
    assert_eq!(climb.presses.len(), 1, "{:?}", climb.presses);
    assert!(climb.up);
}

/// [A364 P6] Whether a walking jump's frozen walk and air control get it to its landing ([`walk_jump_lands`]): at rest at a 0.9 m
/// face the hop clears the top at frame 12 and the control's last steps carry it 0.3 m on (a landing 0.4 m past the take-off: up;
/// 1.2 m: short); walking at 3.5 m/s it is held at the face while under the top and goes on over it; a level gap of 2 m needs about
/// 2 m/s; a 1.0 m top is never cleared by the short clip (0.998 m).
#[test]
fn a_walking_jump_lands_only_with_the_walk_that_carries_it() {
    assert!(walk_jump_lands(0.0, 0.0, 0.4, 0.9));
    assert!(!walk_jump_lands(0.0, 0.0, 1.2, 0.9));
    assert!(walk_jump_lands(3.5, 0.3, 1.2, 0.9));
    assert!(!walk_jump_lands(1.0, 0.0, 2.0, 0.0));
    assert!(walk_jump_lands(3.0, 0.0, 2.0, 0.0));
    // A +1.00 box from a stand (mounted 12 of 12 in the game): over at the steps' highest root, then a quarter of the clip's travel
    // ([A364] the carry of a standstill) and the air control: 0.46 m on.
    assert!(walk_jump_lands(0.0, 0.0, 0.4, 1.0));
    assert!(!walk_jump_lands(0.0, 0.0, 1.0, 1.0));
}

/// A sprint-band ledge jump (1.2 m, over the walk jump's 1.09) of a body that starts at the take-off, at rest:
/// the body backs off for a run-up and presses only at speed with the sprint held.
#[test]
fn a_band_jump_is_not_pressed_at_a_walk_with_the_gate() {
    let p = |x: f32, y: f32, jump: bool| Waypoint {
        at: Vec3::new(x, y, 0.0),
        node: 0,
        jump: jump.then_some(ledge_to(y)),
        low: false,
    };
    let ledge = Ledge {
        take_off: Vec3::new(8.0, 0.0, 0.0),
        way: [1.0, 0.0],
        face: 0.2,
        reach: 1.5,
        gets_up: true,
        lifts: false,
    };
    let mut route = Route::new(vec![p(0.0, 0.0, false), p(8.0, 0.0, false), p(8.4, 1.2, true), p(14.0, 1.2, false)]);
    let before = band_jumps::counts();
    let on = climb_ledge_feel(&mut route, &ledge, Vec3::new(8.0, 0.0, 0.0), yaw_of([1.0, 0.0]), 600, false, 0, Feel::default());
    assert!(!on.presses.is_empty(), "it runs up and jumps: {:?}", on.poses.last());
    assert!(on.presses.iter().all(|(_, at)| at.speed >= SPRINT_PRESS_SPEED_MS), "{:?}", on.presses);
    assert!(on.gates.iter().all(Option::is_none), "pressed at speed with the sprint: no gate, {:?}", on.gates);
    let after = band_jumps::counts();
    let refusals = band_jumps::Slot::RefusedSlow as usize..=band_jumps::Slot::RefusedDirection as usize;
    assert!(after[refusals.clone()].iter().sum::<u64>() > before[refusals].iter().sum::<u64>(), "the slow arrival was refused");
    assert!(on.up, "{:?}", on.poses.last());
}

/// A link the grid labels a sprint jump (1.07 m, over the grid's cap, under the walk jump's 1.09) is in the band,
/// run up to and pressed only at speed with the sprint held.
#[test]
fn a_link_the_grid_calls_a_sprint_jump_is_in_the_band_whatever_its_rise() {
    let p = |x: f32, y: f32, jump: bool| Waypoint {
        at: Vec3::new(x, y, 0.0),
        node: 0,
        jump: jump.then_some(ledge_to(y)),
        low: false,
    };
    let ledge = Ledge { take_off: Vec3::new(8.0, 0.0, 0.0), way: [1.0, 0.0], face: 0.2, reach: 1.2, gets_up: true, lifts: false };
    let mut route = Route::new(vec![p(0.0, 0.0, false), p(8.0, 0.0, false), p(8.4, 1.07, true), p(14.0, 1.07, false)]);
    assert_eq!(route.points()[2].jump, Some(Leap::SprintLedge));
    let new = climb_ledge_feel(&mut route, &ledge, Vec3::new(8.0, 0.0, 0.0), yaw_of([1.0, 0.0]), 600, false, 0, Feel::default());
    assert!(!new.presses.is_empty(), "it runs up and jumps: {:?}", new.poses.last());
    assert!(new.presses.iter().all(|(_, at)| at.speed >= SPRINT_PRESS_SPEED_MS), "{:?}", new.presses);
}

/// At a band jump's take-off at speed with the sprint held, a block the client's `can_sprint` says (aiming here) holds
/// the press, backs the body off (a try spent) and is counted by its reason; the lining up keeps the sprint.
#[test]
fn a_band_jump_waits_for_what_can_sprint_asks_and_is_given_up_after_the_refusals() {
    let p = |x: f32, y: f32, jump: bool| Waypoint {
        at: Vec3::new(x, y, 0.0),
        node: 0,
        jump: jump.then_some(ledge_to(y)),
        low: false,
    };
    let route = || Route::new(vec![p(0.0, 0.0, false), p(8.0, 0.0, false), p(8.4, 1.2, true), p(14.0, 1.2, false)]);
    let run = |block: Option<SprintBlock>| {
        let mut rng = Rng::new(3);
        let mut motor = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
        let mut route = route();
        let mut keys = Vec::new();
        let mut walked = Walked::OnTheWay;
        for _ in 0..3 {
            motor.gait.walking = true;
            motor.gait.sprinting = true;
            motor.gait.facing_ticks = 100;
            let pose = Pose {
                feet: Vec3::new(8.0, 0.0, 0.0),
                yaw: yaw_of([1.0, 0.0]),
                speed: 5.0,
                velocity: [5.0, 0.0],
                sprint_block: block,
                ..Default::default()
            };
            for _ in 0..30 {
                let (decision, w) = motor.walk(&mut route, &pose, 5.0, |_| true);
                keys.push(decision.keys);
                walked = w;
            }
        }
        (keys, walked, motor.keeps_sprint())
    };
    let before = band_jumps::counts();
    let (open, _, keeps) = run(None);
    assert!(open.iter().any(|k| k & key::JUMP != 0), "at speed, no block: it jumps");
    let (blocked, _, _) = run(Some(SprintBlock::Aiming));
    assert!(blocked.iter().all(|k| k & key::JUMP == 0), "aiming: no sprint jump");
    let after = band_jumps::counts();
    let aiming = band_jumps::Slot::RefusedAiming as usize;
    assert!(after[aiming] > before[aiming], "counted as aiming: {after:?}");
    assert!(keeps, "the sprint is kept for the lining up");
}

/// A sprint gap link's lining up keeps the sprint.
#[test]
fn a_sprint_gap_keeps_the_sprint_through_the_lining_up() {
    let p = |x: f32, y: f32, z: f32, jump: bool| Waypoint {
        at: Vec3::new(x, y, z),
        node: 0,
        jump: jump.then_some(Leap::SprintGap(SprintPress { lead: mapdata::PressLead::from_metres(0.5), share: mapdata::Share::FULL, walk: None, aim: PressAim::STRAIGHT, after: AfterLanding::LetGo, way: None })),
        low: false,
    };
    let mut rng = Rng::new(3);
    let mut motor = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
    let mut route =
        Route::new(vec![p(0.0, 0.0, 20.0, false), p(0.0, 0.0, 0.0, false), p(3.0, -1.7, 0.0, true), p(6.0, -1.7, 0.0, false)]);
    motor.gait.walking = true;
    motor.gait.sprinting = true;
    let pose = Pose { feet: Vec3::new(0.0, 0.0, 2.0), yaw: yaw_of([0.0, -1.0]), speed: 5.0, ..Default::default() };
    motor.walk(&mut route, &pose, 5.0, |_| true);
    assert_eq!((motor.lining_up(), motor.keeps_sprint()), (true, true));
}

/// With the reckoned bar the sprint is let go of at the empty bar and kept let go of until the bar is over 20,
/// and for a sprint jump ahead that the bar could not pay (the sprint to it, its run-up, the jump, a margin);
/// without the gauge, or with the bar full, it goes on.
#[test]
fn the_sprint_is_let_go_of_by_the_reckoned_bar() {
    use crate::v026g::bots::stamina::{Gauge, Rates};
    let p = |x: f32, y: f32, jump: bool| Waypoint {
        at: Vec3::new(x, y, 0.0),
        node: 0,
        jump: jump.then_some(ledge_to(y)),
        low: false,
    };
    let route = Route::new(vec![p(0.0, 0.0, false), p(20.0, 0.0, false), p(20.4, 1.2, true), p(40.0, 1.2, false)]);
    let sprinting_after = |gauge: Option<Gauge>, tired: bool| {
        let mut rng = Rng::new(3);
        let mut motor = Motor::new(Feel::default(), &mut rng);
        motor.gait.sprinting = true;
        motor.bar.tired = tired;
        motor.bar.gauge = gauge;
        motor.sprint_by_the_bar(&route, 0.0);
        motor.gait.sprinting
    };
    let bar = |value: f32, low: bool| Some(Gauge { value, low, rates: Rates::LIGHT });
    assert!(sprinting_after(None, false), "no gauge: as before");
    assert!(sprinting_after(bar(100.0, false), false), "a full bar pays the 20 m, the run-up and the jump");
    assert!(!sprinting_after(bar(30.0, false), false), "30 - 22 is under the jump and the margin");
    assert!(!sprinting_after(bar(2.0, false), false), "empty for the sprint");
    assert!(!sprinting_after(bar(0.0, true), false), "locked out");
    assert!(!sprinting_after(bar(10.0, false), true), "tired until the bar is over 20");
    // The jump 20 m on is a sprint jump (1.2 m): with a walk jump (0.5 m) it wants no run-up.
    let walk = Route::new(vec![p(0.0, 0.0, false), p(20.0, 0.0, false), p(20.4, 0.5, true), p(40.0, 0.5, false)]);
    let mut rng = Rng::new(3);
    let mut motor = Motor::new(Feel::default(), &mut rng);
    motor.gait.sprinting = true;
    motor.bar.gauge = bar(40.0, false);
    motor.sprint_by_the_bar(&walk, 0.0);
    assert!(motor.gait.sprinting, "40 - 20 pays a walk jump and the margin");
}

/// The life's reserve (`pace.reserve`) moves the lockout's 3 and 20: the sprint is let go of at the drawn stop, not taken up
/// again before the bar is over stop + gap, and the draw is a life's own (two lives, two numbers; the same seed, the same).
#[test]
fn the_sprint_is_let_go_of_at_the_lifes_reserve_and_taken_up_over_its_gap() {
    use crate::v026g::bots::stamina::{Gauge, Rates};
    use crate::v026g::bots::tuning::Reserve;
    use crate::v026g::bots::tuning::Span;
    let route = Route::new(vec![
        Waypoint { at: Vec3::new(0.0, 0.0, 0.0), node: 0, jump: None, low: false },
        Waypoint { at: Vec3::new(60.0, 0.0, 0.0), node: 0, jump: None, low: false },
    ]);
    let bar = |value: f32| Some(Gauge { value, low: false, rates: Rates::LIGHT });
    let after = |reserve: Option<(f32, f32)>, value: f32, tired: bool| {
        let mut rng = Rng::new(3);
        let mut motor = Motor::new(Feel::default(), &mut rng);
        motor.gait.sprinting = true;
        motor.bar.tired = tired;
        motor.bar.reserve = reserve;
        motor.bar.gauge = bar(value);
        motor.sprint_by_the_bar(&route, 0.0);
        (motor.gait.sprinting, motor.released_by_bar())
    };
    let reserve = Some((20.0, 45.0));
    assert_eq!(after(None, 15.0, false), (true, false), "the old lockout: 15 is over the 3");
    assert_eq!(after(reserve, 15.0, false), (false, true), "under the stop of 20");
    assert_eq!(after(reserve, 30.0, true), (false, true), "tired until the bar is over 45");
    assert_eq!(after(reserve, 50.0, true), (true, false), "back over the start");
    assert_eq!(after(reserve, 30.0, false), (true, false), "between: sprinting goes on");
    // The draw: inside the spans, repeatable, and a life's own.
    let tuning = Reserve { stop: Span::of(10.0, 25.0), gap: Span::of(15.0, 30.0) };
    let draw = |seed: u64| {
        let mut rng = Rng::new(seed);
        let mut motor = Motor::new(Feel::default(), &mut Rng::new(1));
        motor.reserve_for_life(Some(&tuning), &mut rng);
        motor.bar.reserve.expect("drawn")
    };
    let (stop, start) = draw(5);
    assert!((10.0..25.0).contains(&stop) && (stop + 15.0..stop + 30.0).contains(&start), "{stop} {start}");
    assert_eq!(draw(5), (stop, start));
    assert_ne!(draw(6), (stop, start));
    let mut none = Motor::new(Feel::default(), &mut Rng::new(1));
    none.reserve_for_life(None, &mut Rng::new(5));
    assert_eq!(none.bar.reserve, None);
}

/// A sprint-band press is aligned when the body's speed along the jump's way is the press speed or more, within 30
/// degrees of it: 5 m/s straight on is, 5 m/s at 45 degrees (3.5 along) is not, and 4.2 m/s straight on is.
#[test]
fn a_band_press_needs_the_run_along_the_jumps_way() {
    let way = [1.0, 0.0];
    assert!(press_aligned([5.0, 0.0], way));
    assert!(press_aligned([4.2, 0.0], way));
    let d45 = 5.0 * std::f32::consts::FRAC_1_SQRT_2;
    assert!(!press_aligned([d45, d45], way), "3.5 m/s of 5 along the way");
    let d25 = 25.0_f32.to_radians();
    assert!(press_aligned([5.0 * d25.cos(), 5.0 * d25.sin()], way), "25 degrees, 4.5 along");
    let d35 = 35.0_f32.to_radians();
    assert!(!press_aligned([6.0 * d35.cos(), 6.0 * d35.sin()], way), "35 degrees is over the 30");
    assert!(!press_aligned([3.9, 0.0], way), "too slow");
}

/// A tired body does not take the sprint up to walk into a sprint jump (it walks, the bar comes back); a rested one
/// does. A sprint gap link's own run is priced like a ledge's run-up: a bar that pays the way to the gap but not
/// its run lets the sprint go.
#[test]
fn a_tired_body_walks_into_a_sprint_jump_and_a_gap_run_is_priced() {
    use crate::v026g::bots::stamina::{Gauge, Rates};
    let ledge = |tired_bar: f32| {
        let p = |x: f32, y: f32, jump: bool| Waypoint {
            at: Vec3::new(x, y, 0.0),
            node: 0,
            jump: jump.then_some(ledge_to(y)),
            low: false,
        };
        let mut rng = Rng::new(3);
        let mut motor = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
        motor.bar.gauge = Some(Gauge { value: tired_bar, low: false, rates: Rates::LIGHT });
        motor.gait.walking = true;
        let mut route = Route::new(vec![p(0.0, 0.0, false), p(8.0, 0.0, false), p(8.4, 1.2, true), p(14.0, 1.2, false)]);
        let pose = Pose { feet: Vec3::new(6.0, 0.0, 0.0), yaw: yaw_of([1.0, 0.0]), speed: 4.0, ..Default::default() };
        motor.walk(&mut route, &pose, 5.0, |_| true);
        motor.gait.sprinting
    };
    assert!(ledge(100.0), "a full bar: the sprint is taken up for the sprint jump");
    assert!(!ledge(2.0), "a spent bar: it walks");
    let gap = |bar: f32| {
        let p = |x: f32, jump: bool| Waypoint {
            at: Vec3::new(x, if jump { -1.7 } else { 0.0 }, 0.0),
            node: 0,
            jump: jump.then_some(Leap::SprintGap(SprintPress { lead: mapdata::PressLead::from_metres(0.5), share: mapdata::Share::FULL, walk: None, aim: PressAim::STRAIGHT, after: AfterLanding::LetGo, way: None })),
            low: false,
        };
        let route = Route::new(vec![p(-20.0, false), p(0.0, false), p(3.0, true), p(6.0, false)]);
        let mut rng = Rng::new(3);
        let mut motor = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
        motor.gait.sprinting = true;
        motor.bar.gauge = Some(Gauge { value: bar, low: false, rates: Rates::LIGHT });
        motor.sprint_by_the_bar(&route, 19.5);
        motor.gait.sprinting
    };
    // 0.5 m to the take-off: the way costs 0.5, the gap's 1.5 m run 1.5 more, the jump and its margin 15.
    assert!(gap(18.0), "pays the way, the run and the jump");
    assert!(!gap(16.0), "pays the way and the jump, not the run");
}

/// The sprint is let go of 3 m before the edge of a planned drop, so the body is walked off it;
/// far from the edge, the sprint of a long straight stretch goes on.
#[test]
fn a_planned_drop_is_walked_off_not_sprinted_into_the_air() {
    let p = |x: f32, y: f32| Waypoint { at: Vec3::new(x, y, 0.0), node: 0, jump: None, low: false };
    let route = || Route::new(vec![p(0.0, 0.0), p(20.0, 0.0), p(20.5, -3.0), p(60.0, -3.0)]);
    let keys_at = |x: f32| {
        let mut rng = Rng::new(3);
        let mut motor = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
        motor.gait.walking = true;
        motor.gait.sprinting = true;
        motor.gait.facing_ticks = 100;
        let pose = Pose { feet: Vec3::new(x, 0.0, 0.0), yaw: yaw_of([1.0, 0.0]), speed: 5.0, ..Default::default() };
        motor.walk(&mut route(), &pose, 5.0, |_| true).0.keys
    };
    assert_ne!(keys_at(5.0) & key::SPRINT, 0, "far from the edge the sprint goes on");
    assert_eq!(keys_at(18.0) & key::SPRINT, 0, "3 m from the edge: walked off");
}

/// A planned drop the planner found safe at a sprint is sprinted off (the release is skipped, counted), one it did
/// not is walked off as before; a descent by walk links only (a ramp, stairs: a planner's route with no drop
/// recorded) is no drop, the sprint goes on.
#[test]
fn a_drop_safe_at_a_sprint_is_sprinted_off() {
    let p = |x: f32, y: f32| Waypoint { at: Vec3::new(x, y, 0.0), node: 0, jump: None, low: false };
    let points = vec![p(0.0, 0.0), p(20.0, 0.0), p(20.5, -3.0), p(60.0, -3.0)];
    let keys_at = |safe: bool| {
        let mut route = Route::new(points.clone());
        if safe {
            route = route.with_sprint_safe(vec![Vec3::new(20.5, -3.0, 0.0)]);
        }
        let mut rng = Rng::new(3);
        let mut motor = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
        motor.gait.walking = true;
        motor.gait.sprinting = true;
        motor.gait.facing_ticks = 100;
        let pose = Pose { feet: Vec3::new(18.0, 0.0, 0.0), yaw: yaw_of([1.0, 0.0]), speed: 5.0, ..Default::default() };
        motor.walk(&mut route, &pose, 5.0, |_| true).0.keys
    };
    assert_ne!(keys_at(true) & key::SPRINT, 0, "safe at a sprint: the sprint goes on");
    assert_eq!(keys_at(false) & key::SPRINT, 0, "not known to be safe: walked off");
}

/// A descent by walk links only (a planner's route with no drop recorded: stairs, a ramp, 3 m down in 20 m) is no drop:
/// the sprint goes on along it; a route nothing is known of (made by hand) is released as before.
#[test]
fn a_planned_descent_by_walk_links_keeps_the_sprint_with_drop_walk() {
    let p = |x: f32, y: f32| Waypoint { at: Vec3::new(x, y, 0.0), node: 0, jump: None, low: false };
    let keys_at = |planned: bool| {
        let mut route = Route::new(vec![p(0.0, 0.0), p(20.0, -3.0), p(60.0, -3.0)]);
        if planned {
            route = route.planned_by_walks();
        }
        let mut rng = Rng::new(3);
        let mut motor = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
        motor.gait.walking = true;
        motor.gait.sprinting = true;
        motor.gait.facing_ticks = 100;
        let pose = Pose { feet: Vec3::new(8.0, -1.2, 0.0), yaw: yaw_of([1.0, 0.0]), speed: 5.0, ..Default::default() };
        motor.walk(&mut route, &pose, 5.0, |_| true).0.keys
    };
    assert_ne!(keys_at(true) & key::SPRINT, 0, "a descent by walk links: sprinted");
    assert_eq!(keys_at(false) & key::SPRINT, 0, "nothing known of the route: released as before");
}

/// [A386] A gap link's route: along +x to the take-off at the origin, the landing 3 m on and 1.7 m down.
fn gap_route(leap: Leap) -> Route {
    let p = |x: f32, y: f32, jump: Option<Leap>| Waypoint { at: Vec3::new(x, y, 0.0), node: 0, jump, low: false };
    Route::new(vec![p(-10.0, 0.0, None), p(0.0, 0.0, None), p(3.0, -1.7, Some(leap)), p(6.0, -1.7, None)])
}

/// [A386] One tick of a motor walking `route` with the body at `x` on the link's line facing +x, `speed` m/s along it.
fn gap_tick(motor: &mut Motor, route: &mut Route, x: f32, speed: f32, block: Option<SprintBlock>) -> (u32, Walked) {
    let pose = Pose {
        feet: Vec3::new(x, 0.0, 0.0),
        yaw: yaw_of([1.0, 0.0]),
        speed,
        velocity: [speed, 0.0],
        sprint_block: block,
        ..Default::default()
    };
    let (decision, walked) = motor.walk(route, &pose, 5.0, |_| true);
    (decision.keys, walked)
}

fn sprint_link(walk: Option<GapPress>) -> Leap {
    Leap::SprintGap(SprintPress { lead: mapdata::PressLead::from_metres(0.5), share: mapdata::Share::FULL, walk, aim: PressAim::STRAIGHT, after: AfterLanding::LetGo, way: None })
}

/// [F3] The lead gate ([`lead_off`]): the stored window's span on each side where it has width, today's 0.2 m elsewhere.
#[test]
fn the_lead_gate_reads_the_stored_window_where_it_has_width() {
    use mapdata::grid::gap::{SpeedBand, TakeoffWindow};
    let window = |least: f32, most: f32| TakeoffWindow {
        lead_m: (least, most),
        side_m: (0.15, 0.15),
        turn_rad: (0.1, 0.1),
        aim_side_m: 0.0,
        aim_turn_rad: 0.0,
        speed: SpeedBand::Walk,
        fastest_kit: true,
    };
    let lead = 0.6;
    // None stored: today's 0.2 m either side.
    assert!(!lead_off(0.79, lead, None) && lead_off(0.81, lead, None) && !lead_off(0.41, lead, None) && lead_off(0.39, lead, None));
    // The 0.1 m earlier neighbour lands, the 0.2 m one does not: 0.1 m earlier; later the whole 0.2 m.
    let w = Some(window(0.4, 0.7));
    assert!(!lead_off(0.69, lead, w) && lead_off(0.71, lead, w));
    assert!(!lead_off(0.41, lead, w) && lead_off(0.39, lead, w));
    // No width later (the 0.1 m later neighbour does not land): today's 0.2 m that side, not a knife edge at the lead.
    let w = Some(window(0.6, 0.8));
    assert!(!lead_off(0.41, lead, w) && lead_off(0.39, lead, w) && !lead_off(0.79, lead, w));
}

/// [map 91] [`rest_in_window`]: a slow press's rest point with no line to it (Mamayev Kurgan's rise, the rest 0.4 m behind the
/// take-off on no grid floor, a raised floor 0.2-0.3 m behind) rests at the nearest clear point the rest test takes; none
/// when the window has none; never past the take-off.
#[test]
fn a_rest_with_no_line_is_the_nearest_clear_point_the_rest_test_takes() {
    // The take-off at x 0, the way +x: a point m behind it is at x -m.
    let at = |m: f32| Vec3::new(-m, 0.0, 0.0);
    let flown_window = |p: Vec3| (p.x + 0.4).abs() <= FlownWindow::LEAD_M + 1e-4;
    let floor_to_0_3 = |p: Vec3| -p.x <= 0.3 + 1e-4;
    let rest = rest_in_window(0.4, at, &flown_window, &floor_to_0_3).expect("the raised floor is in the window");
    assert!((rest.x + 0.3).abs() < 1e-4, "the clear point nearest the rest point: {rest:?}");
    // No clear point in the window: none, not a rest the press is not walked up from.
    assert_eq!(rest_in_window(0.4, at, &flown_window, &|p: Vec3| -p.x <= 0.15), None);
    // A clear point the rest test does not take is not a rest.
    assert_eq!(rest_in_window(0.4, at, &|p: Vec3| (p.x + 0.4).abs() <= 0.05, &floor_to_0_3), None);
    // Never past the take-off.
    assert_eq!(rest_in_window(0.1, at, &|_| true, &|p: Vec3| p.x > 0.0), None);
}

/// [A386] [`press_due`]: the key moves the body a step later (`StepInput::Previous`), so the press is the tick whose next
/// step starts nearest the lead: at 5 m/s (0.25 m a step) the ticks from 0.875 m before the lead's point down.
#[test]
fn a_press_is_due_on_the_tick_whose_jump_step_starts_nearest_the_lead() {
    assert!(!press_due(1.4, 0.5, 5.0), "two steps' travel out: the next tick is nearer");
    assert!(press_due(0.87, 0.5, 5.0), "the next step starts 0.12 m past the lead, the one after 0.13 m short of it");
    assert!(press_due(0.5, 0.5, 0.0), "at rest at the lead");
    assert!(!press_due(0.6, 0.5, 0.0), "at rest short of it");
}

/// [A386] A sprint link (`Leap::SprintGap`, `Feel::sprint_gaps`) is run straight along its way from its run-up at a sprint,
/// and pressed on the tick its jump step starts nearest the flown lead, only at the client's sprint jump: sprint held, no
/// block and the last step's speed at or over the body's walk cap (0x33705A). Short of the cap at the press: no key, a
/// back-off. Off: a walking gap jump, no sprint held.
#[test]
fn a_sprint_link_is_run_straight_and_pressed_only_at_the_clients_sprint_jump() {
    let motor = || {
        let mut rng = Rng::new(3);
        let mut motor = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
        motor.gait.walking = true;
        motor
    };
    // On the line 2 m before the take-off at a sprint: forward and sprint, no press yet.
    let (run, _) = gap_tick(&mut motor(), &mut gap_route(sprint_link(None)), -2.0, 5.0, None);
    assert_eq!(run & (key::FORWARD | key::SPRINT), key::FORWARD | key::SPRINT, "run straight at a sprint: {run:#x}");
    assert_eq!(run & key::JUMP, 0, "not yet");
    // 0.85 m before the take-off at 5 m/s: the next step starts 0.6 m before it, nearest the lead 0.5: the press.
    let (press, _) = gap_tick(&mut motor(), &mut gap_route(sprint_link(None)), -0.85, 5.0, None);
    assert_ne!(press & key::JUMP, 0, "pressed: {press:#x}");
    // The same place under the body's walk cap (3.5 m/s at level 1): the client would play the short jump: no press.
    let mut slow = motor();
    let (short, _) = gap_tick(&mut slow, &mut gap_route(sprint_link(None)), -0.6, 3.0, None);
    assert_eq!(short & key::JUMP, 0, "under the cap: no press: {short:#x}");
    assert!(slow.route_jump.jump_try.is_some_and(|t| t.back && t.tries == 1), "backed off, the try spent");
    // A body of a faster kit (level 1.1: cap 3.85 m/s) at 3.7 m/s: under its own cap.
    let mut fast_kit = motor();
    let pose = Pose {
        feet: Vec3::new(-0.6, 0.0, 0.0),
        yaw: yaw_of([1.0, 0.0]),
        speed: 3.7,
        velocity: [3.7, 0.0],
        walk_cap: WalkCap::of_level(1.1),
        ..Default::default()
    };
    fast_kit.gait.sprinting = true;
    assert_eq!(fast_kit.walk(&mut gap_route(sprint_link(None)), &pose, 5.0, |_| true).0.keys & key::JUMP, 0, "under its own cap");
}

/// [A386] A sprint link the client refuses now (`can_sprint` 0x2DBF40: here a reload) is pressed by its walking press when
/// the link has one (A385-FORMAT §5), with no sprint; with none it is refused ([`Walked::JumpRefused`]), no try spent.
#[test]
fn a_refused_sprint_link_takes_its_walking_press_or_is_refused() {
    let walk = GapPress { lead: mapdata::PressLead::from_metres(0.8), walk: WalkPress::Cap, share: mapdata::Share::landed(9), aim: PressAim::STRAIGHT, way: None };
    let mut rng = Rng::new(3);
    let mut motor = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
    motor.gait.walking = true;
    let reload = Some(SprintBlock::Reloading);
    // At the walk cap, the walking press's next step 0.8 m before the take-off: pressed, no sprint.
    let (keys, walked) = gap_tick(&mut motor, &mut gap_route(sprint_link(Some(walk))), -1.0, 3.5, reload);
    assert_eq!(walked, Walked::OnTheWay);
    assert_ne!(keys & key::JUMP, 0, "the walking press: {keys:#x}");
    assert_eq!(keys & key::SPRINT, 0, "no sprint: {keys:#x}");
    // No walking press: refused at once, nothing pressed, no try counted.
    let mut rng = Rng::new(3);
    let mut motor = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
    motor.gait.walking = true;
    let (keys, walked) = gap_tick(&mut motor, &mut gap_route(sprint_link(None)), -2.0, 5.0, reload);
    assert_eq!(walked, Walked::JumpRefused(Vec3::ZERO));
    assert_eq!(keys, 0);
    assert!(motor.route_jump.jump_try.is_none_or(|t| t.tries == 0), "no try spent");
}

/// [A386] A gap link's landing stays as flown: after the press the reckoned body goes into the air; on its first step on the
/// ground the move keys and the sprint are let go until it is at rest, then the walk goes on. A route going on on the same
/// top is walked on at once.
#[test]
fn a_route_jumps_landing_lets_go_until_at_rest_then_walks_on() {
    let walk = Leap::Gap(GapPress { lead: mapdata::PressLead::from_metres(0.5), walk: WalkPress::Cap, share: mapdata::Share::FULL, aim: PressAim::STRAIGHT, way: None });
    let run = |route_on_top: bool| {
        let p = |x: f32, y: f32, jump: Option<Leap>| Waypoint { at: Vec3::new(x, y, 0.0), node: 0, jump, low: false };
        // The landing 3 m on, 1.7 m down; the next corner on its top, or a drop 2 m lower.
        let next = if route_on_top { p(6.0, -1.7, None) } else { p(6.0, -3.7, None) };
        let mut route = Route::new(vec![p(-10.0, 0.0, None), p(0.0, 0.0, None), p(3.0, -1.7, Some(walk)), next]);
        let mut rng = Rng::new(3);
        let mut motor = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
        motor.gait.walking = true;
        let pose = |x: f32, y: f32, speed: f32, footing: Footing| Pose {
            feet: Vec3::new(x, y, 0.0),
            yaw: yaw_of([1.0, 0.0]),
            speed,
            velocity: [speed, 0.0],
            footing,
            ..Default::default()
        };
        let (press, _) = motor.walk(&mut route, &pose(-0.7, 0.0, 3.5, Footing::Ground), 5.0, |_| true);
        assert_ne!(press.keys & key::JUMP, 0, "pressed: {:#x}", press.keys);
        motor.decision.clock += 1;
        motor.walk(&mut route, &pose(0.5, 0.3, 3.5, Footing::Air), 5.0, |_| true);
        motor.decision.clock += 1;
        let (landed, _) = motor.walk(&mut route, &pose(3.0, -1.7, 2.0, Footing::Ground), 5.0, |_| true);
        // [utd] While it lets go the lip guard, the landing brake and the watches leave it be (`Motor::letting_go`).
        let settling = motor.letting_go();
        motor.decision.clock += 1;
        let (rest, _) = motor.walk(&mut route, &pose(3.1, -1.7, 0.0, Footing::Ground), 5.0, |_| true);
        (landed.keys, rest.keys, settling, motor.letting_go())
    };
    let moves = key::FORWARD | key::BACK | key::LEFT | key::RIGHT | key::SPRINT;
    // [utd] The same with the route going on along the landing's top: let go until at rest, then walked on (v54's replays:
    // walked on at once and braked by the lip guard, 28 of 44 came back down; let go, all 44 stay).
    for route_on_top in [false, true] {
        let (landed, rest, settling, after) = run(route_on_top);
        assert_eq!(landed & moves, 0, "let go on landing (route on top {route_on_top}): {landed:#x}");
        assert!(settling, "the let-go landing is left be (route on top {route_on_top})");
        assert_ne!(rest & moves, 0, "at rest: walks on (route on top {route_on_top}): {rest:#x}");
        assert!(!after, "at rest it is the walk's again (route on top {route_on_top})");
    }
}

/// [due hold] A flown gap press held past its lead by the due test's other terms is told once at its press: its lead, the
/// ticks it was held and by which terms, where it was first due and where it went (logging only).
#[test]
fn a_gap_press_held_past_its_lead_is_told_at_its_press() {
    let held = DueHeld { take_off: Vec3::new(15.0, 2.0, 26.5), lead: 1.2, first_before: 1.25, since: 100, ticks: [0, 0, 0, 7, 2] };
    let line = held.line(0.05, 2.16, 109);
    assert!(line.contains("due at its lead 1.20 m held 9 ticks (not facing 7, resting 2)"), "{line}");
    assert!(line.contains("from 1.25 m before its take-off") && line.contains("pressed at 0.05 m, 2.16 m/s"), "{line}");
    assert!(!line.contains("not lined"), "a term that held no tick is not named: {line}");
}

/// [A386 R83/R94] An aimed press is lined up on the flight's own line: the point `lead` back from [`aimed_line`]'s origin is
/// `controller::jump::press_point` with the aim's side, and its way is the flight's heading (the link's way turned `turn`
/// counter-clockwise); a straight press keeps the link's take-off and way.
#[test]
fn an_aimed_press_is_lined_up_on_the_flights_own_line() {
    let take_off = Vec3::new(10.0, 2.0, -4.0);
    let way = [0.6, 0.8];
    let straight = Leap::Gap(GapPress { lead: mapdata::PressLead::from_metres(1.2), walk: WalkPress::Cap, share: mapdata::Share::FULL, aim: PressAim::STRAIGHT, way: None });
    assert_eq!(aimed_line(take_off, way, straight), (take_off, way));
    let aim = PressAim::new(-6, 4).expect("within the record's steps");
    let lead = mapdata::PressLead::from_metres(1.2);
    let aimed = Leap::SprintGap(SprintPress { lead, share: mapdata::Share::FULL, walk: None, aim, after: AfterLanding::LetGo, way: None });
    let (origin, heading) = aimed_line(take_off, way, aimed);
    let n = mapdata::controller::jump::Neighbour { lead: 0.0, side: aim.side_m(), turn: aim.turn_rad(), dy: 0.0, fastest: false };
    let flown = mapdata::controller::jump::press_point(take_off, (way[0], way[1]), lead.metres(), n);
    let pressed = Vec3::new(origin.x - heading[0] * lead.metres(), origin.y, origin.z - heading[1] * lead.metres());
    assert!(pressed.distance_xz(flown) < 1e-5 && (pressed.y - flown.y).abs() < 1e-6, "the press point is the flight's: {pressed:?} {flown:?}");
    let (sin, cos) = aim.turn_rad().sin_cos();
    let turned = [way[0] * cos - way[1] * sin, way[0] * sin + way[1] * cos];
    assert!((heading[0] - turned[0]).abs() < 1e-6 && (heading[1] - turned[1]).abs() < 1e-6, "the flight's heading: {heading:?}");
    assert!((aim.side_m() + 0.3).abs() < 1e-6 && (aim.turn_rad() - 0.2).abs() < 1e-6, "R83's aim in steps of 0.05");
    // #1899's widened set: walking leads down to 0.01 (a walk at the take-off is stored so, 0 being the walk-off's code) and
    // the aims (+-6, +-6), (+-3, +-4), (+-3, +-6): the same press point and heading as the flyer's at every one.
    for lead in [0.01, 0.1, 0.3] {
        let lead = mapdata::PressLead::from_metres(lead);
        for (side, turn) in [(6, 6), (-6, -6), (6, -6), (3, 4), (-3, -4), (3, -6), (-3, 6)] {
            let aim = PressAim::new(side, turn).expect("within the record's steps");
            let leap = Leap::Gap(GapPress { lead, walk: WalkPress::Cap, share: mapdata::Share::FULL, aim, way: None });
            let (origin, heading) = aimed_line(take_off, way, leap);
            let n = mapdata::controller::jump::Neighbour { lead: 0.0, side: aim.side_m(), turn: aim.turn_rad(), dy: 0.0, fastest: false };
            let flown = mapdata::controller::jump::press_point(take_off, (way[0], way[1]), lead.metres(), n);
            let pressed = Vec3::new(origin.x - heading[0] * lead.metres(), origin.y, origin.z - heading[1] * lead.metres());
            assert!(pressed.distance_xz(flown) < 1e-5, "lead {} aim {side} {turn}: {pressed:?} {flown:?}", lead.metres());
            assert!((heading[0].hypot(heading[1]) - 1.0).abs() < 1e-5, "a unit heading");
        }
    }
}

/// [A386] A flown press is pressed only within the offsets the grid flew it over (`jump::neighbourhood`): its jump's first
/// step within the lead's ±0.2 m, the feet within 0.15 m of the line; the window is the flyer's own constants.
#[test]
fn a_flown_press_is_pressed_only_within_its_flown_window() {
    assert_eq!(FlownWindow::LEAD_M, 0.2);
    assert_eq!(FlownWindow::SIDE_M, mapdata::controller::jump::NEIGHBOUR_SIDE_M);
    assert_eq!(FlownWindow::TURN_RAD, mapdata::controller::jump::NEIGHBOUR_TURN_RAD);
    let ahead = |before: f32, side: f32| Ahead {
        aim: Vec3::ZERO,
        lined: true,
        way: [1.0, 0.0],
        before,
        side,
        going: true,
        end: None,
        stand: false,
        let_go: false,
        leap: Leap::Gap(GapPress {
            lead: mapdata::PressLead::from_metres(0.4),
            walk: WalkPress::Slow(0),
            share: mapdata::Share::landed(14),
            aim: PressAim::STRAIGHT,
            way: None,
        }),
        approach: Approach::Walk,
        rise: 1.1,
        take_off_above: 0.0,
        lead_m: 0.0,
        least_m: 0.0,
        run_up: 0.4,
        span: 0.5,
        cast: None,
    };
    let pose = Pose::default();
    // A standing jump flown 0.4 m before the take-off: from rest at 0.25 to 0.55 it is in the window ...
    assert_eq!(flown_press_off(&ahead(0.25, 0.0), &pose, 0.0), None);
    assert_eq!(flown_press_off(&ahead(0.55, 0.1), &pose, 0.0), None);
    // ... at 0.17 or 0.64 (map 7's presses) it is not, nor 0.2 m off the line.
    assert_eq!(flown_press_off(&ahead(0.17, 0.0), &pose, 0.0), Some(FlownOff::Lead));
    assert_eq!(flown_press_off(&ahead(0.64, 0.0), &pose, 0.0), Some(FlownOff::Lead));
    assert_eq!(flown_press_off(&ahead(0.4, 0.2), &pose, 0.0), Some(FlownOff::Side));
    // A walking press at the cap: the jump's first step starts a step's travel on (0.575 m now at 3.5 m/s: 0.4 m).
    let walking = |before: f32| Ahead {
        leap: Leap::Gap(GapPress { lead: mapdata::PressLead::from_metres(0.4), walk: WalkPress::Cap, share: mapdata::Share::landed(14), aim: PressAim::STRAIGHT, way: None }),
        ..ahead(before, 0.0)
    };
    let cap = pose.walk_cap.ms();
    assert_eq!(flown_press_off(&walking(0.4 + cap * TICK_S), &pose, cap), None);
    assert_eq!(flown_press_off(&walking(0.1), &pose, cap), Some(FlownOff::Lead), "arrived past its lead");
    // Not flown: not asked.
    let ledge = Ahead { leap: Leap::Ledge, ..ahead(0.0, 0.5) };
    assert_eq!(flown_press_off(&ledge, &pose, 0.0), None);
}

/// [A386] A gap or rim link is pressed only as the grid flew it ([`flown_press_off`]): a slow press of k steps under its
/// walk-up's step k + 1 ((k + 1) / 6 of the cap), and any flown press with the feet within the flight's run-up height of the
/// take-off. Off it: no key, a back-off. A ledge or an unflown gap link is not asked.
#[test]
fn a_gap_link_is_pressed_only_at_its_flown_speed_and_height() {
    let ahead = |leap: Leap, take_off_above: f32| Ahead {
        aim: Vec3::ZERO,
        lined: true,
        way: [1.0, 0.0],
        before: 0.1,
        side: 0.0,
        going: true,
        end: None,
        stand: false,
        let_go: false,
        leap,
        approach: Approach::Walk,
        rise: 2.0,
        take_off_above,
        lead_m: 0.0,
        least_m: 0.0,
        run_up: 0.2,
        span: 0.5,
        cast: None,
    };
    let slow = |k: u8, share: mapdata::Share| {
        Leap::Gap(GapPress { lead: mapdata::PressLead::from_metres(0.1), walk: WalkPress::Slow(k), share, aim: PressAim::STRAIGHT, way: None })
    };
    let pose = Pose::default();
    let flown = mapdata::Share::landed(9);
    // Step 2 of the walk-up is 2 / 6 of 3.5 m/s: under 3 / 6 (1.75) it is the flown press.
    assert_eq!(flown_press_off(&ahead(slow(2, flown), 0.0), &pose, 1.2), None);
    assert_eq!(flown_press_off(&ahead(slow(2, flown), 0.0), &pose, 2.5), Some(FlownOff::Fast));
    // A standing jump: under 1 / 6 of the cap.
    assert_eq!(flown_press_off(&ahead(slow(0, flown), 0.0), &pose, 0.2), None);
    assert_eq!(flown_press_off(&ahead(slow(0, flown), 0.0), &pose, 2.8), Some(FlownOff::Fast));
    // [utd] A press flown at the cap: at the walk-up's end, not under its step 5 (5 / 6 of the cap).
    let cap = Leap::Gap(GapPress { lead: mapdata::PressLead::from_metres(0.1), walk: WalkPress::Cap, share: flown, aim: PressAim::STRAIGHT, way: None });
    let cap_ms = pose.walk_cap.ms();
    assert_eq!(flown_press_off(&ahead(cap, 0.0), &pose, cap_ms), None);
    assert_eq!(flown_press_off(&ahead(cap, 0.0), &pose, 5.0 / 6.0 * cap_ms), None);
    assert_eq!(flown_press_off(&ahead(cap, 0.0), &pose, 2.2), Some(FlownOff::Slow), "v54's 2.2-2.9 m/s presses of cap links");
    // The feet 0.57 m under the take-off: no flight starts there.
    assert_eq!(flown_press_off(&ahead(slow(2, flown), 0.57), &pose, 1.0), Some(FlownOff::Height));
    // Not flown: not asked.
    assert_eq!(flown_press_off(&ahead(slow(2, mapdata::Share::UNFLOWN), 0.57), &pose, 3.0), None);
    assert_eq!(flown_press_off(&ahead(Leap::Ledge, 0.57), &pose, 3.0), None);
    // In a motor: a fast arrival at a standing jump's point is no press, and the walk-up starts again from rest.
    let mut rng = Rng::new(3);
    let mut motor = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
    motor.gait.walking = true;
    let mut route = gap_route(slow(0, flown));
    let (keys, _) = gap_tick(&mut motor, &mut route, -0.1, 0.0, None);
    assert_ne!(keys & key::JUMP, 0, "at rest at its point: the standing jump");
    let mut rng = Rng::new(3);
    let mut motor = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
    motor.gait.walking = true;
    let mut route = gap_route(slow(0, flown));
    // Once at rest on the line, then away off it, then back at its point at 2.8 m/s: no press.
    gap_tick(&mut motor, &mut route, -0.1, 0.0, None);
    motor.route_jump.jump_try.as_mut().expect("a try").pressed = None;
    motor.route_jump.jump_try.as_mut().expect("a try").walk_up = WalkUp::Walking;
    let (keys, _) = gap_tick(&mut motor, &mut route, -0.1, 2.8, None);
    assert_eq!(keys & key::JUMP, 0, "too fast for the standing jump: {keys:#x}");
}

/// [fix-move, owner-16 row 29] A plain jump link 0.9 m up (no press stored) is walked to its point [`LEDGE_STAND_LEAD_M`]
/// before the take-off, stood at until the body is at rest (no move key, no press), and pressed from the stand; one over the
/// standing jump's top keeps the walking jump (no stand).
#[test]
fn a_plain_ledge_up_to_the_standing_top_is_pressed_from_a_stand() {
    let route_up = |rise: f32| {
        let p = |x: f32, y: f32, jump: Option<Leap>| Waypoint { at: Vec3::new(x, y, 0.0), node: 0, jump, low: false };
        Route::new(vec![p(-10.0, 0.0, None), p(0.0, 0.0, None), p(0.5, rise, Some(Leap::Ledge)), p(5.0, rise, None)])
    };
    let fresh = || {
        let mut rng = Rng::new(3);
        let mut motor = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
        motor.gait.walking = true;
        motor
    };
    let mut motor = fresh();
    let mut route = route_up(0.9);
    let (keys, _) = gap_tick(&mut motor, &mut route, -LEDGE_STAND_LEAD_M, 2.0, None);
    assert_eq!(keys & (key::FORWARD | key::JUMP), 0, "at its point, still moving: stands: {keys:#x}");
    let (keys, _) = gap_tick(&mut motor, &mut route, -LEDGE_STAND_LEAD_M, 0.0, None);
    assert_ne!(keys & key::JUMP, 0, "at rest at its point: the standing press: {keys:#x}");
    // Past the leads the exe landed from a stand (0-0.5 m): no stand there, the body comes back to its point.
    let mut motor = fresh();
    let mut route = route_up(0.9);
    let (keys, _) = gap_tick(&mut motor, &mut route, 0.1, 0.0, None);
    assert_eq!(keys & key::JUMP, 0, "past the take-off at rest: no press: {keys:#x}");
    // Over the standing jump's top: the walking jump's approach, no stand short of the face.
    assert!(1.05 > STANDING_JUMP_M && 1.05 <= mapdata::Body::default().max_jump);
    let mut motor = fresh();
    let mut route = route_up(1.05);
    let (keys, _) = gap_tick(&mut motor, &mut route, -LEDGE_STAND_LEAD_M, 2.0, None);
    assert_ne!(keys & key::FORWARD, 0, "a 1.05 m ledge is walked into: {keys:#x}");
}

/// [A386] A slow link (`WalkPress::Slow`, `jump::Kind::Slow`) is walked to its run-up point (its walk-up from a stand before
/// the lead), stood at until the body is at rest (no move key), then walked up and pressed; a standing jump (0 steps) at its
/// point, at rest.
#[test]
fn a_slow_link_comes_to_rest_at_its_run_up_then_walks_up_and_presses() {
    let slow = |steps: u8| Leap::Gap(GapPress { lead: mapdata::PressLead::from_metres(0.6), walk: WalkPress::Slow(steps), share: mapdata::Share::FULL, aim: PressAim::STRAIGHT, way: None });
    let walk_up = mapdata::controller::jump::blend_steps_m(mapdata::controller::jump::WALK_CAP_MS, 3);
    let mut rng = Rng::new(3);
    let mut motor = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
    motor.gait.walking = true;
    let mut route = gap_route(slow(3));
    // At its run-up point, still moving: stands (no move key, no press).
    let (keys, _) = gap_tick(&mut motor, &mut route, -(0.6 + walk_up), 2.0, None);
    assert_eq!(keys & (key::FORWARD | key::JUMP), 0, "stands to come to rest: {keys:#x}");
    // At rest there: walks up.
    let (keys, _) = gap_tick(&mut motor, &mut route, -(0.6 + walk_up), 0.0, None);
    assert_ne!(keys & key::FORWARD, 0, "walks up: {keys:#x}");
    assert_eq!(keys & key::JUMP, 0);
    // The walk-up's press: 0.6 m before the take-off at 1.75 m/s (step 3's 3 / 6 of the cap).
    let (keys, _) = gap_tick(&mut motor, &mut route, -0.65, 1.75, None);
    assert_ne!(keys & key::JUMP, 0, "pressed on the walk-up: {keys:#x}");
    // A standing jump: at rest at its point, pressed.
    let mut rng = Rng::new(3);
    let mut motor = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
    motor.gait.walking = true;
    let mut route = gap_route(slow(0));
    let (keys, _) = gap_tick(&mut motor, &mut route, -0.6, 0.0, None);
    assert_ne!(keys & key::JUMP, 0, "the standing jump: {keys:#x}");
}

/// [loops] A slow press's body walked in at the walk cap is let go where it comes to rest inside the window
/// ([`let_go_travel_m`]), not where its feet enter it; a slow body short of that walks on.
#[test]
fn a_slow_press_lets_go_where_the_body_comes_to_rest_in_its_window() {
    let slow = Leap::Gap(GapPress { lead: mapdata::PressLead::from_metres(0.6), walk: WalkPress::Slow(0), share: mapdata::Share::FULL, aim: PressAim::STRAIGHT, way: None });
    let travel = let_go_travel_m(3.5);
    assert!((travel - 0.6125).abs() < 1e-4, "{travel}");
    let fresh = || {
        let mut rng = Rng::new(3);
        let mut motor = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
        motor.gait.walking = true;
        motor
    };
    let moves = key::FORWARD | key::BACK | key::LEFT | key::RIGHT;
    // The run-up point at -0.6; its window -0.8..-0.4. At -1.3 at 3.5 m/s the rest is at -0.69: let go.
    let (mut motor, mut route) = (fresh(), gap_route(slow));
    let early = slow_rests::count();
    let (keys, _) = gap_tick(&mut motor, &mut route, -1.3, 3.5, None);
    assert_eq!(keys & moves, 0, "its rest is in the window: let go: {keys:#x}");
    assert!(slow_rests::count() > early);
    // At -1.3 at 0.5 m/s the rest is at -1.21, short of it: walks on.
    let (mut motor, mut route) = (fresh(), gap_route(slow));
    let (keys, _) = gap_tick(&mut motor, &mut route, -1.3, 0.5, None);
    assert_ne!(keys & key::FORWARD, 0, "short of the window: walks on: {keys:#x}");
    // At -1.6 at 3.5 m/s the rest is at -0.99, short of it: walks on.
    let (mut motor, mut route) = (fresh(), gap_route(slow));
    let (keys, _) = gap_tick(&mut motor, &mut route, -1.6, 3.5, None);
    assert_ne!(keys & key::FORWARD, 0, "short of the window: walks on: {keys:#x}");
}

/// [loops] A slow standing press whose body never comes to rest at its point (it arrives at 2 m/s every tick) is not waited
/// at forever: each wait of [`PRESS_WAIT_S`] at the press point spends a try, none before it, and after [`JUMP_TRIES`] the
/// link fails ([`Walked::JumpFailed`]) with no press made.
#[test]
fn a_wait_at_the_press_point_spends_a_try_and_the_link_fails() {
    let slow = Leap::Gap(GapPress { lead: mapdata::PressLead::from_metres(0.6), walk: WalkPress::Slow(0), share: mapdata::Share::FULL, aim: PressAim::STRAIGHT, way: None });
    let mut rng = Rng::new(3);
    let mut motor = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
    motor.gait.walking = true;
    let mut route = gap_route(slow);
    let per_wait = (PRESS_WAIT_S / TICK_S).ceil() as usize;
    let spent = press_waits::count();
    for tick in 0..per_wait - 2 {
        let (keys, walked) = gap_tick(&mut motor, &mut route, -0.6, 2.0, None);
        assert_eq!(keys & key::JUMP, 0, "tick {tick}: not at rest, no press");
        assert_eq!(walked, Walked::OnTheWay, "tick {tick}");
    }
    assert_eq!(press_waits::count(), spent, "no try spent before {PRESS_WAIT_S} s");
    let mut failed = None;
    for tick in 0..per_wait * (JUMP_TRIES as usize + 1) {
        let (keys, walked) = gap_tick(&mut motor, &mut route, -0.6, 2.0, None);
        assert_eq!(keys & key::JUMP, 0, "tick {tick}: no press");
        if walked != Walked::OnTheWay {
            failed = Some(walked);
            break;
        }
    }
    assert!(matches!(failed, Some(Walked::JumpFailed(_))), "{failed:?}");
    assert!(press_waits::count() >= spent + u64::from(NO_PRESS_TRIES), "each wait spent a try");
}

/// [stuck watch] A body lining up for a route jump that is held still with its walk held, short of the press point (a wall,
/// another body, a take-off out of reach), has the try's deadline: each [`PRESS_WAIT_S`] spends a try, none before it, and
/// after [`NO_PRESS_TRIES`] non-pressing waits the link fails ([`Walked::JumpFailed`]), as the stuck watch it is no longer
/// left to would not make it. A body that walks on there (2 m/s) spends nothing.
#[test]
fn a_body_held_still_at_a_link_with_its_walk_held_spends_its_tries_and_the_link_fails() {
    let walking = Leap::Gap(GapPress { lead: mapdata::PressLead::from_metres(0.6), walk: WalkPress::Cap, share: mapdata::Share::FULL, aim: PressAim::STRAIGHT, way: None });
    let fresh = || {
        let mut rng = Rng::new(5);
        Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng)
    };
    let per_wait = (PRESS_WAIT_S / TICK_S).ceil() as usize;
    // Walking on 1.5 m before the take-off: lined up, no wait.
    let (mut motor, mut route) = (fresh(), gap_route(walking));
    let (spent, held) = (press_waits::count(), press_waits::blocked_count());
    for tick in 0..per_wait * 2 {
        let (keys, walked) = gap_tick(&mut motor, &mut route, -1.5, 2.0, None);
        assert_eq!(walked, Walked::OnTheWay, "tick {tick}");
        assert_eq!(keys & key::JUMP, 0, "tick {tick}");
    }
    assert!(motor.lining_up(), "the motor owns the body there");
    assert_eq!(press_waits::count(), spent, "walking on: no try spent");
    // Held still there with the walk held: no try before PRESS_WAIT_S, then a try a wait, then the link fails.
    let (mut motor, mut route) = (fresh(), gap_route(walking));
    for tick in 0..per_wait - 2 {
        let (keys, walked) = gap_tick(&mut motor, &mut route, -1.5, 0.0, None);
        assert_ne!(keys & key::FORWARD, 0, "tick {tick}: the walk held: {keys:#x}");
        assert_eq!(walked, Walked::OnTheWay, "tick {tick}");
    }
    assert!(press_waits::blocked_count() > held, "the wait runs for the held body");
    assert_eq!(press_waits::count(), spent, "no try spent before {PRESS_WAIT_S} s");
    let mut failed = None;
    for tick in 0..per_wait * (JUMP_TRIES as usize + 1) {
        let (keys, walked) = gap_tick(&mut motor, &mut route, -1.5, 0.0, None);
        assert_eq!(keys & key::JUMP, 0, "tick {tick}: no press");
        if walked != Walked::OnTheWay {
            failed = Some(walked);
            break;
        }
    }
    assert!(matches!(failed, Some(Walked::JumpFailed(_))), "{failed:?}");
    assert!(press_waits::count() >= spent + u64::from(NO_PRESS_TRIES), "each wait spent a try");
}

/// A jump that does not get the body up is tried again only from the
/// run-up, [`JUMP_TRIES`] times in all, each at the take-off; then it
/// is given up on ([`Walked::JumpFailed`]). Walking or aiming. Held
/// short of the take-off (a wall before it), it is never pressed.
#[test]
fn a_jump_that_did_not_get_up_is_tried_from_the_run_up_then_given_up() {
    for aiming in [false, true] {
        let (mut route, mut ledge) = up_a_ledge(false);
        ledge.gets_up = false;
        let climb = climb_ledge(
            &mut route,
            &ledge,
            Vec3::ZERO,
            yaw_of([1.0, 0.0]),
            800,
            aiming,
        );
        assert!(!climb.up);
        assert_eq!(
            climb.walked,
            Walked::JumpFailed(ledge.take_off),
            "aiming {aiming}"
        );
        let ticks: Vec<usize> = climb.presses.iter().map(|&(tick, _)| tick).collect();
        assert_eq!(
            ticks.len(),
            JUMP_TRIES as usize,
            "aiming {aiming}: {:?} then {:?}",
            climb.presses,
            &climb.poses[climb.poses.len().saturating_sub(5)..]
        );
        for &(_, at) in &climb.presses {
            assert!(
                at.feet.x >= ledge.take_off.x - 0.9,
                "aiming {aiming}: {at:?}"
            );
        }
        // Spaced apart between two tries.
        for pair in ticks.windows(2) {
            assert!(
                pair[1] - pair[0] >= (JUMP_AGAIN_S / TICK_S) as usize,
                "aiming {aiming}: {pair:?}"
            );
        }
        // A wall at x 3: never at the take-off, never pressed.
        let (mut route, mut ledge) = up_a_ledge(false);
        ledge.take_off.x = 3.0;
        ledge.face = 0.0;
        ledge.gets_up = false;
        let held = climb_ledge(
            &mut route,
            &ledge,
            Vec3::ZERO,
            yaw_of([1.0, 0.0]),
            200,
            aiming,
        );
        assert!(held.presses.is_empty(), "aiming {aiming}");
    }
}

/// [`Motor::on_jump_line`] ([`Feel::straight_jumps`]): far back from a ledge's take-off the body is not on its line; lined
/// up within [`STRAIGHT_JUMP_M`] of it, it is, and so it stays through the press and the air (within [`CARRY_S`]); the
/// motor's own keys there are forward alone.
#[test]
fn a_body_lined_up_near_a_take_off_is_on_the_jumps_line_through_the_air() {
    let (mut route, ledge) = up_a_ledge(false);
    let mut rng = Rng::new(31);
    let mut motor = Motor::new(walk_ledges(), &mut rng);
    motor.walk(&mut route, &facing_x(Vec3::new(0.5, 0.0, 0.0)), 5.0, |_| true);
    assert!(!motor.on_jump_line(), "4.1 m before the take-off");
    let climb = climb_ledge(&mut route, &ledge, Vec3::new(2.0, 0.0, 0.0), yaw_of([1.0, 0.0]), 300, false);
    assert_eq!(climb.presses.len(), 1, "{:?}", climb.presses);
    // Replay to the press: on the line from 2 m before it, forward alone, and still on it a few ticks after.
    let (mut route, _) = up_a_ledge(false);
    let mut rng = Rng::new(17);
    let mut motor = Motor::new(walk_ledges(), &mut rng);
    let press = climb.presses[0].0;
    for (tick, pose) in climb.poses.iter().enumerate().take(press + 5) {
        let (decision, _) = motor.walk(&mut route, pose, 5.0, |_| true);
        let before = ledge.take_off.x - pose.feet.x;
        if tick >= press || (motor.decision.jump_line.is_some() && before <= STRAIGHT_JUMP_M - 0.05) {
            assert!(motor.on_jump_line(), "tick {tick}, {before:.2} m before");
            assert_eq!(decision.keys & (key::LEFT | key::RIGHT), 0, "tick {tick}");
        }
    }
}

/// A ledge whose take-off is 0.6 m over the floor the body walks (the route's take-off on a step the body is not
/// on, as at Vostok Radar Station and Mamayev Kurgan, A198): the landing is 1.5 m over the feet, out of any jump's
/// reach. It is never pressed (the hold is always on): the walk goes on up the route's legs, and a body held still
/// there with its walk held has the try's deadline ([`Motor::jump_key`], the stuck watch left to the motor at a link):
/// the link fails after [`JUMP_TRIES`] waits of [`PRESS_WAIT_S`], not before, where it was held forever. An ordinary
/// ledge is climbed as before.
#[test]
fn a_jump_out_of_reach_of_the_feet_is_not_pressed() {
    let p = |x: f32, y: f32, jump: bool| Waypoint { at: Vec3::new(x, y, 0.0), node: 0, jump: jump.then_some(ledge_to(y)), low: false };
    let high = || {
        let route = Route::new(vec![p(0.0, 0.0, false), p(4.6, 0.6, false), p(5.0, 1.5, true), p(10.0, 1.5, false)]);
        let ledge = Ledge { take_off: Vec3::new(4.6, 0.0, 0.0), way: [1.0, 0.0], face: 0.2, reach: 1.2, gets_up: false, lifts: false };
        (route, ledge)
    };
    let feel = Feel::default();
    let (mut route, ledge) = high();
    let climb = climb_ledge_feel(&mut route, &ledge, Vec3::ZERO, yaw_of([1.0, 0.0]), 800, false, 0, feel.clone());
    assert!(climb.presses.is_empty(), "{:?}", climb.presses);
    assert_eq!(climb.walked, Walked::JumpFailed(Vec3::new(4.6, 0.6, 0.0)), "{:?}", climb.poses.last());
    let held_s = climb.poses.len() as f32 * TICK_S;
    assert!(held_s >= NO_PRESS_TRIES as f32 * PRESS_WAIT_S, "the deadline's waits, not sooner: {held_s:.2} s");
    let (mut route, ledge) = up_a_ledge(false);
    let climb = climb_ledge_feel(&mut route, &ledge, Vec3::ZERO, yaw_of([1.0, 0.0]), 300, false, 0, feel);
    assert!(climb.up, "{:?}", climb.poses.last());
    assert_eq!(climb.presses.len(), 1, "{:?}", climb.presses);
}

/// A body a floor under a ledge jump's take-off (the route's walk steps up to it not yet walked), out of reach of the jump,
/// is not lined up: it follows the route up the steps, and is not pressed for. Mamayev Kurgan's (-2.90, 29.58, 105.38): three
/// walk steps from 28.08 up to the take-off, the bots aimed at the run-up point at the take-off's height across them and
/// pressed 1.5 m under it. On the take-off's floor the same body is lined up.
#[test]
fn a_body_a_floor_under_the_take_off_follows_the_route_up_to_it() {
    let p = |x: f32, y: f32, jump: bool| Waypoint { at: Vec3::new(x, y, 0.0), node: 0, jump: jump.then_some(ledge_to(0.82)), low: false };
    let steps = || Route::new(vec![p(0.0, 0.0, false), p(0.75, 0.72, false), p(1.25, 1.5, false), p(1.75, 2.32, true), p(4.0, 2.32, false)]);
    let mut route = steps();
    let mut rng = Rng::new(1);
    let mut motor = Motor::new(walk_ledges(), &mut rng);
    let clear = |_: Vec3| true;
    let mut ahead_of = |motor: &mut Motor, feet: Vec3| {
        let pose = Pose { feet, yaw: 0.0, pitch: 0.0, speed: 0.0, ..Default::default() };
        let (s, _) = route.progress(feet);
        motor.jump_ahead(&route, &pose, s, &clear, None).expect("the jump is ahead")
    };
    // At the steps' foot, 0.6 m before the take-off on the ground and 1.5 m under it.
    let under = ahead_of(&mut motor, Vec3::new(0.65, 0.0, 0.0));
    assert!(!under.lined, "under the take-off: not on the jump's line");
    // The run-up point the lining aimed at: on the jump's line behind the take-off, at the take-off's height, over the ground.
    let run_up = Vec3::new(1.25 - RUN_UP_M, 1.5, 0.0);
    assert!((under.aim - run_up).length() > 0.3, "not the run-up point: {:?}", under.aim);
    let (_, off) = steps().progress(under.aim);
    assert!(off < 0.05, "the aim is on the route's legs: {:?} off {off}", under.aim);
    // On the take-off's floor, on the jump's line: lined up.
    let mut rng = Rng::new(1);
    let mut motor = Motor::new(walk_ledges(), &mut rng);
    let on = ahead_of(&mut motor, Vec3::new(1.2, 1.5, 0.0));
    assert!(on.lined, "{on:?}");
}

/// [`Ahead::out_of_reach`]: the feet under the take-off and the landing above the reach: the bench's failed presses (A198)
/// are out of reach of the jump each made, a body on the take-off's floor is not.
#[test]
fn out_of_reach_asks_both_the_floor_and_the_rise() {
    let ahead = |take_off_above: f32, rise: f32, leap: Leap| Ahead {
        aim: Vec3::ZERO,
        lined: true,
        way: [1.0, 0.0],
        before: 0.0,
        side: 0.0,
        going: true,
        end: None,
        stand: false,
        let_go: false,
        leap,
        approach: Approach::Walk,
        rise,
        take_off_above,
        lead_m: 0.0,
        least_m: 0.0,
        run_up: 0.0,
        span: 0.5,
        cast: None,
    };
    // Vostok Radar Station (8.41, 2.86, -16.51), up 0.95 m: walking jumps pressed 0.08-0.40 m under the take-off.
    for under in [0.08, 0.18, 0.30, 0.40] {
        assert!(ahead(under, 0.95, Leap::Ledge).out_of_reach(STANDING_JUMP_M), "{under}");
    }
    // Mamayev Kurgan (17.35, 29.82, 119.88), up 0.99 m, 0.48-0.56 m under; (63.60, 36.39, 121.12), 1.36-1.50 m under.
    assert!(ahead(0.48, 0.99, Leap::Ledge).out_of_reach(STANDING_JUMP_M));
    assert!(ahead(1.36, 0.87, Leap::Ledge).out_of_reach(SPRINT_JUMP_LOW_M));
    // On the take-off's floor or over it: pressed, whatever the rise.
    assert!(!ahead(0.0, 1.25, Leap::SprintLedge).out_of_reach(SPRINT_JUMP_LOW_M));
    assert!(!ahead(-0.3, 0.9, Leap::Ledge).out_of_reach(STANDING_JUMP_M));
    // Under the floor but within the jump's reach: pressed.
    assert!(!ahead(0.35, 0.6, Leap::Ledge).out_of_reach(STANDING_JUMP_M));
    assert!(!ahead(0.25, 0.9, Leap::SprintLedge).out_of_reach(SPRINT_JUMP_LOW_M));
    assert!(ahead(0.35, 0.7, Leap::Ledge).out_of_reach(STANDING_JUMP_M));
    // A gap link is pressed at its own point: not asked.
    assert!(!ahead(1.0, 1.0, Leap::Gap(GapPress { lead: mapdata::PressLead::from_metres(0.5), walk: WalkPress::Cap, share: mapdata::Share::FULL, aim: PressAim::STRAIGHT, way: None })).out_of_reach(SPRINT_JUMP_LOW_M));
}

/// [map 91] [`Ahead::walks_lined`] and [`Ahead::at_press_point`] on Mamayev Kurgan's rise (a flown standing press, lead 0.4 m):
/// the stand press's body walks only within its press's facing, so the walk starts on the press's tick; any other lined
/// body within [`LINE_UP_GO`]. The press wait counts only at the press's point, not past the take-off on the landing's side.
#[test]
fn a_stand_press_walks_only_facing_its_press_and_waits_only_at_its_point() {
    let gap = |walk: WalkPress| Leap::Gap(GapPress { lead: mapdata::PressLead::from_metres(0.4), walk, share: mapdata::Share::FULL, aim: PressAim::STRAIGHT, way: None });
    let ahead = |leap: Leap, before: f32, side: f32| Ahead {
        aim: Vec3::ZERO,
        lined: true,
        way: [1.0, 0.0],
        before,
        side,
        going: true,
        end: None,
        stand: false,
        let_go: false,
        leap,
        approach: Approach::Walk,
        rise: 1.54,
        take_off_above: 0.0,
        lead_m: 0.0,
        least_m: 0.0,
        run_up: 0.4,
        span: 1.7,
        cast: None,
    };
    let stand = ahead(gap(WalkPress::Slow(0)), 0.31, 0.11);
    assert!(stand.leap.flown());
    // The trace's turns at rest 0.31 m before: 0.36, 0.16 and 0.11 rad off the way stand; within the flight's turn it walks.
    for still in [0.36, 0.16, 0.11] {
        assert!(!stand.walks_lined(still), "{still}");
    }
    assert!(stand.walks_lined(FlownWindow::TURN_RAD) && stand.walks_lined(0.05));
    // A walk-up of steps, a walking press and a ledge walk within LINE_UP_GO, as before.
    for leap in [gap(WalkPress::Slow(2)), gap(WalkPress::Cap), Leap::Ledge] {
        let a = ahead(leap, 0.31, 0.11);
        assert!(a.walks_lined(0.36) && !a.walks_lined(LINE_UP_GO));
    }
    // The wait: at the rest (0.31 m before) and to within the window past the press point (0.21 m before); not 1.95 m past the
    // take-off on the landing's side, nor 0.41 m off the line.
    assert!(stand.at_press_point());
    assert!(ahead(gap(WalkPress::Slow(0)), 0.21, 0.0).at_press_point());
    assert!(!ahead(gap(WalkPress::Slow(0)), -1.95, 0.0).at_press_point());
    assert!(!ahead(gap(WalkPress::Slow(0)), 0.47, 0.41).at_press_point());
    // A ledge's wait is as before.
    assert!(ahead(Leap::Ledge, -0.5, 0.5).at_press_point());
}

/// A route's end up a ledge is not arrived at from under it; up it, it
/// is.
#[test]
fn an_end_up_a_ledge_is_arrived_at_only_up_it() {
    let mut rng = Rng::new(19);
    let p = |x: f32, y: f32, jump: bool| Waypoint {
        at: Vec3::new(x, y, 0.0),
        node: 0,
        jump: jump.then_some(ledge_to(y)),
        low: false,
    };
    let route = || {
        Route::new(vec![
            p(0.0, 0.0, false),
            p(4.6, 0.0, false),
            p(5.0, 0.9, true),
        ])
    };
    let mut motor = Motor::new(Feel::default(), &mut rng);
    let (_, walked) = motor.walk(
        &mut route(),
        &facing_x(Vec3::new(4.6, 0.0, 0.0)),
        5.0,
        |_| true,
    );
    assert_eq!(walked, Walked::OnTheWay);
    let (_, walked) = motor.walk(
        &mut route(),
        &facing_x(Vec3::new(5.0, 0.9, 0.0)),
        5.0,
        |_| true,
    );
    assert_eq!(walked, Walked::Arrived);
}

/// A walk to an exact spot that asks for 0.25 m does not end at 0.45 m (where every other walk ends, within 0.6 m): the
/// body walks on until it is inside.
#[test]
fn a_walk_to_an_exact_spot_goes_on_to_the_radius_the_play_asked_for() {
    let mut rng = Rng::new(7);
    let p = |x: f32| Waypoint {
        at: Vec3::new(x, 0.0, 0.0),
        node: 0,
        jump: None,
        low: false,
    };
    let route = || Route::new(vec![p(0.0), p(5.0)]);
    let at = |x: f32| facing_x(Vec3::new(x, 0.0, 0.0));
    let mut motor = Motor::new(Feel::default(), &mut rng);
    // An ordinary walk ends within Feel::arrive_m (0.6 m) of its end.
    assert_eq!(motor.walk(&mut route(), &at(4.55), 5.0, |_| true).1, Walked::Arrived);
    // An exact spot asked within 0.25 m does not end at 0.45 m, and ends at 0.2 m.
    motor.steering.exact_end = Some(0.25);
    assert_eq!(motor.walk(&mut route(), &at(4.55), 5.0, |_| true).1, Walked::OnTheWay);
    assert_eq!(motor.walk(&mut route(), &at(4.8), 5.0, |_| true).1, Walked::Arrived);
    // Without a radius of its own it ends where every walk ends.
    motor.steering.exact_end = Some(motor.feel.arrive_m);
    assert_eq!(motor.walk(&mut route(), &at(4.55), 5.0, |_| true).1, Walked::Arrived);
}

/// A world that shows the body still under the jump it pressed, after
/// the reckoning took it up and the route on, has the route looked at
/// from the jump's leg again: it is not off the route, and lines up.
#[test]
fn under_a_jump_that_did_not_get_up_the_route_is_taken_back() {
    let mut rng = Rng::new(23);
    let (mut route, _) = up_a_ledge(false);
    let mut motor = Motor::new(Feel::default(), &mut rng);
    // Pressed at the stand point before the take-off.
    let mut pressed = false;
    let standing = facing_x(Vec3::new(4.6 - LEDGE_STAND_LEAD_M, 0.0, 0.0));
    for _ in 0..40 {
        let (decision, _) = motor.walk(&mut route, &standing, 5.0, |_| true);
        pressed |= decision.keys & key::JUMP != 0;
    }
    assert!(pressed);
    // Reckoned up and on.
    motor.walk(&mut route, &facing_x(Vec3::new(6.5, 0.9, 0.0)), 5.0, |_| {
        true
    });
    assert!(route.segment() >= 2);
    // A world: under it.
    let (_, walked) = motor.walk(&mut route, &facing_x(Vec3::new(4.7, 0.0, 0.0)), 5.0, |_| {
        true
    });
    assert_eq!(walked, Walked::OnTheWay);
    assert_eq!(route.segment(), 1);
    assert!(motor.lining_up());
}

/// A low leg is walked crouched, from a metre before it, and not
/// sprinted; past it the body stands again.
#[test]
fn a_low_leg_is_walked_crouched() {
    let mut rng = Rng::new(5);
    let mut motor = Motor::new(Feel::default(), &mut rng);
    let mut route = ledge_then_low();
    let crouched = |motor: &mut Motor, route: &mut Route, x: f32| {
        let (decision, _) = motor.walk(route, &facing_x(Vec3::new(x, 0.0, 0.0)), 5.0, |_| true);
        decision.keys & key::CROUCH != 0
    };
    assert!(!crouched(&mut motor, &mut route, 2.0));
    assert!(crouched(&mut motor, &mut route, 4.5));
    assert!(crouched(&mut motor, &mut route, 7.0));
    let (decision, _) =
        motor.walk(&mut route, &facing_x(Vec3::new(7.0, 0.0, 0.0)), 5.0, |_| {
            true
        });
    assert_eq!(decision.keys & key::SPRINT, 0);
    assert!(!crouched(&mut motor, &mut route, 12.0));
    // Aiming too (a route of its own: a route keeps where the body was).
    let mut route = ledge_then_low();
    let (decision, _) = motor.walk_aiming(
        &mut route,
        &facing_x(Vec3::new(7.0, 0.0, 0.0)),
        5.0,
        |_| true,
        (0.0, 0.0),
    );
    assert_ne!(decision.keys & key::CROUCH, 0, "aiming too");
}

/// Out of a blast (register #30) the sprint is taken on a 6 m route, facing the way, with no 10 m straight stretch and no
/// facing time to wait for; the same route at a walk is not sprinted before its end, nor a run (`Gait::Run`).
#[test]
fn an_escape_sprints_on_a_short_route_and_a_walk_does_not() {
    let sprinted = |gait: Gait, feel: Feel| {
        let mut route = route(&[(0.0, 0.0), (6.0, 0.0)]);
        let (decisions, _) = walk_feel(feel, &mut route, Vec3::new(0.0, 0.0, 0.0), yaw_of([1.0, 0.0]), 80, (gait, Floor::Open), &mut Vec::new());
        decisions.iter().filter(|d| d.keys & key::SPRINT != 0).count()
    };
    let feel = Feel::default();
    assert!(sprinted(Gait::Escape, feel.clone()) >= 5, "an escape sprints: {}", sprinted(Gait::Escape, feel.clone()));
    assert_eq!(sprinted(Gait::Walk, feel.clone()), 0);
    assert_eq!(sprinted(Gait::Run, feel), 0, "a run needs the long straight");
}

/// An escape is the legs running: the sprint into a walking jump is kept as for `Gait::Run`.
#[test]
fn an_escape_and_a_run_both_run() {
    assert!(Gait::Escape.runs() && Gait::Run.runs() && !Gait::Walk.runs() && !Gait::Cruise.runs());
}

/// A doorway's centre and the corner 1 m past it turn the way by 100 degrees together: one turn, read through
/// `merge_m`; each alone is 50.
#[test]
fn two_corners_close_together_are_one_turn() {
    let a = 50f32.to_radians();
    let r = route(&[(0.0, 0.0), (6.0, 0.0), (6.0 + a.cos(), a.sin()), (6.0 + a.cos() + 8.0 * (2.0 * a).cos(), a.sin() + 8.0 * (2.0 * a).sin())]);
    assert!((r.turn_at(1).to_degrees() - 50.0).abs() < 0.5);
    assert!((r.turn_through(1, 2.0).to_degrees() - 100.0).abs() < 0.5, "{}", r.turn_through(1, 2.0).to_degrees());
    assert!((r.turn_through(1, 0.5).to_degrees() - 50.0).abs() < 0.5);
    let (to, k) = r.sharp_ahead(0.0, 80f32.to_radians(), 2.0);
    assert_eq!(k, Some(1));
    assert!((to - 6.0).abs() < 1e-3);
    assert_eq!(r.sharp_ahead(0.0, 80f32.to_radians(), 0.5).1, None);
}

/// Walks a body that does what the keys and turns say, with the
/// movement model, until it arrives; returns the decisions.
fn walk(route: &mut Route, start: Vec3, yaw: f32, ticks: usize) -> (Vec<Decision>, Pose) {
    walk_as(route, start, yaw, ticks, Gait::Walk)
}

/// [`walk`] with the legs asked to `gait`.
fn walk_as(route: &mut Route, start: Vec3, yaw: f32, ticks: usize, gait: Gait) -> (Vec<Decision>, Pose) {
    walk_feel(Feel::default(), route, start, yaw, ticks, (gait, Floor::Open), &mut Vec::new())
}

/// [`walk_as`] with `feel`, each tick's feet put in `feet`.
fn walk_feel(
    feel: Feel,
    route: &mut Route,
    start: Vec3,
    yaw: f32,
    ticks: usize,
    (gait, floor): (Gait, Floor),
    feet: &mut Vec<Vec3>,
) -> (Vec<Decision>, Pose) {
    let kin = Kinematics::default();
    let mut rng = Rng::new(7);
    let mut motor = Motor::new(feel, &mut rng);
    let mut pose = Pose {
        feet: start,
        yaw,
        pitch: 0.0,
        speed: 0.0,
        gait,
        floor,
        ..Default::default()
    };
    let mut blend = crate::v026g::bots::kin::Blend::default();
    let mut decisions = Vec::new();
    for _ in 0..ticks {
        let (decision, walked) = motor.walk(route, &pose, 5.0, |_| true);
        assert!(!matches!(walked, Walked::Off(_)), "{pose:?}");
        decisions.push(decision);
        feet.push(pose.feet);
        if walked == Walked::Arrived {
            break;
        }
        pose.yaw = wrap(pose.yaw + decision.turn.0);
        pose.pitch += decision.turn.1;
        let local = blend.tick(kin.target_local(decision.keys, 1.0), kin.blend_ticks);
        let velocity = crate::v026g::bots::kin::to_world(local, pose.yaw);
        pose.feet = Vec3::new(
            pose.feet.x + velocity[0] * TICK_S,
            0.0,
            pose.feet.z + velocity[1] * TICK_S,
        );
        pose.speed = velocity[0].hypot(velocity[1]);
        pose.velocity = velocity;
    }
    (decisions, pose)
}

#[test]
fn a_body_walks_a_route_round_a_corner_smoothly_and_sprints_on_the_straight() {
    let feel = Feel::default();
    // 30 m along +z, a right angle, 20 m along +x; starting faced away.
    let mut r = route(&[(0.0, 0.0), (0.0, 30.0), (20.0, 30.0)]);
    let (decisions, pose) = walk(&mut r, Vec3::ZERO, PI * 0.9, 600);
    assert!(pose.feet.distance_xz(Vec3::new(20.0, 0.0, 30.0)) <= feel.arrive_m + 0.3);
    // Smooth: the turning speed changes by at most the top change a
    // tick, and never passes the top speed.
    let rates: Vec<f32> = decisions.iter().map(|d| d.turn.0 / TICK_S).collect();
    for pair in rates.windows(2) {
        assert!(
            (pair[1] - pair[0]).abs() <= feel.max_turn_accel * TICK_S + 1e-3
                || pair[1] == 0.0
                || pair[1].abs() < pair[0].abs(),
            "{pair:?}"
        );
    }
    assert!(rates.iter().all(|r| r.abs() <= feel.max_turn_speed + 1e-3));
    // It sprinted on the 30 m stretch, and not into the corner.
    let sprint = |d: &Decision| d.keys & key::SPRINT != 0;
    assert!(decisions.iter().any(sprint));
    // The about-turn at the start: forward let go, then taken up.
    assert_eq!(decisions[0].keys & key::FORWARD, 0);
    assert!(decisions.iter().any(|d| d.keys & key::FORWARD != 0));
    // 50 m at 3.3 to 5.25 m/s plus the turn: well under 20 s.
    assert!(decisions.len() < 400, "{}", decisions.len());
    // Keys change at the humans' rate or below (2.4 set changes a second
    // while moving), and the sprint does not flicker.
    let changes = decisions
        .windows(2)
        .filter(|w| w[0].keys != w[1].keys)
        .count();
    let seconds = decisions.len() as f32 * TICK_S;
    assert!(changes as f32 <= 2.4 * seconds, "{changes} in {seconds} s");
    let sprints = decisions
        .windows(2)
        .filter(|w| (w[0].keys ^ w[1].keys) & key::SPRINT != 0)
        .count();
    assert!(sprints <= 4, "{sprints}");
}

/// [A416, human-steering part D] An aimed walk (the view held off the course) down a 40 m straight sprints on a W+side key set:
/// the view 40 degrees off the way, the keys W+A or W+D, SPRINT held after the straight's own rules; 90 degrees off (a side key
/// alone) it does not: the client's own predicate, no facing wait.
#[test]
fn an_aimed_walk_sprints_on_a_forward_key_set_and_not_on_a_side_one() {
    let run = |off: f32| {
        let mut rng = Rng::new(5);
        let mut motor = Motor::new(Feel::default(), &mut rng);
        let mut r = route(&[(0.0, 0.0), (0.0, 40.0)]);
        let way = yaw_of([0.0, 1.0]);
        let mut keys = Vec::new();
        for tick in 0..20 {
            let pose = Pose {
                feet: Vec3::new(0.0, 0.0, 0.5 + 0.17 * tick as f32),
                yaw: way + off,
                pitch: 0.0,
                speed: 3.4,
                velocity: [0.0, 3.4],
                ..Default::default()
            };
            let (decision, walked) = motor.walk_aiming(&mut r, &pose, 5.0, |_| true, (way + off, 0.0));
            assert_eq!(walked, Walked::OnTheWay);
            keys.push(decision.keys);
        }
        keys
    };
    let off40 = run(40f32.to_radians());
    assert!(off40.iter().all(|&k| k & key::FORWARD != 0 && k & (key::LEFT | key::RIGHT) != 0), "{off40:x?}");
    assert!(off40.iter().any(|&k| k & key::SPRINT != 0), "W+side sprints: {off40:x?}");
    let off90 = run(90f32.to_radians());
    assert!(off90.iter().all(|&k| k & key::FORWARD == 0 && k & key::SPRINT == 0), "a side key alone: no sprint {off90:x?}");
}

/// [A416] The turn cap rises with the skill: a fast turn (a short turn time) at skill 0 stays under the humans' P95 (5.0 rad/s),
/// at skill 1 it goes past it and stays under their P99 ([`Feel::max_turn_speed_top`]).
#[test]
fn the_turn_cap_rises_with_the_skill_to_the_humans_p99() {
    let fastest = |skill: f32| {
        let mut rng = Rng::new(3);
        let mut motor = Motor::new(Feel::default(), &mut rng);
        motor.view.skill = skill;
        motor.view.turn_time = Some(0.02);
        let mut pose = Pose { yaw: 0.0, ..Default::default() };
        let mut most = 0.0f32;
        for _ in 0..30 {
            let (turn, _) = motor.turn_toward(&pose, PI * 0.95, 0.0);
            pose.yaw += turn;
            most = most.max(turn.abs() / TICK_S);
        }
        most
    };
    let feel = Feel::default();
    assert!(fastest(0.0) <= feel.max_turn_speed + 1e-3, "{}", fastest(0.0));
    let top = fastest(1.0);
    assert!(top > feel.max_turn_speed + 1.0 && top <= feel.max_turn_speed_top + 1e-3, "{top}");
}

#[test]
fn standing_it_looks_about_in_eased_turns() {
    let mut rng = Rng::new(3);
    let mut motor = Motor::new(Feel::default(), &mut rng);
    let mut pose = Pose {
        feet: Vec3::ZERO,
        yaw: 0.0,
        pitch: 0.0,
        speed: 0.0,
        ..Default::default()
    };
    let mut turned = 0.0_f32;
    for _ in 0..200 {
        let decision = motor.stand(&pose, &mut rng);
        assert_eq!(decision.keys, 0);
        assert!(decision.turn.0.abs() <= Feel::default().max_turn_speed * TICK_S + 1e-4);
        pose.yaw = wrap(pose.yaw + decision.turn.0);
        turned += decision.turn.0.abs();
    }
    assert!(turned > 1.0, "it looked about: {turned}");
}

/// The floor's height at `x`: a lip 0.4 m high at x = 5.
fn lip(x: f32) -> f32 {
    if x >= 5.0 { 0.4 } else { 0.0 }
}

/// A body reckoned walking along x at a walk's 3.3 m/s from x = 2 for
/// `ticks`, on floors as high as `ground` says; every `period` ticks a
/// world puts the reckoning where `world` (the reckoned x, the tick)
/// has it. The reckoning does not pass `reach` (the foot of a jump: it
/// walks the grid and does not jump). Returns the ticks with a jump.
fn reckoned_to(
    motor: &mut Motor,
    route: &mut Route,
    ground: impl Fn(f32) -> f32,
    mut world: impl FnMut(f32, usize) -> f32,
    (period, reach): (usize, f32),
    ticks: usize,
    aiming: bool,
) -> Vec<usize> {
    let step = 3.3 * TICK_S;
    let mut x = 2.0_f32;
    let mut jumps = Vec::new();
    for tick in 0..ticks {
        if tick > 0 && tick % period == 0 {
            x = world(x, tick);
        }
        let pose = Pose {
            feet: Vec3::new(x, ground(x), 0.0),
            yaw: yaw_of([1.0, 0.0]),
            pitch: 0.0,
            speed: 3.3,
            ..Default::default()
        };
        let (decision, walked) = if aiming {
            motor.walk_aiming(route, &pose, 5.0, |_| true, (pose.yaw, 0.0))
        } else {
            motor.walk(route, &pose, 5.0, |_| true)
        };
        assert_eq!(walked, Walked::OnTheWay, "{tick}: {pose:?}");
        if decision.keys & key::JUMP != 0 {
            assert!(motor.jumped().is_some());
            jumps.push(tick);
        }
        x = (x + step).min(reach);
    }
    jumps
}

fn reckoned(
    motor: &mut Motor,
    route: &mut Route,
    ground: impl Fn(f32) -> f32,
    world: impl FnMut(f32, usize) -> f32,
    ticks: usize,
    aiming: bool,
) -> Vec<usize> {
    reckoned_to(
        motor,
        route,
        ground,
        world,
        (30, f32::INFINITY),
        ticks,
        aiming,
    )
}

/// Caught at x = 4.6, before the lip: a world puts the reckoning back
/// there (plus `replay`: the inputs since the world's tick played again).
fn caught(replay: f32) -> impl FnMut(f32, usize) -> f32 {
    move |x, _| x.min(4.6 + replay)
}

/// A body caught at the foot of a lip the grid walks up (the route's
/// corners far apart: flat in its heights) hops at the first world
/// that shows it, walking or aiming, whether the inputs played again
/// took the reckoning up the lip already or not; once.
#[test]
fn a_body_caught_at_a_lip_hops_once() {
    let mut rng = Rng::new(11);
    for aiming in [false, true] {
        for replay in [0.0, 0.8] {
            let mut motor = Motor::new(Feel::default(), &mut rng);
            let mut route = route(&[(0.0, 0.0), (30.0, 0.0)]);
            let jumps = reckoned(&mut motor, &mut route, lip, caught(replay), 100, aiming);
            assert_eq!(jumps, [30], "aiming {aiming}, replay {replay}");
        }
    }
}

/// Caught for 12 s: a hop at most every [`Feel::hop_every_s`].
#[test]
fn the_hop_cools_down() {
    let mut rng = Rng::new(12);
    let feel = Feel::default();
    let mut motor = Motor::new(feel.clone(), &mut rng);
    let mut route = route(&[(0.0, 0.0), (30.0, 0.0)]);
    let jumps = reckoned(&mut motor, &mut route, lip, caught(0.0), 240, false);
    // A world every 1.5 s: the first after the cool-down hops.
    assert_eq!(jumps, [30, 120, 210]);
    let every = (feel.hop_every_s.get() / TICK_S) as usize;
    assert!(jumps.windows(2).all(|w| w[1] - w[0] >= every), "{jumps:?}");
}

/// On flat ground no hop: walking (the movement model, round a corner,
/// sprinting), caught (by another body, a wall: a jump does not help),
/// or a little slower than reckoned up a ramp.
#[test]
fn flat_walking_never_hops() {
    let mut r = route(&[(0.0, 0.0), (0.0, 30.0), (20.0, 30.0)]);
    let (decisions, _) = walk(&mut r, Vec3::ZERO, PI * 0.9, 600);
    assert!(decisions.iter().all(|d| d.keys & key::JUMP == 0));
    let mut rng = Rng::new(13);
    for aiming in [false, true] {
        let straight = || route(&[(0.0, 0.0), (30.0, 0.0)]);
        let mut motor = Motor::new(Feel::default(), &mut rng);
        let jumps = reckoned(
            &mut motor,
            &mut straight(),
            |_| 0.0,
            caught(0.0),
            240,
            aiming,
        );
        assert!(
            jumps.is_empty(),
            "caught on flat ground, aiming {aiming}: {jumps:?}"
        );
        // Up a 10° ramp at 85 % of the reckoned speed, a world every
        // 3 s: 1.3 m behind at each, 15 % of the way meant.
        let mut motor = Motor::new(Feel::default(), &mut rng);
        let slower = |_, tick: usize| 2.0 + 0.85 * 3.3 * TICK_S * tick as f32;
        // The route up the ramp (a route of flat floor under it is off it).
        let mut ramp = straight().points().to_vec();
        for point in ramp.iter_mut() {
            point.at.y = point.at.x * 0.18;
        }
        let mut ramp = Route::new(ramp);
        let jumps = reckoned_to(
            &mut motor,
            &mut ramp,
            |x| x * 0.18,
            slower,
            (60, f32::INFINITY),
            150,
            aiming,
        );
        assert!(
            jumps.is_empty(),
            "slower up a ramp, aiming {aiming}: {jumps:?}"
        );
    }
}

/// No hop crouched under a low floor, nor near a jump of the route
/// (its own jumps only, as without the hop), nor within
/// [`Feel::hop_after_jump_s`] of one.
#[test]
fn no_hop_under_a_low_floor_or_by_a_planned_jump() {
    let mut rng = Rng::new(14);
    let point = |x: f32, jump: bool, low| Waypoint {
        at: Vec3::new(x, 0.0, 0.0),
        node: 0,
        jump: jump.then_some(Leap::Ledge),
        low,
    };
    for aiming in [false, true] {
        // The lip under a low floor (x 4-8).
        let mut motor = Motor::new(walk_ledges(), &mut rng);
        let mut route = Route::new(vec![
            point(0.0, false, false),
            point(4.0, false, false),
            point(8.0, false, true),
            point(30.0, false, false),
        ]);
        let jumps = reckoned(&mut motor, &mut route, lip, caught(0.0), 240, aiming);
        assert!(jumps.is_empty(), "low, aiming {aiming}: {jumps:?}");
        // Caught at the lip 1.2 m short of the route's own jump (at x
        // 5.8 to 6.2, up 0.9 m from the lip), which the reckoning walks
        // to: the jumps the route makes, and no more (whatever the time
        // since its last). 3 s: two tries, not given up yet.
        let high = |x: f32, y: f32, jump: bool| Waypoint {
            at: Vec3::new(x, y, 0.0),
            jump: jump.then_some(Leap::Gap(GapPress {
                lead: mapdata::PressLead::from_metres(0.2),
                walk: WalkPress::Cap,
                share: mapdata::Share::UNFLOWN,
                aim: PressAim::STRAIGHT,
                way: None,
            })),
            ..point(x, false, false)
        };
        let ledge = || {
            Route::new(vec![
                point(0.0, false, false),
                high(5.8, 0.4, false),
                high(6.2, 1.3, true),
                high(30.0, 1.3, false),
            ])
        };
        let feel = Feel {
            hop_after_jump_s: 0.0,
            ..walk_ledges()
        };
        let mut motor = Motor::new(feel, &mut rng);
        let jumps = reckoned_to(
            &mut motor,
            &mut ledge(),
            lip,
            caught(0.0),
            (30, 5.8),
            60,
            aiming,
        );
        let no_hop = Feel {
            hop_behind_m: f32::INFINITY,
            ..walk_ledges()
        };
        let mut motor = Motor::new(no_hop, &mut rng);
        let planned = reckoned_to(
            &mut motor,
            &mut ledge(),
            lip,
            caught(0.0),
            (30, 5.8),
            60,
            aiming,
        );
        assert!(!planned.is_empty());
        assert_eq!(jumps, planned, "by a planned jump, aiming {aiming}");
        // A jump of the route at x 2.6 to 3 (made at once), then caught
        // at the lip 1.5 s later: not then, at the next world. (Pressed at
        // rest 2.6 m short: the walk-reach gate would hold it for the walk.)
        let mut motor = Motor::new(walk_ledges(), &mut rng);
        let mut route = Route::new(vec![
            point(0.0, false, false),
            point(2.6, false, false),
            high(3.0, 0.0, true),
            point(30.0, false, false),
        ]);
        let jumps = reckoned(&mut motor, &mut route, lip, caught(0.0), 100, aiming);
        assert_eq!(jumps, [3, 60], "after a planned jump, aiming {aiming}");
    }
}

/// [fix-lip] A body caught at the lip (x 5, 0.4 m) with a drop of the route ahead: no hop where the route's heights are flat
/// to the drop's take-off (S222: a hop on the drop's top flew the body past its landing), and a hop where the route climbs the
/// lip to a take-off on its top ([`Motor::climbs_before`]: the combined bench's map 5 lip, held at its foot).
#[test]
fn a_hop_is_kept_off_a_drop_unless_the_route_climbs_to_its_take_off() {
    let mut rng = Rng::new(15);
    let point = |x: f32, y: f32| Waypoint { at: Vec3::new(x, y, 0.0), node: 0, jump: None, low: false };
    for aiming in [false, true] {
        // Flat to the take-off at x 5.6 (the route's progress there when the world puts the body back at 4.6), down 2 m by x 6.
        let mut flat = Route::new(vec![point(0.0, 0.0), point(5.6, 0.0), point(6.0, -2.0), point(30.0, -2.0)]);
        let mut motor = Motor::new(Feel::default(), &mut rng);
        let jumps = reckoned(&mut motor, &mut flat, lip, caught(0.0), 100, aiming);
        assert!(jumps.is_empty(), "flat to the drop, aiming {aiming}: {jumps:?}");
        // Up the lip (0.4 m by x 5) to the take-off on its top at x 5.6, down 2.4 m by x 6.
        let mut up = Route::new(vec![
            point(0.0, 0.0),
            point(4.8, 0.0),
            point(5.0, 0.4),
            point(5.6, 0.4),
            point(6.0, -2.0),
            point(30.0, -2.0),
        ]);
        let before = hop_off_drops::climbed_count();
        let mut motor = Motor::new(Feel::default(), &mut rng);
        let jumps = reckoned(&mut motor, &mut up, lip, caught(0.0), 100, aiming);
        assert_eq!(jumps, [30], "up the lip to the drop, aiming {aiming}");
        assert!(hop_off_drops::climbed_count() > before, "its line's tally");
    }
}

/// [press forecast] A stub of the body model ([`PressFlyer`]): a body walking with the client's blend at the walk cap (k / 6 of
/// it on its k-th step of forward, down by a sixth a step when let go), along its yaw after the tick's turn; a press from a
/// body lands when `lands` says so. One chain or flight a poll while `free` (the match's token), and none on the polls `busy`
/// names; the chains and flights counted.
struct Stub<F: Fn(&Estimate) -> bool> {
    body: Estimate,
    lands: F,
    free: bool,
    busy: fn(u32) -> bool,
    poll: u32,
    chains: u32,
    flights: u32,
    learned: super::super::body::PressLearned,
    /// [S108] How far the body slides along x a step at rest with no key (a floor the client's walker creeps it down).
    creep: f32,
    /// [sprint pass] Whether the walk's sprint key is played (to the sprint's speed); else it is dropped, as before.
    sprints: bool,
    /// [sprint pass] The client's sprint refusal on the walk's pose ([`Pose::sprint_block`]).
    block: Option<SprintBlock>,
    /// [take-off rest] Whether the back key is played (the blend's sixth a step backwards along the yaw); else it is dropped.
    back: bool,
}

fn stub_step(at: &Estimate, keys: u32, turn: f32) -> Estimate {
    let yaw = wrap(at.yaw + turn);
    let cap = mapdata::controller::jump::WALK_CAP_MS;
    let sprint = mapdata::controller::jump::SPRINT_MS;
    let speed = at.velocity[0].hypot(at.velocity[1]);
    let speed = match keys & (key::FORWARD | key::SPRINT) {
        k if k == key::FORWARD | key::SPRINT => (speed + sprint / 6.0).min(sprint),
        key::FORWARD if speed > cap => (speed - cap / 6.0).max(cap),
        key::FORWARD => (speed + cap / 6.0).min(cap),
        _ => (speed - cap / 6.0).max(0.0),
    };
    let [fx, fz] = super::super::kin::forward(yaw);
    let velocity = [fx * speed, fz * speed];
    Estimate {
        time: at.time + 50,
        feet: at.feet + Vec3::new(velocity[0] * TICK_S, 0.0, velocity[1] * TICK_S),
        velocity,
        yaw,
        keys,
        ..*at
    }
}

impl<F: Fn(&Estimate) -> bool> Stub<F> {
    fn new(x: f32, speed: f32, lands: F) -> Self {
        let yaw = yaw_of([1.0, 0.0]);
        let [fx, fz] = super::super::kin::forward(yaw);
        let body = Estimate { velocity: [fx * speed, fz * speed], keys: if speed > 0.0 { key::FORWARD } else { 0 }, ..Estimate::at_rest(Vec3::new(x, 0.0, 0.0), yaw) };
        Self { body, lands, free: true, busy: |_| false, poll: 0, chains: 0, flights: 0, learned: Default::default(), creep: 0.0, sprints: false, block: None, back: false }
    }

    /// [`stub_step`] and the creep of a body at rest with no key.
    fn step(&self, at: &Estimate, keys: u32, turn: f32) -> Estimate {
        let mut next = if self.back { stub_back_step(at, keys, turn) } else { stub_step(at, keys, turn) };
        if keys & key::FORWARD == 0 && next.velocity == [0.0, 0.0] {
            next.feet.x += self.creep;
        }
        next
    }

    fn take(&mut self) -> bool {
        std::mem::take(&mut self.free)
    }
}

impl<F: Fn(&Estimate) -> bool> PressFlyer for Stub<F> {
    fn ready(&self) -> bool {
        true
    }

    fn has_token(&self) -> bool {
        self.free
    }

    fn body(&self) -> Option<Estimate> {
        Some(self.body)
    }

    fn chain(&mut self, from: &Estimate, keys: u32, ticks: u32) -> Option<Vec<Estimate>> {
        if !self.take() {
            return None;
        }
        self.chains += 1;
        let mut out = vec![*from];
        for _ in 0..ticks {
            let next = self.step(out.last().unwrap(), keys, 0.0);
            out.push(next);
        }
        Some(out)
    }

    fn learned(&self, take_off: Vec3, landing: Vec3, cap: f32) -> LinkLearned {
        self.learned.get(take_off, landing, cap)
    }

    fn learn(&mut self, take_off: Vec3, landing: Vec3, cap: f32, learn: &mut dyn FnMut(&mut LinkLearned)) {
        self.learned.learn(take_off, landing, cap, learn);
    }

    fn tap(&mut self, from: &Estimate, keys: u32, held: u32) -> Option<Estimate> {
        if !self.take() {
            return None;
        }
        self.chains += 1;
        let mut at = *from;
        for _ in 0..held {
            at = self.step(&at, keys, 0.0);
        }
        for _ in 0..super::super::body::TAP_STOP_TICKS {
            if at.velocity[0].hypot(at.velocity[1]) < super::super::press_plan::SAME_VELOCITY_MS {
                break;
            }
            at = self.step(&at, 0, 0.0);
        }
        Some(at)
    }

    fn fly(&mut self, from: &Estimate, _plan: &super::super::body::PressPlan) -> Option<PressOutcome> {
        if !self.take() {
            return None;
        }
        self.flights += 1;
        Some(if (self.lands)(from) {
            PressOutcome::Lands { rest: Vec3::new(3.5, -1.7, 0.0) }
        } else {
            PressOutcome::Short { rest: Vec3::new(1.0, -1.7, 0.0) }
        })
    }
}

/// [press forecast] A gap link 0.6 m lead, no stored window (the zone 0.4-1.6 m before the take-off, the lock from 2.65 m).
fn cast_route() -> Route {
    gap_route(Leap::Gap(GapPress { lead: mapdata::PressLead::from_metres(0.6), walk: WalkPress::Cap, share: mapdata::Share::UNFLOWN, aim: PressAim::STRAIGHT, way: None }))
}

fn cast_motor() -> Motor {
    let mut rng = Rng::new(3);
    let mut motor = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
    motor.gait.walking = true;
    motor
}

/// [press forecast] Walks the motor on `route` with the stub's body for at most `ticks` ticks: the press's body (feet, speed),
/// if any, and the walk's ends. `push` moves the body on the tick it names.
/// [take-off rest] [`stub_step`] with the speed signed along the yaw: forward and back blend toward the walk cap either way by a
/// sixth of it a step; with no key the speed falls to rest over six steps from the speed it was let go at (the client's blend,
/// [`let_go_travel_m`]'s), a sixth of that a step (kept in the stub body's `kick`, which nothing else reads here).
fn stub_back_step(at: &Estimate, keys: u32, turn: f32) -> Estimate {
    let yaw = wrap(at.yaw + turn);
    let cap = mapdata::controller::jump::WALK_CAP_MS;
    let [fx, fz] = super::super::kin::forward(yaw);
    let along = at.velocity[0] * fx + at.velocity[1] * fz;
    let (along, fall) = match keys & (key::FORWARD | key::BACK) {
        key::FORWARD => ((along + cap / 6.0).min(cap), 0.0),
        key::BACK => ((along - cap / 6.0).max(-cap), 0.0),
        _ => {
            let fall = if at.kick > 0.0 { at.kick } else { along.abs() / 6.0 };
            let next = along - along.signum() * fall.min(along.abs());
            (next, if next.abs() < 1e-6 { 0.0 } else { fall })
        }
    };
    let velocity = [fx * along, fz * along];
    Estimate { time: at.time + 50, feet: at.feet + Vec3::new(velocity[0] * TICK_S, 0.0, velocity[1] * TICK_S), velocity, yaw, keys, kick: fall, ..*at }
}

fn cast_walk<F: Fn(&Estimate) -> bool>(motor: &mut Motor, route: &mut Route, stub: &mut Stub<F>, ticks: u32, push: Option<(u32, Vec3)>) -> (Option<(Vec3, f32)>, Vec<Walked>) {
    let mut ends = Vec::new();
    for tick in 0..ticks {
        stub.poll = tick;
        stub.free = !(stub.busy)(tick);
        if let Some((at, by)) = push
            && at == tick
        {
            stub.body.feet = stub.body.feet + by;
        }
        let b = stub.body;
        let speed = b.velocity[0].hypot(b.velocity[1]);
        let pose = Pose { feet: b.feet, yaw: b.yaw, speed, velocity: b.velocity, sprint_block: stub.block, ..Default::default() };
        let (decision, walked) = motor.walk_with(route, &pose, 5.0, |_| true, None, Some(stub));
        if walked != Walked::OnTheWay {
            ends.push(walked);
        }
        if decision.keys & key::JUMP != 0 {
            return (Some((b.feet, speed)), ends);
        }
        let played = if stub.sprints { key::FORWARD | key::SPRINT } else { key::FORWARD } | if stub.back { key::BACK } else { 0 };
        // The drive's lining rule after the motor (`drive_tick_inner`): the body plays what it lets through.
        stub.body = stub.step(&stub.body, motor.lined_keys(decision.keys) & played, decision.turn.0);
    }
    (None, ends)
}

/// [press forecast] A body walking in at the cap is pressed on the middle tick of the forecast's run of landing ticks (x -1.25 to
/// -0.725: ticks at -1.25, -1.075, -0.9, -0.725 from x -4.4; the middle, the earlier of two, -1.075), at the cap, one chain or
/// flight a poll.
#[test]
fn a_forecast_press_is_made_on_the_middle_of_the_landing_ticks() {
    let mut motor = cast_motor();
    let mut route = cast_route();
    let mut stub = Stub::new(-4.4, 3.71, |at: &Estimate| (-1.3..=-0.7).contains(&at.feet.x));
    let (pressed, ends) = cast_walk(&mut motor, &mut route, &mut stub, 60, None);
    let (feet, speed) = pressed.unwrap_or_else(|| panic!("no press: {ends:?}"));
    assert!((-1.3..=-0.7).contains(&feet.x) && (speed - 3.71).abs() < 1e-3, "pressed at {feet:?} {speed}");
    assert!(stub.chains >= 1 && stub.flights >= 3, "{} {}", stub.chains, stub.flights);
    let line = motor.forecast.cast_watch.as_ref().map(|watch| watch.text.clone()).unwrap_or_default();
    assert!(line.contains("press forecast: try 1 pressed at plan tick") && line.contains("LLL"), "{line}");
}

/// [press forecast] After a press, one walk tick with the reckoned body at (`x`, `y`) on `footing`, the reckoning's time `known_at`
/// and the newest world's `seen_at`: the keys sent.
fn after_press(motor: &mut Motor, route: &mut Route, stub: &mut Stub<impl Fn(&Estimate) -> bool>, at: (f32, f32, Footing), known_at: u32, seen_at: u32) -> u32 {
    let (x, y, footing) = at;
    let pose = Pose { feet: Vec3::new(x, y, 0.0), yaw: yaw_of([1.0, 0.0]), footing, known_at, seen_at, ..Default::default() };
    motor.walk_with(route, &pose, 5.0, |_| true, None, Some(stub)).0.keys
}

/// [press forecast] A press whose reckoned body comes down off the landing (in the gap, at 5,150 ms) is held, no move key and
/// no jump, and the lip guard, the landing brake and the stuck watches leave it, while the newest world is older than that; a
/// world of that time showing the body up ends the hold, and the press is judged up with the hold in its line (the suite's
/// S235/2: the press landed at the forecast's rest, the reckoning had it fall, and the walk on it took the body back off).
#[test]
fn a_press_the_reckoning_has_down_off_the_landing_is_held_for_a_world() {
    const MOVE_OR_JUMP: u32 = key::FORWARD | key::BACK | key::LEFT | key::RIGHT | key::SPRINT | key::JUMP;
    let mut motor = cast_motor();
    let mut route = cast_route();
    let mut stub = Stub::new(-4.4, 3.5, |at: &Estimate| (-1.3..=-0.7).contains(&at.feet.x));
    let (pressed, ends) = cast_walk(&mut motor, &mut route, &mut stub, 60, None);
    assert!(pressed.is_some(), "no press: {ends:?}");
    for k in 0..3 {
        after_press(&mut motor, &mut route, &mut stub, (0.5 + k as f32 * 0.5, 0.3, Footing::Air), 5_000 + k * 50, 4_000);
        assert!(motor.press_flight() && !motor.press_hold(), "in the air, tick {k}");
    }
    for k in 0..30 {
        let keys = after_press(&mut motor, &mut route, &mut stub, (1.0, -3.0, Footing::Ground), 5_150 + k * 50, 4_000 + k * 30);
        assert!(motor.press_hold() && motor.letting_go(), "down, no world since, tick {k}");
        assert_eq!(keys & MOVE_OR_JUMP, 0, "held, tick {k}");
    }
    after_press(&mut motor, &mut route, &mut stub, (3.2, -1.7, Footing::Ground), 6_700, 5_150);
    assert!(!motor.press_hold());
    let line = motor.take_cast_line().unwrap_or_default();
    assert!(line.contains("landed up") && line.contains("held 1.50 s, the world of 5150 ms"), "{line}");
    assert_eq!(motor.take_held_up(), Some(Vec3::new(3.2, -1.7, 0.0)), "the driver plans again from the body");
    assert_eq!(motor.take_held_up(), None, "once");
}

/// [press forecast] A world at or after the reckoned landing that shows the body down too ends the hold: the walk goes on as
/// before (the press is judged not up at its time).
#[test]
fn a_world_that_shows_the_press_down_ends_its_hold() {
    let mut motor = cast_motor();
    let mut route = cast_route();
    let mut stub = Stub::new(-4.4, 3.5, |at: &Estimate| (-1.3..=-0.7).contains(&at.feet.x));
    let (pressed, ends) = cast_walk(&mut motor, &mut route, &mut stub, 60, None);
    assert!(pressed.is_some(), "no press: {ends:?}");
    for k in 0..3 {
        after_press(&mut motor, &mut route, &mut stub, (0.5 + k as f32 * 0.5, 0.3, Footing::Air), 5_000 + k * 50, 4_000);
    }
    after_press(&mut motor, &mut route, &mut stub, (1.0, -3.0, Footing::Ground), 5_150, 4_000);
    assert!(motor.press_hold());
    after_press(&mut motor, &mut route, &mut stub, (1.0, -3.0, Footing::Ground), 5_200, 5_200);
    assert!(!motor.press_hold() && !motor.letting_go());
    assert_eq!(motor.take_held_up(), None, "not up: the route goes on");
}

/// [press forecast] With the poll's forecast taken by another bot on every other poll, the flights come late: a candidate
/// passed unflown is a miss, so the press is never made off the landing ticks (here none is made on the walk-in; the tries
/// end in a press from rest in them or the link failing).
#[test]
fn late_flights_never_press_off_the_landing_ticks() {
    let mut motor = cast_motor();
    let mut route = cast_route();
    let mut stub = Stub::new(-4.4, 3.5, |at: &Estimate| (-1.3..=-0.7).contains(&at.feet.x));
    stub.busy = |tick| tick % 2 == 1;
    let (pressed, ends) = cast_walk(&mut motor, &mut route, &mut stub, 600, None);
    match pressed {
        Some((feet, _)) => assert!((-1.3..=-0.7).contains(&feet.x), "pressed at {feet:?}"),
        None => assert!(matches!(ends.first(), Some(Walked::JumpFailed(_))), "{ends:?}"),
    }
}

/// [press forecast] No tick of the walk-in lands (only a press at under 0.6 m/s does): the body stops (no key), at rest asks its
/// steps, and presses from the rest (step 0: it and step 1 land).
#[test]
fn a_forecast_with_no_landing_tick_stops_and_presses_from_its_rest() {
    let mut motor = cast_motor();
    let mut route = cast_route();
    let slow = |at: &Estimate| at.velocity[0].hypot(at.velocity[1]) < 1.3 && (-2.0..=-0.4).contains(&at.feet.x);
    let mut stub = Stub::new(-4.4, 3.71, slow);
    let (pressed, ends) = cast_walk(&mut motor, &mut route, &mut stub, 80, None);
    let (feet, speed) = pressed.unwrap_or_else(|| panic!("no press: {ends:?}"));
    assert!((speed - 3.71 / 6.0).abs() < 1e-3 && (-2.0..=-0.4).contains(&feet.x), "pressed at {feet:?} {speed}");
    let line = motor.forecast.cast_watch.as_ref().map(|watch| watch.text.clone()).unwrap_or_default();
    assert!(line.contains("press forecast: try 1 pressed from rest at plan tick 1") && line.contains("walk-in: no run of 3 landing ticks"), "{line}");
}

/// [press forecast, S108] The same rest on a floor that creeps the body 0.0037 m a step with no key (the client's walker on the
/// level_05 gap, the exe and the stand-in alike): the rest ask's body moves off every tick, so the rest is asked from the end
/// of a hold of no key, chained, and pressed from there; the press is the forecast's, from that very body.
#[test]
fn a_creeping_rest_is_asked_from_the_end_of_its_hold() {
    let slow = |at: &Estimate| at.velocity[0].hypot(at.velocity[1]) < 1.3 && (-2.0..=-0.4).contains(&at.feet.x);
    let run = |creep: f32| {
        let mut motor = cast_motor();
        let mut route = cast_route();
        let mut stub = Stub::new(-4.4, 3.71, slow);
        stub.creep = creep;
        let (pressed, ends) = cast_walk(&mut motor, &mut route, &mut stub, 80, None);
        let line = motor.forecast.cast_watch.as_ref().map(|watch| watch.text.clone()).unwrap_or_default();
        (pressed, ends, line)
    };
    let (still, _, line) = run(0.0);
    assert!(still.is_some() && !line.contains("creeps"), "{line}");
    let (pressed, ends, line) = run(-0.0037);
    let (feet, speed) = pressed.unwrap_or_else(|| panic!("no press: {ends:?}"));
    assert!((speed - 3.71 / 6.0).abs() < 1e-3 && (-2.0..=-0.4).contains(&feet.x), "pressed at {feet:?} {speed}");
    assert!(line.contains("pressed from rest at plan tick 1") && line.contains("with no key: asked from the end of a hold"), "{line}");
    assert!(line.contains("rest at the hold's end"), "{line}");
}

/// [take-off rest] [`cast_walk`] with the motor's nav lines of every tick (each try's line) kept.
fn cast_walk_lines<F: Fn(&Estimate) -> bool>(motor: &mut Motor, route: &mut Route, stub: &mut Stub<F>, ticks: u32) -> (Option<(Vec3, f32)>, Vec<Walked>, Vec<String>) {
    let (mut ends, mut lines) = (Vec::new(), Vec::new());
    for tick in 0..ticks {
        stub.poll = tick;
        stub.free = !(stub.busy)(tick);
        let b = stub.body;
        let speed = b.velocity[0].hypot(b.velocity[1]);
        let pose = Pose { feet: b.feet, yaw: b.yaw, speed, velocity: b.velocity, sprint_block: stub.block, ..Default::default() };
        let (decision, walked) = motor.walk_with(route, &pose, 5.0, |_| true, None, Some(stub));
        lines.extend(motor.take_cast_line());
        if walked != Walked::OnTheWay {
            ends.push(walked);
        }
        if decision.keys & key::JUMP != 0 {
            return (Some((b.feet, speed)), ends, lines);
        }
        let played = key::FORWARD | if stub.back { key::BACK } else { 0 };
        stub.body = stub.step(&stub.body, motor.lined_keys(decision.keys) & played, decision.turn.0);
    }
    (None, ends, lines)
}

/// [take-off rest] Only a press from a stand or a step's walk-up 0-0.2 m before the take-off lands (the rev-75 climbs, the exe's
/// standing window): a body there slower than 0.7 m/s.
fn on_the_take_off(at: &Estimate) -> bool {
    at.velocity[0].hypot(at.velocity[1]) < 0.7 && (-0.2..=0.0).contains(&at.feet.x)
}

/// [take-off rest] A gap link whose stored press is a standing one 0.1 m before its take-off (`Slow(0)`, as the builder stores
/// a plain ledge's).
fn stand_route() -> Route {
    gap_route(Leap::Gap(GapPress { lead: mapdata::PressLead::from_metres(0.1), walk: WalkPress::Slow(0), share: mapdata::Share::FULL, aim: PressAim::STRAIGHT, way: None }))
}

/// [take-off rest] A link whose stored press is a standing one ([`stand_route`]) and whose presses land only from a stand on
/// its take-off: no walk-in lands, the first rest (where the stop left the body) finds none, and the try is not spent: the body
/// taps forward onto the stored press's rest, asks there for that press alone and presses it (steps 0 and 1 land, step 2 not:
/// no run of three). Before, the first rest's ask spent the try, each try alike, and the link failed.
#[test]
fn a_first_rest_with_no_press_is_tapped_onto_the_take_off_and_pressed_from_a_stand() {
    let mut motor = cast_motor();
    let mut route = stand_route();
    let mut stub = Stub::new(-4.4, 3.5, on_the_take_off);
    stub.back = true;
    let (to_take_off, pressed_on) = (takeoff_rests::get(takeoff_rests::Slot::ToTakeOff), takeoff_rests::get(takeoff_rests::Slot::PressedOn));
    let (pressed, ends, lines) = cast_walk_lines(&mut motor, &mut route, &mut stub, 300);
    let line = motor.forecast.cast_watch.as_ref().map(|watch| watch.text.clone()).unwrap_or_default();
    let (feet, speed) = pressed.unwrap_or_else(|| panic!("no press: {:?} {line} {lines:#?}", ends.first()));
    assert!((-0.2..=0.0).contains(&feet.x) && speed < 1e-3, "pressed at {feet:?} {speed}: {line}");
    assert!(line.contains("try 1 pressed from rest at plan tick 0"), "{line}");
    assert!(line.contains("take-off rest: no press where it came to rest") && line.contains("take-off rest: tap 1 of 4 forward"), "{line}");
    assert!(takeoff_rests::get(takeoff_rests::Slot::ToTakeOff) > to_take_off && takeoff_rests::get(takeoff_rests::Slot::PressedOn) > pressed_on);
}

/// [take-off rest] A first rest 0.12 m past the take-off (the rev-75 rests 0.07-0.13 m past Vector Laboratory's 1.12 m climb
/// flew `SSSSSS`) taps back onto the take-off rest and presses from a stand.
#[test]
fn a_first_rest_past_the_take_off_is_tapped_back_onto_it() {
    let mut motor = cast_motor();
    let mut route = stand_route();
    let mut stub = Stub::new(0.12, 0.0, on_the_take_off);
    stub.back = true;
    let (pressed, ends, lines) = cast_walk_lines(&mut motor, &mut route, &mut stub, 300);
    let line = motor.forecast.cast_watch.as_ref().map(|watch| watch.text.clone()).unwrap_or_default();
    let (feet, speed) = pressed.unwrap_or_else(|| panic!("no press: {:?} {line} {lines:#?}", ends.first()));
    assert!((-0.2..=0.0).contains(&feet.x) && speed < 1e-3, "pressed at {feet:?} {speed}: {line}");
    assert!(line.contains("take-off rest: tap 1 of 4 back"), "{line}");
}

/// [take-off rest] A link flown at the walk cap ([`cast_route`]) has no stored press from rest: a first rest that finds no
/// press spends the try there, as before, with no tap onto the take-off (the 96-match bench of 2026-11-29: such re-asks pressed
/// where the forecast had refused).
#[test]
fn a_link_flown_at_the_cap_is_not_tapped_onto_its_take_off() {
    let mut motor = cast_motor();
    let mut route = cast_route();
    let mut stub = Stub::new(-4.4, 3.5, on_the_take_off);
    stub.back = true;
    let (pressed, _, lines) = cast_walk_lines(&mut motor, &mut route, &mut stub, 300);
    let all = lines.join("\n");
    assert!(all.contains("spent: no press from rest"), "{all}");
    assert!(!all.contains("take-off rest: no press where it came to rest") && !all.contains("take-off rest: tap"), "{all}");
    let line = motor.forecast.cast_watch.as_ref().map(|watch| watch.text.clone()).unwrap_or_default();
    assert!(pressed.is_none_or(|_| !line.contains("from rest at plan tick 0")), "no standing press: {line}");
}

/// [take-off rest] A first rest that presses is pressed there, as before: no tap (the creeping and slow-press tests above are
/// the same rests; here the count of taps does not move).
#[test]
fn a_first_rest_that_presses_is_not_moved() {
    let slow = |at: &Estimate| at.velocity[0].hypot(at.velocity[1]) < 1.3 && (-2.0..=-0.4).contains(&at.feet.x);
    let mut motor = cast_motor();
    let mut route = cast_route();
    let mut stub = Stub::new(-4.4, 3.71, slow);
    let (pressed, ends, lines) = cast_walk_lines(&mut motor, &mut route, &mut stub, 80);
    assert!(pressed.is_some(), "{ends:?} {lines:#?}");
    let line = motor.forecast.cast_watch.as_ref().map(|watch| watch.text.clone()).unwrap_or_default();
    assert!(line.contains("try 1 pressed from rest at plan tick 1") && !line.contains("take-off rest"), "{line}");
}

/// [sprint pass] A gap link up 1.1 m (over the standing jump's top) with a walking press stored, its landing 1 m on.
fn rising_cast_route() -> Route {
    let leap = Leap::Gap(GapPress { lead: mapdata::PressLead::from_metres(0.6), walk: WalkPress::Cap, share: mapdata::Share::UNFLOWN, aim: PressAim::STRAIGHT, way: None });
    let p = |x: f32, y: f32, jump: Option<Leap>| Waypoint { at: Vec3::new(x, y, 0.0), node: 0, jump, low: false };
    Route::new(vec![p(-10.0, 0.0, None), p(0.0, 0.0, None), p(1.0, 1.1, Some(leap)), p(4.0, 1.1, None)])
}

/// [sprint pass] Up a link over the standing jump's top the walk-in sprints onto the line, its plan is chained and flown with
/// forward and the sprint, and the press is made sprinting on the middle of the landing ticks (here only a press at over 4 m/s
/// lands, x -2 to -1). The same link with the sprint refused (the bar) walks in at the cap, as before.
#[test]
fn a_rise_over_the_standing_jump_is_walked_in_and_pressed_at_a_sprint() {
    let fast = |at: &Estimate| at.velocity[0].hypot(at.velocity[1]) > 4.0 && (-2.0..=-1.0).contains(&at.feet.x);
    let mut motor = cast_motor();
    let mut route = rising_cast_route();
    let mut stub = Stub::new(-6.0, 3.5, fast);
    stub.sprints = true;
    let (pressed, ends) = cast_walk(&mut motor, &mut route, &mut stub, 80, None);
    let (feet, speed) = pressed.unwrap_or_else(|| panic!("no press: {ends:?}"));
    assert!((-2.0..=-1.0).contains(&feet.x) && speed > 4.0, "pressed at {feet:?} {speed}");
    assert_eq!(stub.body.keys & (key::FORWARD | key::SPRINT), key::FORWARD | key::SPRINT, "sprinting into the press");
    let line = motor.forecast.cast_watch.as_ref().map(|watch| watch.text.clone()).unwrap_or_default();
    assert!(line.contains("press forecast: try 1 pressed sprinting at plan tick"), "{line}");
    // The sprint refused (the bar): no sprint pass, the walk-in at the cap (no press: only a sprint lands here).
    let mut motor = cast_motor();
    let mut route = rising_cast_route();
    let mut stub = Stub::new(-6.0, 3.5, fast);
    stub.sprints = true;
    stub.block = Some(SprintBlock::Tired);
    let (pressed, _) = cast_walk(&mut motor, &mut route, &mut stub, 80, None);
    assert_eq!(pressed, None, "a walk-in at the cap");
}

/// [sprint pass] A sprint walk-in with no landing tick (only a slow press lands): the body stops and presses from its rest as
/// before, and the link is learned for the sprint alone (the next try walks in at the cap).
#[test]
fn a_sprint_walk_in_with_no_run_falls_back_to_the_rest_and_is_learned() {
    let slow = |at: &Estimate| at.velocity[0].hypot(at.velocity[1]) < 1.3 && (-2.0..=-0.4).contains(&at.feet.x);
    let mut motor = cast_motor();
    let mut route = rising_cast_route();
    let mut stub = Stub::new(-6.0, 3.71, slow);
    stub.sprints = true;
    let (pressed, ends) = cast_walk(&mut motor, &mut route, &mut stub, 120, None);
    let (feet, speed) = pressed.unwrap_or_else(|| panic!("no press: {ends:?}"));
    assert!((speed - 3.71 / 6.0).abs() < 1e-3 && (-2.0..=-0.4).contains(&feet.x), "pressed at {feet:?} {speed}");
    let line = motor.forecast.cast_watch.as_ref().map(|watch| watch.text.clone()).unwrap_or_default();
    assert!(line.contains("pressed from rest") && line.contains("sprint walk-in: no run of 3 landing ticks"), "{line}");
    let learned = stub.learned.get(Vec3::ZERO, Vec3::new(1.0, 1.1, 0.0), Pose::default().walk_cap.ms());
    assert_eq!((learned.sprint_in, learned.walk_in), (WalkIn::NoRun, WalkIn::Unknown));
}

/// [press forecast] A walk-in that found no run (every candidate flown) is learned for the match: the next bot at the link (a
/// fresh motor, the same match's store) skips the walk-in, stops and presses from its rest, with fewer flights.
#[test]
fn a_walk_in_with_no_run_is_skipped_on_the_next_crossing() {
    let slow = |at: &Estimate| at.velocity[0].hypot(at.velocity[1]) < 1.3 && (-2.0..=-0.4).contains(&at.feet.x);
    let mut stub = Stub::new(-4.4, 3.71, slow);
    let mut route = cast_route();
    let (pressed, ends) = cast_walk(&mut cast_motor(), &mut route, &mut stub, 80, None);
    assert!(pressed.is_some(), "{ends:?}");
    let (take_off, landing) = (Vec3::new(0.0, 0.0, 0.0), Vec3::new(3.0, -1.7, 0.0));
    assert_eq!(stub.learned.get(take_off, landing, 3.71).walk_in, WalkIn::NoRun);
    let first = stub.flights + stub.chains;
    let learned = std::mem::take(&mut stub.learned);
    let mut stub = Stub::new(-4.4, 3.71, slow);
    stub.learned = learned;
    let mut motor = cast_motor();
    let mut route = cast_route();
    let (pressed, ends) = cast_walk(&mut motor, &mut route, &mut stub, 80, None);
    assert!(pressed.is_some(), "{ends:?}");
    let line = motor.forecast.cast_watch.as_ref().map(|watch| watch.text.clone()).unwrap_or_default();
    assert!(line.contains("walk-in skipped (no run here this match)") && !line.contains("walk-in: no run"), "{line}");
    assert!(stub.flights + stub.chains < first, "{} against {first}", stub.flights + stub.chains);
}

/// [press forecast] No press from anywhere lands: each try is spent (backed off to the run-up, walked in again) and after
/// [`JUMP_TRIES`] the link fails, no press made.
#[test]
fn a_forecast_that_never_lands_spends_its_tries_and_the_link_fails() {
    let mut motor = cast_motor();
    let mut route = cast_route();
    let mut stub = Stub::new(-4.4, 3.5, |_: &Estimate| false);
    let spent = press_casts::get(press_casts::Slot::SpentNoPress) + press_casts::get(press_casts::Slot::SpentRestAgain) + press_casts::get(press_casts::Slot::SpentDeadline);
    let (pressed, ends) = cast_walk(&mut motor, &mut route, &mut stub, 600, None);
    assert_eq!(pressed, None);
    assert!(matches!(ends.first(), Some(Walked::JumpFailed(_))), "{ends:?}");
    let now = press_casts::get(press_casts::Slot::SpentNoPress) + press_casts::get(press_casts::Slot::SpentRestAgain) + press_casts::get(press_casts::Slot::SpentDeadline);
    assert!(now - spent >= u64::from(JUMP_TRIES), "{}", now - spent);
    // [keep off] The link's fault, as the forecast flew every press from a rest: another jump's take-off is not asked for.
    let take_off = Vec3::new(0.0, 0.0, 0.0);
    assert!(motor.no_press_lands(take_off), "{:?}", motor.route_jump.jump_try);
    assert!(!motor.no_press_lands(take_off + Vec3::new(1.0, 0.0, 0.0)));
    motor.route_jump.jump_try = motor.route_jump.jump_try.map(|jump| super::press::JumpTry { pressed: Some(1), ..jump });
    assert!(!motor.no_press_lands(take_off), "pressed once: the body's");
}

/// [press forecast] A body pushed off the chain's place (2 cm sideways after the lock, inside [`LOCK_SIDE_M`]) is planned again from where it is, and
/// still pressed in the landing ticks.
#[test]
fn a_pushed_body_is_planned_again() {
    let mut motor = cast_motor();
    let mut route = cast_route();
    let mut stub = Stub::new(-4.4, 3.71, |at: &Estimate| (-1.3..=-0.7).contains(&at.feet.x));
    let moved = press_casts::get(press_casts::Slot::Moved);
    let (pressed, ends) = cast_walk(&mut motor, &mut route, &mut stub, 60, Some((10, Vec3::new(0.0, 0.0, 0.02))));
    let (feet, _) = pressed.unwrap_or_else(|| panic!("no press: {ends:?}"));
    assert!((-1.3..=-0.7).contains(&feet.x), "pressed at {feet:?}");
    assert!(press_casts::get(press_casts::Slot::Moved) > moved, "planned again");
    assert!(stub.chains >= 2, "{}", stub.chains);
}

/// [try deadline] batt-m3's spawn exit: a body that teammates push back out of the lock (here 2.65 m before the take-off,
/// held back to 3.4 m whenever it gets to 2.0 m, for 5 s) spends no try by the deadline: the deadline runs from its last
/// arrival at the lock, and each push starts it again (the try's line says so). Let go, it is pressed in the landing
/// ticks on its first try.
#[test]
fn a_body_pushed_back_out_of_the_lock_spends_no_try_by_the_deadline() {
    let mut motor = cast_motor();
    let mut route = cast_route();
    let mut stub = Stub::new(-4.4, 3.5, |at: &Estimate| (-1.3..=-0.7).contains(&at.feet.x));
    let mut pushes = 0;
    let mut pressed = None;
    for tick in 0..200 {
        stub.poll = tick;
        stub.free = true;
        if tick < 100 && stub.body.feet.x > -2.0 {
            stub.body.feet.x = -3.4;
            pushes += 1;
        }
        let b = stub.body;
        let speed = b.velocity[0].hypot(b.velocity[1]);
        let pose = Pose { feet: b.feet, yaw: b.yaw, speed, velocity: b.velocity, ..Default::default() };
        let (decision, walked) = motor.walk_with(&mut route, &pose, 5.0, |_| true, None, Some(&mut stub));
        assert!(!matches!(walked, Walked::JumpFailed(_)), "tick {tick}: the link failed");
        if decision.keys & key::JUMP != 0 {
            pressed = Some((tick, b.feet));
            break;
        }
        stub.body = stub.step(&stub.body, motor.lined_keys(decision.keys) & key::FORWARD, decision.turn.0);
    }
    assert!(pushes >= 5, "{pushes} pushes");
    let (tick, feet) = pressed.expect("no press after the pushes");
    assert!(tick >= 100 && (-1.3..=-0.7).contains(&feet.x), "pressed at tick {tick} at {feet:?}");
    // Try 1: no try was spent while the body was held back; the pushes' restarts are in its line.
    let line = motor.forecast.cast_watch.as_ref().map(|watch| watch.text.clone()).unwrap_or_default();
    assert!(line.contains("try 1 pressed") && line.contains("deadline restarted: off the lock"), "{line}");
}

#[test]
fn motor_new_life_resets_transient_state_and_preserves_link_tries() {
    let mut rng = Rng::new(7);
    let mut motor = Motor::new(Feel::default(), &mut rng);
    let take_off = Vec3::new(1.0, 0.0, 2.0);
    let landing = Vec3::new(3.0, 1.0, 2.0);
    motor.route_jump.link_tries.set(take_off, landing, 2);
    motor.landing.stay = Stay::Settling { since: 10 };
    motor.drops.walk_off = super::super::walk_off::WalkOff::LetGo {
        link: super::super::path::WalkOffRelease {
            take_off,
            landing,
            let_go: super::super::path::LetGo::Standing,
            crouched: false,
            line: super::super::path::DropLine::ToLanding,
        },
        since: 10,
        from: take_off,
        along: 0.2,
        step: 0.1,
        still_on_top: 0,
    };
    motor.key_pick.key_hold = Some(KeyHold { sector: 1, at: 10, held: 3 });
    motor.drops.last_s = Some(4.5);
    motor.bar.tired = true;
    motor.hops.trail.push_back((10, take_off));
    motor.forecast.watch_now = WatchNow::Hold;

    assert!(motor.new_life(), "should report active stay/walk_off cleared");
    assert_eq!(motor.landing.stay, Stay::Idle);
    assert_eq!(motor.drops.walk_off, super::super::walk_off::WalkOff::Idle);
    assert!(motor.key_pick.key_hold.is_none());
    assert!(motor.drops.last_s.is_none());
    assert!(!motor.bar.tired);
    assert!(motor.hops.trail.is_empty());
    assert_eq!(motor.forecast.watch_now, WatchNow::Off);
    assert!(!motor.letting_go());
    // Cross-life match knowledge (A387) is preserved.
    assert_eq!(motor.route_jump.link_tries.of(take_off, landing), 2);
    // Second call with clean state reports no leaked active state.
    assert!(!motor.new_life());
}

#[test]
fn stay_flying_and_settling_time_out_instead_of_hanging_forever() {
    let mut rng = Rng::new(9);
    let mut motor = Motor::new(Feel::default(), &mut rng);
    motor.decision.clock = 100;
    motor.landing.stay = Stay::Pressed { at: 100, landing: StayLanding::LetGo };
    let air_pose = Pose { footing: Footing::Air, speed: 3.0, ..Default::default() };

    // Enter Flying at clock 100.
    let _ = motor.stay_keys(&air_pose, key::FORWARD);
    assert_eq!(motor.landing.stay, Stay::Flying { since: 100, landing: StayLanding::LetGo });

    // Still Flying at 1.95 s (39 ticks).
    motor.decision.clock = 139;
    let _ = motor.stay_keys(&air_pose, key::FORWARD);
    assert_eq!(motor.landing.stay, Stay::Flying { since: 100, landing: StayLanding::LetGo });

    // At 2.0 s (40 ticks): times out back to Idle.
    motor.decision.clock = 140;
    let _ = motor.stay_keys(&air_pose, key::FORWARD);
    assert_eq!(motor.landing.stay, Stay::Idle);

    // Now test Settling timeout on a sliding slope (speed stays >= STILL_MS).
    motor.decision.clock = 200;
    motor.landing.stay = Stay::Flying { since: 195, landing: StayLanding::LetGo };
    let sliding_pose = Pose { footing: Footing::Ground, speed: 1.2, ..Default::default() };
    let keys = motor.stay_keys(&sliding_pose, key::FORWARD | key::SPRINT);
    assert_eq!(motor.landing.stay, Stay::Settling { since: 200 });
    assert_eq!(keys, 0, "Settling strips move keys while active");
    assert!(motor.letting_go());

    // Still Settling at 0.95 s (19 ticks).
    motor.decision.clock = 219;
    let keys = motor.stay_keys(&sliding_pose, key::FORWARD | key::SPRINT);
    assert_eq!(motor.landing.stay, Stay::Settling { since: 200 });
    assert_eq!(keys, 0);

    // At 1.0 s (20 ticks): times out to Idle and stops stripping keys.
    motor.decision.clock = 220;
    let keys = motor.stay_keys(&sliding_pose, key::FORWARD | key::SPRINT);
    assert_eq!(motor.landing.stay, Stay::Idle);
    assert_eq!(keys, key::FORWARD | key::SPRINT);
    assert!(!motor.letting_go());
}

/// [NAV-5] A hip-look (`walk_aiming_with` with `sprint_block: None`) during a press-forecast approach
/// and locked plan does not wipe `self.cast`, does not turn off the locked chain, and presses cleanly on try 1.
#[test]
fn walk_aiming_with_preserves_press_forecast_across_hip_glances() {
    let mut motor = cast_motor();
    let mut route = cast_route();
    let mut stub = Stub::new(-4.4, 3.5, |at: &Estimate| (-1.3..=-0.7).contains(&at.feet.x));
    let mut pressed = None;
    let mut aimed_ticks = 0u32;
    let mut lined_glances = 0u32;
    for tick in 0..80 {
        stub.poll = tick;
        stub.free = true;
        let b = stub.body;
        let speed = b.velocity[0].hypot(b.velocity[1]);
        let pose = Pose { feet: b.feet, yaw: b.yaw, speed, velocity: b.velocity, ..Default::default() };
        let (decision, walked) = if tick % 2 == 1 {
            aimed_ticks += 1;
            // Once lined up for the forecast press, glance 45 deg off-course: lined forecast must hold yaw and cast.
            let glance = if motor.decision.jump_line.is_some() {
                lined_glances += 1;
                b.yaw + 0.8
            } else {
                b.yaw
            };
            motor.walk_aiming_with(&mut route, &pose, 5.0, |_| true, (glance, 0.0), Some(&mut stub))
        } else {
            motor.walk_with(&mut route, &pose, 5.0, |_| true, None, Some(&mut stub))
        };
        assert_eq!(walked, Walked::OnTheWay, "tick {tick}: {walked:?}");
        if tick >= 5 {
            assert!(motor.forecast.cast.is_some(), "tick {tick}: walk_aiming_with wiped self.cast");
        }
        if decision.keys & key::JUMP != 0 {
            pressed = Some(b.feet);
            break;
        }
        stub.body = stub.step(&stub.body, motor.lined_keys(decision.keys) & key::FORWARD, decision.turn.0);
    }
    let feet = pressed.expect("forecast press should fire despite hip-look ticks");
    assert!(aimed_ticks >= 5 && lined_glances >= 3, "aimed={aimed_ticks}, lined_glances={lined_glances}");
    assert!((-1.3..=-0.7).contains(&feet.x), "pressed in window: {feet:?}");
    assert_eq!(stub.chains, 1, "forecast plan should not be reset by walk_aiming_with");
}

/// [NAV-5] `walk_aiming_with` without `pose.sprint_block` executes lined `SprintGap` jumps instead of
/// returning `Walked::JumpRefused`; with `pose.sprint_block = Some(SprintBlock::Aiming)` it still refuses.
#[test]
fn walk_aiming_with_runs_sprint_gap_without_block_and_refuses_with_block() {
    let mut rng = Rng::new(3);
    let mut motor = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
    motor.gait.walking = true;
    let yaw = yaw_of([1.0, 0.0]);
    let run_pose = Pose {
        feet: Vec3::new(-2.0, 0.0, 0.0),
        yaw,
        speed: 5.0,
        velocity: [5.0, 0.0],
        ..Default::default()
    };
    let (run, walked) = motor.walk_aiming_with(&mut gap_route(sprint_link(None)), &run_pose, 5.0, |_| true, (yaw + 0.9, 0.0), None);
    assert_eq!(walked, Walked::OnTheWay, "hip-look without sprint_block must not refuse SprintGap");
    assert_eq!(run.keys & (key::FORWARD | key::SPRINT), key::FORWARD | key::SPRINT, "lined sprint jump sprints: {:#x}", run.keys);

    let press_pose = Pose {
        feet: Vec3::new(-0.85, 0.0, 0.0),
        yaw,
        speed: 5.0,
        velocity: [5.0, 0.0],
        ..Default::default()
    };
    let (press, walked) = motor.walk_aiming_with(&mut gap_route(sprint_link(None)), &press_pose, 5.0, |_| true, (yaw + 0.9, 0.0), None);
    assert_eq!(walked, Walked::OnTheWay);
    assert_ne!(press.keys & key::JUMP, 0, "hip-look SprintGap presses jump at lead: {:#x}", press.keys);

    // Actual ADS sprint block still refuses a sprint-only SprintGap.
    let mut rng = Rng::new(3);
    let mut blocked = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
    blocked.gait.walking = true;
    let ads_pose = Pose { sprint_block: Some(SprintBlock::Aiming), ..run_pose };
    let (dec, walked) = blocked.walk_aiming_with(&mut gap_route(sprint_link(None)), &ads_pose, 5.0, |_| true, (yaw + 0.9, 0.0), None);
    assert_eq!(walked, Walked::JumpRefused(Vec3::ZERO));
    assert_eq!(dec.keys, 0);
}

/// [NAV-5] `walk_aiming_with` applies `step_cap` look-ahead capping and respects `press_hold()`.
#[test]
fn walk_aiming_with_applies_step_cap_and_press_hold() {
    let mut rng = Rng::new(11);
    let mut motor = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
    let p = |x: f32, y: f32| Waypoint { at: Vec3::new(x, y, 0.0), node: 0, jump: None, low: false };
    let mut route = Route::new(vec![p(0.0, 0.0), p(1.0, 0.0), p(1.2, 0.25), p(5.0, 0.25)]);
    let pose = Pose {
        feet: Vec3::new(0.5, 0.0, 0.0),
        yaw: yaw_of([1.0, 0.0]),
        speed: 3.0,
        velocity: [3.0, 0.0],
        ..Default::default()
    };
    let (_, walked) = motor.walk_aiming_with(&mut route, &pose, 5.0, |_| true, (pose.yaw + 0.5, 0.0), None);
    assert_eq!(walked, Walked::OnTheWay);
    assert_eq!(motor.last_steer().map(|(_, src)| src), Some("aim_clear_step_cap"));

    // While a forecast press watch is in Held phase (reckoning down off landing, awaiting a world),
    // walk_aiming_with must strip move and jump keys just like walk_with.
    let mut rng = Rng::new(11);
    let mut motor = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
    motor.decision.clock = 100;
    motor.forecast.cast_watch = Some(CastWatch {
        at: 80,
        take_off: Vec3::ZERO,
        landing: Vec3::new(2.0, 1.0, 0.0),
        cap: 3.5,
        rest_lead: None,
        forecast: None,
        text: String::new(),
        phase: WatchPhase::Held { at: 500, tick: 95, feet: Vec3::new(0.5, 0.0, 0.0) },
    });
    let hold_pose = Pose {
        feet: Vec3::new(0.5, 0.0, 0.0),
        yaw: yaw_of([1.0, 0.0]),
        footing: Footing::Ground,
        known_at: 550,
        seen_at: 400,
        ..Default::default()
    };
    let (dec, walked) = motor.walk_aiming_with(&mut route, &hold_pose, 5.0, |_| true, (hold_pose.yaw + 0.5, 0.0), None);
    assert_eq!(walked, Walked::OnTheWay);
    assert!(motor.press_hold(), "cast_watch_tick must run in walk_aiming_with");
    assert_eq!(dec.keys & (key::FORWARD | key::BACK | key::LEFT | key::RIGHT | key::SPRINT | key::JUMP), 0);
}

#[test]
fn look_ahead_calls_clear_once_per_candidate_target() {
    let mut rng = Rng::new(7);
    let motor = Motor::new(Feel::default(), &mut rng);
    let p = |x: f32| Waypoint { at: Vec3::new(x, 0.0, 0.0), node: 0, jump: None, low: false };
    let route = Route::new(vec![p(0.0), p(10.0)]);
    // Clear at initial look-ahead: `clear` must be invoked exactly once (no trailing duplicate call).
    let calls = std::cell::Cell::new(0u32);
    let (target, ok) = motor.look_ahead(
        &route,
        0.0,
        4.0,
        &|_| {
            calls.set(calls.get() + 1);
            true
        },
        RouteHeight::Floor,
    );
    assert!(ok);
    assert!((target.x - 4.0).abs() < 1e-4);
    assert_eq!(calls.get(), 1, "clear initial look-ahead must call `clear` once, not twice");

    // Blocked past 1.5 m, clear within 1.5 m: each step calls `clear` once, no extra call on exit.
    let calls = std::cell::Cell::new(0u32);
    let (target, ok) = motor.look_ahead(
        &route,
        0.0,
        4.0,
        &|pt| {
            calls.set(calls.get() + 1);
            pt.x <= 1.5
        },
        RouteHeight::Floor,
    );
    assert!(ok);
    assert!(target.x <= 1.5);
    // 4.0 (false) -> 2.4 (false) -> 1.44 (true) = 3 calls total.
    assert_eq!(calls.get(), 3, "shortening look-ahead must call `clear` once per candidate");
}

#[test]
fn down_land_y_m_accepts_sloped_down_landing_without_weakening_is_up() {
    let take_off = Vec3::new(0.0, 2.0, 0.0);
    let down_landing = Vec3::new(2.0, 0.0, 0.0);
    // 0.50 m below/above a downward landing is within DOWN_LAND_Y_M (0.60 m), outside UP_M (0.35 m).
    assert!(on_landing(Vec3::new(2.0, 0.50, 0.0), down_landing));
    assert!(on_landing(Vec3::new(2.0, -0.50, 0.0), down_landing));
    assert!(!on_landing(Vec3::new(2.0, 0.65, 0.0), down_landing));
    // Upward `is_up` MUST remain strictly governed by UP_M = 0.35 m.
    let up_take_off = Vec3::new(0.0, 0.0, 0.0);
    let up_landing = Vec3::new(1.0, 1.0, 0.0);
    assert!(!is_up(Vec3::new(1.0, 0.55, 0.0), up_take_off, up_landing), "0.45 m below upward ledge must not count as up");
    assert!(is_up(Vec3::new(1.0, 0.70, 0.0), up_take_off, up_landing), "0.30 m below upward ledge counts as up");
    let _ = take_off;
}

/// [press forecast] Starvation of the match's single `PressToken` pauses `PLAN_DEADLINE_S` up to
/// `MAX_STARVE_GRACE_TICKS` (2.0 s) so a bot waiting at the lock does not falsely hit `CastWhy::Deadline` at 2.0 s,
/// while prolonged starvation past `PLAN_DEADLINE_S + 2.0 s` still terminates cleanly with `CastWhy::Deadline`.
#[test]
fn press_token_starvation_pauses_deadline_with_bounded_grace() {
    let slow = |at: &Estimate| at.velocity[0].hypot(at.velocity[1]) < 1.3 && (-2.0..=-0.4).contains(&at.feet.x);

    // Starved for 50 ticks (2.5 s > PLAN_DEADLINE_S = 2.0 s), then token becomes available:
    // must NOT hit CastWhy::Deadline and must press cleanly on try 1.
    let mut motor = cast_motor();
    let mut route = cast_route();
    let mut stub = Stub::new(-0.8, 0.0, slow);
    stub.busy = |tick| tick < 50;
    let (pressed, ends, lines) = cast_walk_lines(&mut motor, &mut route, &mut stub, 100);
    assert!(pressed.is_some(), "should press once token frees at 2.5 s: ends={ends:?} lines={lines:?}");
    assert!(
        lines.iter().all(|l| !l.contains("no press 2 s after the lock")),
        "must not spend a try by deadline during 2.5 s token starvation: {lines:?}"
    );
    let watch = motor.forecast.cast_watch.as_ref().map(|w| w.text.clone()).unwrap_or_default();
    assert!(watch.contains("try 1 pressed from rest"), "{watch}");

    // Prolonged starvation past PLAN_DEADLINE_S + MAX_STARVE_GRACE_TICKS (> 4.0 s):
    // must NOT spend at 2.5 s, and MUST spend cleanly with CastWhy::Deadline shortly after 4.0 s.
    let mut motor = cast_motor();
    let mut route = cast_route();
    let mut stub = Stub::new(-0.8, 0.0, slow);
    stub.busy = |_| true;
    let (pressed, _, early_lines) = cast_walk_lines(&mut motor, &mut route, &mut stub, 55);
    assert_eq!(pressed, None);
    assert!(
        early_lines.is_empty(),
        "should still be inside starvation grace at 2.75 s: {early_lines:?}"
    );
    let (pressed, _, late_lines) = cast_walk_lines(&mut motor, &mut route, &mut stub, 45);
    assert_eq!(pressed, None);
    assert!(
        late_lines.iter().any(|l| l.contains("spent: no press 2 s after the lock")),
        "prolonged starvation past 4.0 s must still hit CastWhy::Deadline: {late_lines:?}"
    );
}

/// [sprint pass] A wide level or moderate-rise gap (`span >= WIDE_GAP_SPRINT_M` and `rise >= WIDE_GAP_MIN_RISE_M`)
/// selects `CastGait::Sprint` in `CastLink::pass` even when `rise <= STANDING_JUMP_M`, and falls back to
/// `CastGait::Walk` when sprint is refused or `learned.sprint_in == WalkIn::NoRun`.
#[test]
fn wide_gap_pass_selects_sprint_and_falls_back_on_refusal_or_learned_no_run() {
    let cap = mapdata::controller::jump::WALK_CAP_MS;
    let sprint_ms = mapdata::controller::jump::Flight { cap, dy: 0.0 }.sprint_ms();
    let walk_zone = (0.4, 1.6);
    let stored_sprint = (0.4, 1.95);

    // Wide gap with rise = 0.0 and rise = 0.69 (<= STANDING_JUMP_M): picks CastGait::Sprint with sprint_zone.
    assert_eq!(
        CastLink::pass(0.0, true, true, LinkLearned::default(), walk_zone, stored_sprint, cap),
        (CastGait::Sprint, stored_sprint, sprint_ms)
    );
    assert_eq!(
        CastLink::pass(0.69, true, true, LinkLearned::default(), walk_zone, SPRINT_PASS_ZONE, cap),
        (CastGait::Sprint, SPRINT_PASS_ZONE, sprint_ms)
    );
    // Refused sprint (`!may_sprint`) or learned sprint `NoRun`: falls back to CastGait::Walk.
    assert_eq!(
        CastLink::pass(0.0, true, false, LinkLearned::default(), walk_zone, stored_sprint, cap),
        (CastGait::Walk, walk_zone, cap)
    );
    let no_sprint = LinkLearned { sprint_in: WalkIn::NoRun, ..Default::default() };
    assert_eq!(
        CastLink::pass(0.69, true, true, no_sprint, walk_zone, SPRINT_PASS_ZONE, cap),
        (CastGait::Walk, walk_zone, cap)
    );
    // Narrow gap with rise <= STANDING_JUMP_M stays CastGait::Walk.
    assert_eq!(
        CastLink::pass(0.69, false, true, LinkLearned::default(), walk_zone, SPRINT_PASS_ZONE, cap),
        (CastGait::Walk, walk_zone, cap)
    );

    // End-to-end: 3.0 m wide gap with rise = +0.69 m (<= STANDING_JUMP_M) where only sprint speed (> 4 m/s) lands.
    let leap = Leap::Gap(GapPress {
        lead: mapdata::PressLead::from_metres(0.6),
        walk: WalkPress::Cap,
        share: mapdata::Share::UNFLOWN,
        aim: PressAim::STRAIGHT,
        way: None,
    });
    let p = |x: f32, y: f32, jump: Option<Leap>| Waypoint { at: Vec3::new(x, y, 0.0), node: 0, jump, low: false };
    let mut route = Route::new(vec![p(-10.0, 0.0, None), p(0.0, 0.0, None), p(3.0, 0.69, Some(leap)), p(6.0, 0.69, None)]);
    let fast = |at: &Estimate| at.velocity[0].hypot(at.velocity[1]) > 4.0 && (-2.0..=-1.0).contains(&at.feet.x);
    let mut motor = cast_motor();
    let mut stub = Stub::new(-6.0, 3.5, fast);
    stub.sprints = true;
    let (pressed, ends) = cast_walk(&mut motor, &mut route, &mut stub, 80, None);
    let (feet, speed) = pressed.unwrap_or_else(|| panic!("wide gap should press sprinting: {ends:?}"));
    assert!((-2.0..=-1.0).contains(&feet.x) && speed > 4.0, "pressed at {feet:?} {speed}");
    let line = motor.forecast.cast_watch.as_ref().map(|w| w.text.clone()).unwrap_or_default();
    assert!(line.contains("press forecast: try 1 pressed sprinting at plan tick"), "{line}");
}

/// [sprint pass] On a shorter balcony where the full `SPRINT_PASS_ZONE` run-up (clamped to 3.70 m) is blocked
/// (`clear(at(3.70)) == false`) but the stored sprint run-up (`most + SPRINT_RUN_UP_M`, 2.10 m) is clear, both
/// wide gaps and rising jumps (`rise > STANDING_JUMP_M`) still pick `CastGait::Sprint` with `stored_sprint_zone`
/// instead of falling back to `CastGait::Walk`.
#[test]
fn wide_gap_on_short_balcony_uses_stored_sprint_zone() {
    let leap = Leap::Gap(GapPress {
        lead: mapdata::PressLead::from_metres(0.6),
        walk: WalkPress::Cap,
        share: mapdata::Share::UNFLOWN,
        aim: PressAim::STRAIGHT,
        way: None,
    });
    let p = |x: f32, y: f32, jump: Option<Leap>| Waypoint { at: Vec3::new(x, y, 0.0), node: 0, jump, low: false };
    let fast = |at: &Estimate| at.velocity[0].hypot(at.velocity[1]) > 4.0 && (-1.8..=-0.6).contains(&at.feet.x);

    // Short balcony (x >= -3.2): blocks full 3.70 m run-up, clears stored sprint run-up (2.10-2.60 m).
    for (label, target) in [("wide gap", p(3.0, 0.0, Some(leap))), ("rising jump", p(1.0, 1.15, Some(leap)))] {
        let mut route = Route::new(vec![p(-3.2, 0.0, None), p(0.0, 0.0, None), target, p(6.0, target.at.y, None)]);
        let mut motor = cast_motor();
        let mut stub = Stub::new(-3.1, 3.5, fast);
        stub.sprints = true;
        let mut pressed = None;
        for tick in 0..80 {
            stub.poll = tick;
            stub.free = true;
            let b = stub.body;
            let speed = b.velocity[0].hypot(b.velocity[1]);
            let pose = Pose { feet: b.feet, yaw: b.yaw, speed, velocity: b.velocity, ..Default::default() };
            let (decision, walked) = motor.walk_with(&mut route, &pose, 5.0, |pt| pt.x >= -3.2, None, Some(&mut stub));
            assert_eq!(walked, Walked::OnTheWay, "{label} tick {tick}: {walked:?}");
            if decision.keys & key::JUMP != 0 {
                pressed = Some((b.feet, speed));
                break;
            }
            stub.body = stub.step(&stub.body, motor.lined_keys(decision.keys) & (key::FORWARD | key::SPRINT), decision.turn.0);
        }
        let (feet, speed) = pressed.unwrap_or_else(|| panic!("{label}: short balcony must press sprinting via stored sprint zone"));
        assert!((-1.8..=-0.6).contains(&feet.x) && speed > 4.0, "{label}: pressed at {feet:?} {speed}");
        let line = motor.forecast.cast_watch.as_ref().map(|w| w.text.clone()).unwrap_or_default();
        assert!(line.contains("pressed sprinting"), "{label}: {line}");
    }

    // Balcony too short even for the stored sprint run-up (x >= -1.8 < 2.10 m): falls back to Walk (no sprint press).
    let mut route = Route::new(vec![p(-1.8, 0.0, None), p(0.0, 0.0, None), p(3.0, 0.0, Some(leap)), p(6.0, 0.0, None)]);
    let mut motor = cast_motor();
    let mut stub = Stub::new(-1.7, 3.5, fast);
    stub.sprints = true;
    let mut pressed_short = None;
    for tick in 0..80 {
        stub.poll = tick;
        stub.free = true;
        let b = stub.body;
        let speed = b.velocity[0].hypot(b.velocity[1]);
        let pose = Pose { feet: b.feet, yaw: b.yaw, speed, velocity: b.velocity, ..Default::default() };
        let (decision, _) = motor.walk_with(&mut route, &pose, 5.0, |pt| pt.x >= -1.8, None, Some(&mut stub));
        if decision.keys & key::JUMP != 0 {
            pressed_short = Some((b.feet, speed));
            break;
        }
        stub.body = stub.step(&stub.body, motor.lined_keys(decision.keys) & (key::FORWARD | key::SPRINT), decision.turn.0);
    }
    assert_eq!(pressed_short, None, "insufficient run-up for stored sprint zone must fall back to Walk");
}

/// [press forecast] Impossible rises (`rise > IMPOSSIBLE_RISE_M` = 2.25 m) with `NoLanding { longest: 0 }` exhaust tries on
/// try 1, reachable rim rises (`2.05 m <= IMPOSSIBLE_RISE_M`) keep all [`JUMP_TRIES`], and creeping rests (`cast_creep`)
/// with `NoLanding { longest: 0 }` exhaust after try 2 instead of burning a 3rd try.
#[test]
fn impossible_rise_exhausts_on_try_1_and_creeping_zero_exhausts_after_try_2() {
    assert_eq!(IMPOSSIBLE_RISE_M, 2.25);
    let leap = Leap::Gap(GapPress {
        lead: mapdata::PressLead::from_metres(0.6),
        walk: WalkPress::Cap,
        share: mapdata::Share::UNFLOWN,
        aim: PressAim::STRAIGHT,
        way: None,
    });
    let p = |x: f32, y: f32, jump: Option<Leap>| Waypoint { at: Vec3::new(x, y, 0.0), node: 0, jump, low: false };

    // Reachable rim rise (2.05 m <= IMPOSSIBLE_RISE_M): must NOT exhaust on try 1.
    let mut rim_route = Route::new(vec![p(-10.0, 0.0, None), p(0.0, 0.0, None), p(1.0, 2.05, Some(leap)), p(4.0, 2.05, None)]);
    let mut motor = cast_motor();
    let mut stub = Stub::new(-4.4, 3.5, |_: &Estimate| false);
    let (_, ends, lines) = cast_walk_lines(&mut motor, &mut rim_route, &mut stub, 400);
    assert!(matches!(ends.first(), Some(Walked::JumpFailed(_))), "expected JumpFailed: {ends:?}");
    assert_eq!(lines.len(), JUMP_TRIES as usize, "2.05 m rim rise must keep all tries: {lines:#?}");

    // Impossible rise (2.40 m > IMPOSSIBLE_RISE_M): fails immediately after 1 spent try.
    let mut high_route = Route::new(vec![p(-10.0, 0.0, None), p(0.0, 0.0, None), p(1.0, 2.40, Some(leap)), p(4.0, 2.40, None)]);
    let mut motor = cast_motor();
    let mut stub = Stub::new(-4.4, 3.5, |_: &Estimate| false);
    let (pressed, ends, lines) = cast_walk_lines(&mut motor, &mut high_route, &mut stub, 200);
    assert_eq!(pressed, None);
    assert!(matches!(ends.first(), Some(Walked::JumpFailed(_))), "expected JumpFailed: {ends:?}");
    assert_eq!(lines.len(), 1, "impossible rise must exhaust on try 1: {lines:#?}");

    // Creeping floor on normal rise (0.50 m <= IMPOSSIBLE_RISE_M) with longest == 0: fails after 2 spent tries.
    let mut creep_route = Route::new(vec![p(-10.0, 0.0, None), p(0.0, 0.0, None), p(1.0, 0.50, Some(leap)), p(4.0, 0.50, None)]);
    let mut motor = cast_motor();
    let mut stub = Stub::new(-4.4, 3.5, |_: &Estimate| false);
    stub.creep = -0.0037;
    let (pressed, ends, lines) = cast_walk_lines(&mut motor, &mut creep_route, &mut stub, 400);
    assert_eq!(pressed, None);
    assert!(matches!(ends.first(), Some(Walked::JumpFailed(_))), "expected JumpFailed: {ends:?}");
    assert_eq!(lines.len(), 2, "creeping longest == 0 must exhaust after try 2: {lines:#?}");
    assert!(
        lines.iter().all(|l| l.contains("rest at the hold's end")),
        "both tries should exercise cast_creep: {lines:#?}"
    );
}

/// [press forecast] A world-fix snap during `Asking` (`pose.seen_at` advanced) resets to `Stopping` without entering
/// `Creeping`, without incrementing `cast.asks`, and without converting the ask into `Plan::stored`.
/// Likewise, a world-fix shift of `body.feet` during `Sizing` resets to `Stopping`.
#[test]
fn world_fix_during_asking_and_sizing_resets_cleanly_without_creeping_or_stored_conversion() {
    let leap = Leap::Gap(GapPress {
        lead: mapdata::PressLead::from_metres(0.5),
        walk: WalkPress::Slow(2),
        share: mapdata::Share::FULL,
        aim: PressAim::STRAIGHT,
        way: None,
    });
    let p = |x: f32, y: f32, jump: Option<Leap>| Waypoint { at: Vec3::new(x, y, 0.0), node: 0, jump, low: false };
    let mut route = Route::new(vec![p(-10.0, 0.0, None), p(0.0, 0.0, None), p(1.0, 0.5, Some(leap)), p(4.0, 0.5, None)]);
    let mut motor = cast_motor();
    // Walk-in fails (no landing tick), so body comes to rest and enters Asking.
    let mut stub = Stub::new(-0.8, 0.0, |_: &Estimate| false);
    let mut seen_at = 1_000u32;
    let mut entered_asking = false;
    for tick in 0..40 {
        stub.poll = tick;
        stub.free = true;
        let b = stub.body;
        let speed = b.velocity[0].hypot(b.velocity[1]);
        let pose = Pose { feet: b.feet, yaw: b.yaw, speed, velocity: b.velocity, seen_at, ..Default::default() };
        let (decision, walked) = motor.walk_with(&mut route, &pose, 5.0, |_| true, None, Some(&mut stub));
        assert_eq!(walked, Walked::OnTheWay);
        if matches!(motor.forecast.cast.as_ref().map(|c| &c.state), Some(CastState::Asking { .. })) {
            entered_asking = true;
            assert_eq!(motor.forecast.cast.as_ref().unwrap().asks, 0, "asks must not increment before completion");
            break;
        }
        stub.body = stub.step(&stub.body, motor.lined_keys(decision.keys) & key::FORWARD, decision.turn.0);
    }
    assert!(entered_asking, "expected to enter CastState::Asking");

    // World fix snaps stationary body by 2 cm (`seen_at` advances): must reset to Stopping, NOT Creeping, asks still 0.
    seen_at += 50;
    stub.body.feet.x -= 0.02;
    stub.free = true;
    let b = stub.body;
    let pose = Pose { feet: b.feet, yaw: b.yaw, speed: 0.0, velocity: [0.0, 0.0], seen_at, ..Default::default() };
    let _ = motor.walk_with(&mut route, &pose, 5.0, |_| true, None, Some(&mut stub));
    let cast = motor.forecast.cast.as_ref().unwrap();
    assert!(matches!(cast.state, CastState::Stopping), "world fix must reset to Stopping, got {:?}", cast.state);
    assert_eq!(cast.asks, 0, "aborted ask must leave asks == 0");

    // Also test Sizing reset on world-fix feet shift: inject Sizing state and shift feet by 2 cm.
    motor.forecast.cast.as_mut().unwrap().state = CastState::Sizing(Sizing::new(key::BACK, 1.0, b.feet));
    stub.body.feet.x += 0.02;
    stub.free = true;
    let b2 = stub.body;
    let pose2 = Pose { feet: b2.feet, yaw: b2.yaw, speed: 0.0, velocity: [0.0, 0.0], seen_at: seen_at + 50, ..Default::default() };
    let _ = motor.walk_with(&mut route, &pose2, 5.0, |_| true, None, Some(&mut stub));
    assert!(
        matches!(motor.forecast.cast.as_ref().map(|c| &c.state), Some(CastState::Stopping)),
        "world fix feet shift must reset Sizing to Stopping"
    );
}

#[test]
fn walk_off_let_go_terminates_cleanly_when_route_becomes_none() {
    let mut rng = Rng::new(11);
    let mut motor = Motor::new(Feel::default(), &mut rng);
    let take_off = Vec3::new(0.0, 2.0, 0.0);
    let landing = Vec3::new(0.6, 0.15, 0.0);
    motor.decision.clock = 100;
    motor.drops.walk_off = super::super::walk_off::WalkOff::LetGo {
        link: super::super::path::WalkOffRelease {
            take_off,
            landing,
            let_go: super::super::path::LetGo::At(0.0),
            crouched: true,
            line: super::super::path::DropLine::ToLanding,
        },
        since: 100,
        from: take_off,
        along: 0.1,
        step: 0.1,
        still_on_top: 0,
    };
    assert!(motor.letting_go());

    // While airborne off-route (`step_to`), crouch is held and move keys are stripped; `letting_go()` stays true.
    let air = Pose { feet: Vec3::new(0.4, 1.2, 0.0), footing: Footing::Air, speed: 1.5, ..Default::default() };
    let d_air = motor.step_to(&air, Vec3::new(5.0, 0.15, 0.0), None);
    assert_eq!(d_air.keys, key::CROUCH);
    assert!(motor.letting_go());

    // Landed and still while `stand` / `aim_still` runs (route == None): `LetGo` completes and emits its line.
    let down = Pose { feet: landing, footing: Footing::Ground, speed: 0.05, ..Default::default() };
    let d_stand = motor.stand(&down, &mut rng);
    assert_eq!(d_stand.keys, 0);
    assert!(!motor.letting_go(), "WalkOff::LetGo must finish cleanly off-route");
    let line = motor.take_walk_off_line().expect("ended walk-off line emitted");
    assert!(line.contains("landed"), "{line}");

    // Next `aim_still` tick transitions `Done` back to `Idle`.
    let _ = motor.aim_still(&down, (0.0, 0.0));
    assert_eq!(motor.drops.walk_off, super::super::walk_off::WalkOff::Idle);
}
