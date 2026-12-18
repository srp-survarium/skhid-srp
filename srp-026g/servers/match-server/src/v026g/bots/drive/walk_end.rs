//! Where a walk ends: the play's way of arriving ([`Arrival`]), the radius of an exact end, and the last step onto a goal
//! ([`can_there_step`]).

use super::Gates;
use super::super::{Go, Intent, Tactics, Vec3, motor, path};

/// [Go::To arrival] Whether a body still walks for a play's [`Go`], the one rule every reader of it in the drive asks. A goal
/// is reached within its `within_m` across, and only on its floor: the floor a route to it is planned to
/// ([`path::goal_floor`]) no more than [`motor::ARRIVE_BELOW_M`] over the feet, the motor's own end rule (`Motor::arrived`: an end
/// up a ledge is jumped to). The flat test alone ended a walk 0.4-0.9 m across from a goal 1.03-1.08 m up a ledge: the body
/// stood under it with no route asked, the grid's climbs up never tried (the level_04 ledge spots S182, S243, S249, S260, S262).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Arrival {
    /// No goal ([`Go::Stay`]) or the goal reached.
    Rests,
    /// A goal beyond its reach across.
    Walks(Vec3),
    /// A goal within its reach across whose floor is up a ledge over the feet (by `rise`, m): walked to, as one beyond.
    UpTo { at: Vec3, rise: f32 },
    /// [T3] A goal within its reach across whose floor lies more than [`motor::ARRIVE_OVER_M`] under the feet (by `drop`, m: the
    /// top of a drop to it): walked to, as one beyond. The 887 final round's "stops at the top" timeouts rested over it.
    DownTo { at: Vec3, drop: f32 },
}

impl Arrival {
    pub(super) fn of(go: Go, feet: Vec3, grid: &mapdata::WalkGrid) -> Self {
        let Go::To { at, within_m } = go else {
            return Self::Rests;
        };
        if feet.distance_xz(at) > within_m {
            return Self::Walks(at);
        }
        match path::goal_floor(grid, at).map(|node| grid.position(node).y - feet.y) {
            Some(rise) if rise > motor::ARRIVE_BELOW_M => Self::UpTo { at, rise },
            Some(rise) if -rise > motor::ARRIVE_OVER_M => Self::DownTo { at, drop: -rise },
            _ => Self::Rests,
        }
    }

    /// The goal still walked to.
    pub(super) fn goal(self) -> Option<Vec3> {
        match self {
            Self::Rests => None,
            Self::Walks(at) | Self::UpTo { at, .. } | Self::DownTo { at, .. } => Some(at),
        }
    }
}

/// Minimum horizontal arrival radius when tightening `Motor::exact_end` to match an intent with `0 < within_m < arrive_m`,
/// and minimum micro-step radius when `from == to` (`there == true`).
pub(super) const TIGHT_ARRIVE_MIN_M: f32 = 0.15;

/// Maximum horizontal distance at which a body already on the goal's floor (`from == to`) micro-steps via `Motor::step_to`
/// instead of holding the goal off (`NoWayMemory::hold`) and standing idle.
const THERE_STEP_MAX_M: f32 = 1.0;

/// Arrival radius for `Motor::exact_end` given `intent` and route goal `route_at`:
/// - An exact spot (`within_m == 0.0`) keeps `intent.exact_arrive_m.unwrap_or(arrive_m)`.
/// - Any tighter goal (`0 < within_m < arrive_m`) passes `within_m.min(arrive_m).max(TIGHT_ARRIVE_MIN_M)` so
///   `Motor::end_arrival` does not return `Walked::Arrived` while `Arrival::of` still asks to walk.
pub(super) fn exact_end_radius(intent: &Intent, route_at: Vec3, arrive_m: f32) -> Option<f32> {
    if Gates::exact_spot(intent) == Some(route_at) {
        return Some(intent.exact_arrive_m.unwrap_or(arrive_m));
    }
    match intent.go {
        Go::To { at, within_m } if at == route_at && within_m < arrive_m => {
            Some(within_m.min(arrive_m).max(TIGHT_ARRIVE_MIN_M))
        }
        _ => None,
    }
}

/// Horizontal distance past which a body already on the goal's floor (`from == to`) should micro-step toward `at`
/// instead of holding the goal off (`NoWayMemory::hold`) and idling.
fn there_step_radius(intent: &Intent, at: Vec3, arrive_m: f32) -> Option<f32> {
    let Go::To { at: goal_at, within_m } = intent.go else {
        return None;
    };
    if goal_at != at {
        return None;
    }
    let radius = if within_m == 0.0 {
        intent.exact_arrive_m.unwrap_or(arrive_m)
    } else {
        within_m.max(TIGHT_ARRIVE_MIN_M)
    };
    Some(radius)
}

/// Whether a body whose start floor equals its goal floor (`from == to`) should micro-step straight toward `at` via
/// `Motor::step_to` (still guarded downstream by `guard_keys` / `guard_own_traps`) instead of holding
/// the goal off (`NoWayMemory::hold`).
pub(super) fn can_there_step(
    intent: &Intent,
    at: Vec3,
    feet: Vec3,
    arrive_m: f32,
    tactics: &Tactics,
    time: u32,
    side: Option<i32>,
) -> Option<f32> {
    let stop_m = there_step_radius(intent, at, arrive_m)?;
    let flat = feet.distance_xz(at);
    if flat <= stop_m || flat > THERE_STEP_MAX_M || (at.y - feet.y).abs() > motor::ARRIVE_BELOW_M {
        return None;
    }
    let grid = &tactics.world.grid;
    let from = grid.locate(feet, 1.5)?;
    let to = path::goal_floor(grid, at)?;
    if from != to {
        return None;
    }
    if !tactics.allowed(from, time, side, intent.objective) || tactics.on_island(from) {
        return None;
    }
    if !tactics.clear_line_for(feet, at, time, side, intent.objective) {
        return None;
    }
    Some(stop_m)
}

/// Whether the floor a route to `goal` is planned to ([`path::goal_floor`]) is the shut landing `landing`: the pathfinder never
/// shuts a goal's own floor, so shutting `landing` alone would replan the identical route every tick. A goal that is no floor's own
/// point (a container, a man on a prop) has its floor up to [`path::goal_floor`]'s reach aside: level_08's container stands 0.8 m
/// from the top its way ends on, and a carrier whose jump onto that top failed was handed the same jump every tick to the match's end.
///
/// For a jump the motor gave up for the match. A sprint link refused for a moment ([`goal_is_on_landing`] there) is shut to the next
/// search by the body's reach too, the goal's floor's link with it: that search finds another way or proves there is none.
pub(super) fn goals_floor_is_landing(grid: &mapdata::WalkGrid, landing: Vec3, goal: Vec3) -> bool {
    goal_is_on_landing(landing, goal) || path::goal_floor(grid, goal).is_some_and(|floor| goal_is_on_landing(landing, grid.position(floor)))
}

/// Whether the point `goal` itself is on `landing` (a refused landing or riser top, or one ahead).
pub(super) fn goal_is_on_landing(landing: Vec3, goal: Vec3) -> bool {
    landing.distance_xz(goal) < super::super::stuck::LANDING_SHUT_M
        && (landing.y - goal.y).abs() < super::super::stuck::LANDING_SHUT_UP_M
}
