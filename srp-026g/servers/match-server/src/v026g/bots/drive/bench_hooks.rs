//! The bench's hooks that read the drive's own types, called through `bench!` (`mod.rs`). Test builds only; they decide nothing.

use super::super::bench_probe::Probe;
use super::super::view::Place;
use super::{GUARD_FLOOR, GUARD_WHY, Go, LipGuard, PlaceView, Route, Vec3, apart, key, motor};

/// The lip guard's verdict on the tick's `keys`, why, and what had made the keys it changed.
#[allow(clippy::too_many_arguments)]
pub(super) fn guarded(
    probe: &mut Probe,
    me: &PlaceView,
    guard: LipGuard,
    planned: &[Vec3],
    keys: u32,
    route: Option<&(Route, Vec3)>,
    go: Go,
    place: Place,
    time: u32,
) {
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
