//! The links a [`Route`] takes and what the planner recorded of them: its jumps and ledges, its drops and walk-offs, its side lanes.

use mapdata::{NodeId, Vec3};

use super::Route;
use super::presses::{DropLine, Leap, WalkOffRelease};

/// The most a body's progress along its route moves between two ticks and still is a walk over a drop's edge
/// ([`Route::left_drop_edge`]), metres: 0.2 m a tick at a sprint, with room for a jump in the progress.
const DROP_EDGE_STEP_M: f32 = 1.0;

/// What the planner knows of the drops of a route within a stretch, as to a sprint ([`Route::drop_record`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DropRecord {
    /// No drop in the stretch.
    None,
    /// Every drop in it is harmless at a sprint.
    Safe,
    /// One is not.
    Unsafe,
    /// One has no record (the route was not made by the planner, or was made from another).
    Unknown,
    /// None is a Drop link: the planner's route goes down by walk links only (a ramp, stairs), however far down its
    /// corners are.
    Walk,
}

/// The shallowest Drop link, metres: the client's step height (`Body::client().step`, 0.8), from which a grid link is
/// a drop and not a step.
pub(crate) const DROP_LINK_MIN_M: f32 = 0.8;

/// The speed a body leaves a drop's edge at when it sprints, m/s: a sprint is 5.0-5.1 m/s in the client (PROVEN: the
/// J0 and item 10 rows, 5.08 m/s in the air with the key held).
pub(crate) const SPRINT_FLIGHT_MPS: f32 = 5.1;

impl Route {
    /// Whether a corner reached by a jump lies between `s0` and `s1` metres
    /// along the route.
    fn jumps_between(&self, s0: f32, s1: f32) -> bool {
        self.points
            .iter()
            .zip(&self.along)
            .any(|(point, &a)| point.jump.is_some() && a >= s0 && a <= s1)
    }

    /// The next waypoint after `s` that is reached by a jump: its index and
    /// the distance to the waypoint before it (where the jump starts).
    pub(crate) fn next_jump(&self, s: f32) -> Option<(usize, f32)> {
        let first = self.along.partition_point(|&a| a <= s).max(1);
        (first..self.points.len())
            .find(|&k| self.points[k].jump.is_some())
            .map(|k| (k, self.along[k - 1] - s))
    }

    /// How far before the take-off the walking jump into waypoint `k` is pressed, when its ledge's top is short
    /// ([`WalkGrid::press_lead`]): the planner knew the grid; None is the motor's own lead.
    pub(crate) fn ledge_lead(&self, k: usize) -> Option<f32> {
        let landing = self.points[k].at;
        self.ledge_leads.iter().find(|(at, ..)| *at == landing).map(|&(_, lead, _)| lead)
    }

    /// [A347a] The latest press of the walking jump into waypoint `k`, metres before the take-off ([`WalkGrid::press_least`]):
    /// a press nearer the take-off carries the body off its short top. None where the planner set none.
    pub(crate) fn ledge_least(&self, k: usize) -> Option<f32> {
        let landing = self.points[k].at;
        self.ledge_leads.iter().find(|(at, ..)| *at == landing).map(|&(.., least)| least).filter(|&least| least > 0.0)
    }

    /// [walk lane] The Walk links this route walks on a side line ([`WalkGrid::walk_lane`]): (foot, top, lane).
    pub(crate) fn lane_walks(&self) -> &[(NodeId, NodeId, mapdata::grid::controlled::WalkLane)] {
        &self.lane_walks
    }

    /// [walk lane] The lane walk of the leg the body was last found on ([`Self::progress`]): the line's start and end, and the
    /// lane; None on any other leg.
    pub(crate) fn lane_walk_on(&self) -> Option<(Vec3, Vec3, mapdata::grid::controlled::WalkLane)> {
        let lane_leg = |k: usize| {
            let (a, b) = (self.points.get(k)?, self.points.get(k + 1)?);
            let &(.., lane) = self.lane_walks.iter().find(|&&(foot, top, _)| foot == a.node && top == b.node && foot != top)?;
            Some((a.at, b.at, lane))
        };
        // The side step onto the line (from the foot's centre to the line's start, one floor) is the lane walk's too.
        let on_step = self.points.get(self.segment).zip(self.points.get(self.segment + 1)).is_some_and(|(a, b)| a.node == b.node);
        lane_leg(self.segment).or_else(|| if on_step { lane_leg(self.segment + 1) } else { None })
    }

    /// [walk lane] Where a body at `feet` on a lane walk steers ([`Self::lane_walk_on`]): on the line, past the feet's place on
    /// it by the walk check's own aim past its target (`controlled::AIM_PAST_M`), at the line's end's height. None off a lane walk.
    pub(crate) fn lane_aim(&self, feet: Vec3) -> Option<Vec3> {
        let (from, to, _) = self.lane_walk_on()?;
        let (dx, dz) = (to.x - from.x, to.z - from.z);
        let length = dx.hypot(dz);
        if length < 1e-4 {
            return None;
        }
        let (ux, uz) = (dx / length, dz / length);
        let along = ((feet.x - from.x) * ux + (feet.z - from.z) * uz).clamp(0.0, length) + mapdata::grid::controlled::AIM_PAST_M;
        Some(Vec3::new(from.x + ux * along, to.y, from.z + uz * along))
    }

    /// How deep the top is past the face of the jump link into waypoint `k`, metres ([`top_depth`]); None where the
    /// planner did not measure it (a jump made some other way).
    pub(crate) fn ledge_top(&self, k: usize) -> Option<f32> {
        let landing = self.points[k].at;
        self.ledge_tops.iter().find(|(at, _)| *at == landing).map(|&(_, depth)| depth)
    }

    /// Whether waypoint `k` is reached by a sprint jump (the planner's label, [`Leap::SprintLedge`]).
    pub(crate) fn sprint_ledge(&self, k: usize) -> bool {
        self.points[k].jump == Some(Leap::SprintLedge)
    }

    /// [sprint link] The landing of the route's next jump from `s` (metres along it) when it takes off within `within` metres and
    /// only a sprint gets up it: a sprint ledge, a sprint gap with no walking press (the motor refuses either while the sprint is
    /// blocked, `Motor::jump_ahead`), or any other jump up more than the client's standing jump ([`mapdata::grid::STANDING_JUMP_M`]:
    /// the motor's walk-in sprints at it, `Motor::pass`, and a walk-in at the walk's cap does not get up).
    pub(crate) fn sprint_link_within(&self, s: f32, within: f32) -> Option<Vec3> {
        let (k, before) = self.next_jump(s)?;
        let sprint = match self.points[k].jump {
            Some(Leap::SprintLedge) => true,
            Some(Leap::SprintGap(press)) => press.walk.is_none(),
            Some(_) => self.points[k].at.y - self.points[k - 1].at.y > mapdata::grid::STANDING_JUMP_M,
            None => false,
        };
        (before <= within && sprint).then_some(self.points[k].at)
    }

    /// The landings of the drops the route makes from `s` to `within` metres on (a
    /// planned fall: the body walks off the edge there).
    pub(crate) fn drop_landings(&self, s: f32, within: f32) -> Vec<Vec3> {
        let first = self.along.partition_point(|&a| a <= s).max(1);
        (first..self.points.len())
            .take_while(|&k| self.along[k - 1] <= s + within)
            .filter(|&k| self.drop_into(k).is_some())
            .map(|k| self.points[k].at)
            .collect()
    }

    /// [drop give-ups] Whether a drop the route walks off at release ([`Self::walk_off_at`]'s links: its Drop links and its walked-off
    /// gap drops) has its take-off within `within` metres of `s` (on, or [fix-lip] behind: [`Self::walk_off_near`]), or is the leg the
    /// body at `s` is on.
    pub(crate) fn walk_off_within(&self, s: f32, within: f32) -> bool {
        self.walk_off_near(s, within).is_some()
    }

    /// [fix-lip] Whether the route's walk-off near `s` ([`Self::walk_off_near`]) has its take-off behind `s`: the body is past it.
    pub(crate) fn walk_off_behind(&self, s: f32, within: f32) -> bool {
        self.walk_off_near(s, within).is_some_and(|k| self.along[k - 1] <= s)
    }

    /// [drop give-ups, fix-lip] The waypoint of the route's walk-off ([`Self::walk_off_at`]'s links) whose take-off is within `within`
    /// of `s` along the route, ahead or behind, or whose leg `s` is on: the first such. Behind too: a body just over the edge of its own
    /// drop is measured past the drop's leg as soon as its flat place passes the landing's (a landing under the take-off), and the
    /// drop it is in is still the route's.
    fn walk_off_near(&self, s: f32, within: f32) -> Option<usize> {
        (1..self.points.len())
            .filter(|&k| self.along[k - 1] <= s + within && (self.along[k - 1] >= s - within || s <= self.along[k]))
            .find(|&k| self.walk_offs.iter().any(|w| w.landing == self.points[k].at))
    }

    /// [drop give-ups] Whether the stop forecast `path` (the feet tick by tick from the body at `s`, `body::stop_path`) goes the route's
    /// way to one of its walk-offs within `within` ([`Self::walk_off_within`]): every point of it still up (under a lip's height
    /// below its first, as `body::stays_up` counts a fall) lies within `line_m` (flat) of the route's line from `s` through that drop's
    /// leg (or from the drop's leg through `s`'s, for a body past its take-off). A forecast that leaves the line before it falls (keys toward a side rim) is not the route's drop.
    pub(crate) fn walk_off_path_on_line(&self, s: f32, within: f32, path: &[Vec3], line_m: f32) -> bool {
        let Some(top) = path.first().map(|p| p.y) else {
            return false;
        };
        let first = self.along.partition_point(|&a| a <= s).max(1);
        let Some(landing) = self.walk_off_near(s, within) else {
            return false;
        };
        // The legs from the body's to the drop's, whichever comes first (a body just past the take-off is on a leg after it).
        let (from, to) = ((first - 1).min(landing - 1), landing.max(first).min(self.points.len() - 1));
        let near_line = |p: Vec3| {
            (from..to).any(|k| {
                let (a, b) = (self.points[k].at, self.points[k + 1].at);
                let (dx, dz) = (b.x - a.x, b.z - a.z);
                let length2 = dx * dx + dz * dz;
                let t = if length2 < 1e-6 { 0.0 } else { (((p.x - a.x) * dx + (p.z - a.z) * dz) / length2).clamp(0.0, 1.0) };
                (p.x - a.x - dx * t).hypot(p.z - a.z - dz * t) <= line_m
            })
        };
        path.iter().take_while(|p| top - p.y < mapdata::grid::LIP_DROP_M).all(|&p| near_line(p))
    }

    /// Whether the route drops onto a floor within `within` metres of `feet` (anywhere along it): a drop the planner
    /// recorded ([`DropTruth::Links`]), whatever its height, so a drop link under a lip's height counts, and the
    /// body that lands on a lower floor beside its landing (a shelf at a ledge's foot) is the route's.
    #[cfg(test)]
    pub(crate) fn drops_near(&self, feet: Vec3, within: f32) -> bool {
        (1..self.points.len()).any(|k| self.points[k].at.distance_xz(feet) <= within && self.drop_into(k).is_some())
    }

    /// What the planner knows of the drop that waypoint `k` is reached by (`k` at least 1), as to a sprint:
    /// a Drop link of the planner's path (`sprint_drops`); a route made some other way keeps the height rule.
    pub(super) fn drop_into(&self, k: usize) -> Option<DropRecord> {
        if self.points[k].jump.is_some() {
            return None;
        }
        let landing = self.points[k].at;
        let known = self.sprint_drops.iter().find(|(at, _)| *at == landing).map(|&(_, safe)| safe);
        let by_height = || self.points[k - 1].at.y - landing.y >= mapdata::grid::LIP_DROP_M;
        match known {
            Some(safe) => Some(if safe { DropRecord::Safe } else { DropRecord::Unsafe }),
            None if self.planned => None,
            None => by_height().then_some(DropRecord::Unknown),
        }
    }

    /// What the planner knows of the drops from `s` to `within` metres on
    /// ([`Self::drop_landings`]), as to a sprint.
    pub(crate) fn drop_record(&self, s: f32, within: f32) -> DropRecord {
        let mut record = DropRecord::None;
        let first = self.along.partition_point(|&a| a <= s).max(1);
        for this in (first..self.points.len())
            .take_while(|&k| self.along[k - 1] <= s + within)
            .filter_map(|k| self.drop_into(k))
        {
            let rank = |r: DropRecord| match r {
                DropRecord::None => 0,
                DropRecord::Walk => 1,
                DropRecord::Safe => 2,
                DropRecord::Unknown => 3,
                DropRecord::Unsafe => 4,
            };
            if rank(this) > rank(record) {
                record = this;
            }
        }
        record
    }

    /// [A1b] The drop link walked off at release whose leg the body at `s` metres along the route is on (the leg into its
    /// landing), and how far the body's `feet` are along the link's own way past its take-off, m: measured from the link's
    /// take-off along its line ([`DropLine`]: the grid way it was flown along, else towards its landing), not from the leg's
    /// start, which a pulled route may have merged into an earlier corner.
    pub(crate) fn walk_off_at(&self, s: f32, feet: Vec3) -> Option<(WalkOffRelease, f32)> {
        let k = self.along.partition_point(|&a| a <= s).max(1);
        let landing = self.points.get(k)?.at;
        let release = *self.walk_offs.iter().find(|w| w.landing == landing)?;
        let [wx, wz] = release.line.way(release.take_off, release.landing).unwrap_or([0.0, 0.0]);
        Some((release, (feet.x - release.take_off.x) * wx + (feet.z - release.take_off.z) * wz))
    }

    /// [retarget] Where a body at `s` with its `feet` on the leg of a drop flown along a grid way ([`DropLine::Flown`]) steers,
    /// `ahead` metres on: on that way from the take-off, `ahead` past the body's own point along it, at the take-off's height.
    /// None off such a leg: the route's own points are the line (a drop flown towards its landing walks the route's leg).
    pub(crate) fn flown_drop_target(&self, s: f32, feet: Vec3, ahead: f32) -> Option<Vec3> {
        let (release, along) = self.walk_off_at(s, feet)?;
        let DropLine::Flown([wx, wz]) = release.line else {
            return None;
        };
        let t = along.max(0.0) + ahead;
        Some(Vec3::new(release.take_off.x + wx * t, release.take_off.y, release.take_off.z + wz * t))
    }

    /// How far along the route the take-off of the first drop from `s` to `within` metres on is
    /// (as [`Self::drop_landings`]); at most `s` where the body is on the drop's leg already.
    pub(crate) fn next_drop_edge_along(&self, s: f32, within: f32) -> Option<f32> {
        let first = self.along.partition_point(|&a| a <= s).max(1);
        (first..self.points.len())
            .take_while(|&k| self.along[k - 1] <= s + within)
            .find(|&k| self.drop_into(k).is_some())
            .map(|k| self.along[k - 1])
    }

    /// [fix-lip] How many walk-offs ([`Self::walk_off_at`]) and risers ([`Self::riser_ahead`]) the route carries, for the log.
    pub(crate) fn record_counts(&self) -> (usize, usize) {
        (self.walk_offs.len(), self.risers.len())
    }

    /// Whether a drop the route makes from `s` to `within` metres on (as
    /// [`Self::drop_landings`]) is one a sprint carries over the harmless fall: its landing is not among those the
    /// planner found safe at a sprint ([`SPRINT_FLIGHT_MPS`]).
    pub(super) fn sprint_unsafe_drop(&self, s: f32, within: f32) -> bool {
        self.drop_record(s, within) != DropRecord::Safe
    }

    /// The first drop the route makes from `s` to `within` metres on (as
    /// [`Self::drop_landings`]): how far along its landing is, and the landing.
    pub(crate) fn next_drop(&self, s: f32, within: f32) -> Option<(f32, Vec3)> {
        let first = self.along.partition_point(|&a| a <= s).max(1);
        (first..self.points.len())
            .take_while(|&k| self.along[k - 1] <= s + within)
            .find(|&k| self.drop_into(k).is_some())
            .map(|k| (self.along[k], self.points[k].at))
    }

    /// Whether the body went over the edge of a drop (the take-off of a leg that is a
    /// planned fall) between the progress `before` and `s` of two ticks. A step of more than [`DROP_EDGE_STEP_M`]
    /// is a new route, not a walk.
    pub(crate) fn left_drop_edge(&self, before: f32, s: f32) -> bool {
        if !(s > before && s - before <= DROP_EDGE_STEP_M) {
            return false;
        }
        let edge = self.along.partition_point(|&a| a <= before);
        (edge..self.points.len().saturating_sub(1))
            .take_while(|&k| self.along[k] <= s)
            .any(|k| self.drop_into(k + 1).is_some())
    }

    /// Whether the route from `s` to `within` metres on makes a planned link: a jump, or a leg that goes down by `drop_m`
    /// or more (a Drop link: the body leaves the ground there, and no walk in a line goes with it).
    pub(crate) fn link_ahead(&self, s: f32, within: f32, drop_m: f32) -> bool {
        let first = self.along.partition_point(|&a| a <= s).max(1);
        (first..self.points.len())
            .take_while(|&k| self.along[k - 1] <= s + within)
            .any(|k| self.points[k].jump.is_some() || self.points[k - 1].at.y - self.points[k].at.y >= drop_m)
    }
}
