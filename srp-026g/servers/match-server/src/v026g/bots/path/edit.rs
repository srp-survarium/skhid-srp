//! A [`Route`] made from its corners, or from another route: a jump put on its end, a stretch replaced, a stand put before it, and
//! the planner's records put on it.

use mapdata::{NodeId, Vec3};

use super::{Route, Waypoint};
use super::follow::OFF_WALK_BELOW_M;
use super::presses::Leap;
use super::unverified_legs::{UnverifiedLeg, unverified};
#[cfg(test)]
use super::presses::{RiserUp, WalkOffRelease};

impl Route {
    /// A route by its corners, each leg as high as the line between its
    /// ends.
    pub(crate) fn new(points: Vec<Waypoint>) -> Self {
        let mut route = Self::with_floors(points, Vec::new());
        route.floors = route
            .points
            .iter()
            .zip(&route.along)
            .map(|(point, &along)| (along, point.at.y))
            .collect();
        route
    }

    /// The floors' heights of this route with the distance to each of its points now `new_at` (one for each point): the
    /// distances along a leg are scaled to the leg's new length.
    pub(super) fn rescaled_floors(&self, new_at: &[f32]) -> Vec<(f32, f32)> {
        let n = self.points.len();
        self.floors
            .iter()
            .map(|&(d, y)| {
                let k = self.along.partition_point(|&a| a < d);
                if k == 0 {
                    return (d, y);
                }
                if k >= n {
                    return (new_at[n - 1] + (d - self.along[n - 1]), y);
                }
                let old_len = self.along[k] - self.along[k - 1];
                let new_len = new_at[k] - new_at[k - 1];
                let scale = if old_len > 1e-6 { new_len / old_len } else { 1.0 };
                (new_at[k - 1] + (d - self.along[k - 1]) * scale, y)
            })
            .collect()
    }

    /// This route with a jump from its end onto `to` (on floor `node`): a
    /// way out of a pocket, which no link of the grid makes
    /// (`escape.rs`). The floors along it are kept; the jump's leg is as
    /// high as the line between its ends. A rise over `max_jump` (the grid body's standing jump) is a sprint jump,
    /// labelled as the planner labels a jump link ([`Leap::SprintLedge`]).
    pub(crate) fn then_jump(self, to: Vec3, node: NodeId, max_jump: f32) -> Self {
        let Self {
            mut points,
            mut floors,
            along,
            planned,
            sprint_drops,
            ledge_leads,
            ledge_tops,
            gates,
            risers,
            crouch_climbs,
            walk_offs,
            lane_walks,
            unverified,
            leg_paths,
            stranded,
            ..
        } = self;
        // A planned walk has its start at least (an escape's walk to an
        // exit's floor it stands on is that floor alone).
        debug_assert!(!points.is_empty(), "a jump after an empty route");
        let Some(&last) = points.last() else {
            return Self::new(Vec::new());
        };
        let along = along.last().copied().unwrap_or(0.0);
        points.push(Waypoint {
            at: to,
            node,
            jump: Some(if to.y - last.at.y > max_jump { Leap::SprintLedge } else { Leap::Ledge }),
            low: false,
        });
        floors.push((along + last.at.distance_xz(to), to.y));
        let mut route = Self::with_floors(points, floors);
        // [pull unknown] The jump goes after the last point: the unverified legs keep their waypoints.
        unverified::carried_jump_stand(unverified.len());
        route.unverified = unverified;
        route.leg_paths = leg_paths;
        route.walk_offs = walk_offs;
        route.lane_walks = lane_walks;
        route.sprint_drops = sprint_drops;
        route.ledge_leads = ledge_leads;
        route.ledge_tops = ledge_tops;
        route.gates = gates;
        route.risers = risers;
        route.crouch_climbs = crouch_climbs;
        route.planned = planned;
        route.stranded = stranded;
        route
    }

    /// This route with its stretch from `s0` to `s1` metres along it
    /// replaced by `mid`, a route from the point at `s0` to the point at
    /// `s1` (a local detour round a lane, `threat.rs`). The corners before
    /// `s0` and after `s1` and the floors' heights along them are kept.
    pub(super) fn spliced(&self, s0: f32, s1: f32, mid: &Route) -> Self {
        const EPS: f32 = 0.05;
        let (s0, s1) = (s0.max(0.0), s1.max(s0));
        let before = self.along.partition_point(|&a| a < s0 - EPS);
        let after = self.along.partition_point(|&a| a <= s1 + EPS);
        let mut points: Vec<Waypoint> = self.points[..before].to_vec();
        let first_mid = points.len();
        points.extend(mid.points.iter().copied());
        let first_after = points.len();
        points.extend(self.points[after..].iter().copied());
        let mut route = Self::with_floors(points, Vec::new());
        let mut floors: Vec<(f32, f32)> = self
            .floors
            .iter()
            .copied()
            .filter(|&(a, _)| a < s0 - EPS)
            .collect();
        if let Some(&start) = route.along.get(first_mid) {
            floors.extend(mid.floors.iter().map(|&(a, y)| (start + a, y)));
        }
        if let (Some(&now), Some(&was)) = (route.along.get(first_after), self.along.get(after)) {
            floors.extend(
                self.floors
                    .iter()
                    .filter(|&&(a, _)| a >= self.along[after])
                    .map(|&(a, y)| (a - was + now, y)),
            );
        }
        route.floors = floors;
        route.sprint_drops = self.sprint_drops.iter().chain(&mid.sprint_drops).copied().collect();
        route.ledge_leads = self.ledge_leads.iter().chain(&mid.ledge_leads).copied().collect();
        route.ledge_tops = self.ledge_tops.iter().chain(&mid.ledge_tops).copied().collect();
        route.gates = self.gates.iter().chain(&mid.gates).copied().collect();
        route.risers = self.risers.iter().chain(&mid.risers).copied().collect();
        route.crouch_climbs = self.crouch_climbs.iter().chain(&mid.crouch_climbs).copied().collect();
        route.walk_offs = self.walk_offs.iter().chain(&mid.walk_offs).copied().collect();
        route.lane_walks = self.lane_walks.iter().chain(&mid.lane_walks).copied().collect();
        route.planned = self.planned && mid.planned;
        route.leg_paths = self.leg_paths.iter().chain(&mid.leg_paths).copied().collect();
        route.unverified = self.spliced_legs(before, after, first_mid, first_after, mid);
        route.stranded = if before > 0 { self.stranded } else { mid.stranded };
        route
    }

    /// [pull unknown] The unverified legs of [`Self::spliced`]'s route: its points before `before` kept, `mid`'s from `first_mid`,
    /// its points from `after` on from `first_after`. A leg of this route with both ends kept keeps them; one of `mid` is moved
    /// to its place, its floors after this route's in the new `leg_paths`. A leg of which the splice keeps one end (the leg
    /// into `before`, the leg out of `after - 1`) is still walked in part, from its kept end to `mid`'s end there: it is kept,
    /// tested by its own floors (a straight line that walks walks in part), and laid again from them only when `mid` ends on its
    /// floor there; else it keeps no floors (none to lay again from: the old handling, a plan from the body). The legs within
    /// the replaced stretch go with it.
    fn spliced_legs(&self, before: usize, after: usize, first_mid: usize, first_after: usize, mid: &Route) -> Vec<UnverifiedLeg> {
        let offset = self.leg_paths.len() as u32;
        let (mid_first, mid_last) = (mid.points.first().map(|p| p.node), mid.points.last().map(|p| p.node));
        let mut legs = Vec::with_capacity(self.unverified.len() + mid.unverified.len());
        for &leg in &self.unverified {
            if leg.to < before {
                legs.push(leg);
            } else if leg.to == before && before > 0 && first_mid < first_after {
                // Its start kept, its end now `mid`'s first point.
                let floors = if mid_first == Some(self.points[leg.to].node) { leg.floors } else { (0, 0) };
                legs.push(UnverifiedLeg { to: first_mid, floors, ..leg });
            }
        }
        legs.extend(mid.unverified.iter().map(|m| UnverifiedLeg { to: m.to + first_mid, floors: (m.floors.0 + offset, m.floors.1), ..*m }));
        for &leg in &self.unverified {
            if leg.to > after {
                legs.push(UnverifiedLeg { to: leg.to - after + first_after, ..leg });
            } else if leg.to == after && after > 0 && after < self.points.len() && first_mid < first_after {
                // Its end kept, its start now `mid`'s last point.
                let floors = if mid_last == Some(self.points[after - 1].node) { leg.floors } else { (0, 0) };
                if leg.to == before {
                    // The splice is within this one leg (no point of it replaced): both its pieces are walked, each tested.
                    unverified::kept();
                }
                legs.push(UnverifiedLeg { to: first_after, floors, ..leg });
            }
        }
        let own = legs.len() - mid.unverified.len();
        unverified::carried_splice(legs.len());
        unverified::cut_splice(self.unverified.len().saturating_sub(own));
        legs
    }

    /// A route by its corners and the floors' heights along it
    /// ([`Route::floors`]).
    pub(super) fn with_floors(points: Vec<Waypoint>, floors: Vec<(f32, f32)>) -> Self {
        let mut along = Vec::with_capacity(points.len());
        let mut total = 0.0;
        for (k, point) in points.iter().enumerate() {
            if k > 0 {
                total += points[k - 1].at.distance_xz(point.at);
            }
            along.push(total);
        }
        Self {
            points,
            along,
            floors,
            segment: 0,
            below_walk_m: OFF_WALK_BELOW_M,
            sprint_drops: Vec::new(),
            ledge_leads: Vec::new(),
            ledge_tops: Vec::new(),
            lane_walks: Vec::new(),
            gates: Vec::new(),
            risers: Vec::new(),
            crouch_climbs: Vec::new(),
            planned: false,
            walk_offs: Vec::new(),
            unverified: Vec::new(),
            leg_paths: Vec::new(),
            stranded: false,
        }
    }

    /// The route of a body that stands where the grid has no floor (on the top of an object): its own place
    /// first, then the route from the floor it lands on. The first leg is a drop at its start, so the body
    /// walking off the edge is on the route (a body may be [`FALL_BACK_M`] along it above the floor).
    pub(crate) fn from_stand(self, feet: Vec3) -> Self {
        let Some(first) = self.points.first().copied() else {
            return self;
        };
        let lead = feet.distance_xz(first.at);
        let mut points = vec![Waypoint { at: feet, ..first }];
        points.extend(self.points);
        let mut floors = vec![(0.0, feet.y)];
        floors.push((1e-3, first.at.y));
        floors.extend(self.floors.into_iter().map(|(along, y)| (along + lead + 1e-3, y)));
        let mut route = Self::with_floors(points, floors);
        route.sprint_drops = self.sprint_drops;
        route.ledge_leads = self.ledge_leads;
        route.ledge_tops = self.ledge_tops;
        route.lane_walks = self.lane_walks;
        route.gates = self.gates;
        route.risers = self.risers;
        route.crouch_climbs = self.crouch_climbs;
        route.walk_offs = self.walk_offs;
        route.planned = self.planned;
        // [pull unknown] The body's own place goes first: the unverified legs end one waypoint later.
        route.unverified = self.unverified.into_iter().map(|leg| UnverifiedLeg { to: leg.to + 1, ..leg }).collect();
        route.leg_paths = self.leg_paths;
        route.stranded = true;
        unverified::carried_jump_stand(route.unverified.len());
        route
    }

    /// This route with its corner at `at` a door gate (tests of the walk).
    #[cfg(test)]
    pub(crate) fn with_gate(mut self, at: Vec3) -> Self {
        self.gates.push(at);
        self
    }

    /// This route with a riser up (tests of the walk).
    #[cfg(test)]
    pub(crate) fn with_riser(mut self, riser: RiserUp) -> Self {
        self.risers.push(riser);
        self
    }

    /// This route's rule for a body under a walked leg ([`OFF_WALK_BELOW_M`]).
    pub(crate) fn set_below_walk(&mut self, metres: f32) {
        self.below_walk_m = metres;
    }

    /// A route by its corners over the floors' heights `floors` (distance along it, height), as the planner makes
    /// them: the tests' hump.
    #[cfg(test)]
    pub(crate) fn over_floors(points: Vec<Waypoint>, floors: Vec<(f32, f32)>) -> Self {
        Self::with_floors(points, floors)
    }

    /// This route with this top under the jump link landing at `landing` (the tests').
    #[cfg(test)]
    pub(crate) fn with_ledge_top(mut self, landing: Vec3, depth: f32) -> Self {
        self.ledge_tops.push((landing, depth));
        self
    }

    /// This route with these walk-offs at release (the tests').
    #[cfg(test)]
    pub(crate) fn with_walk_offs(mut self, walk_offs: Vec<WalkOffRelease>) -> Self {
        self.walk_offs = walk_offs;
        self
    }

    /// This route as one the planner made, with no drop recorded (the tests').
    #[cfg(test)]
    pub(crate) fn planned_by_walks(mut self) -> Self {
        self.planned = true;
        self
    }

    /// This route with these landings found safe at a sprint (the tests').
    #[cfg(test)]
    fn with_ledge_lead(mut self, landing: Vec3, lead: f32) -> Self {
        self.ledge_leads.push((landing, lead, 0.0));
        self
    }

    /// [A347a] This route with a short top's press window at this landing (the tests').
    #[cfg(test)]
    fn with_ledge_window(mut self, landing: Vec3, lead: f32, least: f32) -> Self {
        self.ledge_leads.push((landing, lead, least));
        self
    }

    #[cfg(test)]
    pub(crate) fn with_sprint_safe(mut self, landings: Vec<Vec3>) -> Self {
        self.sprint_drops = landings.into_iter().map(|at| (at, true)).collect();
        self
    }
}
