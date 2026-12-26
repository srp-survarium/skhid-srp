use super::lip::{GaveUpFall, LIP_GIVE_UP, LIP_HELD_SCORE, LIP_RESUME_M, LipMay, fall_after_give_up, lip_guard};
use super::lip_keys::{JUMP_AIR_MAX_MS, guard_keys};
use super::riser::{RISER_LIFT_WAIT_MS, RISER_SPRINT_M, RISER_TICK_WALK_M, RISER_WALK_MPS};
use super::side_steps::STRAFE_CLEAR_M;
use super::unstick_keys::unstick_replay;
use super::walk_end::TIGHT_ARRIVE_MIN_M;
use super::*;
use super::super::World;
use crate::v026g::bots::body::Carried;
use crate::v026g::bots::objective::{Mode, TeamMode};
use crate::v026g::bots::side::Side;
use crate::v026g::bots::side_states::SideState;
use crate::v026g::bots::signals::LifeSkill;

/// [fix-lip] A route jump's flight: carried while the carry holds, then flown on in the air until the body is on the ground or
/// `JUMP_AIR_MAX_MS` after the carry; a new carry starts again.
#[test]
fn a_route_jump_is_flown_on_after_its_carry_until_on_the_ground() {
    let air = JumpAir::Ground.next(false, false, 0);
    assert_eq!(air, JumpAir::Ground, "a fall with no route jump is not one");
    let air = air.next(true, false, 1_000);
    assert_eq!(air, JumpAir::Carried { at: 1_000 });
    let air = air.next(false, false, 1_050);
    assert_eq!(air, JumpAir::After { carried_at: 1_000 });
    assert_eq!(air.next(false, false, 1_500), JumpAir::After { carried_at: 1_000 });
    assert_eq!(air.next(false, true, 1_500), JumpAir::Ground, "on the ground");
    assert_eq!(air.next(false, false, 1_000 + JUMP_AIR_MAX_MS), JumpAir::Ground, "at most the watch's wait");
    assert_eq!(JumpAir::Carried { at: 1_000 }.next(false, true, 1_050), JumpAir::Ground, "landed within the carry");
}

/// [Go::To arrival] A goal 1.03 m up a ledge, within its reach across, is still walked to from under it (as the level_04
/// ledge spots' were not); on its floor it is reached; beyond its reach across it is walked to. A point over the feet's own
/// floor (a use point a metre up) is reached from under it: its floor is the feet's.
#[test]
fn a_goal_up_a_ledge_within_its_reach_across_is_walked_to_from_under_it() {
    // A floor at 0 and a ledge 1.03 m high from x 10 on.
    use crate::v026g::bots::body::tests::{floor, wall_x};
    let mut triangles: Vec<mapdata::Triangle> = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
    triangles.extend(floor(10.0, 0.0, 20.0, 10.0, 1.03));
    triangles.extend(wall_x(10.0, 0.0, 10.0).map(|mut t| {
        t.v.iter_mut().for_each(|v| v.y = v.y.min(1.03));
        t
    }));
    let grid = mapdata::WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, mapdata::Body::default());
    let goal = Vec3::new(10.4, 1.03, 5.0);
    let go = Go::To { at: goal, within_m: 1.0 };
    let under = Vec3::new(9.8, 0.0, 5.0);
    let up = Arrival::of(go, under, &grid);
    assert!(matches!(up, Arrival::UpTo { at, rise } if at == goal && (rise - 1.03).abs() < 0.05), "{up:?}");
    assert_eq!(up.goal(), Some(goal));
    assert_eq!(Arrival::of(go, Vec3::new(10.6, 1.03, 5.0), &grid), Arrival::Rests);
    assert_eq!(Arrival::of(go, Vec3::new(5.0, 0.0, 5.0), &grid), Arrival::Walks(goal));
    let use_point = Go::To { at: Vec3::new(5.4, 1.0, 5.0), within_m: 1.0 };
    assert_eq!(Arrival::of(use_point, Vec3::new(5.0, 0.0, 5.0), &grid), Arrival::Rests);
    assert_eq!(Arrival::of(Go::Stay, under, &grid), Arrival::Rests);
    assert!(super::super::nav_log::arrival_up_line(goal, 1.03, under).starts_with("nav: goal up a ledge kept: goal "));
    // [T3] A goal under the ledge, within its reach across of feet on the ledge's top (1.03 m over its floor): walked to.
    let low = Go::To { at: Vec3::new(9.0, 0.0, 5.0), within_m: 2.0 };
    let down = Arrival::of(low, Vec3::new(10.6, 1.03, 5.0), &grid);
    assert!(matches!(down, Arrival::DownTo { drop, .. } if (drop - 1.03).abs() < 0.05), "{down:?}");
    assert_eq!(down.goal(), Some(Vec3::new(9.0, 0.0, 5.0)));
    assert_eq!(Arrival::of(low, Vec3::new(8.5, 0.0, 5.0), &grid), Arrival::Rests);
    assert!(super::super::nav_log::arrival_down_line(goal, 1.03, under).starts_with("nav: goal down kept: goal "));
}

/// [`Pace::Escape`]: the sights, crouch and side steps of the reflex's wish are let go by every reason, the trigger by a blast's only; a
/// grenade key stays.
#[test]
fn an_escape_lets_go_of_the_sights_the_crouch_and_the_side_steps_and_by_its_reason_the_trigger() {
    let wish = reflex::Override {
        keys: key::AIM | key::CROUCH | key::GRENADE,
        strafe: key::LEFT,
        strafe_away: true,
        fire: true,
        ..reflex::Override::default()
    };
    let blast = escape_legs(EscapeWhy::Grenade).of(wish);
    assert_eq!(blast.keys, key::GRENADE);
    assert_eq!((blast.strafe, blast.strafe_away, blast.fire), (0, false, false));
    let zone = escape_legs(EscapeWhy::Zone).of(wish);
    assert_eq!(zone.keys, key::GRENADE);
    assert_eq!((zone.strafe, zone.strafe_away, zone.fire), (0, false, true));
}

fn intent(fire: bool, let_go: bool, zone_ok: bool) -> Intent {
    Intent { fire, let_go, zone_ok, ..Intent::stay() }
}

/// The side step is tested over the move the keys make: a weave of a walk
/// forward is the diagonal, not the pure side step; with the switch off,
/// or keys that cancel, the pure side step of the `strafe` side.
#[test]
fn the_side_step_is_tested_over_the_move_the_keys_make() {
    let pure = |yaw: f32, left: bool| {
        let [sx, sz] = kin::forward(yaw + std::f32::consts::FRAC_PI_2);
        let sign = if left { 1.0 } else { -1.0 };
        Vec3::new(sign * sx * STRAFE_CLEAR_M, 0.0, sign * sz * STRAFE_CLEAR_M)
    };
    let near = |a: Vec3, b: Vec3| (a - b).length() < 1e-4;
    for yaw in [0.0_f32, 0.7, 2.5, -1.9] {
        for (strafe, left) in [(key::LEFT, true), (key::RIGHT, false)] {
            // Standing: the pure side step either way.
            for by_keys in [false, true] {
                let moved = side_step(strafe, strafe, yaw, by_keys);
                assert!(near(moved, pure(yaw, left)));
            }
            // Off: the pure side step whatever the walk.
            for walk in [key::FORWARD, key::BACK] {
                let moved = side_step(walk | strafe, strafe, yaw, false);
                assert!(near(moved, pure(yaw, left)));
            }
            // On: a weave forward or back is the diagonal, a stride long.
            for walk in [key::FORWARD, key::BACK] {
                let moved = side_step(walk | strafe, strafe, yaw, true);
                assert!(near(moved, unstick_step(walk | strafe, yaw)));
                assert!((moved.length() - STRAFE_CLEAR_M).abs() < 1e-4);
                assert!(!near(moved, pure(yaw, left)));
                // Its side is the step's side.
                assert!(moved.dot(pure(yaw, left)) > 0.0);
            }
        }
        // Keys that cancel move nowhere: the pure side step.
        let moved = side_step(key::LEFT | key::RIGHT, key::LEFT, yaw, true);
        assert!(near(moved, pure(yaw, true)));
    }
}

/// The fight's side step: its own side if clear; refused at a lip, the other side when `slides`, else it
/// stands; the step away from a teammate is never turned over; with the lip switch off it stands as it did.
#[test]
fn a_refused_side_step_slides_to_the_clear_side_only_when_asked_to() {
    let (walk, left, right) = (key::FORWARD, key::LEFT, key::RIGHT);
    // The left side is refused, the right clear; and the reverse.
    let only = |clear: u32| move |_: u32, strafe: u32| strafe == clear;
    let choose = |keys, strafe, away, sees, slides, ask: &dyn Fn(u32, u32) -> bool| {
        choose_step(keys, strafe, away, sees, slides, ask)
    };
    for (keys, strafe) in [
        (left, left),
        (walk | left, left),
        (right, right),
        (walk | right, right),
    ] {
        let other = if strafe == left { right } else { left };
        let flipped = (keys & !(left | right)) | other;
        let (own, ask_other) = (only(strafe), only(other));
        // Its own side clear: taken.
        assert_eq!(
            choose(keys, strafe, false, true, true, &own),
            Step::Own(keys)
        );
        // Refused, the other clear: slides with the switch, stands without it or with the lip switch off.
        assert_eq!(
            choose(keys, strafe, false, true, true, &ask_other),
            Step::Slid(flipped)
        );
        assert_eq!(
            choose(keys, strafe, false, true, false, &ask_other),
            Step::Stand
        );
        assert_eq!(
            choose(keys, strafe, false, false, true, &ask_other),
            Step::Stand
        );
        // The step away from a teammate is never turned over.
        assert_eq!(
            choose(keys, strafe, true, true, true, &ask_other),
            Step::Stand
        );
        // Both refused: it stands.
        assert_eq!(
            choose(keys, strafe, false, true, true, &|_, _| false),
            Step::Stand
        );
        // The weave keeps its walk key: only the side key changes.
        assert_eq!(
            flipped & (key::FORWARD | key::BACK),
            keys & (key::FORWARD | key::BACK)
        );
    }
    // The other side is asked for the counts when the switch is off (nothing changes), and only then.
    let counted = |step, away, sees| bench_hooks::other_side_clear(step, left, left, away, sees, only(right));
    assert_eq!(choose_step(left, left, false, true, false, only(right)), Step::Stand);
    assert_eq!(counted(Step::Stand, false, true), Some(true));
    assert_eq!(counted(Step::Stand, false, false), None);
    assert_eq!(choose_step(left, left, true, true, false, only(right)), Step::Stand);
    assert_eq!(counted(Step::Stand, true, true), None);
    assert_eq!(counted(Step::Own(left), false, true), None);
}

/// Standing to throw a smoke or hold for a cloud keeps the route; any other stand drops it.
#[test]
fn standing_to_throw_a_smoke_keeps_the_route() {
    let legs = |why| Some(Legs { at: Vec3::ZERO, within_m: 1.0, run: false, crouch: false, why });
    assert!(Gates::keeps_route(legs(LegsWhy::ThrowingSmoke)));
    assert!(Gates::keeps_route(legs(LegsWhy::WaitingForCloud)), "a hold for a cloud walks on through the crossing");
    assert!(!Gates::keeps_route(legs(LegsWhy::Throwing)), "a frag throw drops it as before");
    assert!(!Gates::keeps_route(legs(LegsWhy::Range)));
    assert!(!Gates::keeps_route(None));
}

/// The fight's stand gives way to a take's walk (its use look), a straight step and the way into their base; not to a
/// plain route, and no other legs give way.
#[test]
fn the_fight_stand_gives_way_to_objective_work() {
    let legs = |why| Legs { at: Vec3::ZERO, within_m: 1.0, run: false, crouch: false, why };
    let walk = Intent::to(Vec3::new(8.0, 0.0, 0.0), Pace::Walk);
    let stand = legs(LegsWhy::Stand);
    assert!(!Gates::stand_yields(&stand, &walk, None), "a plain route: the stand holds");
    assert!(!Gates::stand_yields(&stand, &walk, Some(PlayKind::Flank)), "a fight play's route: the stand holds");
    assert!(Gates::stand_yields(&stand, &walk, Some(PlayKind::Collect)), "a take's walk in, along its path");
    assert!(Gates::stand_yields(&stand, &walk, Some(PlayKind::Intercept)), "the walk that cuts a thief off");
    assert!(Gates::stand_yields(&stand, &walk, Some(PlayKind::Bring)), "the way home of a carrier who can shoot");
    assert!(Gates::stand_yields(&stand, &walk.looking(Look::Use(Vec3::new(8.0, 0.5, 0.0))), None));
    assert!(Gates::stand_yields(&stand, &walk.into_base(), None));
    assert!(Gates::stand_yields(&stand, &Intent { straight: true, ..walk }, None));
    assert!(!Gates::stand_yields(&legs(LegsWhy::Range), &walk, Some(PlayKind::Collect)), "only the stand gives way");
}

#[test]
fn a_carrier_fires_only_when_its_play_let_go_of_the_battery() {
    for (fire, let_go, carrying, expect) in [
        (true, false, false, true),
        (true, false, true, false),
        (true, true, true, true),
        (true, true, false, true),
        (false, true, false, false),
        (false, false, true, false),
    ] {
        assert_eq!(Gates::may_fire(&intent(fire, let_go, false), carrying), expect, "{fire} {let_go} {carrying}");
    }
}

/// The ticks the tests count the keys held.
const HOLD: u32 = 2;

/// A body of the slab 2 m over the field, at `x` on its z = 33 line, walking at `speed` along `yaw`.
pub(super) fn on_the_slab(x: f32, yaw: f32, speed: f32) -> PlaceView {
    let [fx, fz] = kin::forward(yaw);
    PlaceView {
        place: 0,
        side: Side::FIRST,
        part: crate::v026g::bots::side::Part::Whole,
        bot: true,
        present: true,
        alive: true,
        feet: Vec3::new(x, 2.0, 33.0),
        yaw,
        pitch: 0.0,
        velocity: [fx * speed, fz * speed],
        keys: key::FORWARD,
        health: 1.0,
        spawned: 0,
        kills: 0,
        deaths: 0,
        streak: 0,
        carried: Carried::Nothing,
        seen_at: 0,
        late_ms: 0,
        known_at: 0,
        quiet_steps: 0.0,
        capsule_crouched: false,
        seat_height_m: None,
        fix_feet: None,
        colliding_with_player: false,
        by_night: Default::default(),
    },
    by_night: Default::default(),
}

/// [S5c] Where the client's walk off [`slab`]'s rim at z 33 (along +x) comes down: its walk-off's landing.
fn rim_landing(grid: &mapdata::WalkGrid) -> Vec3 {
    grid.off_links()
        .iter()
        .filter(|l| l.kind == mapdata::LinkKind::GapDrop && grid.position(l.from).y > 1.9 && grid.position(l.to).y < 0.1)
        .map(|l| (grid.position(l.from), grid.position(l.to)))
        .filter(|(a, b)| a.x > 55.5 && (a.z - 33.0).abs() < 0.2 && b.x > a.x)
        .map(|(_, b)| b)
        .min_by(|p, q| (p.z - 33.0).abs().total_cmp(&(q.z - 33.0).abs()))
        .expect("a walk-off off the rim at z 33")
}

pub(super) fn slab() -> Arc<World> {
    let solids = crate::v026g::bots::body::tests::floor(50.0, 30.0, 56.0, 36.0, 2.0);
    crate::v026g::bots::tactics::tests::field_with_solids(&solids, |_| {})
}

/// A walk at a 2 m drop's rim is braked where its stop would take the body over, and left alone
/// walking away from it, along it, far from it, or to a landing the route drops to.
#[test]
fn a_walk_that_would_carry_the_body_over_a_rim_is_let_go() {
    let world = slab();
    let grid = &world.grid;
    let kin = kin::Kinematics::default();
    let toward = -std::f32::consts::FRAC_PI_2; // facing +x, the rim at x = 56
    let guard = |me: &PlaceView, planned: &[Vec3]| lip_guard(grid, &kin, me, 0.0, key::FORWARD, planned, HOLD);
    let at_rim = on_the_slab(55.4, toward, 3.5);
    // It brakes: the stop from 55.4 at 3.5 m/s is past the rim even braking (the reckoning's margin).
    let swapped = |guard: LipGuard| match guard {
        LipGuard::Swapped(keys) | LipGuard::Braked(keys) => Some(keys),
        _ => None,
    };
    assert_eq!(swapped(guard(&at_rim, &[])), Some(key::BACK));
    // The same body walking away, along the rim, or from far inside.
    assert_eq!(guard(&on_the_slab(55.4, -toward, 3.5), &[]), LipGuard::Safe);
    assert_eq!(guard(&on_the_slab(55.6, 0.0, 3.5), &[]), LipGuard::Safe);
    assert_eq!(guard(&on_the_slab(52.0, toward, 3.5), &[]), LipGuard::Clear);
    // The route drops off this rim by its walk-off (S5c), to the walk-off's landing about 1.9 m past the rim. The held walk's own
    // forecast comes down at x 56.39, past `PLANNED_LANDING_M` short of it, so the guard lets go of the keys: the glide stops on
    // the rim, and the margin point slid over the edge comes down at the walk-off's landing (`WalkOffs::Landings`), the route's.
    // It does not brake back.
    assert_eq!(guard(&at_rim, &[rim_landing(grid)]), LipGuard::Swapped(0));
    // A landing within a metre of both, where the held walk comes down and where the walk-off sets the margin point, is planned.
    assert_eq!(guard(&at_rim, &[Vec3::new(57.25, 0.0, 33.0)]), LipGuard::Safe);
    // A landing elsewhere is not.
    assert_eq!(swapped(guard(&at_rim, &[Vec3::new(40.0, 0.0, 10.0)])), Some(key::BACK));
    // With no keys held there is nothing to let go of.
    assert_eq!(lip_guard(grid, &kin, &at_rim, 0.0, 0, &[], HOLD), LipGuard::Clear);
}

/// [gave-up fall] A given-up guard stops a walk whose own forecast goes over the rim, and leaves alone one that stays up: along
/// the rim, away from it, far from it.
#[test]
fn a_given_up_guard_still_stops_a_walk_over_the_rim() {
    let world = slab();
    let grid = &world.grid;
    let kin = kin::Kinematics::default();
    let toward = -std::f32::consts::FRAC_PI_2; // facing +x, the rim at x = 56
    let fall = |me: &PlaceView, keys: u32| fall_after_give_up(&RimWalk::from_view(grid, &kin, me, 0.0, keys, &[], HOLD), |_| false);
    let changed = |f: GaveUpFall| matches!(f, GaveUpFall::Changed(LipGuard::Swapped(_) | LipGuard::Braked(_)));
    let sprint = key::FORWARD | key::SPRINT;
    assert!(changed(fall(&on_the_slab(55.4, toward, 3.5), sprint)), "over the rim");
    assert!(changed(fall(&on_the_slab(55.4, toward, 0.5), sprint)), "from a walk, sprinting on");
    assert_eq!(fall(&on_the_slab(55.4, -toward, 3.5), sprint), GaveUpFall::Up, "away");
    assert_eq!(fall(&on_the_slab(55.6, 0.0, 3.5), key::FORWARD), GaveUpFall::Up, "along");
    assert_eq!(fall(&on_the_slab(52.0, toward, 3.5), sprint), GaveUpFall::Up, "far");
    // The route's way goes down over this rim (its walk-off from the rim to where the client comes down, S5c: the forecast's end,
    // no more than a lip's height under the drop's leg there): the fall is the route's. A way that stays on top does not take it.
    let route = |points: &[(f32, f32, f32)]| {
        super::super::path::Route::new(
            points.iter().map(|&(x, y, z)| super::super::path::Waypoint { at: Vec3::new(x, y, z), node: 0, jump: None, low: false }).collect(),
        )
    };
    let l = rim_landing(grid);
    let down = route(&[(55.0, 2.0, 33.0), (56.0, 2.0, 33.0), (l.x, l.y, l.z), (60.0, 0.0, l.z)]);
    let top = route(&[(55.0, 2.0, 33.0), (55.5, 2.0, 30.0)]);
    let at_rim = on_the_slab(55.4, toward, 3.5);
    let by = |r: &super::super::path::Route| {
        fall_after_give_up(&RimWalk::from_view(grid, &kin, &at_rim, 0.0, sprint, &[], HOLD), |end| {
            r.ends_on_way(0, at_rim.feet, end, GAVE_UP_WAY_AHEAD_M, GAVE_UP_WAY_M, mapdata::grid::LIP_DROP_M)
        })
    };
    assert_eq!(by(&down), GaveUpFall::OnTheWay, "the route's way down");
    assert!(changed(by(&top)), "off the route's way");
    // Short 0.25 m legs (8 legs = 2.0 m ahead): still within GAVE_UP_WAY_AHEAD_M (3.0 m), even beyond 3 legs.
    let fine_down = route(&[
        (55.0, 2.0, 33.0),
        (55.25, 2.0, 33.0),
        (55.50, 2.0, 33.0),
        (55.75, 2.0, 33.0),
        (56.0, 2.0, 33.0),
        (56.25, 1.0, 33.0),
        (l.x, l.y, l.z),
        (l.x + 0.4, l.y, l.z),
    ]);
    assert_eq!(by(&fine_down), GaveUpFall::OnTheWay, "fine legs within 3 m ahead");
    // Long 10 m leg: checks 3 m ahead of feet, not past it.
    let long = route(&[(0.0, 0.0, 0.0), (10.0, 0.0, 0.0)]);
    assert!(long.ends_on_way(0, Vec3::new(5.0, 0.0, 0.0), Vec3::new(7.5, 0.0, 0.0), GAVE_UP_WAY_AHEAD_M, GAVE_UP_WAY_M, 1.0));
    assert!(!long.ends_on_way(0, Vec3::new(1.0, 0.0, 0.0), Vec3::new(6.0, 0.0, 0.0), GAVE_UP_WAY_AHEAD_M, GAVE_UP_WAY_M, 1.0));
}

/// [#2081] A trap on one side, a drop on the other: a body at rest by a 2 m rim, facing it, walks the diagonal toward a known own
/// trap at its side. Straight on misses the trap but its stop goes over the rim; the own-trap guard takes no replacement the lip
/// guard's test refuses, so it stops instead.
#[test]
fn dodging_an_own_trap_never_steps_off_a_ledge() {
    let world = slab();
    let grid = &world.grid;
    let kin = kin::Kinematics::default();
    let toward = -std::f32::consts::FRAC_PI_2; // facing +x, the rim at x = 56
    let at_rest = |x: f32| PlaceView { velocity: [0.0, 0.0], keys: 0, ..on_the_slab(x, toward, 0.0) };
    let lip_ok = |me: &PlaceView, k: u32| matches!(lip_guard_with(&RimWalk::from_view(grid, &kin, me, 0.0, k, &[], HOLD), true), LipGuard::Clear | LipGuard::Safe);
    // Where the walk straight on goes over and a stop stays up.
    let me = (0..20)
        .map(|k| at_rest(55.0 + 0.05 * k as f32))
        .find(|me| !lip_ok(me, key::FORWARD) && lip_ok(me, 0))
        .expect("a place by the rim where straight on falls");
    let at = body::Estimate::of_view(&me, grid.locate(me.feet, 1.5));
    let stop = body::Stop { kin: &kin, level: 1.0, grid, planned: &[], hold: traps::GUARD_HOLD_TICKS, margin: body::RECKONING_M };
    let path_of = |k: u32| body::stop_path(&at, k, 0.0, &stop);
    let diagonal = key::FORWARD | key::LEFT;
    let touches = |k: u32, t: Vec3| traps::path_touches(&path_of(k), &[t.into()], me.feet);
    // A trap at its side the diagonal runs into, and neither straight on nor a stop does.
    let trap = (-12..=12)
        .flat_map(|dz| (-6..=6).map(move |dx| Vec3::new(me.feet.x + 0.1 * dx as f32, 2.0, me.feet.z + 0.1 * dz as f32)))
        .find(|&t| touches(diagonal, t) && !touches(key::FORWARD, t) && !touches(0, t))
        .expect("a trap the diagonal touches");
    let blind = traps::own_trap_guard(
        &traps::GuardWalk {
            feet: me.feet,
            velocity: me.velocity,
            yaw: me.yaw,
            turn: 0.0,
            keys: diagonal,
            discs: &[trap.into()],
            jumping: false,
        },
        path_of,
        |_| true,
    );
    assert_eq!(blind, traps::OwnTrapGuard::Swapped(key::FORWARD), "without the lip test it walks straight on, over the rim");
    let guarded = traps::own_trap_guard(
        &traps::GuardWalk {
            feet: me.feet,
            velocity: me.velocity,
            yaw: me.yaw,
            turn: 0.0,
            keys: diagonal,
            discs: &[trap.into()],
            jumping: false,
        },
        path_of,
        |k| lip_ok(&me, k),
    );
    assert_eq!(guarded, traps::OwnTrapGuard::Swapped(0), "with it the body stops, on the slab and off the trap");
}

/// [fix-move, owner-16 rows 1-3] The quiet look yields to a route jump whose take-off is within the motor's line-up plus the
/// way the held gun's aim needs to come down, and to a riser whose top is within the riser gait's sprint reach plus that way;
/// not to one a little further, nor to a plain walk.
#[test]
fn the_quiet_look_yields_to_a_route_jump_or_a_riser_close_ahead() {
    use crate::v026g::bots::reflex::SightsYield;
    let tuning = crate::v026g::bots::tuning::Tuning::default();
    let me = PlaceView { velocity: [0.0, 0.0], ..on_the_slab(52.0, -std::f32::consts::FRAC_PI_2, 0.0) };
    let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
    assert_eq!(sights_yield(&bot, &me), None, "no route");
    let way = |x: f32, jump| path::Waypoint { at: Vec3::new(x, 2.0, 33.0), node: 0, jump, low: false };
    let lower = bot.reflex.held_gun().aim_ms as f32 / 1000.0 * RISER_WALK_MPS + RISER_TICK_WALK_M;
    assert!(lower > RISER_TICK_WALK_M, "the gun's aim time counts: {lower}");
    let reach = motor::SPRINT_LINE_UP_FROM_M + lower;
    let jump_at = |take_off: f32| {
        path::Route::new(vec![way(52.0, None), way(take_off, None), way(take_off + 1.0, Some(path::Leap::Ledge))])
    };
    for (take_off, want) in [(52.0 + reach - 0.1, Some(SightsYield::Jump)), (52.0 + reach + 0.1, None)] {
        let route = jump_at(take_off);
        bot.routing.route = Some((route.clone(), route.end()));
        assert_eq!(sights_yield(&bot, &me), want, "take-off {:.2} m on", take_off - 52.0);
    }
    let walk = path::Route::new(vec![way(52.0, None), way(54.0, None), way(60.0, None)]);
    bot.routing.route = Some((walk.clone(), walk.end()));
    assert_eq!(sights_yield(&bot, &me), None, "a plain walk");
    let riser = |x: f32| path::RiserUp {
        top: Vec3::new(x, 3.0, 33.0),
        take_off: Vec3::new(x - 0.4, 2.0, 33.0),
        press: path::RiserPress::Unflown,
    };
    for (top, want) in [(52.0 + RISER_SPRINT_M + lower - 0.05, Some(SightsYield::Riser)), (52.0 + RISER_SPRINT_M + lower + 0.05, None)] {
        bot.routing.route = Some((walk.clone().with_riser(riser(top)), walk.end()));
        assert_eq!(sights_yield(&bot, &me), want, "riser top {:.2} m on", top - 52.0);
    }
}

/// [fix-move, owner-16 row 2] At a riser's face a body that may sprint sprints into it; one that may not (here the aim held) is
/// pressed up by the grid's walking jump when it has one, and with none flown the riser is refused with its top and the
/// refusal's reason for the log (the route is then planned again without it).
#[test]
fn a_riser_with_neither_the_sprint_nor_a_press_is_refused() {
    let tuning = crate::v026g::bots::tuning::Tuning::default();
    let me = PlaceView { velocity: [0.0, 0.0], ..on_the_slab(52.0, -std::f32::consts::FRAC_PI_2, 0.0) };
    let top = Vec3::new(52.6, 3.0, 33.0);
    let way = |x: f32| path::Waypoint { at: Vec3::new(x, 2.0, 33.0), node: 0, jump: None, low: false };
    let gait = |press: path::RiserPress, keys: u32| {
        let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
        let route = path::Route::new(vec![way(52.0), way(56.0)])
            .with_riser(path::RiserUp { top, take_off: Vec3::new(52.2, 2.0, 33.0), press });
        bot.routing.route = Some((route.clone(), route.end()));
        let mut keys = keys;
        let step = riser_gait(&mut bot, &me, &mut keys, 1_000, None, &tuning);
        (step, keys)
    };
    let (step, keys) = gait(path::RiserPress::NoPress, key::FORWARD);
    assert_eq!((step, keys & key::SPRINT), (None, key::SPRINT), "free: sprinted into");
    match gait(path::RiserPress::NoPress, key::FORWARD | key::AIM) {
        (Some(RiserStep::Refused { top: at, line }), keys) => {
            assert_eq!(at, top);
            assert_eq!(keys & key::SPRINT, 0);
            assert!(line.contains("keys 0x80 held") && line.contains("no press flown"), "{line}");
        }
        other => panic!("{other:?}"),
    }
    assert!(
        matches!(gait(path::RiserPress::Unflown, key::FORWARD | key::AIM).0, Some(RiserStep::Press(_))),
        "a walking jump at the face"
    );
}

/// [fix-move S284] A body that may sprint sprints into a riser's face; held there for the lift's wait with the top still over
/// it, the sprint is given up and the riser is played as for a body that may not sprint (here its walking jump at the face, with
/// the hold as its reason). Off the face the hold starts again; a riser with no press is refused after the same wait.
#[test]
fn a_riser_sprint_held_at_its_face_past_the_lift_wait_is_given_up() {
    let tuning = crate::v026g::bots::tuning::Tuning::default();
    let toward = -std::f32::consts::FRAC_PI_2; // facing +x
    let me = PlaceView { velocity: [0.0, 0.0], ..on_the_slab(52.0, toward, 0.0) };
    let away = PlaceView { velocity: [0.0, 0.0], ..on_the_slab(51.75, toward, 0.0) };
    let top = Vec3::new(52.6, 3.0, 33.0);
    let way = |x: f32| path::Waypoint { at: Vec3::new(x, 2.0, 33.0), node: 0, jump: None, low: false };
    let bot_at = |press: path::RiserPress| {
        let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
        let route = path::Route::new(vec![way(50.0), way(56.0)])
            .with_riser(path::RiserUp { top, take_off: Vec3::new(52.2, 2.0, 33.0), press });
        bot.routing.route = Some((route.clone(), route.end()));
        bot
    };
    let tick = |bot: &mut Bot, me: &PlaceView, time: u32| {
        let mut keys = key::FORWARD;
        let step = riser_gait(bot, me, &mut keys, time, None, &tuning);
        (step, keys & key::SPRINT)
    };
    let start = 1_000;
    let mut bot = bot_at(path::RiserPress::Unflown);
    for time in (start..start + RISER_LIFT_WAIT_MS).step_by(50) {
        assert_eq!(tick(&mut bot, &me, time), (None, key::SPRINT), "sprinted into at {time}");
    }
    match tick(&mut bot, &me, start + RISER_LIFT_WAIT_MS) {
        (Some(RiserStep::Press(line)), 0) => assert!(line.contains("the sprint held at its face 1000 ms, not lifted"), "{line}"),
        other => panic!("{other:?}"),
    }
    // Off the face (still within the sprint's reach of the riser), and back: the hold starts again.
    let later = start + RISER_LIFT_WAIT_MS + 50;
    assert_eq!(tick(&mut bot, &away, later), (None, key::SPRINT));
    assert_eq!(tick(&mut bot, &me, later + 50), (None, key::SPRINT), "the hold starts again");
    assert_eq!(bot.jumping.riser_face.map(|face| face.held_ms(later + 50)), Some(0));
    // No press flown: refused after the same wait, with the hold as its reason.
    let mut bot = bot_at(path::RiserPress::NoPress);
    for time in (start..start + RISER_LIFT_WAIT_MS).step_by(50) {
        assert_eq!(tick(&mut bot, &me, time), (None, key::SPRINT));
    }
    match tick(&mut bot, &me, start + RISER_LIFT_WAIT_MS) {
        (Some(RiserStep::Refused { top: at, line }), 0) => {
            assert_eq!(at, top);
            assert!(line.contains("not lifted") && line.contains("no press flown"), "{line}");
        }
        other => panic!("{other:?}"),
    }
}

/// [#2081] A route over a noticed trap that the own-trap guard holds at rest (the walk on it refused, no other key) past the
/// longest think gap ends, and the trap is shut for the bot's searches; a route the guard lets walk is kept.
#[test]
fn a_route_the_own_trap_guard_holds_at_rest_ends_and_shuts_the_trap() {
    let world = slab();
    let tuning = crate::v026g::bots::tuning::Tuning::default();
    let toward = -std::f32::consts::FRAC_PI_2; // facing +x
    let me = PlaceView { velocity: [0.0, 0.0], keys: 0, ..on_the_slab(52.0, toward, 0.0) };
    let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
    let trap = Vec3::new(52.7, 2.0, 33.0);
    bot.features.traps.react.notice_standing(&[trap], &world.grid);
    let way = |x: f32| path::Waypoint { at: Vec3::new(x, 2.0, 33.0), node: 0, jump: None, low: false };
    let route = path::Route::new(vec![way(52.0), way(55.5)]);
    let goal = route.end();
    bot.routing.route = Some((route, goal));
    let start = 1_000;
    let mut now = start;
    while bot.routing.route.is_some() && now < start + 3_000 {
        let keys = traps::guard_own_traps(&mut bot, key::FORWARD, 0.0, &me, &tuning, &world.grid, |_| true, now);
        assert_eq!(keys.map(|k| k & key::FORWARD), Some(0), "the walk onto it is held at {now}");
        now += 50;
    }
    assert!(bot.routing.route.is_none(), "the route ended");
    assert!(now - start > tuning.think.think_ms.1, "only past the longest think gap: {} ms", now - start);
    let shut = bot.features.traps.react.blocked_field();
    assert!(!shut.is_empty() && !shut.open(world.grid.locate(trap, 1.5).unwrap()), "the trap is shut for its searches");
    // Walking away the guard says nothing and the route stands.
    bot.routing.route = Some((path::Route::new(vec![way(52.0), way(50.5)]), Vec3::new(50.5, 2.0, 33.0)));
    for k in 0..20 {
        assert_eq!(traps::guard_own_traps(&mut bot, key::BACK, 0.0, &me, &tuning, &world.grid, |_| true, now + 50 * k), None);
    }
    assert!(bot.routing.route.is_some());
}

/// [#2081 a-c] The guard's own-trap discs: a jump's line-up and a press held for its gate walk on the ground and are guarded,
/// the jump's air is not; a promised trap takes the world's armed trap's place as soon as a world shows it (the bench's batt s2:
/// the promise lay 0.26 m off the trap); every disc's contact carries the reckoning's margin.
#[test]
fn the_own_trap_guard_keeps_line_ups_off_and_reads_the_worlds_trap() {
    let world = slab();
    let tuning = crate::v026g::bots::tuning::Tuning::default();
    let toward = -std::f32::consts::FRAC_PI_2; // facing +x
    let me = PlaceView { velocity: [0.0, 0.0], keys: 0, ..on_the_slab(52.0, toward, 0.0) };
    let fresh = || {
        let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
        bot.features.traps.field = Arc::new(crate::v026g::bots::trap_know::TrapField::round(vec![Vec3::new(53.0, 2.0, 33.0)], &world.grid));
        bot
    };
    let guard = |bot: &mut Bot, keys: u32| traps::guard_own_traps(bot, keys, 0.0, &me, &tuning, &world.grid, |_| true, 1_000);
    // The walk on toward a trap 1.0 m ahead: within contact + the reckoning's margin (0.80 m at a fresh world), refused.
    assert_eq!(guard(&mut fresh(), key::FORWARD).map(|k| k & key::FORWARD), Some(0));
    // A line-up and a held press are guarded as the walk.
    let mut bot = fresh();
    bot.motor.test_line_up();
    assert_eq!(guard(&mut bot, key::FORWARD).map(|k| k & key::FORWARD), Some(0), "a line-up walks on the ground");
    let mut bot = fresh();
    bot.jumping.jump_hold = 2;
    assert_eq!(guard(&mut bot, key::FORWARD).map(|k| k & key::FORWARD), Some(0), "a held press too");
    // The press's own tick is left to the route.
    assert_eq!(guard(&mut fresh(), key::FORWARD | key::JUMP), None);
    // A promise 1.6 m ahead that no world shows yet: within contact + both margins (1.51 m) of the stop, refused.
    let mut bot = fresh();
    bot.features.traps.field = Arc::new(crate::v026g::bots::trap_know::TrapField::round(vec![Vec3::new(53.6, 2.0, 33.0)], &world.grid));
    assert_eq!(guard(&mut bot, key::FORWARD).map(|k| k & key::FORWARD), Some(0), "the promise's margin");
    // The world shows it 0.1 m past the promise: its place, without the promise's margin (0.80 m), and the walk stands.
    bot.features.traps.world_armed = Arc::new(vec![Vec3::new(53.7, 2.0, 33.0)]);
    assert_eq!(guard(&mut bot, key::FORWARD), None, "the world's trap 1.7 m ahead");
    // The world shows it 0.6 m nearer: its place is read at once.
    bot.features.traps.world_armed = Arc::new(vec![Vec3::new(53.0, 2.0, 33.0)]);
    assert_eq!(guard(&mut bot, key::FORWARD).map(|k| k & key::FORWARD), Some(0), "the world's trap 1.0 m ahead");
    // The reckoning's margin grows with the world's age: a trap 0.85 m past the stop's reach is clear of a fresh world's
    // (0.80 m) and not of a second-old one's (0.90 m).
    let at = body::Estimate::of_view(&me, world.grid.locate(me.feet, 1.5));
    let stop = body::Stop { kin: &tuning.kin, level: 1.0, grid: &world.grid, planned: &[], hold: traps::GUARD_HOLD_TICKS, margin: body::RECKONING_M };
    let reach = body::stop_path(&at, key::FORWARD, 0.0, &stop).iter().map(|p| p.x).fold(f32::MIN, f32::max);
    bot.features.traps.world_armed = Arc::new(vec![Vec3::new(reach + 0.85, 2.0, 33.0)]);
    bot.features.traps.field = Arc::new(crate::v026g::bots::trap_know::TrapField::round(vec![Vec3::new(reach + 0.85, 2.0, 33.0)], &world.grid));
    assert_eq!(guard(&mut bot, key::FORWARD), None, "a fresh world");
    let old = PlaceView { seen_at: 0, known_at: 1_000, ..me.clone() };
    assert_eq!(
        traps::guard_own_traps(&mut bot, key::FORWARD, 0.0, &old, &tuning, &world.grid, |_| true, 1_000).map(|k| k & key::FORWARD),
        Some(0),
        "a second-old world"
    );
    // A world trap past the promise match is another trap: the promise stands, with its margin.
    bot.features.traps.world_armed = Arc::new(vec![Vec3::new(60.0, 2.0, 33.0)]);
    assert_eq!(guard(&mut bot, key::FORWARD).map(|k| k & key::FORWARD), Some(0));
}

/// [#2081 d] A fall onto an own trap below: a body walking off a 2 m rim, the trap on the field under its landing. The guard tests
/// each forecast leg against the traps of its own floor (the bench's tdm s3: a placer fell onto its own trap 1.5 m down).
#[test]
fn the_own_trap_guard_refuses_a_fall_onto_an_own_trap_below() {
    let world = slab();
    let grid = &world.grid;
    let kin = kin::Kinematics::default();
    let toward = -std::f32::consts::FRAC_PI_2; // facing +x, the rim at x = 56
    let me = on_the_slab(55.6, toward, 3.5);
    let at = body::Estimate::of_view(&me, grid.locate(me.feet, 1.5));
    let stop = body::Stop { kin: &kin, level: 1.0, grid, planned: &[], hold: traps::GUARD_HOLD_TICKS, margin: body::RECKONING_M };
    let path = body::stop_path(&at, key::FORWARD, 0.0, &stop);
    let landing = *path.last().unwrap();
    assert!(landing.y < 1.0, "the walk on falls off the rim: {landing:?}");
    let below = Vec3::new(landing.x, 0.0, landing.z);
    assert!(traps::path_touches(&path, &[below.into()], me.feet), "the landing on the trap below");
    let guard = traps::own_trap_guard(
        &traps::GuardWalk {
            feet: me.feet,
            velocity: me.velocity,
            yaw: me.yaw,
            turn: 0.0,
            keys: key::FORWARD,
            discs: &[below.into()],
            jumping: false,
        },
        |k| body::stop_path(&at, k, 0.0, &stop),
        |_| true,
    );
    assert_ne!(guard, traps::OwnTrapGuard::Clear);
    // A trap on the field far from the landing is no matter; one under the walk on the slab's own floor is (the start's floor).
    assert!(!traps::path_touches(&path, &[Vec3::new(landing.x, 0.0, landing.z + 3.0).into()], me.feet));
}

/// [#2081] The unstick replay's keys pass the own-trap guard: a replay walking a bot onto its own trap is let go, its jump press
/// left alone.
#[test]
fn the_unstick_replay_passes_the_own_trap_guard() {
    let world = slab();
    let tactics = crate::v026g::bots::tactics::Tactics::new(world.clone(), 1.0);
    let tuning = crate::v026g::bots::tuning::Tuning::default();
    let toward = -std::f32::consts::FRAC_PI_2; // facing +x
    let me = PlaceView { velocity: [0.0, 0.0], keys: 0, ..on_the_slab(52.0, toward, 0.0) };
    let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
    let trap = Vec3::new(52.8, 2.0, 33.0);
    bot.features.traps.field = Arc::new(crate::v026g::bots::trap_know::TrapField::round(vec![trap], &world.grid));
    assert!(bot.arm_unstick(key::FORWARD, 10, me.feet, super::UnstickKind::Floor));
    let d = unstick_replay(&mut bot, &me, &tactics, &tuning, 1_000).expect("a replay tick");
    assert_eq!(d.keys & key::FORWARD, 0, "the walk onto the trap is let go: {:#x}", d.keys);
    // Away from the trap the replay's keys stand.
    assert!(bot.arm_unstick(key::BACK, 10, me.feet, super::UnstickKind::Floor));
    let d = unstick_replay(&mut bot, &me, &tactics, &tuning, 1_050).expect("a replay tick");
    assert_ne!(d.keys & key::BACK, 0, "{:#x}", d.keys);
    // No trap: the replay as it was.
    bot.features.traps.field = Arc::default();
    assert!(bot.arm_unstick(key::FORWARD, 10, me.feet, super::UnstickKind::Floor));
    let d = unstick_replay(&mut bot, &me, &tactics, &tuning, 1_100).expect("a replay tick");
    assert_ne!(d.keys & key::FORWARD, 0, "{:#x}", d.keys);
}

/// [NV1] The ladder's hop along a way behind the body turns the view to it with no key, tick by tick at the bots' turn limits,
/// and presses FORWARD and the jump on the first tick it faces it; facing it off the ground it waits; with too few ticks for
/// the turn it presses nothing.
#[test]
fn a_hop_turns_to_its_way_and_then_jumps_forward() {
    let world = slab();
    let tactics = crate::v026g::bots::tactics::Tactics::new(world, 1.0);
    let tuning = crate::v026g::bots::tuning::Tuning::default();
    let toward = -std::f32::consts::FRAC_PI_2; // facing +x
    let behind = kin::wrap(toward + std::f32::consts::PI * 0.75);
    let mut me = PlaceView { velocity: [0.0, 0.0], keys: 0, ..on_the_slab(53.0, toward, 0.0) };
    let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
    // The turn's budget, as the ladder gives it: the bot's own turn for the angle, half again and two ticks.
    let budget = super::super::stuck::hop_turn_budget(bot.motor.turn_ticks(kin::wrap(behind - toward), super::super::stuck::HOP_FACE_RAD, super::super::stuck::HOP_TURN_CAP_TICKS));
    assert!(budget < super::super::stuck::HOP_TURN_CAP_TICKS, "a 135 deg turn within the cap: {budget}");
    bot.arm_hop(behind, budget, 16, me.feet, super::UnstickKind::Floor);
    let mut turned = 0;
    let jumped = loop {
        let d = unstick_replay(&mut bot, &me, &tactics, &tuning, 1_000 + turned * 50).expect("a hop tick");
        if d.keys != 0 {
            break d;
        }
        assert!(d.turn.0.abs() > 0.0, "a tick of the turn turns");
        me.yaw = kin::wrap(me.yaw + d.turn.0);
        turned += 1;
        assert!(turned <= budget, "turned within its ticks");
    };
    assert!(turned > 1, "a 135 deg turn takes more than a tick: {turned}");
    assert_eq!(jumped.keys & (key::FORWARD | key::JUMP | key::BACK | key::LEFT | key::RIGHT), key::FORWARD | key::JUMP, "{:#x}", jumped.keys);
    assert!(kin::wrap(me.yaw - behind).abs() <= crate::v026g::bots::stuck::HOP_FACE_RAD);
    // Its hold goes on with FORWARD and no jump.
    let next = unstick_replay(&mut bot, &me, &tactics, &tuning, 2_000).expect("the hold");
    assert_eq!(next.keys & (key::FORWARD | key::JUMP), key::FORWARD, "{:#x}", next.keys);
    // Facing its way but off the ground (walked off the spot since the catch): it waits with no key; on the ground, it hops.
    let me = PlaceView { velocity: [0.0, 0.0], keys: 0, ..on_the_slab(53.0, toward, 0.0) };
    let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
    bot.arm_hop(toward, 4, 16, me.feet, super::UnstickKind::Floor);
    bot.reckoning.footing = motor::Footing::Air;
    let d = unstick_replay(&mut bot, &me, &tactics, &tuning, 2_500).expect("waiting");
    assert_eq!(d.keys, 0, "no press in the air: {:#x}", d.keys);
    bot.reckoning.footing = motor::Footing::Ground;
    let d = unstick_replay(&mut bot, &me, &tactics, &tuning, 2_550).expect("the hop");
    assert_eq!(d.keys & (key::FORWARD | key::JUMP), key::FORWARD | key::JUMP, "{:#x}", d.keys);
    // Two ticks for the same turn: it turns, then gives up with no key pressed.
    let mut me = PlaceView { velocity: [0.0, 0.0], keys: 0, ..on_the_slab(53.0, toward, 0.0) };
    let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
    bot.arm_hop(behind, 2, 16, me.feet, super::UnstickKind::Floor);
    for k in 0..3 {
        match unstick_replay(&mut bot, &me, &tactics, &tuning, 3_000 + k * 50) {
            Some(d) => {
                assert_eq!(d.keys, 0, "turning only: {:#x}", d.keys);
                me.yaw = kin::wrap(me.yaw + d.turn.0);
            }
            None => {
                assert!(bot.freeing.unstick.is_none());
                return;
            }
        }
    }
    panic!("a turn not done in its ticks presses nothing");
}

#[test]
fn unstick_never_arms_zero_keys_exits_early_on_progress_and_respects_lip_guard() {
    let world = slab();
    let tactics = crate::v026g::bots::tactics::Tactics::new(world, 1.0);
    let tuning = crate::v026g::bots::tuning::Tuning::default();
    let toward = -std::f32::consts::FRAC_PI_2; // facing +x, rim at x = 56
    let start_me = PlaceView { velocity: [0.0, 0.0], keys: 0, ..on_the_slab(52.0, toward, 0.0) };
    let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);

    // Zero keys never arm unstick (and clear any stale replay).
    assert!(!bot.arm_unstick(0, 15, start_me.feet, super::UnstickKind::Floor));
    assert!(bot.freeing.unstick.is_none());
    assert!(unstick_replay(&mut bot, &start_me, &tactics, &tuning, 1_000).is_none());

    // Exits early once moved > UNSTICK_CLEAR_M (0.6 m) from start.
    assert!(bot.arm_unstick(key::FORWARD, 15, start_me.feet, super::UnstickKind::Floor));
    let moved_me = PlaceView { feet: Vec3::new(52.7, start_me.feet.y, start_me.feet.z), ..start_me.clone() };
    assert!(unstick_replay(&mut bot, &moved_me, &tactics, &tuning, 1_050).is_none());
    assert!(bot.freeing.unstick.is_none(), "early exit must clear unstick");

    // Near the rim (x = 55.4 facing +x): Floor unstick walking off the rim is caught by lip_guard and cancelled.
    let rim_me = on_the_slab(55.4, toward, 3.5);
    assert!(bot.arm_unstick(key::FORWARD, 15, rim_me.feet, super::UnstickKind::Floor));
    let d = unstick_replay(&mut bot, &rim_me, &tactics, &tuning, 1_100).expect("guarded tick");
    assert_ne!(d.keys, key::FORWARD, "lip_guard must brake or swap off-rim unstick");
    assert!(bot.freeing.unstick.is_none(), "lip_guard intervention must cancel remaining unstick ticks");

    // Intentional LedgeDrop unstick skips lip_guard so trapped-ledge drops still execute.
    assert!(bot.arm_unstick(key::FORWARD, 15, rim_me.feet, super::UnstickKind::LedgeDrop));
    let d = unstick_replay(&mut bot, &rim_me, &tactics, &tuning, 1_150).expect("ledge-drop tick");
    assert_eq!(d.keys, key::FORWARD);
    assert!(bot.freeing.unstick.is_some());
}

#[test]
fn bot_new_life_resets_nav_and_lip_state() {
    let tuning = crate::v026g::bots::tuning::Tuning::default();
    let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
    let feet = Vec3::new(10.0, 0.0, 10.0);
    bot.lips.lip_watch = LipWatch::GaveUp { feet, keys: key::FORWARD };
    bot.lips.lip_hold.swapped(key::LEFT, 1_000);
    bot.jumping.jump_air = JumpAir::Carried { at: 1_000 };
    bot.routing.no_ways.hold(feet, 1_000, 4_000, HoldWhy::OffSpin);
    bot.routing.no_ways.mark_no_way(feet, 5_000);
    bot.walking.queue_hold = apart::QueueHold::Holding { since: 1_000, abreast: false };
    bot.walking.lane = apart::Lane::Over { hand: apart::Hand::Left, until: 5_000 };
    assert!(bot.arm_unstick(key::BACK, 10, feet, super::UnstickKind::Floor));

    bot.new_life(LifeSkill::even(0.5), None, Vec3::new(0.0, 0.0, 0.0));
    assert_eq!(bot.lips.lip_watch, LipWatch::default());
    assert_eq!(bot.jumping.jump_air, JumpAir::default());
    assert!(matches!(bot.walking.held, Held::Free));
    assert!(bot.routing.no_ways.held().is_none());
    assert!(bot.routing.no_ways.proven_no_ways().is_empty());
    assert_eq!(bot.walking.queue_hold, apart::QueueHold::Free);
    assert_eq!(bot.walking.lane, apart::Lane::Centre);
    assert!(bot.freeing.unstick.is_none());
}

/// A body goes as any other could unless the client lets it no sprint or a hurt leg slows it.
#[test]
fn a_carrier_a_hurt_leg_and_a_fresh_hit_are_not_at_full_pace() {
    use super::super::legs::LegDamage;
    use super::super::pools::LimbMax;
    let tuning = crate::v026g::bots::tuning::Tuning::default();
    let me = on_the_slab(50.0, 0.0, 3.5);
    let now = 10_000;
    let hurt = |legs: [f32; 2], hit: u32| motor::Hurt::of(legs.map(Some), LimbMax::NATIVE, hit, now);
    let of = |me: &PlaceView, hurt: motor::Hurt| {
        let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
        bot.hits.hurt = hurt;
        super::gait::full_pace(&bot, me, now)
    };
    assert!(of(&me, hurt([0.5, 0.5], 0)));
    for carried in [Carried::Battery(0), Carried::Artefact] {
        assert!(!of(&PlaceView { carried, ..me.clone() }, hurt([0.5, 0.5], 0)), "{carried:?} lets it no sprint");
    }
    assert!(!of(&me, hurt([0.5, 0.05], 0)), "a hurt leg slows it");
    assert!(!of(&me, hurt([0.5, 0.5], 0).with_leg_damage(LegDamage::One { until: now + 1_000 })), "a leg wound lets it no sprint");
    assert!(!of(&me, hurt([0.5, 0.5], now - 100)), "a hit's stagger");
    assert!(of(&me, hurt([0.5, 0.5], now - motor::STAGGER_SPRINT_MS)), "over");
}

/// [fix-lip] The guard leaves a carried route jump (the carry's keys are the client's, `JumpCarry::hold`); the same walk at the
/// same rim, not carried, is still held.
#[test]
fn the_guard_leaves_a_carried_jump() {
    let world = slab();
    let tactics = crate::v026g::bots::tactics::Tactics::new(world.clone(), 1.0);
    let tuning = crate::v026g::bots::tuning::Tuning::default();
    let toward = -std::f32::consts::FRAC_PI_2; // facing +x, the rim at x = 56
    let me = on_the_slab(55.4, toward, 3.5);
    let guarded = |bot: &mut Bot| {
        let mut decision = Decision { keys: key::FORWARD, turn: (0.0, 0.0) };
        guard_keys(bot, &mut decision, &me, &tactics, &tuning, 1_000);
        decision.keys
    };
    let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
    assert!(bot.motor.feel.lip_guard_ticks > 0, "the guard is on");
    assert_ne!(guarded(&mut bot), key::FORWARD, "on the ground the walk over the rim is held");
    let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
    bot.motor.route_jump.carrying = true;
    assert_eq!(guarded(&mut bot), key::FORWARD, "a carried jump");
}

/// [body physics S4b] The guard leaves a line-up walking straight ahead at a rim (its take-off's lip), and judges one walking
/// there with a side key (a line-up whose view the fight holds elsewhere): held as any walk.
#[test]
fn the_guard_leaves_a_straight_line_up_only() {
    let world = slab();
    let tactics = crate::v026g::bots::tactics::Tactics::new(world.clone(), 1.0);
    let tuning = crate::v026g::bots::tuning::Tuning::default();
    let me = on_the_slab(55.4, -std::f32::consts::FRAC_PI_2, 3.5);
    let guarded = |bot: &mut Bot, keys: u32| {
        let mut decision = Decision { keys, turn: (0.0, 0.0) };
        guard_keys(bot, &mut decision, &me, &tactics, &tuning, 1_000);
        (decision.keys, bot.bench.guard)
    };
    let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
    bot.motor.test_line_up();
    assert_eq!(guarded(&mut bot, key::FORWARD), (key::FORWARD, 5), "a line-up straight ahead is left");
    // The route's jump off the rim: its take-off at the feet's level.
    let way = |x: f32, y: f32, jump| path::Waypoint { at: Vec3::new(x, y, 33.0), node: 0, jump, low: false };
    let route = path::Route::new(vec![way(52.0, 2.0, None), way(55.9, 2.0, None), way(57.5, 0.0, Some(path::Leap::Ledge))]);
    let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
    bot.routing.route = Some((route.clone(), route.end()));
    bot.motor.test_line_up();
    let (keys, verdict) = guarded(&mut bot, key::FORWARD | key::RIGHT | key::AIM);
    assert!(verdict != 5 && keys & (key::FORWARD | key::RIGHT) != key::FORWARD | key::RIGHT, "a line-up with a side key is judged: {keys:#x} {verdict}");
    // Up on a landing a metre over that take-off, still lining up: left (a brake there walked bodies back off the top).
    let up = PlaceView { feet: me.feet + Vec3::new(0.0, 1.0, 0.0), ..me.clone() };
    let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
    bot.routing.route = Some((route.clone(), route.end()));
    bot.motor.test_line_up();
    let mut decision = Decision { keys: key::FORWARD | key::RIGHT, turn: (0.0, 0.0) };
    guard_keys(&mut bot, &mut decision, &up, &tactics, &tuning, 1_000);
    assert_eq!((decision.keys, bot.bench.guard), (key::FORWARD | key::RIGHT, 5), "up on the landing: left");
}

/// [press forecast] The guard leaves a forecast press in its flight (`Motor::press_flight`): the same walk at the same rim, out
/// of it, is still held.
#[test]
fn the_guard_leaves_a_forecast_press_in_its_flight() {
    let world = slab();
    let tactics = crate::v026g::bots::tactics::Tactics::new(world.clone(), 1.0);
    let tuning = crate::v026g::bots::tuning::Tuning::default();
    let me = on_the_slab(55.4, -std::f32::consts::FRAC_PI_2, 3.5);
    let guarded = |bot: &mut Bot| {
        let mut decision = Decision { keys: key::FORWARD, turn: (0.0, 0.0) };
        guard_keys(bot, &mut decision, &me, &tactics, &tuning, 1_000);
        decision.keys
    };
    let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
    assert_ne!(guarded(&mut bot), key::FORWARD, "on the ground the walk over the rim is held");
    let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
    bot.motor.test_press_flight();
    assert_eq!(guarded(&mut bot), key::FORWARD, "a forecast press in its flight");
}

/// A slab 6 m over the field, deeper than the harmless drop, so no link leaves its rim and no floor of it is a lip:
/// under the controller edge the guard does not look (the body model holds the body there as at a wall).
#[test]
fn a_walk_at_a_rim_with_no_link_is_clear_under_controller_edge() {
    let floor = crate::v026g::bots::body::tests::floor;
    let mut triangles: Vec<mapdata::Triangle> = floor(40.0, 20.0, 70.0, 46.0, 0.0).to_vec();
    triangles.extend(floor(50.0, 30.0, 56.0, 36.0, 6.0));
    let grid = mapdata::WalkGrid::build(&triangles, [40.0, 20.0, 70.0, 46.0], 0.25, mapdata::Body::default())
        .with_open_sides(&triangles, crate::v026g::bots::body::SUPPORT_M);
    let toward = -std::f32::consts::FRAC_PI_2; // facing +x, the rim at x = 56
    let at_rim = PlaceView { feet: Vec3::new(55.4, 6.0, 33.0), ..on_the_slab(55.4, toward, 3.5) };
    let rim = grid.locate(Vec3::new(55.875, 6.0, 33.125), 0.1).unwrap();
    assert!(!grid.is_lip(rim) && !grid.near_lip(rim) && grid.near_open_side(rim), "an open rim, no lip");
    let client = kin::Kinematics::default();
    assert_eq!(lip_guard(&grid, &client, &at_rim, 0.0, key::FORWARD, &[], HOLD), LipGuard::Clear);
}

/// A sprint at a rim is stopped before it, never doomed: with the stop forecast's margin at the body's edge (A93), which falls
/// late, the sprint is safe further on and then braked: 5 m/s on the slab is safe to 54.5 m and braked from 55.3 m (the rim at
/// 56), with no walk that stays up in between.
#[test]
fn a_sprint_at_a_rim_is_stopped_before_it() {
    let world = slab();
    let toward = -std::f32::consts::FRAC_PI_2;
    let keys = key::FORWARD | key::SPRINT;
    let kin = kin::Kinematics::default();
    let mut seen = Vec::new();
    for x in [53.5f32, 54.0, 54.5, 55.0, 55.3, 55.5, 55.7] {
        let me = on_the_slab(x, toward, 5.0);
        let guard = lip_guard(&world.grid, &kin, &me, 0.0, keys, &[], HOLD);
        seen.push((x, guard));
        if let LipGuard::Swapped(k) = guard {
            assert_eq!(k & key::SPRINT, 0, "{x}: {k:#x}");
        }
    }
    assert!(!seen.iter().any(|&(_, guard)| guard == LipGuard::Doomed), "{seen:?}");
    assert!(seen.iter().any(|&(_, guard)| matches!(guard, LipGuard::Braked(_) | LipGuard::Swapped(_))), "{seen:?}");
}

/// [`Feel::lip_guard_full`], the key-less tick: a body at a rim that has let go of its keys glides on over it, and only the
/// full guard asks (and brakes it); it leaves a body that is slow, or far from the rim, alone.
#[test]
fn a_glide_over_a_rim_with_no_key_held_is_braked_by_the_full_guard() {
    let world = slab();
    let grid = &world.grid;
    let kin = kin::Kinematics::default();
    let toward = -std::f32::consts::FRAC_PI_2;
    let at_rim = on_the_slab(55.4, toward, 3.5);
    assert_eq!(lip_guard(grid, &kin, &at_rim, 0.0, 0, &[], HOLD), LipGuard::Clear, "as it was: nothing to let go of");
    assert!(matches!(lip_guard_with(&RimWalk::from_view(grid, &kin, &at_rim, 0.0, 0, &[], HOLD), true), LipGuard::Braked(_) | LipGuard::Swapped(_)));
    assert_eq!(lip_guard_with(&RimWalk::from_view(grid, &kin, &on_the_slab(55.4, toward, 0.2), 0.0, 0, &[], HOLD), true), LipGuard::Clear, "no glide");
    assert_eq!(lip_guard_with(&RimWalk::from_view(grid, &kin, &on_the_slab(52.0, toward, 3.5), 0.0, 0, &[], HOLD), true), LipGuard::Clear, "far from the rim");
    // With the keys held it is the same as ever.
    let walk = |full: bool| lip_guard_with(&RimWalk::from_view(grid, &kin, &at_rim, 0.0, key::FORWARD, &[], HOLD), full);
    assert_eq!(walk(true), walk(false));
}

/// [`Feel::lip_guard_full`], the floors about the reckoned feet: at the edge of the lip's band the full guard looks where the
/// old one does not, and never the other way about.
#[test]
fn the_full_guard_looks_at_the_floors_about_the_reckoned_feet() {
    let world = slab();
    let grid = &world.grid;
    let kin = kin::Kinematics::default();
    let toward = -std::f32::consts::FRAC_PI_2;
    let (mut wider, mut narrower) = (0, 0);
    for k in 0..60 {
        let me = on_the_slab(50.0 + k as f32 * 0.1, toward, 0.1);
        let old = lip_guard(grid, &kin, &me, 0.0, key::FORWARD, &[], HOLD) != LipGuard::Clear;
        let new = lip_guard_with(&RimWalk::from_view(grid, &kin, &me, 0.0, key::FORWARD, &[], HOLD), true) != LipGuard::Clear;
        wider += usize::from(new && !old);
        narrower += usize::from(old && !new);
    }
    assert_eq!((wider > 0, narrower), (true, 0), "wider {wider} narrower {narrower}");
}

/// The stop forecast's margin at the body's edge: a walk along the rim on the slab's last floor (its centre 0.125 m inside the
/// rim) stays up, the body held by the client's edge, with the full guard and the plain one (the full guard still holds a body
/// whose side is past the support), and a walk toward the rim is stopped.
#[test]
fn a_walk_along_a_rim_is_not_held_with_the_margin_at_the_bodys_edge() {
    let world = slab();
    let grid = &world.grid;
    let body = kin::Kinematics::default();
    let held = |guard: LipGuard| matches!(guard, LipGuard::Swapped(_) | LipGuard::Braked(_) | LipGuard::Doomed);
    let walk = |kin: &kin::Kinematics, x: f32, yaw: f32, full: bool| lip_guard_with(&RimWalk::from_view(grid, kin, &on_the_slab(x, yaw, 3.5), 0.0, key::FORWARD, &[], HOLD), full);
    // Along the rim on its last floor.
    assert_eq!(walk(&body, 55.875, 0.0, true), LipGuard::Safe);
    // Reckoned 0.1 m past the boundary (within the support).
    assert_eq!(walk(&body, 56.1, 0.0, false), LipGuard::Safe);
    // There a reckoning's error further out is past the support (0.225 + 0.3 > `SUPPORT_M`): the full guard holds it still.
    assert!(held(walk(&body, 56.1, 0.0, true)));
    // Toward the rim: stopped.
    let toward = -std::f32::consts::FRAC_PI_2;
    for full in [false, true] {
        assert!(held(walk(&body, 55.4, toward, full)), "{full}");
    }
}

/// [`Feel::lip_guard_full`], the give-up is a state with what ends it: kept while the body stays near where it was given up and
/// holds the same move keys (asked for the glide only), watched again once it has moved or presses other keys.
#[test]
fn a_bot_given_up_is_watched_again_when_it_moves_or_changes_its_keys() {
    let (home, keys) = (Vec3::new(10.0, 2.0, 10.0), key::FORWARD);
    let mut watch = LipWatch::default();
    let mut may = LipMay::Keys;
    for k in 0..u32::from(LIP_GIVE_UP / LIP_HELD_SCORE + 1) {
        (watch, may) = watch.after_full(LipGuard::Swapped(0), k * 50, home, keys);
    }
    assert_eq!((watch, may), (LipWatch::GaveUp { feet: home, keys }, LipMay::Glide));
    // Minutes later, still there and still pressing it: still given up (no timer).
    let (kept, may) = watch.after_full(LipGuard::Safe, 600_000, home + Vec3::new(0.2, 0.0, 0.0), keys | key::CROUCH);
    assert_eq!((kept, may), (watch, LipMay::Glide));
    // Moved 0.5 m, or other move keys: watched again, the guard may change keys.
    let (moved, may) = watch.after_full(LipGuard::Safe, 1_000, home + Vec3::new(LIP_RESUME_M, 0.0, 0.0), keys);
    assert_eq!((moved, may), (LipWatch::Watching(0), LipMay::Keys));
    let (turned, may) = watch.after_full(LipGuard::Safe, 1_000, home, key::BACK);
    assert_eq!((turned, may), (LipWatch::Watching(0), LipMay::Keys));
}

#[test]
fn the_guard_gives_a_bot_up_that_it_keeps_stopping() {
    let mut watch = LipWatch::default();
    let mut time = 0;
    let mut may = true;
    // Keys changed tick after tick: given up at the score.
    for _ in 0..(LIP_GIVE_UP / LIP_HELD_SCORE + 1) {
        (watch, may) = watch.after(LipGuard::Swapped(0), time);
        time += 50;
    }
    assert!(!may);
    assert!(matches!(watch, LipWatch::Off(_)));
    // Left alone while it is off, picked up again after.
    assert!(!watch.after(LipGuard::Swapped(0), time).1);
    let LipWatch::Off(until) = watch else { unreachable!() };
    assert_eq!(watch.after(LipGuard::Safe, until).0, LipWatch::Watching(0));
    // A change every other tick adds up too, a change now and then does not.
    let (mut watch, mut tripped) = (LipWatch::default(), false);
    for k in 0..200 {
        let guard = if k % 2 == 0 { LipGuard::Swapped(0) } else { LipGuard::Safe };
        let (next, may) = watch.after(guard, k * 50);
        watch = next;
        tripped |= !may;
    }
    assert!(tripped);
    let (mut watch, mut tripped) = (LipWatch::default(), false);
    for k in 0..200 {
        let guard = if k % 10 == 0 { LipGuard::Swapped(0) } else { LipGuard::Safe };
        let (next, may) = watch.after(guard, k * 50);
        watch = next;
        tripped |= !may;
    }
    assert!(!tripped);
}

/// [take.press_on_meet] While the play asks ([`Intent::use_on_meet`]) and the view ray meets the battery's box, USE goes
/// down on every other tick, let go on the tick between (the client starts a use only on the key's down edge, 0x2D88B1), the
/// presses counted for the play; none with the view held for a throw, none with the view off the box (no timed press),
/// none when the play asks for none, none for a carrier, none kept when the tick's keys lost it; a press at another battery
/// begins anew.
#[test]
fn a_take_presses_use_on_every_other_tick_its_view_ray_meets_the_box() {
    use crate::v026g::bots::kin::yaw_of;
    use crate::v026g::bots::plays::collect::UsePresses;
    let tuning = crate::v026g::bots::tuning::Tuning::default();
    let mut s = crate::v026g::bots::plays::tests::Scenario::field(crate::v026g::bots::view::Mode::Teams(crate::v026g::bots::objective::TeamMode::Batteries));
    let at = Vec3::new(25.0, 0.0, 12.0);
    let me = s.bot(0, 0, Vec3::new(26.0, 0.0, 12.0));
    me.keys = 0;
    for _ in 0..4 {
        let eye = me.eye();
        me.yaw = yaw_of([at.x - eye.x, at.z - eye.z]);
        me.pitch = (at.y - eye.y).atan2(eye.distance_xz(at));
    }
    let me = s.view.places[0].clone();
    let asks = Intent::stay().looking(Look::Use(at)).pressing_use_on_meet(at);
    // Six ticks of 50 ms, each tick's keys sent as the next tick's `sent_keys`.
    let run = |bot: &mut Bot, me: &PlaceView, intent: &Intent, using: bool, from: u32| -> Vec<bool> {
        (0..6)
            .map(|tick| {
                let time = from + tick * 50;
                let at = press_on_meet(bot, me, me.eye(), intent, using, &s.tactics, time);
                let keys = std::mem::take(&mut bot.keying.press);
                keep_use_press(bot, me, me.eye(), at, keys, time);
                bot.keying.sent_keys = keys;
                bot.keying.sent_keys & key::USE != 0
            })
            .collect()
    };
    let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
    assert_eq!(run(&mut bot, &me, &asks, true, 1_000), [true, false, true, false, true, false]);
    assert_eq!(bot.playing.use_pressed, Some(UsePresses { at, first: 1_000, last: 1_200, count: 3 }));
    // The view held for a throw: no press.
    assert_eq!(run(&mut bot, &me, &asks, false, 2_000), [false; 6]);
    // The view off the box: no press, however long.
    let away = PlaceView { yaw: me.yaw + std::f32::consts::PI, ..me.clone() };
    assert_eq!(run(&mut bot, &away, &asks, true, 3_000), [false; 6]);
    // The play asks for none: no press.
    assert_eq!(run(&mut bot, &me, &Intent::stay().looking(Look::Use(at)), true, 4_000), [false; 6]);
    assert_eq!(bot.playing.use_pressed.map(|p| p.count), Some(3));
    // Another battery: its presses begin anew.
    let other = Intent::stay().looking(Look::Use(at)).pressing_use_on_meet(at + Vec3::new(0.0, 0.0, 0.05));
    let mut fresh = Bot::new(1, 0, Side::FIRST, None, &tuning);
    fresh.playing.use_pressed = bot.playing.use_pressed;
    assert!(run(&mut fresh, &me, &other, true, 5_000)[0]);
    assert_eq!(fresh.playing.use_pressed.map(|p| (p.first, p.count)), Some((5_000, 3)));
    // A carrier: no press (and no ray).
    let carrier = PlaceView { carried: Carried::Battery(0), ..me.clone() };
    assert_eq!(run(&mut fresh, &carrier, &asks, true, 6_000), [false; 6]);
    // The artefact's carrier has his hands free: he presses as one who carries nothing.
    let armed = PlaceView { carried: Carried::Artefact, ..me.clone() };
    let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
    assert_eq!(run(&mut bot, &armed, &asks, true, 6_000), [true, false, true, false, true, false]);
    // A press the tick's keys lost (the escape's strip) is not kept as one.
    let mut stripped = Bot::new(1, 0, Side::FIRST, None, &tuning);
    let pressed = press_on_meet(&mut stripped, &me, me.eye(), &asks, true, &s.tactics, 7_000);
    assert_eq!(pressed, Some(plays::UseOn::Battery(at)));
    keep_use_press(&mut stripped, &me, me.eye(), pressed, 0, 7_000);
    assert_eq!(stripped.playing.use_pressed, None);
}

/// Catch the Artifact's take by the same press: once as the view enters the artefact within the rule's reach, and not again while the
/// play keeps that press; on the key's down edge alone; none from too far, off it, or with the view held for a throw.
#[test]
fn an_artefact_is_pressed_at_once_as_the_view_meets_it() {
    use crate::v026g::bots::kin::yaw_of;
    use crate::v026g::bots::objective::LoneMode;
    use crate::v026g::bots::view::{Mode, TakeRule};
    let tuning = crate::v026g::bots::tuning::Tuning::default();
    let mut s = crate::v026g::bots::plays::tests::Scenario::field(Mode::Lone(LoneMode::CatchTheBattery));
    let at = Vec3::new(25.0, 0.13, 12.0);
    s.bot(0, 0, Vec3::new(26.0, 0.0, 12.0));
    let looking_from = |x: f32| {
        let mut me = PlaceView { feet: Vec3::new(x, 0.0, 12.0), ..s.view.places[0].clone() };
        for _ in 0..4 {
            let eye = me.eye();
            me.yaw = yaw_of([at.x - eye.x, at.z - eye.z]);
            me.pitch = (at.y - eye.y).atan2(eye.distance_xz(at));
        }
        me
    };
    let asks = Intent::stay().looking(Look::Use(at)).using_on_meet(plays::UseOn::Press { press: plays::press::PressFor::Take { at, rule: TakeRule::for_test() }, margin_m: 0.0 });
    let presses = |bot: &mut Bot, me: &PlaceView, using: bool| -> Vec<bool> {
        (0..4)
            .map(|tick| {
                let time = 1_000 + tick * 50;
                let pressed = press_on_meet(bot, me, me.eye(), &asks, using, &s.tactics, time);
                let keys = std::mem::take(&mut bot.keying.press);
                keep_use_press(bot, me, me.eye(), pressed, keys, time);
                bot.keying.sent_keys = keys;
                keys & key::USE != 0
            })
            .collect()
    };
    let near = looking_from(26.0);
    let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
    assert_eq!(presses(&mut bot, &near, true), [true, false, false, false]);
    assert_eq!(bot.playing.use_pressed.map(|p| (p.first, p.count)), Some((1_000, 1)));
    let mut held = Bot::new(1, 0, Side::FIRST, None, &tuning);
    held.keying.sent_keys = key::USE;
    assert_eq!(presses(&mut held, &near, true), [false, true, false, false], "a down edge");
    let away = PlaceView { yaw: near.yaw + std::f32::consts::PI, ..near.clone() };
    for (me, using) in [(&looking_from(28.0), true), (&away, true), (&near, false)] {
        assert_eq!(presses(&mut Bot::new(1, 0, Side::FIRST, None, &tuning), me, using), [false; 4], "{:?}", me.feet);
    }
}

#[test]
fn a_use_takes_the_view_when_in_reach_and_the_reflex_holds_none_for_a_grenade() {
    let eye = super::view::still_eye(Vec3::ZERO, false);
    let look = |at| Intent { look: Look::Use(at), ..Intent::stay() };
    let near = Vec3::new(0.0, 0.5, 1.0);
    let far = Vec3::new(0.0, 0.5, USE_LOOK_M + 1.0);
    assert!(Gates::using(&look(near), eye, false));
    assert!(!Gates::using(&look(near), eye, true));
    assert!(!Gates::using(&look(far), eye, false));
    assert!(!Gates::using(&Intent::stay(), eye, false));
}

/// A walking body keeps its view on a place where it expects a man; any other place it looks at is a glance off its course.
#[test]
fn a_watched_place_keeps_a_walking_bodys_view() {
    use view_schedule::{Ask, Take, View};
    let at = Vec3::new(5.0, 0.0, 5.0);
    let ticks_looked = |look| {
        let mut view = View::default();
        let looks = (0..100u32).filter(|tick| {
            let ask = Ask { look: true, urgent: is_look_urgent(false, &reflex::Override::default(), false, false, look), walking: true };
            let (next, take) = view.step(ask, tick * 100);
            view = next;
            take == Take::Look
        });
        looks.count()
    };
    assert_eq!(ticks_looked(Look::Watch(at)), 100);
    assert!(ticks_looked(Look::At(at)) < 50, "{}", ticks_looked(Look::At(at)));
}

#[test]
fn a_zone_way_out_is_wanted_with_no_goal_and_a_play_that_does_not_stand_there_on_purpose() {
    let goal = Some(Vec3::new(1.0, 0.0, 2.0));
    assert!(Gates::wants_zone_way_out(&intent(true, false, false), None));
    assert!(!Gates::wants_zone_way_out(&intent(true, false, false), goal));
    assert!(!Gates::wants_zone_way_out(&intent(true, false, true), None));
    assert!(!Gates::wants_zone_way_out(&intent(true, false, true), goal));
}

#[test]
fn a_body_in_a_hurting_zone_runs_unless_already_escaping_or_reflex_maneuvers_legs() {
    assert!(Gates::runs_out(Pace::Walk, true, true));
    assert!(Gates::runs_out(Pace::Cruise, true, true));
    assert!(Gates::runs_out(Pace::Arrive, true, true));
    assert!(Gates::runs_out(Pace::Run, true, true));
    assert!(Gates::runs_out(Pace::Sneak, true, true), "sneaking in a hurting zone must stand and run out");
    assert!(!Gates::runs_out(Pace::Escape(EscapeWhy::Grenade), true, true));
    assert!(!Gates::runs_out(Pace::Escape(EscapeWhy::Zone), true, true));
    assert!(!Gates::runs_out(Pace::Walk, false, true));
    assert!(!Gates::runs_out(Pace::Walk, true, false));
}

/// Fix 3: `Gates::keeps_zone_take_stance` preserves crouch and walk pace on `zone_ok` take stands
/// (`Go::Stay` or crouched `Look::Use`), while upright transit and all non-`zone_ok` intents
/// still run out of hurting zones.
#[test]
fn zone_ok_take_stance_is_preserved_while_non_zone_ok_and_transit_still_run_out() {
    let bat = Vec3::new(20.0, 0.0, 20.0);
    let stay_crouched = Intent::stay().crouched().looking(Look::Use(bat)).zone_ok();
    let stay_upright = Intent::stay().looking(Look::Use(bat)).zone_ok();
    let close_crouched = Intent::to(bat, Pace::Walk).crouched().looking(Look::Use(bat)).zone_ok();
    let upright_transit = Intent::to(bat, Pace::Run).looking(Look::Use(bat)).zone_ok();
    let non_zone_ok_stay = Intent::stay().crouched().looking(Look::Use(bat));
    let non_zone_ok_walk = Intent::to(bat, Pace::Walk).crouched().looking(Look::Use(bat));

    assert!(Gates::keeps_zone_take_stance(&stay_crouched));
    assert!(Gates::keeps_zone_take_stance(&stay_upright));
    assert!(Gates::keeps_zone_take_stance(&close_crouched));
    assert!(!Gates::keeps_zone_take_stance(&upright_transit), "upright transit across a zone still runs out");
    assert!(!Gates::keeps_zone_take_stance(&non_zone_ok_stay), "non-zone_ok standing crouched still runs out");
    assert!(!Gates::keeps_zone_take_stance(&non_zone_ok_walk), "non-zone_ok walking crouched still runs out");
}

#[test]
fn a_straight_walk_gives_way_to_a_zone_way_out() {
    assert!(Gates::straight(true, false));
    assert!(!Gates::straight(true, true));
    assert!(!Gates::straight(false, false));
    assert!(!Gates::straight(false, true));
}

#[test]
fn only_a_goal_within_nothing_is_an_exact_spot() {
    let at = Vec3::new(3.0, 0.0, 4.0);
    let go = |within_m| Intent { go: Go::To { at, within_m }, ..Intent::stay() };
    assert_eq!(Gates::exact_spot(&go(0.0)), Some(at));
    assert_eq!(Gates::exact_spot(&go(0.5)), None);
    assert_eq!(Gates::exact_spot(&Intent::stay()), None);
}

/// [NAV-4] Intents with `0 < within_m < feel.arrive_m` tighten `Motor::exact_end` to match `Arrival::of`
/// (floored at `TIGHT_ARRIVE_MIN_M`), eliminating age-0 `Walked::Arrived` churn while preserving exact-spot radii.
#[test]
fn tighter_within_m_syncs_exact_end_with_arrival_of() {
    let at = Vec3::new(5.0, 0.0, 0.0);
    let arrive_m = tactics::ARRIVE_M;
    let go = |within_m, exact_arrive_m| Intent { go: Go::To { at, within_m }, exact_arrive_m, ..Intent::stay() };
    assert_eq!(exact_end_radius(&go(0.25, None), at, arrive_m), Some(0.25));
    assert_eq!(exact_end_radius(&go(0.3, None), at, arrive_m), Some(0.3));
    assert_eq!(exact_end_radius(&go(0.05, None), at, arrive_m), Some(TIGHT_ARRIVE_MIN_M));
    assert_eq!(exact_end_radius(&go(0.0, Some(0.1)), at, arrive_m), Some(0.1));
    assert_eq!(exact_end_radius(&go(0.0, None), at, arrive_m), Some(arrive_m));
    assert_eq!(exact_end_radius(&go(0.8, None), at, arrive_m), None);
    assert_eq!(exact_end_radius(&go(0.25, None), Vec3::new(9.0, 0.0, 0.0), arrive_m), None);

    // Motor::walk agrees with Arrival::of when exact_end is set from exact_end_radius.
    let p = |x: f32| path::Waypoint { at: Vec3::new(x, 0.0, 0.0), node: 0, jump: None, low: false };
    let mut rng = crate::v026g::bots::rng::Rng::new(7);
    let mut motor = motor::Motor::new(motor::Feel::default(), &mut rng);
    motor.steering.exact_end = exact_end_radius(&go(0.3, None), at, motor.feel.arrive_m);
    let pose = |x: f32| motor::Pose { feet: Vec3::new(x, 0.0, 0.0), yaw: kin::yaw_of([1.0, 0.0]), ..Default::default() };
    assert_eq!(motor.walk(&mut path::Route::new(vec![p(0.0), p(5.0)]), &pose(4.55), 5.0, |_| true).1, motor::Walked::OnTheWay);
    assert_eq!(motor.walk(&mut path::Route::new(vec![p(0.0), p(5.0)]), &pose(4.75), 5.0, |_| true).1, motor::Walked::Arrived);
}

/// [NAV-4] When `from == to` (`there == true`) on a walkable floor while `feet.distance_xz(at) > within_m`,
/// `drive_tick_inner` micro-steps via `Motor::step_to` instead of holding the goal off and standing idle.
#[test]
fn same_floor_goal_micro_steps_via_step_to_instead_of_no_way() {
    let world = slab();
    let tactics = crate::v026g::bots::tactics::Tactics::new(world.clone(), 1.0);
    let tuning = crate::v026g::bots::tuning::Tuning::default();
    // Locate a reachable ground floor node and pick two points inside the same cell > 0.25 m apart.
    let cell = world.grid.locate(Vec3::new(30.125, 0.0, 30.125), 1.5).expect("ground floor");
    let center = world.grid.position(cell);
    let feet = Vec3::new(center.x - 0.11, center.y, center.z - 0.11);
    let goal = Vec3::new(center.x + 0.11, center.y, center.z + 0.11);
    assert_eq!(world.grid.locate(feet, 1.5), Some(cell));
    assert_eq!(path::goal_floor(&world.grid, goal), Some(cell));
    assert!(feet.distance_xz(goal) > 0.25, "dist={}", feet.distance_xz(goal));

    let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
    bot.playing.intent = Intent { go: Go::To { at: goal, within_m: 0.20 }, pace: Pace::Walk, fire: false, ..Intent::stay() };
    let me = PlaceView { feet, yaw: kin::yaw_of([1.0, 0.0]), velocity: [0.0, 0.0], ..on_the_slab(feet.x, kin::yaw_of([1.0, 0.0]), 0.0) };
    let view = MatchView {
        mode: super::view::Mode::Teams(crate::v026g::bots::objective::TeamMode::Batteries),
        time: super::view::MatchTime::before_the_end(600.0, 600.0),
        world_time: 1_000,
        ..MatchView::for_test(1_000, vec![me.clone()])
    };
    let mut searching = Searching::default();
    searching.new_poll(10_000, &[1, 0]);
    let mut press = body::PressMatch::default();
    let mut lanes = lane_draw::TeamLanes::default();
    let mut route_prog = RouteProgressCache::default();
    let decision = drive_tick_inner(
        &mut bot,
        DriveTick { me: &me, tactics: &tactics, tuning: &tuning, time: 1_000 },
        &view,
        &mut DriveShared { searching: &mut searching, crew: SideState::fresh(Side::FIRST).crew, press: &mut press, lanes: &mut lanes },
        &threat::Picture::default(),
        &mut route_prog,
    );
    assert_eq!(bot.routing.no_ways.held(), None, "same-floor clear goal must not be held off");
    assert_ne!(decision.keys & (key::FORWARD | key::BACK | key::LEFT | key::RIGHT), 0, "must micro-step toward goal: {:#x}", decision.keys);

    // Off-grid goal (no floor under goal): must NOT micro-step.
    let off_grid = Vec3::new(-5.0, center.y, -5.0);
    let off_intent = Intent { go: Go::To { at: off_grid, within_m: 0.20 }, ..Intent::stay() };
    assert_eq!(can_there_step(&off_intent, off_grid, feet, tactics::ARRIVE_M, &tactics, 1_000, None), None);
}

/// [objective way] A leg of a drawn way (`Intent::way_drawn`) is walked by the plain search, with no lane drawn for it; the same walk
/// unmarked draws one (the hold of the lane draw, `LaneState::replan`).
#[test]
fn a_leg_of_a_drawn_way_draws_no_lane() {
    let tactics = crate::v026g::bots::tactics::Tactics::new(crate::v026g::bots::tactics::tests::field_with(|_| {}), 1.0);
    let tuning = crate::v026g::bots::tuning::Tuning::default();
    let goal = Vec3::new(28.0, 0.0, 16.0);
    for marked in [false, true] {
        let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
        let walk = Intent::to(goal, Pace::Walk);
        bot.playing.intent = if marked { walk.way_drawn() } else { walk };
        let me = PlaceView { feet: Vec3::new(10.0, 0.0, 10.0), ..on_the_slab(10.0, 0.0, 0.0) };
        let view = MatchView {
            mode: super::view::Mode::Teams(crate::v026g::bots::objective::TeamMode::Research),
            time: super::view::MatchTime::before_the_end(600.0, 600.0),
            world_time: 1_000,
            ..MatchView::for_test(1_000, vec![me.clone()])
        };
        let mut searching = Searching::default();
        searching.new_poll(10_000, &[1, 0]);
        let mut press = body::PressMatch::default();
        let mut lanes = lane_draw::TeamLanes::default();
        let mut route_prog = RouteProgressCache::default();
        drive_tick_inner(
            &mut bot,
            DriveTick { me: &me, tactics: &tactics, tuning: &tuning, time: 1_000 },
            &view,
            &mut DriveShared { searching: &mut searching, crew: SideState::fresh(Side::FIRST).crew, press: &mut press, lanes: &mut lanes },
            &threat::Picture::default(),
            &mut route_prog,
        );
        assert!(bot.routing.route.is_some(), "marked {marked}: a route");
        let undrawn = matches!(bot.features.lane.replan(goal, false), lane_draw::Replan::Draw);
        assert_eq!(undrawn, marked, "marked {marked}");
    }
}

/// [NAV-7] A `Flown(Cap)` riser pinned at its face after `RISER_LIFT_WAIT_MS` (or non-sprinting with
/// `before <= 0.1 && along < 0.5`) emits `RiserStep::Refused` instead of returning `None` forever.
#[test]
fn a_riser_flown_cap_pinned_at_face_is_refused() {
    let tuning = crate::v026g::bots::tuning::Tuning::default();
    let toward = -std::f32::consts::FRAC_PI_2; // facing +x
    let top = Vec3::new(52.6, 3.0, 33.0);
    let take_off = Vec3::new(52.2, 2.0, 33.0);
    let cap_press = path::RiserPress::Flown(path::Leap::Gap(path::GapPress {
        lead: mapdata::PressLead::from_metres(0.5),
        walk: path::WalkPress::Cap,
        share: mapdata::Share::FULL,
        aim: path::PressAim::STRAIGHT,
        way: None,
    }));
    let way = |x: f32| path::Waypoint { at: Vec3::new(x, 2.0, 33.0), node: 0, jump: None, low: false };
    let make_bot = || {
        let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
        let route = path::Route::new(vec![way(50.0), way(56.0)])
            .with_riser(path::RiserUp { top, take_off, press: cap_press });
        bot.routing.route = Some((route.clone(), route.end()));
        bot
    };
    // Pinned right at the face (before = 0.0, along = 0.0) past RISER_LIFT_WAIT_MS: refused.
    let pinned_me = PlaceView { feet: take_off, velocity: [0.0, 0.0], ..on_the_slab(take_off.x, toward, 0.0) };
    let mut bot = make_bot();
    let start = 1_000;
    for time in (start..start + RISER_LIFT_WAIT_MS).step_by(50) {
        let mut keys = key::FORWARD;
        assert_eq!(riser_gait(&mut bot, &pinned_me, &mut keys, time, None, &tuning), None);
        assert_ne!(keys & key::SPRINT, 0);
    }
    let mut keys = key::FORWARD;
    match riser_gait(&mut bot, &pinned_me, &mut keys, start + RISER_LIFT_WAIT_MS, None, &tuning) {
        Some(RiserStep::Refused { top: at, .. }) => assert_eq!(at, top),
        other => panic!("expected RiserStep::Refused after lift wait, got {other:?}"),
    }
    assert_eq!(bot.jumping.riser_face, None);

    // Non-sprinting (aim held) and pinned at face (before = 0.05, along = 0.0): refused immediately.
    let mut bot = make_bot();
    let near_face = PlaceView { feet: Vec3::new(take_off.x - 0.05, take_off.y, take_off.z), velocity: [0.0, 0.0], ..pinned_me };
    let mut keys = key::FORWARD | key::AIM;
    assert!(matches!(riser_gait(&mut bot, &near_face, &mut keys, start, None, &tuning), Some(RiserStep::Refused { top: at, .. }) if at == top));
}

/// Standable floor with `key::CROUCH` at a riser clears crouch and sprints over the riser;
/// crouch-only floor (`!can_stand`) stays crouched and refuses.
#[test]
fn riser_gait_clears_crouch_on_standable_floor() {
    let tri = |a, b, c| mapdata::Triangle { v: [a, b, c], walker: mapdata::WalkerBehaviour::BySlope };
    // Ground slab across x in [0, 10], z in [0, 10], y = 0; low ceiling slab at y = 1.4 over x in [5, 10]
    // (stand height is ~1.8 m, crouch height is ~1.1 m -> x < 5 standable, x > 5 crouch-only).
    let triangles = [
        tri(Vec3::new(0.0, 0.0, 0.0), Vec3::new(10.0, 0.0, 0.0), Vec3::new(10.0, 0.0, 10.0)),
        tri(Vec3::new(0.0, 0.0, 0.0), Vec3::new(10.0, 0.0, 10.0), Vec3::new(0.0, 0.0, 10.0)),
        tri(Vec3::new(5.0, 1.4, 0.0), Vec3::new(10.0, 1.4, 10.0), Vec3::new(10.0, 1.4, 0.0)),
        tri(Vec3::new(5.0, 1.4, 0.0), Vec3::new(5.0, 1.4, 10.0), Vec3::new(10.0, 1.4, 10.0)),
    ];
    let grid = mapdata::WalkGrid::build(&triangles, [0.0, 0.0, 10.0, 10.0], 0.5, mapdata::Body::default());
    let stand_node = grid.locate(Vec3::new(2.25, 0.0, 5.25), 0.5).expect("standable node");
    let low_node = grid.locate(Vec3::new(7.75, 0.0, 5.25), 0.5).expect("low-ceiling node");
    assert!(grid.can_stand(stand_node), "open floor must be standable");
    assert!(!grid.can_stand(low_node), "under low ceiling must be crouch-only");

    let tuning = crate::v026g::bots::tuning::Tuning::default();
    let toward = -std::f32::consts::FRAC_PI_2;
    let run_case = |node: mapdata::NodeId| {
        let feet = grid.position(node);
        let top = Vec3::new(feet.x + 0.6, feet.y + 0.8, feet.z);
        let way = |x: f32| path::Waypoint { at: Vec3::new(x, feet.y, feet.z), node, jump: None, low: false };
        let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
        let route = path::Route::new(vec![way(feet.x), way(feet.x + 4.0)])
            .with_riser(path::RiserUp { top, take_off: feet, press: path::RiserPress::NoPress });
        bot.routing.route = Some((route.clone(), route.end()));
        let me = PlaceView { feet, velocity: [0.0, 0.0], ..on_the_slab(feet.x, toward, 0.0) };
        let mut keys = key::FORWARD | key::CROUCH;
        let step = riser_gait(&mut bot, &me, &mut keys, 1_000, Some(&grid), &tuning);
        (step, keys, top)
    };

    // Standable floor: crouch cleared and sprint set.
    let (step, keys, _) = run_case(stand_node);
    assert_eq!(step, None, "standable floor clears crouch and sprints over riser");
    assert_eq!(keys & key::CROUCH, 0, "CROUCH must be cleared");
    assert_ne!(keys & key::SPRINT, 0, "SPRINT must be set");

    // Crouch-only floor: crouch kept and riser refused.
    let (step, keys, top) = run_case(low_node);
    assert!(matches!(step, Some(RiserStep::Refused { top: at, .. }) if at == top), "crouch-only floor still refuses: {step:?}");
    assert_ne!(keys & key::CROUCH, 0, "CROUCH must remain held under low ceiling");
    assert_eq!(keys & key::SPRINT, 0, "must not sprint under low ceiling");
}

/// Repeated in-place `relaid_leg` on the same leg within 5 s refuses the relay so the caller cuts/ends and
/// replans, without shutting Walk links in `walk_shuts`; relays on a different leg or after > 5 s are still allowed.
#[test]
fn repeated_relaid_leg_refuses_without_shutting_walk_shuts() {
    let from = Vec3::new(4.25, 0.0, 5.25);
    let to = Vec3::new(4.75, 0.0, 5.25);
    let from_wp = path::Waypoint { at: from, node: 1, jump: None, low: false };
    let next_wp = path::Waypoint { at: to, node: 2, jump: None, low: false };
    let tuning = crate::v026g::bots::tuning::Tuning::default();
    let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
    let route = path::Route::new(vec![from_wp, next_wp]);
    bot.routing.route = Some((route.clone(), route.end()));

    // First relay: accepted and recorded.
    assert!(apply_leg_relay(&mut bot, from, from, to, true, Some(route.clone()), 10_000));
    assert!(bot.stuck.shut_walks(10_000).is_none());

    // Repeat within 5 s on the same leg (within 2 m): refused without shutting Walk links.
    assert!(!apply_leg_relay(
        &mut bot,
        from,
        from + Vec3::new(0.5, 0.0, 0.0),
        to + Vec3::new(0.0, 0.0, 0.5),
        true,
        Some(route.clone()),
        13_000,
    ));
    assert!(bot.stuck.shut_walks(13_000).is_none(), "must not shut Walk links on repeat relay");
    assert!(bot.stuck.tell_failed_links().is_empty());

    // Different leg (> 2 m away) within 5 s: allowed.
    let other_from = Vec3::new(14.0, 0.0, 5.25);
    let other_to = Vec3::new(15.0, 0.0, 5.25);
    assert!(apply_leg_relay(&mut bot, other_from, other_from, other_to, false, Some(route.clone()), 14_000));

    // Same leg after > 5 s: allowed again.
    assert!(apply_leg_relay(&mut bot, other_from, other_from, other_to, true, Some(route), 19_500));
}

/// A goal on no floor (a container, past the field's edge here) with a 0.9 m crate beside it: the nearest floor to its point is the
/// crate's top, 0.8 m off, and every jump onto the crate is given up by this body's motor. The search never shuts a goal's own
/// floor, so the last jump left is handed back on every tick. The goal's point is off the landing, its floor is the landing: the
/// goal is given up as no way (held off and proven) for the play to choose again, and the body is not left at the jump's foot with
/// no key down (level_08, a carrier 88 s to the match's end). The hold is for the goals on that top's level: one on the ground
/// beside the crate, within the replan distance, is searched at once.
#[test]
fn a_goal_whose_floor_is_the_failed_jumps_landing_is_given_up() {
    use crate::v026g::bots::body::tests::floor;
    let world = crate::v026g::bots::tactics::tests::field_with_solids(&floor(30.5, 0.0, 31.0, 0.5, 0.9), |_| {});
    let grid = &world.grid;
    let goal = Vec3::new(30.75, 0.5, -0.7);
    let top = grid.position(path::goal_floor(grid, goal).expect("a floor near the container"));
    assert!((top.y - 0.9).abs() < 0.05, "the goal's nearest floor is the crate's top: {top:?}");
    assert!(!goal_is_on_landing(top, goal) && goals_floor_is_landing(grid, top, goal));
    assert!(!goals_floor_is_landing(grid, top, Vec3::new(40.0, 0.0, 20.0)), "a goal elsewhere");

    let tactics = crate::v026g::bots::tactics::Tactics::new(world.clone(), 1.0);
    let tuning = crate::v026g::bots::tuning::Tuning::default();
    let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
    let me = PlaceView { feet: Vec3::new(30.75, 0.0, 2.5), ..on_the_slab(30.75, kin::yaw_of([0.0, -1.0]), 0.0) };
    let tick = |bot: &mut Bot, time: u32| {
        let view = MatchView {
            mode: super::view::Mode::Teams(crate::v026g::bots::objective::TeamMode::Batteries),
            time: super::view::MatchTime::before_the_end(600.0, 600.0),
            world_time: time,
            ..MatchView::for_test(time, vec![me.clone()])
        };
        let mut searching = Searching::default();
        searching.new_poll(50_000, &[1, 0]);
        let mut press = body::PressMatch::default();
        let mut lanes = lane_draw::TeamLanes::default();
        drive_tick_inner(
            bot,
            DriveTick { me: &me, tactics: &tactics, tuning: &tuning, time },
            &view,
            &mut DriveShared { searching: &mut searching, crew: SideState::fresh(Side::FIRST).crew, press: &mut press, lanes: &mut lanes },
            &threat::Picture::default(),
            &mut RouteProgressCache::default(),
        );
    };
    bot.playing.intent = Intent::to(goal, Pace::Walk).within(0.5);
    let (mut jumps, mut time) = (0, 1_000);
    while bot.routing.no_ways.held().is_none() && time < 9_000 {
        time += 50;
        tick(&mut bot, time);
        // The route's jump onto the crate is one the motor gave up.
        let jump = bot.routing.route.as_ref().and_then(|(route, _)| {
            let points = route.points();
            (1..points.len()).find(|&k| points[k].jump.is_some()).map(|k| (points[k - 1].at, points[k].at))
        });
        if let Some((take_off, landing)) = jump {
            jumps += 1;
            bot.motor.test_spend_jump(take_off, landing);
        }
    }
    assert!(jumps > 0, "the way onto the crate is a jump");
    assert_eq!(bot.routing.no_ways.held().map(|(at, _)| at), Some(goal), "held off ({jumps} ticks with a jump)");
    assert!(bot.routing.no_ways.held_for_a_jump());
    assert!(bot.routing.no_ways.proven_no_ways().iter().any(|&(at, _)| at == goal), "proven for the play");
    // While it is held off no search renews the proof: the play reads the hold as one.
    assert!(plays::goals::no_way_failing(&bot.routing.no_ways.no_ways_for_play(time + 9_000), goal, time + 9_000));

    let ground = Vec3::new(29.6, 0.0, 0.6);
    assert!(goal.distance_xz(ground) <= REPLAN_MOVED_M && grid.position(path::goal_floor(grid, ground).unwrap()).y < 0.1);
    bot.playing.intent = Intent::to(ground, Pace::Walk).within(0.3);
    tick(&mut bot, time + 50);
    assert!(bot.routing.route.as_ref().is_some_and(|&(_, at)| at == ground), "the ground beside it is searched at once");
}

/// [NAV-7] `goal_is_on_landing` matches goals on the refused landing/riser top and rejects far or vertically off goals.
#[test]
fn goal_on_landing_guard_matches_only_goals_on_that_landing() {
    let landing = Vec3::new(10.0, 2.0, 10.0);
    assert!(goal_is_on_landing(landing, Vec3::new(10.2, 2.1, 10.0)));
    assert!(!goal_is_on_landing(landing, Vec3::new(15.0, 2.0, 10.0)));
    assert!(!goal_is_on_landing(landing, Vec3::new(10.0, 5.0, 10.0)));
}

/// [sprint link] The bug: a play sneaking (or walking, or crouched) toward a goal whose last leg is a sprint ledge had its own
/// pace read as a blocked sprint, and the motor refused the link at its take-off on every tick (the lattice bench's level_03
/// TDM seed 7, a Cut bot 52 s at its spot's foot). Within the sprint's line-up of such a link the play's slow pace and
/// crouch give way to a run, and nothing blocks the sprint; out of it, or for a link a walk gets up, the play's pace stands.
#[test]
fn a_plays_slow_pace_gives_way_to_a_sprint_link_ahead() {
    use super::path::{Leap, Route, Waypoint};
    let route = |leap: Leap| {
        let p = |x: f32, y: f32, jump: Option<Leap>| Waypoint { at: Vec3::new(x, y, 0.0), node: 0, jump, low: false };
        Route::new(vec![p(0.0, 0.0, None), p(6.0, 0.0, None), p(7.0, 1.6, Some(leap))])
    };
    let ledge = route(Leap::SprintLedge);
    // A plain ledge 1.6 m up is over the standing jump too: only a sprint gets up it.
    assert!(route(Leap::Ledge).sprint_link_within(2.0, motor::SPRINT_LINE_UP_FROM_M).is_some());
    let walked = {
        let p = |x: f32, y: f32, jump: Option<Leap>| Waypoint { at: Vec3::new(x, y, 0.0), node: 0, jump, low: false };
        Route::new(vec![p(0.0, 0.0, None), p(6.0, 0.0, None), p(7.0, 0.9, Some(Leap::Ledge))])
    };
    let sneak = Intent { pace: Pace::Sneak, ..Intent::stay() };
    let walk = Intent { pace: Pace::Walk, crouch: true, ..Intent::stay() };
    // The take-off is 6 m along: out of the line-up from the start, in it 2 m on.
    assert_eq!(ledge.sprint_link_within(0.0, motor::SPRINT_LINE_UP_FROM_M), None);
    assert_eq!(ledge.sprint_link_within(2.0, motor::SPRINT_LINE_UP_FROM_M), Some(Vec3::new(7.0, 1.6, 0.0)), "its landing");
    assert_eq!(walked.sprint_link_within(2.0, motor::SPRINT_LINE_UP_FROM_M), None);
    for intent in [sneak, walk] {
        assert_eq!(tick_sprint_block(false, false, 0, &intent, false), Some(motor::SprintBlock::Busy), "the bug: the play's pace blocks");
        let paced = sprint_link_pace(intent, ledge.sprint_link_within(2.0, motor::SPRINT_LINE_UP_FROM_M).is_some());
        assert!(paced.pace == Pace::Run && !paced.crouch);
        assert_eq!(tick_sprint_block(false, false, 0, &paced, false), None);
        // The client's blocks and the tight walk stay.
        assert_eq!(tick_sprint_block(false, false, key::AIM, &paced, false), Some(motor::SprintBlock::Aiming));
        assert_eq!(tick_sprint_block(false, false, 0, &paced, true), Some(motor::SprintBlock::Busy));
        // No sprint link ahead: the play's pace stands.
        assert_eq!(sprint_link_pace(intent, walked.sprint_link_within(2.0, motor::SPRINT_LINE_UP_FROM_M).is_some()), intent);
    }
}

#[test]
fn tick_sprint_block_syncs_same_tick_sprint_strips_into_pose() {
    let run = Intent { pace: Pace::Run, ..Intent::stay() };
    let walk = Intent { pace: Pace::Walk, ..Intent::stay() };
    let sneak = Intent { pace: Pace::Sneak, ..Intent::stay() };
    let crouch = Intent { crouch: true, pace: Pace::Run, ..Intent::stay() };

    assert_eq!(tick_sprint_block(false, false, 0, &run, false), None);
    assert_eq!(tick_sprint_block(false, false, key::AIM, &run, false), Some(motor::SprintBlock::Aiming));
    assert_eq!(tick_sprint_block(false, false, key::RELOAD, &run, false), Some(motor::SprintBlock::Reloading));
    assert_eq!(tick_sprint_block(true, false, 0, &run, false), Some(motor::SprintBlock::Busy));
    // Firing suppressed by `using` does not strip sprint on this tick.
    assert_eq!(tick_sprint_block(true, true, 0, &run, false), None);
    assert_eq!(tick_sprint_block(false, false, key::GRENADE, &run, false), Some(motor::SprintBlock::Busy));
    assert_eq!(tick_sprint_block(false, false, key::CROUCH, &run, false), Some(motor::SprintBlock::Busy));
    assert_eq!(tick_sprint_block(false, false, 0, &crouch, false), Some(motor::SprintBlock::Busy));
    assert_eq!(tick_sprint_block(false, false, 0, &walk, false), Some(motor::SprintBlock::Busy));
    assert_eq!(tick_sprint_block(false, false, 0, &sneak, false), Some(motor::SprintBlock::Busy));
    assert_eq!(tick_sprint_block(false, false, 0, &run, true), Some(motor::SprintBlock::Busy));
}

#[test]
fn calm_sprint_walk_gate_keeps_sprint_while_motor_keeps_sprint() {
    let walk_gate = pace::Gate::Walk(pace::Walk::Hold);

    // Normal cruise walk under Gate::Walk strips SPRINT.
    let mut keys = key::FORWARD | key::SPRINT;
    let stripped = apply_calm_sprint_gate(&mut keys, walk_gate, false);
    assert!(stripped, "Gate::Walk without keeps_sprint strips SPRINT");
    assert_eq!(keys, key::FORWARD);

    // Lined sprint jump (`motor.keeps_sprint() == true`) preserves SPRINT under Gate::Walk.
    let mut lined_keys = key::FORWARD | key::SPRINT | key::JUMP;
    let stripped = apply_calm_sprint_gate(&mut lined_keys, walk_gate, true);
    assert!(!stripped, "Gate::Walk must not strip SPRINT while motor.keeps_sprint() is true");
    assert_eq!(lined_keys, key::FORWARD | key::SPRINT | key::JUMP);

    // Gate::Run leaves SPRINT untouched regardless.
    let mut run_keys = key::FORWARD | key::SPRINT;
    assert!(!apply_calm_sprint_gate(&mut run_keys, pace::Gate::Run, false));
    assert_eq!(run_keys, key::FORWARD | key::SPRINT);
}

#[test]
fn own_trap_refusal_sets_short_per_bot_backoff_instead_of_500ms_spin() {
    let world = slab();
    let tactics = crate::v026g::bots::tactics::Tactics::new(world.clone(), 1.0);
    let tuning = crate::v026g::bots::tuning::Tuning::default();
    let feet = Vec3::new(52.125, 2.0, 33.125);
    let goal = Vec3::new(56.0, 2.0, 33.125);
    let now = 10_000;

    // Non-objective play (Crossfire), route fails FALLBACK_REACH_M (`keeps_contact == false`):
    // backs off OWN_TRAP_NO_WAY_MS (not 500 ms), marks per-bot unreachable, never poisons team `no_way_to`.
    let mut bot = Bot::new(1, 8, Side::FIRST, None, &tuning);
    bot.playing.assignment = Some(super::team::Assignment {
        kind: plays::PlayKind::Crossfire,
        target: plays::TargetRef::None,
        slot: None,
        score: 1.0,
        since: 1_000,
        reason: "test",
    });
    let me = PlaceView { feet, ..on_the_slab(feet.x, 0.0, 0.0) };
    let tick = DriveTick { me: &me, tactics: &tactics, tuning: &tuning, time: now };
    let view = MatchView { mode: Mode::Teams(TeamMode::Batteries), ..MatchView::for_test(now, vec![me.clone()]) };
    let (route, refused) = apply_own_trap_checked(
        &mut bot,
        tick,
        &view,
        goal,
        false,
        traps::OwnTrapRoute::Refused { keeps_contact: false },
    );
    assert!(route.is_none());
    assert!(refused);
    assert_eq!(bot.routing.no_ways.held(), Some((goal, now + traps::OWN_TRAP_NO_WAY_MS)));
    assert!(bot.routing.no_ways.proven_no_ways().is_empty(), "must not poison team-wide no_way_to");
    assert!(bot.routing.no_ways.unreachable.holds(goal, now + 500), "per-bot unreachable holds during backoff");
    assert_eq!(bot.routing.no_ways.unreachable.until(goal, now), Some(now + traps::OWN_TRAP_NO_WAY_MS));

    // Route still clears contact (`keeps_contact == true`): backs off REFUSED_HOLD_MS without marking unreachable.
    let mut contact_bot = Bot::new(1, 9, Side::FIRST, None, &tuning);
    let (route, refused) = apply_own_trap_checked(
        &mut contact_bot,
        tick,
        &view,
        goal,
        false,
        traps::OwnTrapRoute::Refused { keeps_contact: true },
    );
    assert!(route.is_none());
    assert!(refused);
    assert_eq!(contact_bot.routing.no_ways.held(), Some((goal, now + traps::REFUSED_HOLD_MS)));
    assert!(contact_bot.routing.no_ways.unreachable.is_empty(), "contact-clear route waits for REFUSED_HOLD_MS");

    // A walk that is the objective's own, by the walk's word, by its play (Collect) or by what the body carries: backs off
    // OWN_TRAP_NO_WAY_MS to stop replan spin, but never records unreachable or team-wide no_way_to.
    let carrier = PlaceView { carried: Carried::Battery(1), ..me.clone() };
    for (body, kind, objective) in [
        (&me, plays::PlayKind::Crossfire, true),
        (&me, plays::PlayKind::Collect, false),
        (&carrier, plays::PlayKind::Crossfire, false),
    ] {
        let mut bot = Bot::new(1, 10, Side::FIRST, None, &tuning);
        bot.playing.assignment = Some(super::team::Assignment {
            kind,
            target: plays::TargetRef::None,
            slot: None,
            score: 1.0,
            since: 1_000,
            reason: "test",
        });
        let (route, refused) = apply_own_trap_checked(
            &mut bot,
            DriveTick { me: body, ..tick },
            &view,
            goal,
            objective,
            traps::OwnTrapRoute::Refused { keeps_contact: false },
        );
        assert!(route.is_none() && refused);
        assert_eq!(bot.routing.no_ways.held(), Some((goal, now + traps::OWN_TRAP_NO_WAY_MS)));
        assert!(bot.routing.no_ways.proven_no_ways().is_empty());
        assert!(bot.routing.no_ways.unreachable.is_empty(), "{kind:?}, {:?}, {objective}: no goal of the objective's is unreachable", body.carried);
    }
}

#[test]
fn stationary_gave_up_breaks_glide_brake_loop_while_moving_gave_up_still_brakes_glide() {
    let world = slab();
    let tactics = crate::v026g::bots::tactics::Tactics::new(world.clone(), 1.0);
    let tuning = crate::v026g::bots::tuning::Tuning::default();
    let toward = -std::f32::consts::FRAC_PI_2;
    let me = on_the_slab(55.4, toward, 3.5);
    let feet = me.feet;
    let here = world.grid.locate(feet, 1.0);
    let mut route_prog = RouteProgressCache::default();

    // Stationary `GaveUp { keys: 0 }` (entered on self-induced wall-brake loop): glide brake is suppressed.
    let mut bot_stat = Bot::new(0, 0, Side::FIRST, None, &tuning);
    bot_stat.lips.lip_watch = LipWatch::GaveUp { feet, keys: 0 };
    let mut dec_stat = crate::v026g::bots::Decision { keys: 0, turn: (0.0, 0.0) };
    guard_keys_at(&mut bot_stat, &mut dec_stat, DriveTick { me: &me, tactics: &tactics, tuning: &tuning, time: 1_000 }, here, &mut route_prog);
    assert_eq!(dec_stat.keys, 0, "stationary GaveUp must suppress infinite glide brake loop");

    // Moving `GaveUp { keys: key::FORWARD }` when bot releases keys while genuinely gliding: still brakes!
    let mut bot_mov = Bot::new(0, 0, Side::FIRST, None, &tuning);
    bot_mov.lips.lip_watch = LipWatch::GaveUp { feet, keys: key::FORWARD };
    let mut dec_mov = crate::v026g::bots::Decision { keys: 0, turn: (0.0, 0.0) };
    guard_keys_at(&mut bot_mov, &mut dec_mov, DriveTick { me: &me, tactics: &tactics, tuning: &tuning, time: 1_000 }, here, &mut route_prog);
    assert_ne!(dec_mov.keys, 0, "genuine glide after moving GaveUp must still be braked");
}

/// [under its floor] A body in a hole the grid has no floor in, 0.95 m under the floor beside it (`locate` takes floors up to 1 m
/// over the feet) and over a floor it drops to: a route from the floor beside it, on along that floor with no drop, has its
/// first leg over the body by more than a walked leg keeps a body on it (`Route::progress` finds it on no leg: off at once,
/// every replan); the route starts on the floor below, its own place first, and the body is on it. 0.5 m under the floor
/// beside it, the route starts there as before.
#[test]
fn a_body_under_the_floor_beside_it_plans_from_the_floor_below() {
    use crate::v026g::bots::body::tests::floor;
    use mapdata::{Body, Triangle, WalkerBehaviour};
    let mut tris = Vec::new();
    // The low floor; the slab over its north part, on east to the goal at its own height (a route from it drops nowhere); a
    // ramp from the low floor's south part up to the slab's east end.
    tris.extend(floor(0.0, 0.0, 10.0, 8.0, 0.0));
    tris.extend(floor(4.5, 0.0, 23.0, 4.0, 3.3));
    tris.push(Triangle { v: [Vec3::new(10.0, 0.0, 4.0), Vec3::new(20.0, 3.3, 4.0), Vec3::new(20.0, 3.3, 8.0)], walker: WalkerBehaviour::BySlope });
    tris.push(Triangle { v: [Vec3::new(10.0, 0.0, 4.0), Vec3::new(20.0, 3.3, 8.0), Vec3::new(10.0, 0.0, 8.0)], walker: WalkerBehaviour::BySlope });
    tris.extend(floor(20.0, 4.0, 23.0, 8.0, 3.3));
    let grid = mapdata::WalkGrid::build(&tris, [0.0, -1.0, 24.0, 9.0], 0.25, Body::default());
    let goal = grid.locate(Vec3::new(22.0, 3.3, 2.0), 1.5).expect("the goal's floor");
    let feet = Vec3::new(4.3, 3.3 - 0.95, 2.0);
    let here = grid.locate(feet, 1.5).expect("the slab's floor, over the feet");
    assert!(grid.position(here).y - feet.y > path::OFF_WALK_BELOW_M, "the premise: the floor `locate` finds is over the feet");
    let walked_off = |route: &mut path::Route| {
        route.set_below_walk(path::OFF_WALK_BELOW_M);
        route.progress_readonly(feet).1.is_infinite()
    };
    let mut from_here = path::plan(&grid, here, goal).expect("a way from the slab");
    assert!(walked_off(&mut from_here), "a route from the slab: the body under it is on none of its legs");
    let RouteStart::Stand(Some(below)) = route_start(&grid, Some(here), feet, path::OFF_WALK_BELOW_M) else {
        panic!("under the slab: {:?}", route_start(&grid, Some(here), feet, path::OFF_WALK_BELOW_M));
    };
    assert!(grid.position(below).y.abs() < 0.05, "the low floor: {:?}", grid.position(below));
    let mut stand = stranded_leg(path::plan(&grid, below, goal).expect("a way from the low floor"), feet);
    assert!(!walked_off(&mut stand), "the route from the low floor, the feet first: the body is on it");
    // Within a walked leg's reach under the slab: from the slab, as before.
    let near = Vec3::new(4.3, 3.3 - 0.5, 2.0);
    assert_eq!(
        route_start(&grid, grid.locate(near, 1.5), near, path::OFF_WALK_BELOW_M),
        RouteStart::Floor(grid.locate(near, 1.5).unwrap())
    );
}
