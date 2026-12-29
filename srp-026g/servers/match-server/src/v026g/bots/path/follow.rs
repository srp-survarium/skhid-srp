//! A [`Route`] followed: where the body is along it, the point to steer at, the height of its floors, its turns and its end.

use mapdata::Vec3;

use super::{Route, RouteHeight, Waypoint};
use super::presses::RiserUp;
#[cfg(test)]
use super::counts::{below_walk, past_drop};

/// A body whose feet are this far above or below the floor a leg passes
/// over where it is along it is not on that leg, however near it is on the
/// ground plane ([`Route::progress`]), metres. GUESS: over a step (0.6 m) and a jump's
/// rise (1.05 m), under a storey (about 2.5 m); in 0x4da3b51d a carrier
/// fell 2.9 m off a walkway its route went on along, 0.7 m off its spot
/// on the ground plane, and pushed into the wall under it for 273 s
/// (`docs/notes/player_bots_stuck.md` §8).
pub(crate) const OFF_ROUTE_HEIGHT_M: f32 = 1.5;

/// A body this far under the floor a walked leg passes over where it is
/// along it is not on that leg, metres: a walk goes up and down no more than
/// a step (0.6 m, [`mapdata::grid`]'s `STEP_UP_M`), so a body further under
/// the leg's floor than a step and its slack has fallen off it, into a hole
/// beside it (Mamayev Kurgan's pit at (96.6, 26.9, 136.2): 1.1 m under the
/// route, kept on it by [`OFF_ROUTE_HEIGHT_M`], pushed 4-5 s at a waypoint
/// 1.1 m up it had no link to). A leg that is a jump keeps
/// [`OFF_ROUTE_HEIGHT_M`]: its floor rises by the jump's height along it.
pub(crate) const OFF_WALK_BELOW_M: f32 = 0.9;
/// [slid step] A floor more than this over a body's feet is one the body does not stand at, however near across, metres
/// ([`Route::segment_under`]), and a step that rises more is a face, not a slope's (`drive::climb_over`): the bound for a flat leg
/// ([`super::CUT_FLAT_M`]). Level 1's step rises 0.6 m; one of the 0.25 m lattice on a slope rises as much as this only aslant, from 40 degrees on.
pub(crate) const UNDER_LEG_M: f32 = 0.3;
/// A door gate ([`Route::gate_within`]) is reached when the body is within this many metres of it along the route.
const GATE_REACHED_M: f32 = 0.25;

/// A body above its route's floor by more than [`OFF_ROUTE_HEIGHT_M`] is
/// still on it if the route was that high within this far back along it
/// (it is falling down the route's own drop), metres. GUESS: a body that
/// walks off a 3 m ledge at a run (3.3 m/s) falls for 0.8 s and comes down
/// about 2.6 m on; the bench's falls off the route went up 0.73 +- 0.16 a
/// match when a planned drop was called off the route in the air.
const FALL_BACK_M: f32 = 3.0;

/// A body under its route's floor is taken to have fallen off it there
/// ([`Route::fell_from`]) within this far of it across, metres. GUESS: a
/// body that walks off a 3 m ledge comes down about 2.6 m on
/// ([`FALL_BACK_M`]); farther, it came some other way.
const FELL_FROM_M: f32 = 3.0;

impl Route {
    /// Whether this route begins with a synthetic drop leg from a stranded stand ([`Route::starting_at_stand`]).
    pub(crate) fn is_stranded(&self) -> bool {
        self.stranded
    }

    /// The distance along the route to the first door gate ([`Route::door_centred`]) that the body at `s` metres along it
    /// has not reached and that is within `ahead` metres of it, if there is one: the walk steers at the gate, not past it,
    /// so the body goes through the middle of the doorway.
    pub(crate) fn gate_within(&self, s: f32, ahead: f32) -> Option<f32> {
        self.points
            .iter()
            .zip(&self.along)
            .filter(|(point, a)| **a > s + GATE_REACHED_M && **a <= s + ahead && self.gates.contains(&point.at))
            .map(|(_, &a)| a)
            .next()
    }

    /// [C2 riser] The nearest riser top of the route ([`Route::risers`]) within `within` m (flat) of `feet` that is still
    /// over them by half a metre (not yet climbed).
    pub(crate) fn riser_ahead(&self, feet: Vec3, within: f32) -> Option<RiserUp> {
        self.risers
            .iter()
            .filter(|r| r.top.y - feet.y > 0.5 && r.top.distance_xz(feet) <= within)
            .min_by(|a, b| a.top.distance_xz(feet).total_cmp(&b.top.distance_xz(feet)))
            .copied()
    }

    /// [S7] The nearest crouched climb of the route ([`Route::crouch_climbs`]) whose take-off is within `within` m (flat) of
    /// `feet` and whose top is still over them by more than [`mapdata::grid::controlled::CUT_RISE_M`], as (take-off, top).
    pub(crate) fn crouch_climb_ahead(&self, feet: Vec3, within: f32) -> Option<(Vec3, Vec3)> {
        self.crouch_climbs
            .iter()
            .filter(|(from, top)| top.y - feet.y > mapdata::grid::controlled::CUT_RISE_M && from.distance_xz(feet) <= within)
            .min_by(|a, b| a.0.distance_xz(feet).total_cmp(&b.0.distance_xz(feet)))
            .copied()
    }

    /// The door gates of this route ([`Route::door_centred`]): the corners put at the middle of a doorway.
    #[cfg(test)]
    pub(crate) fn gates(&self) -> &[Vec3] {
        &self.gates
    }

    /// Where the floors behind the body at `s` on `segment` that count for it start: [`FALL_BACK_M`] back,
    /// not past the landing of the last drop at or before the segment's start (a waypoint a lip's
    /// height or more under the one before it, reached by no jump). On a stranded route ([`Self::starting_at_stand`]),
    /// the synthetic `k = 1` drop from `feet` to the landing floor is skipped so the body can walk along
    /// segment 1 up to [`FALL_BACK_M`] to step off the prop edge, while real drops (`k >= 2`) stay bounded.
    pub(super) fn fall_back_from(&self, segment: usize, s: f32) -> f32 {
        let back = s - FALL_BACK_M;
        let first = if self.stranded { 2 } else { 1 };
        (first..=segment)
            .rev()
            .find(|&k| self.points[k].jump.is_none() && self.points[k - 1].at.y - self.points[k].at.y >= mapdata::grid::LIP_DROP_M)
            .map_or(back, |k| back.max(self.along[k]))
    }

    /// The highest floor from `s0` to `s1` metres along the route.
    fn highest_floor(&self, s0: f32, s1: f32) -> f32 {
        let k0 = self.floors.partition_point(|&(along, _)| along <= s0);
        let k1 = self.floors.partition_point(|&(along, _)| along < s1);
        self.floors[k0.min(k1)..k1]
            .iter()
            .map(|&(_, y)| y)
            .fold(self.floor_at(s0).max(self.floor_at(s1)), f32::max)
    }

    /// The point `s` metres along the route at the given height.
    pub(crate) fn at(&self, s: f32, height: RouteHeight) -> Vec3 {
        match height {
            RouteHeight::Chord => self.point_at(s),
            RouteHeight::Floor => self.floor_point(s),
        }
    }

    /// The point `s` metres along the route on its floor.
    pub(crate) fn floor_point(&self, s: f32) -> Vec3 {
        let at = self.point_at(s);
        Vec3::new(at.x, self.floor_at(s), at.z)
    }

    /// Where a body at `feet` fell off the route from, if it did: the
    /// route's floor over it on the segment the body was last on or the
    /// next, more than [`OFF_ROUTE_HEIGHT_M`] over the feet and within
    /// [`FELL_FROM_M`] of them across (the nearest such).
    pub(crate) fn fell_from(&self, feet: Vec3) -> Option<Vec3> {
        let last = self.points.len().checked_sub(2)?;
        (self.segment..=(self.segment + 1).min(last))
            .filter_map(|segment| {
                let (a, b) = (self.points[segment].at, self.points[segment + 1].at);
                let (dx, dz) = (b.x - a.x, b.z - a.z);
                let length2 = dx * dx + dz * dz;
                let t = if length2 < 1e-6 {
                    0.0
                } else {
                    (((feet.x - a.x) * dx + (feet.z - a.z) * dz) / length2).clamp(0.0, 1.0)
                };
                let at = self.floor_point(self.along[segment] + t * length2.sqrt());
                (at.y - feet.y > self.below_m(segment) && at.distance_xz(feet) <= FELL_FROM_M)
                    .then_some(at)
            })
            .min_by(|p, q| p.distance_xz(feet).total_cmp(&q.distance_xz(feet)))
    }

    /// The floor's height `s` metres along the route (on the line between
    /// the heights kept).
    fn floor_at(&self, s: f32) -> f32 {
        let k = self.floors.partition_point(|&(along, _)| along <= s);
        match (self.floors.get(k.wrapping_sub(1)), self.floors.get(k)) {
            (Some(&(a, ya)), Some(&(b, yb))) if b - a > 1e-6 => ya + (yb - ya) * (s - a) / (b - a),
            (Some(&(_, y)), _) | (None, Some(&(_, y))) => y,
            (None, None) => 0.0,
        }
    }

    /// How far under the floor of leg `segment` a body is still on it:
    /// [`Self::below_walk_m`] on a walked leg, [`OFF_ROUTE_HEIGHT_M`] on a jump.
    fn below_m(&self, segment: usize) -> f32 {
        if self.points[segment + 1].jump.is_some() {
            OFF_ROUTE_HEIGHT_M
        } else {
            self.below_walk_m
        }
    }

    pub fn points(&self) -> &[Waypoint] {
        &self.points
    }

    /// [route shut] The jump or drop leg whose flight the point `s` metres along lies in (past its take-off, short of its
    /// landing): its landing's index `k` (`points()[k - 1]` the take-off). A jump leg is one its landing is reached by a
    /// [`Leap`]; a drop leg one [`Self::drop_into`] knows by the links. None on a walked leg.
    pub(crate) fn flight_leg(&self, s: f32) -> Option<usize> {
        let k = self.along.partition_point(|&a| a <= s);
        if k == 0 || k >= self.points.len() || s <= self.along[k - 1] {
            return None;
        }
        (self.points[k].jump.is_some() || self.drop_into(k).is_some()).then_some(k)
    }

    pub fn length(&self) -> f32 {
        self.along.last().copied().unwrap_or(0.0)
    }

    pub(crate) fn end(&self) -> Vec3 {
        self.points.last().map_or(Vec3::ZERO, |point| point.at)
    }

    /// How far along the route the body at `feet` is, and how far it is
    /// off the route (both on the ground plane). The body is looked for on
    /// the segment it was last on and the next few, never behind: a route
    /// that passes the same place twice is followed in order. A segment
    /// whose floor where the body is along it is more than
    /// [`OFF_ROUTE_HEIGHT_M`] above the feet is not where the body is (a
    /// walkway over the floor it fell to), nor one that far under the feet
    /// and under every floor of the route [`FALL_BACK_M`] back (a body
    /// falling down the route's own drop is on it); with none left it is
    /// off the route (infinitely far).
    pub(crate) fn progress(&mut self, feet: Vec3) -> (f32, f32) {
        let (s, off, segment) = self.progress_at(feet, true);
        self.segment = segment;
        (s, off)
    }

    /// [`Self::progress`] without advancing the route's segment cursor: avoids cloning the route for
    /// read-only progress checks.
    pub(crate) fn progress_readonly(&self, feet: Vec3) -> (f32, f32) {
        let (s, off, _) = self.progress_at(feet, true);
        (s, off)
    }

    /// [sprint link] [`Self::progress_readonly`] that the bench's `past_drop` and `below_walk` rows do not count: a look ahead
    /// by the drive before the motor's own read, which those rows count (`drive::sprint_link_pace`).
    pub(crate) fn progress_peek(&self, feet: Vec3) -> (f32, f32) {
        let (s, off, _) = self.progress_at(feet, false);
        (s, off)
    }

    fn progress_at(&self, feet: Vec3, _counted: bool) -> (f32, f32, usize) {
        if self.points.len() < 2 {
            return (0.0, self.end().distance_xz(feet), self.segment);
        }
        let last = self.points.len() - 2;
        let mut best = (f32::INFINITY, self.segment, 0.0);
        #[cfg(test)]
        let mut only_new_rule = false;
        for segment in self.segment..=(self.segment + 3).min(last) {
            let (a, b) = (self.points[segment].at, self.points[segment + 1].at);
            let (dx, dz) = (b.x - a.x, b.z - a.z);
            let length2 = dx * dx + dz * dz;
            let t = if length2 < 1e-6 {
                0.0
            } else {
                (((feet.x - a.x) * dx + (feet.z - a.z) * dz) / length2).clamp(0.0, 1.0)
            };
            let s = self.along[segment] + t * length2.sqrt();
            let above = |from: f32| feet.y > self.highest_floor(from, s) + OFF_ROUTE_HEIGHT_M;
            #[cfg(test)]
            if _counted
                && feet.y >= self.floor_at(s) - self.below_m(segment)
                && !above(s - FALL_BACK_M)
                && above(self.fall_back_from(segment, s))
            {
                past_drop::count();
            }
            if feet.y < self.floor_at(s) - self.below_m(segment) || above(self.fall_back_from(segment, s)) {
                #[cfg(test)]
                if feet.y >= self.floor_at(s) - OFF_ROUTE_HEIGHT_M
                    && feet.y <= self.highest_floor(s - FALL_BACK_M, s) + OFF_ROUTE_HEIGHT_M
                {
                    only_new_rule = true;
                }
                continue;
            }
            let (px, pz) = (a.x + dx * t, a.z + dz * t);
            let off = ((feet.x - px).powi(2) + (feet.z - pz).powi(2)).sqrt();
            if off < best.0 - 1e-3 {
                best = (off, segment, t * length2.sqrt());
            }
        }
        #[cfg(test)]
        if _counted && best.0.is_infinite() && only_new_rule {
            below_walk::count();
        }
        (self.along[best.1] + best.2, best.0, best.1)
    }

    /// How far along the route the body was last found: the start of its segment ([`Self::progress`]), metres.
    pub(crate) fn walked(&self) -> f32 {
        self.along.get(self.segment).copied().unwrap_or(0.0)
    }

    /// The point `s` metres along the route (the end past it).
    pub(crate) fn point_at(&self, s: f32) -> Vec3 {
        if s <= 0.0 || self.points.len() < 2 {
            return self.points.first().map_or(Vec3::ZERO, |point| point.at);
        }
        let k = self.along.partition_point(|&a| a <= s);
        if k >= self.points.len() {
            return self.end();
        }
        let (a, b) = (self.points[k - 1].at, self.points[k].at);
        let span = self.along[k] - self.along[k - 1];
        let t = if span < 1e-6 {
            1.0
        } else {
            (s - self.along[k - 1]) / span
        };
        a + (b - a) * t
    }

    /// Whether the route's next point is a lip's height ([`mapdata::grid::LIP_DROP_M`]) or more under `feet`: the body
    /// has a drop down ahead of it (the route's own, or one the route was planned past from a reckoning already down).
    pub(crate) fn heads_down_from(&self, feet: Vec3) -> bool {
        self.points.get(self.segment + 1).is_some_and(|next| feet.y - next.at.y >= mapdata::grid::LIP_DROP_M)
    }

    /// From `s` on: the distance to the next corner that turns by more than
    /// `angle` radians (or to the end), and that corner's waypoint index.
    pub(crate) fn straight_ahead(&self, s: f32, angle: f32) -> (f32, Option<usize>) {
        let first = self.along.partition_point(|&a| a <= s);
        for k in first..self.points.len().saturating_sub(1) {
            if self.points[k + 1].jump.is_some() || self.turn_at(k) > angle {
                return (self.along[k] - s, Some(k));
            }
        }
        ((self.length() - s).max(0.0), None)
    }

    /// From `s` on: the distance to the next corner whose turn through `merge_m` ([`Route::turn_through`]) is more than
    /// `angle` radians, or that leads to a jump (or to the end), and that corner's waypoint index (`Feel::sprint_turns`).
    #[cfg(test)]
    pub(crate) fn sharp_ahead(&self, s: f32, angle: f32, merge_m: f32) -> (f32, Option<usize>) {
        let first = self.along.partition_point(|&a| a <= s);
        for k in first..self.points.len().saturating_sub(1) {
            if self.points[k + 1].jump.is_some() || self.turn_through(k, merge_m) > angle {
                return (self.along[k] - s, Some(k));
            }
        }
        ((self.length() - s).max(0.0), None)
    }

    /// How far the way turns at waypoint `k`, radians: the most any leg starting within `merge_m` metres after it turns
    /// from the leg into it, so corners that close together (a doorway's centre and the corner after it) are one turn.
    /// [`Route::turn_at`] for the corner alone.
    #[cfg(test)]
    pub(crate) fn turn_through(&self, k: usize, merge_m: f32) -> f32 {
        if k == 0 || k + 1 >= self.points.len() {
            return 0.0;
        }
        let (a, b) = (self.points[k - 1].at, self.points[k].at);
        let (ux, uz) = (b.x - a.x, b.z - a.z);
        let nu = (ux * ux + uz * uz).sqrt();
        if nu < 1e-4 {
            return self.turn_at(k);
        }
        let mut most = 0.0f32;
        for j in k..self.points.len() - 1 {
            if j > k && self.along[j] - self.along[k] > merge_m {
                break;
            }
            let (c, d) = (self.points[j].at, self.points[j + 1].at);
            let (vx, vz) = (d.x - c.x, d.z - c.z);
            let nv = (vx * vx + vz * vz).sqrt();
            if nv >= 1e-4 {
                most = most.max(((ux * vx + uz * vz) / (nu * nv)).clamp(-1.0, 1.0).acos());
            }
        }
        most
    }

    /// The body is looked for from segment `segment` again (never later than
    /// it was): a world showed it still under the jump that segment leads
    /// up, which the reckoning had it up ([`Route::progress`] never goes
    /// back by itself).
    pub(crate) fn back_to(&mut self, segment: usize) {
        self.segment = self.segment.min(segment);
    }

    /// The segment the body was last found on ([`Route::progress`]).
    pub(crate) fn segment(&self) -> usize {
        self.segment
    }

    /// [slid step] The segment that holds a body caught at `feet`: the one it was last found on, or, where that one goes from a floor to itself
    /// (a side step onto a lane's line, a corner moved off a wall) and starts more than [`UNDER_LEG_M`] over the feet, the one before it.
    /// [`Self::progress`] looks across alone and never back: a body at the foot of a climb, less than half a metre short of its top, is on the
    /// leg past the top. Level 1's step (-9.1, 21.4, -56.7) to (-8.8, 22.0, -56.4): 50 of 74 give-ups before it were on the leg from the top's
    /// floor to itself, and blamed no step.
    ///
    /// Not back over a leg to another floor, though it starts as high: it may be the very step the body slides off. In level 6's hollow the feet
    /// were that far under the false step's own start at the give-up that shut it first in 7 of 41 starts.
    pub(crate) fn segment_under(&self, feet: Vec3) -> usize {
        let past = |k: usize| match (self.points.get(k), self.points.get(k + 1)) {
            (Some(from), Some(to)) => from.node == to.node && from.at.y - feet.y > UNDER_LEG_M,
            _ => false,
        };
        (0..=self.segment).rev().find(|&k| !past(k)).unwrap_or(self.segment)
    }

    /// [gave-up fall] Whether `end` is on the route's way ahead: within `line_m` across the route
    /// within `ahead_m` forward of `feet` starting at leg `from` (clamping the final leg at `ahead_m`),
    /// and no more than `drop` under that leg's height there (a floor the route walks to, not one under it).
    pub(crate) fn ends_on_way(&self, from: usize, feet: Vec3, end: Vec3, ahead_m: f32, line_m: f32, drop: f32) -> bool {
        let last = self.points.len().saturating_sub(1);
        let mut walked = 0.0f32;
        for k in from..last {
            let (mut a, b) = (self.points[k].at, self.points[k + 1].at);
            if k == from {
                let (dx0, dz0) = (b.x - a.x, b.z - a.z);
                let l2 = dx0 * dx0 + dz0 * dz0;
                if l2 >= 1e-6 {
                    let t0 = (((feet.x - a.x) * dx0 + (feet.z - a.z) * dz0) / l2).clamp(0.0, 1.0);
                    a = Vec3::new(a.x + dx0 * t0, a.y + (b.y - a.y) * t0, a.z + dz0 * t0);
                }
            }
            let (dx, dz) = (b.x - a.x, b.z - a.z);
            let len = dx.hypot(dz);
            let rem = ahead_m - walked;
            if k > from && rem <= 0.0 {
                break;
            }
            let max_t = if len < 1e-3 { 1.0 } else { (rem / len).clamp(0.0, 1.0) };
            let length2 = dx * dx + dz * dz;
            let t = if length2 < 1e-6 {
                0.0
            } else {
                (((end.x - a.x) * dx + (end.z - a.z) * dz) / length2).clamp(0.0, max_t)
            };
            let across = (end.x - a.x - dx * t).hypot(end.z - a.z - dz * t);
            if across <= line_m && end.y >= a.y + (b.y - a.y) * t - drop {
                return true;
            }
            walked += len;
        }
        false
    }

    /// Whether the route from `s` to `within` metres on goes over a floor
    /// a standing body does not fit under ([`Waypoint::low`]), short of the route's next riser ([`Route::risers`]).
    /// [face] A riser is climbed standing: sprinted into, else a walking jump at it (`drive/riser.rs` `riser_gait`; a sprint and a
    /// jump from a crouch are what the crouch key refuses). A low leg past its top is crouched from the top on, not before the
    /// climb. The crouch [`super::motor::LOW_AHEAD_M`] before a low leg reached back over the climb: on level_07 (map 97) the face at
    /// z = -17.4 has a sprint climb of +1.08 m (the grid's `Takeoff::Climb` gap links) and floors of 1.39 m headroom past its
    /// top, so the bot walked into the face crouched with forward held (keys 0x101), the client's capsule crouched, and it never
    /// sprinted nor pressed: 55 stuck lines, 15 bots in 14 local matches (recording 1bbc905a, player 15, 662-684 s); the
    /// spot suite's three starts at that face on 1afba01c2 stuck there 3, 2 and 5 times.
    pub(crate) fn low_ahead(&self, s: f32, within: f32) -> bool {
        let first = self.along.partition_point(|&a| a <= s).max(1);
        (first..self.points.len())
            .take_while(|&k| self.along[k - 1] <= s + within)
            .take_while(|&k| !self.risers.iter().any(|riser| riser.top == self.points[k].at))
            .any(|k| self.points[k].low)
    }

    /// How much the route turns at waypoint `k`, radians (0 at the ends).
    pub(crate) fn turn_at(&self, k: usize) -> f32 {
        if k == 0 || k + 1 >= self.points.len() {
            return 0.0;
        }
        let (a, b, c) = (
            self.points[k - 1].at,
            self.points[k].at,
            self.points[k + 1].at,
        );
        let (ux, uz, vx, vz) = (b.x - a.x, b.z - a.z, c.x - b.x, c.z - b.z);
        let (nu, nv) = ((ux * ux + uz * uz).sqrt(), (vx * vx + vz * vz).sqrt());
        if nu < 1e-4 || nv < 1e-4 {
            return 0.0;
        }
        ((ux * vx + uz * vz) / (nu * nv)).clamp(-1.0, 1.0).acos()
    }
}
