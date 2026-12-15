//! The bench's hooks that read the drive's own types, called through `bench!` (`mod.rs`). Test builds only; they decide nothing.

use super::super::bench_probe::Probe;
use super::super::trap_know::TrapField;
use super::super::view::Place;
use super::{GUARD_FLOOR, GUARD_WHY, Go, LipGuard, RimWalk, PlaceView, Route, Step, Tactics, Vec3, apart, key, motor, other_side, reflex, side_step, traps};

/// The fight's side step as it was taken or refused; refused, whether the other side was clear ([`other_side_clear`]).
#[allow(clippy::too_many_arguments, reason = "a bench hook with one caller: what it counts")]
pub(super) fn side_stepped(
    probe: &mut Probe,
    me: &PlaceView,
    tactics: &Tactics,
    step: Step,
    aiming_still: bool,
    keys: u32,
    over: &reflex::Override,
    ask: impl Fn(u32, u32) -> bool,
) {
    let other_clear = other_side_clear(step, keys, over.strafe, over.strafe_away, tactics.clear_step_sees_lip, ask);
    let clear = matches!(step, Step::Own(_));
    motor::counts::side_step(clear);
    probe.stepped = match (clear, aiming_still) {
        (true, true) => 1,
        (true, false) => 2,
        (false, _) => 3,
    };
    if let Some(other_clear) = other_clear {
        let grid = &tactics.world.grid;
        let in_band = grid
            .locate(me.feet, 1.0)
            .is_some_and(|node| grid.near_lip(node));
        motor::counts::slide_asked(other_clear, !aiming_still, in_band);
    }
    if matches!(step, Step::Slid(_)) {
        motor::counts::slid();
    }
}

/// Whether the other side of a refused side step was clear (`ask`, the step's own test); `None`: not asked, the step taken, its
/// ground test blind to lips, or a step away from a teammate.
pub(super) fn other_side_clear(
    step: Step,
    keys: u32,
    strafe: u32,
    away: bool,
    sees_lip: bool,
    ask: impl Fn(u32, u32) -> bool,
) -> Option<bool> {
    match step {
        Step::Own(_) => None,
        Step::Slid(_) => Some(true),
        Step::Stand if !sees_lip || away => None,
        Step::Stand => {
            let (flipped, other) = other_side(keys, strafe);
            Some(ask(flipped, other))
        }
    }
}

/// The step apart from a teammate as it was held off, taken (`clear`) or refused; refused, whether the other side was clear of the
/// ground's test and of the `fields` of traps, at (time, side, objective).
#[allow(clippy::too_many_arguments, reason = "a bench hook with one caller: what it counts")]
pub(super) fn stepped_apart(
    probe: &mut Probe,
    me: &PlaceView,
    tactics: &Tactics,
    held_off: bool,
    clear: bool,
    keys: u32,
    away: apart::Away,
    [own, noticed]: [&TrapField; 2],
    (time, side, objective): (u32, Option<i32>, bool),
) {
    let other_clear = !held_off && !clear && {
        let other = away.other_key();
        let other_to = me.feet + side_step(keys | other, other, me.yaw, tactics.clear_step_sees_lip);
        tactics.clear_step_seeing(me.feet, other_to, time, side, objective, false)
            && traps::step_keeps_clear(own, me.feet, other_to)
            && traps::step_keeps_clear(noticed, me.feet, other_to)
    };
    probe.step_apart(held_off, clear, other_clear);
}

/// The lip guard's verdict on the tick's `keys`, why, and what had made the keys it changed.
pub(super) fn guarded(
    probe: &mut Probe,
    walk: &RimWalk<'_>,
    guard: LipGuard,
    route: Option<&(Route, Vec3)>,
    go: Go,
    place: Place,
    time: u32,
) {
    let RimWalk { me, planned, keys, .. } = *walk;
    probe.guard_at = (me.velocity, me.feet);
    probe.guard = match guard {
        LipGuard::Clear => 0,
        LipGuard::Safe => 1,
        LipGuard::Swapped(_) => 2,
        LipGuard::Braked(_) | LipGuard::Doomed => 3,
    };
    probe.guard_why = if matches!(guard, LipGuard::Swapped(_) | LipGuard::Braked(_) | LipGuard::Doomed) { GUARD_WHY.get() } else { 0 };
    if matches!(guard, LipGuard::Swapped(_) | LipGuard::Braked(_)) && probe.guard_dbg < 6 && std::env::var_os("SRP_GUARD_DEBUG").is_some() {
        probe.guard_dbg += 1;
        let route = route.map(|(r, goal)| (r.length(), r.points().len(), goal.to_array()));
        eprintln!("GUARDDBG t={time} place={place} guard={guard:?} keys={keys:#x} feet={:?} v={:?} planned={planned:?} route={route:?} intent={go:?}", me.feet.to_array(), me.velocity);
    }
    match guard {
        LipGuard::Swapped(_) => motor::counts::lip_guard(true),
        LipGuard::Braked(_) | LipGuard::Doomed => motor::counts::lip_guard(false),
        _ => {}
    }
    // A269c: what made the keys the guard changed, on what floors.
    if matches!(guard, LipGuard::Swapped(_) | LipGuard::Braked(_)) {
        const MOVE: u32 = key::FORWARD | key::BACK | key::LEFT | key::RIGHT | key::SPRINT;
        let from = match (probe.keys_from, probe.walk) {
            (1, _) => motor::counts::GuardFrom::SideStep,
            (2, _) => motor::counts::GuardFrom::Apart,
            _ if keys & MOVE == 0 => motor::counts::GuardFrom::Glide,
            (_, 2) => motor::counts::GuardFrom::RouteAimed,
            (_, 1) if probe.lane == apart::LaneUse::Applied => motor::counts::GuardFrom::RouteLane,
            (_, 1) => motor::counts::GuardFrom::Route,
            _ => motor::counts::GuardFrom::Keys,
        };
        motor::counts::guard_from(from, GUARD_FLOOR.get());
    }
}
