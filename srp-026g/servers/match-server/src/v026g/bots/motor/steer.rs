//! Where a walk of the route steers: the point ahead on it, cut short for a drop or a step up, moved over for a lane
//! ([`Motor::steer_target`]).

use mapdata::Vec3;

use super::super::path::{DROP_LINK_MIN_M, Route, RouteHeight};
use super::{Motor, Pose};
use super::jump_ahead::Ahead;
#[cfg(test)]
use super::counters::{counts, drop_aim, step_aim};

/// The look ahead is not shortened below this, metres.
pub(super) const MIN_AHEAD_M: f32 = 0.5;

/// With [`Feel::unclear_aim`], how far back of the progress along the route the walk looks for a point it walks to in a
/// line, metres (the doorway behind the leg it has been taken to be on).
const BACK_AIM_M: f32 = 3.0;

/// What the walk steers at ([`Motor::aim_point`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Aim {
    /// A point the body walks to in a line.
    Clear(Vec3),
    /// The nearest the look-ahead came, not one (the rule is off).
    Unclear(Vec3),
    /// No point of the route is one.
    None,
}

/// The lane a walk is in this tick (A175, `spacing.lane`): how far to the left the steering point moves (negative: the right), whether the body itself stands where a shift is safe
/// (or why not), and the test of a shifted point against the route's own (the same floor, off a lip and a fall; or why not).
pub struct LaneAim<'a> {
    pub offset_m: f32,
    pub body: Result<(), super::super::apart::Unsafe>,
    pub safe: &'a dyn Fn(Vec3, Vec3) -> Result<(), super::super::apart::Unsafe>,
}

/// A lane is kept off a gate, a jump or a drop within this far past the look-ahead, m, and off the route's last stretch of this length, m: the route's own line is the one that lines
/// up for a jump, a gate or an arrival.
const LANE_ROUTE_M: f32 = 4.0;
const LANE_END_M: f32 = 6.0;
/// The steering point is this far from the feet at least for a side to be known, m.
const LANE_MIN_AIM_M: f32 = 0.5;

/// The aim past a drop's landing when the look-ahead is cut to it, metres (the target is just past the landing's point).
const DROP_AIM_PAST_M: f32 = 0.05;
/// [step aim] An up-step on the route: its floor rises this much or more over [`STEP_WINDOW`] scans, m (a slope rises that
/// much over 0.25 m only past 31 degrees).
pub(in crate::v026g::bots) const STEP_RISE_M: f32 = 0.15;
/// [step aim] The route's floor is read every this many metres ahead for an up-step ([`Motor::step_cap`]): half a cell.
const STEP_SCAN_M: f32 = 0.125;
/// [step aim] The scans an up-step's rise is read over (0.25 m).
const STEP_WINDOW: usize = 2;
/// [step aim] A scan within this of the step's highest reads as its top, m.
const STEP_TOP_SLACK_M: f32 = 0.02;
/// [step aim] The aim past an up-step's top when the look-ahead is cut to it, m: on the route's line just over the top.
pub(super) const STEP_AIM_PAST_M: f32 = 0.15;
/// [step aim] The body is up the step once its feet are within this of the step's top in height, m.
const STEP_UP_M: f32 = 0.1;

impl Motor {
    /// [F5] How this tick's walk steered (its heading, the point and the route there, `walking`), if a walk decided this tick:
    /// the key trace's (`key_sources::Steer`). Decides nothing.
    pub fn steer(&self) -> Option<super::super::key_sources::Steer> {
        self.steering.steer.filter(|&(at, _)| at == self.decision.clock).map(|(_, steer)| steer)
    }

    /// The last walk tick's steer target and source, for the held watch line (decides nothing).
    pub fn last_steer(&self) -> Option<(Vec3, &'static str)> {
        self.steering.steer.map(|(_, steer)| (steer.target, steer.source))
    }

    /// The look-ahead cut to the landing of a drop within it that the body (`feet`) is still
    /// above: the target is the landing, and the walk goes off the edge. A run of ticks it applies to is counted
    /// (`drop_aim`), and a long one (the body stays above the drop) is the harm.
    fn drop_cap(&mut self, route: &Route, s: f32, feet: Vec3, ahead: f32) -> f32 {
        let cap = route
            .next_drop(s, ahead)
            .filter(|&(_, landing)| feet.y - landing.y >= DROP_LINK_MIN_M)
            .map(|(along, _)| (along - s).max(0.0) + DROP_AIM_PAST_M);
        match cap {
            Some(cap) if cap < ahead => {
                self.drops.drop_aim_run += 1;
                #[cfg(test)]
                drop_aim::tick(self.drops.drop_aim_run);
                cap
            }
            _ => {
                self.drops.drop_aim_run = 0;
                ahead
            }
        }
    }

    /// [step aim] The look-ahead cut to just past the top of an up-step on the route within it ([`STEP_RISE_M`] or more
    /// between two of its floor's points [`STEP_SCAN_M`] apart) while the body (`feet`) is still below that top: the walk
    /// steers up the step on the route's own line, not across the step's side to the route's points past it. level_05 day
    /// 4: the step (-55.875, 8.278, 13.164) -> (-55.625, 8.495, 13.164), the route turning south-east past its top; the
    /// look-ahead aimed at (-55.1, 8.64, 12.6), across the step's corner, and the body pushed into the step's side at 0 m/s
    /// (v93: 16 stuck episodes in B, 8 in A); the exe walks the body up from those feet toward the top (port = exe).
    pub(super) fn step_cap(route: &Route, s: f32, feet: Vec3, ahead: f32) -> f32 {
        let steps = (ahead / STEP_SCAN_M).ceil() as usize;
        let mut heights = Vec::with_capacity(steps + 1);
        heights.push(route.at(s, RouteHeight::Floor).y);
        for k in 1..=steps {
            let here = route.at(s + k as f32 * STEP_SCAN_M, RouteHeight::Floor).y;
            heights.push(here);
            // The rise over the last STEP_WINDOW scans: a step, not a slope.
            let low = heights[k.saturating_sub(STEP_WINDOW)..k].iter().copied().fold(f32::INFINITY, f32::min);
            if here - low >= STEP_RISE_M && here - feet.y > STEP_UP_M {
                // The step's top: the first scan of the window that reaches it.
                let top = (k.saturating_sub(STEP_WINDOW)..=k).find(|&j| heights[j] >= here - STEP_TOP_SLACK_M).unwrap_or(k);
                #[cfg(test)]
                step_aim::tick();
                return ahead.min(top as f32 * STEP_SCAN_M + STEP_AIM_PAST_M);
            }
        }
        ahead
    }

    /// The point of the route the walk steers at: `ahead` metres on from `s`, nearer by 0.6 while the body does not walk
    /// to it in a line (`clear`), down to [`MIN_AHEAD_M`]. Where even that is not clear the body is on the wrong side of
    /// something (a wall between it and the route's next legs): with [`Feel::unclear_aim`] off it steers at the unclear
    /// point all the same (into the wall); on, at the farthest route point it does walk to in a line, within
    /// [`BACK_AIM_M`] back of `s`, and with none the route is lost to it ([`Aim::None`]: off the route, planned again from
    /// where it stands). `feet`: the body's, for the route's risers within reach.
    pub(super) fn aim_point(&self, route: &Route, s: f32, feet: Vec3, ahead: f32, clear: &impl Fn(Vec3) -> bool) -> Aim {
        // [walk lane] On a Walk link the client's walk tick makes only from a side line of the walk check (and the side step
        // onto it): that line, aimed past the feet's place on it as the check's walk aims ([`Route::lane_aim`]). The look-ahead
        // would cut it (batt-m3's floor 421325: the centre line stays under the riser).
        if let Some(aim) = route.lane_aim(feet) {
            return Aim::Clear(aim);
        }
        let (target, found) = self.look_ahead(route, s, ahead, clear, self.heights());
        if found {
            return Aim::Clear(target);
        }
        #[cfg(test)]
        counts::unclear();
        // The unclear point is no wall when the route itself leaves the ground within reach (a jump, a drop): a walk in a line
        // to the far side of a ledge does not exist (a 1.3-2 m drop: `clear` is right), and the route goes over it. The body
        // steers on as with the rule off (the drop's own aim and the lip guard act at the edge); stepping back along the
        // route would be away from the edge it is to take.
        let reach = ahead.max(self.feel.look_ahead_m) + MIN_AHEAD_M;
        if route.link_ahead(s, reach, mapdata::Body::client().step)
            || (route.is_stranded() && feet.y - target.y >= mapdata::Body::client().step)
        {
            #[cfg(test)]
            counts::unclear_link();
            return Aim::Unclear(target);
        }
        // [fix-move S004] Nor where the route climbs a riser within reach ([`Route::riser_ahead`]: a Walk link up a face the
        // walking body is held by, sprinted into or jumped, `drive::riser_gait`): every point up it is over the face for a walk
        // in a line, so the look-ahead is cut to the body and the steps back reach the route under its own feet. Steering there
        // turned the body about at the face every tick it got there (the Vector Laboratory spawn exit, 1.1 m up), so the riser
        // gait's sprint, which needs the forward key into the face, never held. The body steers on up the riser's way.
        if route.riser_ahead(feet, reach).is_some() {
            #[cfg(test)]
            counts::unclear_riser();
            return Aim::Unclear(target);
        }
        let mut back = MIN_AHEAD_M;
        while back > -BACK_AIM_M {
            back -= 0.5;
            let point = route.at((s + back).max(0.0), RouteHeight::Floor);
            if clear(point) {
                #[cfg(test)]
                counts::unclear_back();
                return Aim::Clear(point);
            }
        }
        #[cfg(test)]
        counts::unclear_off();
        Aim::None
    }

    /// How high the route's points are taken for the walk's tests of the ground (always the floor's height).
    pub(in crate::v026g::bots) fn heights(&self) -> RouteHeight {
        RouteHeight::Floor
    }

    /// The point of the route `ahead` metres on from `s`, nearer by 0.6 while the body does not walk to it in a
    /// line, down to [`MIN_AHEAD_M`]; whether the one it came to is one.
    pub(super) fn look_ahead(&self, route: &Route, s: f32, mut ahead: f32, clear: &impl Fn(Vec3) -> bool, height: RouteHeight) -> (Vec3, bool) {
        let mut target = route.at(s + ahead, height);
        let mut ok = clear(target);
        while ahead > MIN_AHEAD_M && !ok {
            #[cfg(test)]
            {
                counts::cut();
                if height == RouteHeight::Chord && clear(route.at(s + ahead, RouteHeight::Floor)) {
                    counts::cut_false();
                }
            }
            ahead *= 0.6;
            target = route.at(s + ahead, height);
            ok = clear(target);
        }
        (target, ok)
    }

    /// The steering point `target` moved over to the lane, when the route is plain ahead of the body and the shifted point is one the body walks to in a line and a floor the route
    /// chose (`lane.safe`); else `target` itself, with the reason in [`Self::lane_use`].
    #[allow(clippy::too_many_arguments, reason = "one caller, whose steering point and its place on the route it moves")]
    fn laned(&mut self, route: &Route, s: f32, ahead: f32, feet: Vec3, target: Vec3, lane: LaneAim<'_>, clear: &impl Fn(Vec3) -> bool) -> Vec3 {
        use super::super::apart::LaneUse;
        let reach = ahead.max(self.feel.look_ahead_m) + LANE_ROUTE_M;
        if route.length() - s < LANE_END_M
            || route.gate_within(s, reach).is_some()
            || route.link_ahead(s, reach, mapdata::Body::client().step)
        {
            self.steering.lane_use = LaneUse::RouteBusy;
            return target;
        }
        let (dx, dz) = (target.x - feet.x, target.z - feet.z);
        let len = dx.hypot(dz);
        if len < LANE_MIN_AIM_M {
            self.steering.lane_use = LaneUse::RouteBusy;
            return target;
        }
        // The left of the way is a quarter turn: (-dz, dx).
        let shifted = Vec3::new(target.x - dz / len * lane.offset_m, target.y, target.z + dx / len * lane.offset_m);
        if let Err(why) = lane.body.and_then(|()| (lane.safe)(shifted, target)) {
            self.steering.lane_use = LaneUse::UnsafeFloor(why);
            return target;
        }
        if !clear(shifted) {
            self.steering.lane_use = LaneUse::NoRoom;
            return target;
        }
        self.steering.lane_use = LaneUse::Applied;
        shifted
    }

    /// Choose this tick's steering target and diagnostic source, sharing look-ahead caps (`drop_cap`, `step_cap`,
    /// `gate_within`), `flown_drop_target`, `precise_line`, and optional lane offset between course and aimed walks.
    pub(super) fn steer_target(
        &mut self,
        route: &Route,
        pose: &Pose,
        s: f32,
        jump: Option<Ahead>,
        lane: Option<LaneAim<'_>>,
        clear: &impl Fn(Vec3) -> bool,
    ) -> Option<(Vec3, &'static str)> {
        if let Some(jump) = jump {
            return Some((jump.aim, "jump"));
        }
        let mut ahead = self.feel.look_ahead_m + self.feel.look_ahead_per_speed * pose.speed;
        let mut cap_source = "aim_clear";
        ahead = ahead.min(self.steering.ahead_cap.unwrap_or(f32::INFINITY));
        let after_drop = self.drop_cap(route, s, pose.feet, ahead);
        if after_drop < ahead {
            cap_source = "aim_clear_drop_cap";
        }
        ahead = after_drop;
        // [step aim] Up a step on the route's line, not across its side (`Motor::step_cap`).
        let after_step = Self::step_cap(route, s, pose.feet, ahead);
        if after_step < ahead {
            cap_source = "aim_clear_step_cap";
        }
        ahead = after_step;
        // A door gate on the way is steered at, not past (`Route::door_centred`).
        if let Some(gate) = route.gate_within(s, ahead) {
            ahead = (gate - s).max(MIN_AHEAD_M);
            cap_source = "aim_clear_gate";
        }
        // [retarget] On the leg of a drop flown along a grid way: along that way, as the builder walked it.
        if let Some(target) = route.flown_drop_target(s, pose.feet, ahead) {
            return Some((target, "flown_drop"));
        }
        match (self.aim_point(route, s, pose.feet, ahead, clear), self.steering.precise.line()) {
            // [S5] Along a thin top: on its line.
            (Aim::Clear(_) | Aim::Unclear(_), Some((line, forward))) => Some((line.target(pose.feet, forward, ahead), "precise_line")),
            (Aim::Clear(target), None) => match lane {
                Some(lane) if !self.steering.precise.holds_line() => {
                    let moved = self.laned(route, s, ahead, pose.feet, target, lane, clear);
                    let src = if moved != target { "aim_clear_laned" } else { cap_source };
                    Some((moved, src))
                }
                _ => Some((target, cap_source)),
            },
            (Aim::Unclear(target), None) => Some((target, "aim_unclear")),
            // No point of the route is one the body walks to in a line: it is off it.
            (Aim::None, _) => None,
        }
    }
}
