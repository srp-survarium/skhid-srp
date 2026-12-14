//! After a route jump: whether the feet are up it or on its landing, the landing let go on or held ([`Stay`]), and the keys
//! against a landing's run ([`Motor::landing_brake`]).

use std::collections::VecDeque;
use std::f32::consts::PI;

use mapdata::Vec3;

use super::super::kin::{wrap, yaw_of};
use super::super::path::Route;
use super::{Footing, Motor, Pose};
use super::counters::stays;
use super::keys::keys_toward;
use super::press::{CARRY_S, STILL_MS};
use crate::v026g::drive::key;
#[cfg(test)]
use super::counters::landings;

/// [A386] A gap or rim link's landing "stays" as the grid flew it (A385-FORMAT §1, §6): from the landing the keys are let go and
/// the body comes to rest on the top. After such a press the motor follows the reckoned body into the air and, on its first
/// step on the ground, lets go of the move keys until it is at rest ([`STILL_MS`]), unless the route's next corner is on the
/// same top (then the walk on is the route's).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Stay {
    /// No such landing under way.
    #[default]
    Idle,
    /// Pressed at this motor tick; not yet in the air.
    Pressed { at: u32, landing: StayLanding },
    /// In the air since `since` (motor ticks).
    Flying { since: u32, landing: StayLanding },
    /// [item 10] Landed from a held sprint (`path::AfterLanding::Held`): the forward key alone along the press's heading, `left`
    /// more ticks (a motor tick is the client's 50 ms step, `kin::TICK_S`), then its `walk.then`.
    Held { walk: HeldWalk, left: u32 },
    /// Landed: the move keys let go until at rest, since `since` (motor ticks).
    Settling { since: u32 },
}

/// [item 10] What a pressed link's landing does ([`Stay`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum StayLanding {
    /// The move keys let go at the landing until at rest (A385-FORMAT §1).
    LetGo,
    /// The forward key held after the landing (`path::AfterLanding::Held`, [`HeldWalk`]).
    Held(HeldWalk),
}

/// [item 10] A held sprint's walk after its landing, as pressed: `steps` ticks of the forward key alone along `heading` (the
/// press's line, unit map x/z: `jump::held_flight` walks along it), then `then`; `landing` the link's, for the log.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct HeldWalk {
    pub(super) steps: u32,
    pub(super) heading: [f32; 2],
    pub(super) landing: Vec3,
    pub(super) then: AfterHeld,
}

/// [item 10] After a held sprint's held steps ([`Stay::Held`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum AfterHeld {
    /// The move keys let go until at rest, as a let-go landing ([`Stay::Settling`]): the route goes on off the top.
    Settle,
    /// The route's walk goes on: its next corner is on the same top.
    WalkOn,
}

/// The landing window after a route jump's press, seconds: from the first ground the jump can land on (a
/// 1 m jump is in the air about 0.6 s) to the end of the coast (the J0 rows: a sprint coasts 1.3 m, a walk 0.45 m).
const LANDING_FROM_S: f32 = 0.6;
const LANDING_TO_S: f32 = 1.6;
/// The same window after the take-off of a planned drop: a 1.4 m fall lands in 0.53 s, a 5 m fall in 1.0 s.
const LANDING_DROP_FROM_S: f32 = 0.5;
/// Only a body carried at this speed at least is braked, m/s.
const LANDING_MIN_SPEED_MS: f32 = 2.5;
/// A run's coast, seconds of its speed (5 m/s coasts 1.3 m).
const LANDING_COAST_S: f32 = 0.26;
/// The route's next leg is looked at this far on, metres.
const LANDING_LEG_M: f32 = 1.5;

/// Maximum time [`Stay::Flying`] waits for landing before returning to [`Stay::Idle`], seconds.
const STAY_FLYING_MAX_S: f32 = 2.0;
/// Maximum time [`Stay::Settling`] holds move keys off waiting for speed < [`STILL_MS`] before returning to [`Stay::Idle`], seconds.
const STAY_SETTLING_MAX_S: f32 = 1.0;
/// The feet within this under the landing's floor (and at most half the
/// jump's rise), within [`UP_NEAR_M`] of it across: up the ledge, metres.
pub(crate) const UP_M: f32 = 0.35;
const UP_NEAR_M: f32 = 1.5;
// [body physics S4] The one verdict ([`is_up`]): the motor's numbers are the shared model's.
const _: () = assert!(UP_NEAR_M == client_body::verdict::LANDS_FLAT_M && UP_M == client_body::verdict::UP_UNDER_M);

impl Motor {
    /// The keys against a landing run ([`Feel::landing_cancel_deg`]): in the window after a route jump's press
    /// ([`LANDING_FROM_S`] .. [`LANDING_TO_S`]), the body carried at [`LANDING_MIN_SPEED_MS`] or more, whose run
    /// goes into a wall within its coast ([`LANDING_COAST_S`]) or away from both the route's next leg
    /// ([`LANDING_LEG_M`] on) and the goal. Counted once per jump ([`landings`]), braked only when the feel
    /// says so. None when there is nothing to cancel.
    pub(super) fn landing_brake(
        &mut self,
        route: &Route,
        pose: &Pose,
        s: f32,
        clear: &impl Fn(Vec3) -> bool,
    ) -> Option<u32> {
        let LandingWatch { at, counted, from } = self.landing.last_press?;
        let t = self.since(at);
        let first = match from {
            LandingFrom::Jump => LANDING_FROM_S,
            LandingFrom::Drop => LANDING_DROP_FROM_S,
        };
        if !(first..LANDING_TO_S).contains(&t) {
            return None;
        }
        let [vx, vz] = pose.velocity;
        let speed = vx.hypot(vz);
        if speed < LANDING_MIN_SPEED_MS {
            return None;
        }
        let carried = yaw_of([vx, vz]);
        let off = |to: Vec3| wrap(yaw_of([to.x - pose.feet.x, to.z - pose.feet.z]) - carried).abs();
        let against = off(route.point_at(s + LANDING_LEG_M)).min(off(route.end()));
        let coast = LANDING_COAST_S * speed;
        let blocked = !clear(pose.feet + Vec3::new(vx / speed * coast, 0.0, vz / speed * coast));
        let limit = self.feel.landing_cancel_deg.to_radians();
        let cancel = limit > 0.0 && (blocked || against > limit);
        if !counted {
            self.landing.last_press = Some(LandingWatch { at, counted: true, from });
            bench!(landings::seen(from, against, blocked, cancel));
        }
        cancel.then(|| keys_toward(wrap(carried + PI - pose.yaw)))
    }

    /// [A386] The keys after a gap or rim link's press ([`Stay`]): into the air on the reckoning; on its first step on the ground
    /// the move keys and the sprint let go until the body is at rest. A press the reckoning never takes into the air within
    /// [`CARRY_S`] is let be.
    pub(super) fn stay_keys(&mut self, pose: &Pose, keys: u32) -> u32 {
        self.landing.stay = match (self.landing.stay, pose.footing) {
            (Stay::Pressed { landing, .. }, Footing::Air) => Stay::Flying { since: self.decision.clock, landing },
            (Stay::Pressed { at, .. }, Footing::Ground) if self.since(at) > CARRY_S => Stay::Idle,
            (Stay::Flying { landing: StayLanding::LetGo, .. }, Footing::Ground) => Stay::Settling { since: self.decision.clock },
            // [item 10] The landing tick is the first held step. The walk ends after its steps, or when the body leaves the
            // ground (then let go, as a let-go landing).
            (Stay::Flying { landing: StayLanding::Held(walk), .. }, Footing::Ground) => Stay::Held { walk, left: walk.steps },
            (Stay::Flying { since, .. }, Footing::Air) if self.since(since) >= STAY_FLYING_MAX_S => {
                log::debug!(
                    "motor Stay::Flying timed out after {:.2} s at ({:.2}, {:.2}, {:.2})",
                    self.since(since),
                    pose.feet.x,
                    pose.feet.y,
                    pose.feet.z
                );
                Stay::Idle
            }
            (Stay::Held { walk, left }, Footing::Ground) if left > 1 => Stay::Held { walk, left: left - 1 },
            (Stay::Held { walk, left }, footing) => {
                let off_ground = footing == Footing::Air;
                self.landing.held_line = Some(stays::held(pose.feet, walk.landing, walk.steps - left + 1, off_ground));
                match walk.then {
                    _ if off_ground => Stay::Settling { since: self.decision.clock },
                    AfterHeld::Settle => Stay::Settling { since: self.decision.clock },
                    AfterHeld::WalkOn => Stay::Idle,
                }
            }
            (Stay::Settling { .. }, _) if pose.speed < STILL_MS => Stay::Idle,
            (Stay::Settling { since }, _) if self.since(since) >= STAY_SETTLING_MAX_S => {
                log::debug!(
                    "motor Stay::Settling timed out after {:.2} s (speed {:.2} m/s) at ({:.2}, {:.2}, {:.2})",
                    self.since(since),
                    pose.speed,
                    pose.feet.x,
                    pose.feet.y,
                    pose.feet.z
                );
                Stay::Idle
            }
            (stay, _) => stay,
        };
        match self.landing.stay {
            Stay::Settling { .. } => {
                bench!(stays::let_go());
                keys & !(key::FORWARD | key::BACK | key::LEFT | key::RIGHT | key::SPRINT)
            }
            // [item 10] The forward key alone, as the grid flew it (`jump::held_flight`: at the walk cap, the sprint flag down
            // through the landing; no jump, no side key).
            Stay::Held { .. } => key::FORWARD,
            _ => keys,
        }
    }

    /// [item 10] Whether the body is in a held sprint's held steps ([`Stay::Held`]).
    pub(super) fn holding_landing(&self) -> bool {
        matches!(self.landing.stay, Stay::Held { .. })
    }

    /// [item 10] From a held sprint's press through its flight and its held steps, the yaw toward the press's heading (pitch as
    /// `turn`): the grid flew it on one heading (`jump::held_flight` walks the held steps along it); else `turn`.
    pub(super) fn held_turn(&self, pose: &Pose, turn: (f32, f32)) -> (f32, f32) {
        match self.landing.stay {
            Stay::Pressed { landing: StayLanding::Held(walk), .. }
            | Stay::Flying { landing: StayLanding::Held(walk), .. }
            | Stay::Held { walk, .. } => (wrap(yaw_of(walk.heading) - pose.yaw), turn.1),
            _ => turn,
        }
    }

    /// [item 10] The log line of the last held sprint's walk that ended, once (for the driver's nav log).
    pub(crate) fn take_held_line(&mut self) -> Option<String> {
        self.landing.held_line.take()
    }
}

/// [A387] Whether a world's `feet` stand on the top a route jump from `take_off` to `landing` leads to, judged on the walk grid:
/// the floor under the feet (within the capsule's radius) is one of the top's floors, those joined to the landing's floor by
/// Walk links without going under [`is_up`]'s height, no farther from the landing than a sprint goes in `since_s` (4.9587 m/s,
/// F5: a body up the jump cannot have gone farther by this world). [`is_up`] judged by a projection: past half the link and
/// within 1.5 m of the landing, so a body on a rim top wider than its landing floor was "short" (owner-5 R3: 20 of 35 presses
/// said "short" with the body up). Our judge: no client claim.
pub(crate) fn on_top(grid: &mapdata::WalkGrid, feet: Vec3, take_off: Vec3, landing: Vec3, since_s: f32) -> bool {
    let low = landing.y - UP_M.min((0.5 * (landing.y - take_off.y)).max(0.1));
    let reach = UP_NEAR_M.max(super::super::stamina::SPRINT_MPS * since_s);
    if feet.y < low || feet.distance_xz(landing) > reach {
        return false;
    }
    let near = grid.body().radius;
    let (Some(top), Some(at)) = (
        grid.locate_within(landing, near, super::super::kin::FIX_ABOVE_M),
        grid.locate_within(feet, near, super::super::kin::FIX_ABOVE_M),
    ) else {
        return false;
    };
    let on = |n: mapdata::NodeId| grid.position(n).y >= low && grid.position(n).distance_xz(landing) <= reach;
    on(at) && walk_joined(grid, top, at, on)
}

/// Log-only vertical tolerance for judging whether feet landed on a downward route jump's floor
/// ([`on_landing`], [`on_landing_floor`]): wider than [`UP_M`] so sloped or stepped down-landings
/// are not mislabelled `not down`, without touching [`UP_M`] or [`is_up`].
const DOWN_LAND_Y_M: f32 = 0.60;

/// [fix-lip] Whether a world's `feet` stand on the floor a route jump down to `landing` lands on, judged on the walk grid: the floor
/// under the feet (within the capsule's radius) is joined to the landing's floor by Walk links, every floor on the way within [`DOWN_LAND_Y_M`]
/// of the landing's height and no farther from it than a sprint goes in `since_s` (as [`on_top`]). [`on_landing`] asked for the feet
/// within [`UP_NEAR_M`] of the landing point, and a world comes every 2 s: a body that landed and walked on before the next world was
/// "not down" (the spot suite's S408 at 887697d4a: on the landing at 8.10-8.15 s, the world at 9.0 s 1.8 m on at the same level).
/// Read only by the jump's log line; decides nothing.
pub(crate) fn on_landing_floor(grid: &mapdata::WalkGrid, feet: Vec3, landing: Vec3, since_s: f32) -> bool {
    let level = |y: f32| (y - landing.y).abs() <= DOWN_LAND_Y_M;
    let reach = UP_NEAR_M.max(super::super::stamina::SPRINT_MPS * since_s);
    if !level(feet.y) || feet.distance_xz(landing) > reach {
        return false;
    }
    let near = grid.body().radius;
    let (Some(floor), Some(at)) = (
        grid.locate_within(landing, near, super::super::kin::FIX_ABOVE_M),
        grid.locate_within(feet, near, super::super::kin::FIX_ABOVE_M),
    ) else {
        return false;
    };
    let on = |n: mapdata::NodeId| level(grid.position(n).y) && grid.position(n).distance_xz(landing) <= reach;
    on(floor) && on(at) && walk_joined(grid, floor, at, on)
}

/// Whether the floor `to` is reached from `from` by Walk links over floors `on` holds for.
fn walk_joined(grid: &mapdata::WalkGrid, from: mapdata::NodeId, to: mapdata::NodeId, on: impl Fn(mapdata::NodeId) -> bool) -> bool {
    let mut seen = std::collections::HashSet::from([from]);
    let mut queue = VecDeque::from([from]);
    while let Some(n) = queue.pop_front() {
        if n == to {
            return true;
        }
        for (m, kind) in grid.links(n) {
            if kind == mapdata::LinkKind::Walk && on(m) && seen.insert(m) {
                queue.push_back(m);
            }
        }
    }
    false
}

/// Whether feet stand on a jump's landing: within [`UP_NEAR_M`] of it across and within [`DOWN_LAND_Y_M`] of its floor's height either
/// way. Unlike [`is_up`] it has an upper bound, so feet still on the take-off of a jump down (a gap link to a lower floor) are
/// not on its landing (A293: 38 of 45 downward route jumps the log called `up` never left the top). Read only by the jump's log
/// line ([`super::nav_log`]); decides nothing.
pub(crate) fn on_landing(feet: Vec3, landing: Vec3) -> bool {
    feet.distance_xz(landing) <= UP_NEAR_M && (feet.y - landing.y).abs() <= DOWN_LAND_Y_M
}

/// What a watched landing started from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LandingFrom {
    /// The press of a route jump.
    Jump,
    /// The take-off of a planned drop ([`Route::left_drop_edge`]).
    Drop,
}

/// The landing being watched ([`Motor::landing_brake`]): when it started, whether it is counted yet, and from what.
#[derive(Clone, Copy, Debug)]
pub(super) struct LandingWatch {
    pub(super) at: u32,
    pub(super) counted: bool,
    pub(super) from: LandingFrom,
}
