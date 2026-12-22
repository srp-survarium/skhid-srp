//! Out of a zone: the nearest way out or the exit field's, and the step out of one to a better floor near by.

use std::sync::Arc;

use mapdata::NodeId;
use mapdata::Vec3;

use super::super::path::Route;
use super::super::path;
use super::super::route_filter::RouteFilter;
use super::{Access, EXIT_CLEAR_M, Tactics};

/// A way out of a zone is looked for over at most this many floors.
const ESCAPE_FLOORS: usize = 20_000;
/// Maximum A* floor expansions for planning a route out of a zone (`escape_way`, `out_of_ring`).
pub(super) const ESCAPE_PLAN_ITERS: usize = 16_000;
/// A step out of a grenade's blast ([`Tactics::step_out`]) looks over at most
/// this many floors: its reach is a few seconds' walk, about 14 m, a disc of
/// some 10,000 floors at the grid's 0.25 m.
const STEP_OUT_FLOORS: usize = 12_000;
/// With no floor outside the blast in reach, the one as far as it gets is
/// taken only if it is this much farther than where the body stands, metres.
const STEP_OUT_GAIN_M: f32 = 0.5;
/// How many floors outside a blast [`Tactics::step_out_routes`] plans a route to, at most.
pub(super) const STEP_OUT_CANDIDATES: usize = 6;
/// A step out of a grenade's blast as it is asked for ([`Tactics::step_out`]).
#[derive(Clone, Copy)]
pub(crate) struct StepOut<'a> {
    /// The floor the body stands on.
    pub(crate) from: NodeId,
    /// Where the grenade comes to rest, and how far from it its blast reaches, metres.
    pub(crate) rest: Vec3,
    pub(crate) radius: f32,
    /// How far the body may walk, metres.
    pub(crate) reach_m: f32,
    pub(crate) access: Access,
    pub(crate) filter: &'a RouteFilter,
}

/// What [`Tactics::step_out_scan`] found.
pub(super) struct StepOutScan {
    /// The floors outside the radius, in the order found.
    pub(super) outside: Vec<NodeId>,
    /// The floor in reach farthest from the blast, and how far.
    farthest: Option<(NodeId, f32)>,
    /// How far the start is from the blast.
    start_far: f32,
}

/// Which floor [`Tactics::step_out_routes`] gave.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StepOutPick {
    /// The nearest floor outside the radius by link distance, its route within reach.
    Nearest,
    /// A later one: the nearer floors' routes were longer than the reach.
    Later,
    /// None outside within reach by its route: the farthest floor in reach.
    Farthest,
}

/// A way out ends at least this far from where it starts, metres: past the
/// motor's arrival distance, so the body really walks out.
const ESCAPE_MIN_M: f32 = 1.5;
/// The ways out a body chooses from lie within this of the nearest, metres
/// of the way to them. GUESS: round a zone a few metres across, both sides
/// (the Cologne anomaly bench's comparison took 6).
const ESCAPE_BAND_M: f32 = 6.0;
/// Ways out are taken this far apart round a zone, metres. GUESS: a body's
/// width or two.
const ESCAPE_SPACING_M: f32 = 1.0;
/// A metre of the way out inside the zone weighs as this many metres of
/// the way on to the goal. GUESS (the bench's comparison took 3).
const ESCAPE_IN_WEIGHT: f32 = 3.0;
/// A body walks out of a zone at least this fast, m/s: a walk aiming
/// forward (`kin`: 3.18, rev 76).
const ESCAPE_WALK_MPS: f32 = 3.18;
/// A zone's hit a second is read at most this, of a body's health, where
/// ways out are compared by it ([`Tactics::escape`]): a zone the map file
/// gives no hit for is infinite (`Hazard::hit_per_s`).
const ESCAPE_HIT_CAP: f32 = 1.0;
/// The floors [`Tactics::live_exit_of`] looks over for the way out of a live field: most of a big map's, for a field
/// wider than [`ESCAPE_FLOORS`] reaches (it runs only when the escape search found nothing).
const LIVE_EXIT_FLOORS: usize = 100_000;
/// A zone whose hit a second is at most this, of a body's health (`[0, 1]`,
/// as `BodyView::health` and the zones' hits), may be walked on through to a
/// way out further on while on. GUESS: under a tenth of a body's health in a
/// crossing of 2 s. It was 5.0, as if in health points: every zone of the
/// maps but one (Mamayev Kurgan's 120 a second) was mild, those of 0.8-1.2
/// a second too, a body's death in about a second.
const MILD_HIT_PS: f32 = 0.05;

/// Whether a zone that hits `hit_per_s` a second is mild ([`MILD_HIT_PS`]).
pub(super) fn mild(hit_per_s: f32) -> bool {
    hit_per_s <= MILD_HIT_PS
}

/// How a way out counts the floors a zone that kills hurts on (a hit a second of [`ESCAPE_HIT_CAP`] or more).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Deadly {
    /// As every other zone's: open where no way stays under the hit of the start's floor, and from the band of such a zone, where the
    /// body is not hurt, from the first.
    AsAny,
    /// [keep off] After all others: a way over them only where there is none beside them, or from one of them.
    Last,
}

/// The floors a way out may go over, the narrower first ([`Tactics::escape_way`]).
#[derive(Clone, Copy, Debug)]
enum Over {
    /// Those with no zone, those a body may walk on, those of the start's own zones, and those whose hit is not above the start's.
    NoWorse,
    /// All but those a zone that kills hurts on.
    NotDeadly,
    Any,
}

impl Tactics {
    /// The way out for a body on `from`, a floor it may not walk on now
    /// (inside a zone it was pushed or stepped into, or one about to come
    /// on): to a floor at least [`ESCAPE_MIN_M`] off that it may walk on
    /// and every floor next to it too (clear of the zone's edge). No route
    /// to any goal starts there, so without it the body would stand in the
    /// fire.
    ///
    /// The search never goes down into a zone stronger than the body's own
    /// (`Tactics::escape`): the floors open to it are those no zone
    /// marks, those of the start's own zones, those it may walk on, and
    /// those whose hit a second is not above the start's. From a mild zone
    /// the nearest way out may be over a strong one beside it (the 0.90
    /// stretch of the zone-damage bench); this goes round it, a few metres
    /// more. When that finds no way (nested zones, deep in a big zone) the
    /// ceiling is lifted and the nearest way over any floors is taken, as
    /// it was; so is the route to the way out when none stays under it.
    /// With [`Deadly::Last`] the nearest way beside the zones that kill
    /// comes before that: level_06's drop off the rock at (59.2, 17.2,
    /// 78.6), out of a zone of 0.14 a second, lands two thirds of a metre
    /// from one of 120, in its band, and the body ran on into that one.
    ///
    /// Which way out: the ways out within [`ESCAPE_BAND_M`] of the nearest,
    /// one a metre round the zone ([`ESCAPE_SPACING_M`]).
    /// - With no `goal`, the nearest.
    /// - With a goal, the one with the least way in the zone (×
    ///   [`ESCAPE_IN_WEIGHT`]) plus the line from it to the goal. A way out
    ///   other than the nearest only when the zone stays off till the body
    ///   is out at a walk ([`ESCAPE_WALK_MPS`]), or it is mild
    ///   ([`MILD_HIT_PS`]): forward through a zone that is off, back out of
    ///   one that is on. The Cologne anomaly bench (runs 2b and 8): the
    ///   nearest way out alone went back the way it came, then in again.
    /// - None within [`ESCAPE_FLOORS`] (deep in a big zone): the way out
    ///   the zone's exit field gives ([`Self::exit_of`]).
    ///
    /// `filter`: its hard part (the landings of jumps and drops the body gave up,
    /// [`super::super::stuck::Stuck::shut_landings`]): neither the search nor the
    /// route to the way out goes over what it shuts.
    #[cfg(test)]
    pub(super) fn escape(
        &self,
        from: NodeId,
        goal: Option<Vec3>,
        access: Access,
        filter: &RouteFilter,
    ) -> Option<Route> {
        self.escape_way(from, goal, access, filter, Deadly::AsAny).map(|(route, _)| route)
    }

    /// [`Self::escape`] and how its way out was found ([`EscapeEnd`]). [zone exit clear] A search that stops at
    /// [`ESCAPE_FLOORS`] with no way out (a zone wider than it reaches: Cologne's batteries zone marks 466,125 floors) takes
    /// the exit field's way ([`Self::exit_of`]) at once: the search with the ceiling lifted reaches no farther.
    pub(crate) fn escape_way(
        &self,
        from: NodeId,
        goal: Option<Vec3>,
        access: Access,
        filter: &RouteFilter,
        deadly: Deadly,
    ) -> Option<(Route, EscapeEnd)> {
        let Access { time, side, objective } = access;
        let grid = &self.world.grid;
        let shut = |n: NodeId| !filter.hard_open(grid, n);
        let ok = |n: NodeId| self.allowed(n, time, side, objective);
        let (start_hit, start_set) = (
            self.hazards.hit_per_s(from).min(ESCAPE_HIT_CAP),
            self.hazards.set_of(from),
        );
        let kills = |n: NodeId| self.hazards.hit_from(n, ESCAPE_HIT_CAP);
        // From a floor that kills there is only the nearest way.
        let spares = deadly == Deadly::Last && !kills(from);
        // Floors open to the search.
        let open_over = |over: Over| {
            move |n: NodeId| match over {
                Over::NoWorse => {
                    let no_worse = || self.hazards.set_of(n) == start_set || self.hazards.hit_per_s(n).min(ESCAPE_HIT_CAP) <= start_hit;
                    self.hazards.set_of(n).is_none() || (no_worse() && !(spares && kills(n))) || ok(n)
                }
                Over::NotDeadly => ok(n) || !kills(n),
                Over::Any => true,
            }
        };
        let start = grid.position(from);
        // [hazard.leave_islands] A dry island is no way out: the search goes on over it to the floors the spawns reach.
        let island = self.island_test();
        let skipped = std::cell::Cell::new(false);
        let search = |open: &dyn Fn(NodeId) -> bool| EscapeScratch::with(grid.len(), from, |seen, queue| {
            // [bot CPU] The floors seen by a stamp a floor and the queue's buffer, kept between calls ([`EscapeScratch`]): the same
            // floors in the same order as the fresh set and queue each call had (a bot borne in a zone asks every tick).
            let mut first: Option<f32> = None;
            // The ways out, each with the way to it.
            let mut outs: Vec<(NodeId, f32)> = Vec::new();
            let mut capped = false;
            while let Some((a, d)) = queue.pop_front() {
                if first.is_some_and(|first| d > first + ESCAPE_BAND_M) {
                    break;
                }
                let at = grid.position(a);
                let out = at.distance_xz(start) >= ESCAPE_MIN_M && ok(a) && grid.links(a).all(|(b, _)| ok(b));
                if out && island(a) {
                    skipped.set(true);
                } else if out {
                    first.get_or_insert(d);
                    if !outs
                        .iter()
                        .any(|&(out, _)| grid.position(out).distance_xz(at) < ESCAPE_SPACING_M)
                    {
                        outs.push((a, d));
                    }
                    continue;
                }
                if seen.len() > ESCAPE_FLOORS {
                    capped = true;
                    break;
                }
                for (b, _) in grid.links(a) {
                    if grid.plans(a, b) && filter.step_open(grid, a, b) && open(b) && seen.insert(b) {
                        queue.push_back((b, d + grid.position(b).distance_xz(at)));
                    }
                }
            }
            (outs, capped)
        });
        let wider: &[Over] = if spares { &[Over::NotDeadly, Over::Any] } else { &[Over::Any] };
        let mut over = Over::NoWorse;
        let (mut outs, mut capped) = search(&open_over(over));
        for &next in wider {
            if !outs.is_empty() || capped {
                break;
            }
            over = next;
            (outs, capped) = search(&open_over(over));
        }
        let nearest = outs.iter().copied().min_by(|a, b| a.1.total_cmp(&b.1));
        // Out of a spawn area (no zone there): the nearest way, as ever.
        let goal = goal.filter(|_| self.hazards.marked_at(from));
        let out = match (goal, nearest) {
            (Some(goal), Some(nearest)) => {
                let mild = mild(self.hazards.hit_per_s(from));
                let in_time = |d: f32| {
                    let walk_ms = (d / ESCAPE_WALK_MPS * 1000.0) as u32;
                    self.hazards.allowed_for(from, time, walk_ms)
                };
                let score = |&(out, d): &(NodeId, f32)| {
                    d * ESCAPE_IN_WEIGHT + grid.position(out).distance_xz(goal)
                };
                outs.iter()
                    .filter(|&&(out, d)| out == nearest.0 || mild || in_time(d))
                    .min_by(|a, b| score(a).total_cmp(&score(b)))
                    .map(|&(out, _)| out)
            }
            (None, nearest) => nearest.map(|(out, _)| out),
            (Some(_), None) => None,
        };
        #[cfg(test)]
        escapes::count(out.is_some(), out.is_some() && out != nearest.map(|n| n.0));
        #[cfg(test)]
        if skipped.get() {
            islands::count(islands::OUTS_SKIPPED);
        }
        let (out, end) = match out {
            Some(out) => (out, EscapeEnd::Searched),
            None => {
                let end = if capped { EscapeEnd::FieldPastSearch } else { EscapeEnd::FieldNoneFound };
                (self.exit_of(from, side, objective)?, end)
            }
        };
        #[cfg(test)]
        escapes::count_field(end);
        let open = open_over(over);
        let route = self
            .plan_escape_bounded(from, out, |n| !shut(n) && open(n), filter.jumps(), ESCAPE_PLAN_ITERS)
            .or_else(|| self.plan_escape_bounded(from, out, |n| !shut(n), filter.jumps(), ESCAPE_PLAN_ITERS));
        #[cfg(test)]
        if let Some(route) = &route {
            self.count_escape_route(route, from, access);
        }
        route.map(|route| (route, end))
    }

    /// Region-corridored, iteration-bounded route plan used for escaping a zone or ring (`escape_way`, `out_of_ring`),
    /// preventing uncapped whole-grid A* floods on large maps. `shut`: the links it keeps off, one way (`RouteFilter::jumps`).
    pub(crate) fn plan_escape_bounded(
        &self,
        from: NodeId,
        to: NodeId,
        allowed: impl Fn(NodeId) -> bool,
        shut: Option<Arc<mapdata::regions::ShutWalks>>,
        max_iters: usize,
    ) -> Option<Route> {
        let mut iters = max_iters;
        match path::plan_start(
            self.ground(),
            from,
            to,
            allowed,
            |_| true,
            path::Limits { shut, ..path::Limits::FULL },
            &mut iters,
        ) {
            Ok(route) => route,
            Err(_) => {
                log::debug!("tactics: plan_escape_bounded capped at {max_iters} iters ({from} -> {to})");
                None
            }
        }
    }

    /// [`grenade_avoid`](super::super::tuning::AvoidTuning) The floor a body at
    /// `from` steps to, to be out of the blast of a grenade at `rest`: the
    /// nearest floor it may stand on whose chest is `radius` or more from
    /// `rest`, by the way over the floors it may walk (what
    /// [`Self::allowed`] and `filter` let through; a link the planner does
    /// not use is not walked), within `reach_m` of walking. With none in
    /// reach, the floor in reach farthest from `rest`, if that is
    /// [`STEP_OUT_GAIN_M`] farther than where the body stands (it goes as far
    /// as it gets, and stays when it is at the best of it). From a floor
    /// already outside, the nearest floor outside is its own: it stays.
    ///
    /// One breadth-first search like [`Self::escape`]'s, over the floors
    /// within the reach only: about 10,000 at most, once for each body that
    /// steps out of each grenade.
    pub(crate) fn step_out(&self, ask: &StepOut<'_>) -> Option<Vec3> {
        self.step_out_where(ask, false)
    }

    /// [`Self::step_out`], with `never_nearer`: a floor nearer `rest` than where the body stands (by more than
    /// [`STEP_OUT_GAIN_M`]) is not walked over, so the way found never leads toward the blast and back out of it.
    fn step_out_where(&self, ask: &StepOut<'_>, never_nearer: bool) -> Option<Vec3> {
        let grid = &self.world.grid;
        let scan = self.step_out_scan(ask, 1, never_nearer);
        match scan.outside.first() {
            Some(&node) => Some(grid.position(node)),
            None => scan.farthest.filter(|&(_, far)| far > scan.start_far + STEP_OUT_GAIN_M).map(|(node, _)| grid.position(node)),
        }
    }

    /// [`Self::step_out`] checked by the route the body will walk (register #30): the floors outside `radius`, nearest by link
    /// distance first (at most [`STEP_OUT_CANDIDATES`] of them, so the planner runs on few), the first whose planned route
    /// ([`Self::route_nodes`], the walker's own) is within `reach_m` of walking; else the farthest floor within `far_m` (the
    /// most the time could allow, at the sprint), as [`Self::step_out`] gives it: a body that cannot get out of the blast still
    /// goes as far from it as it gets, the damage falling with the distance. The link distance is a lower bound of a walk, not the walk: a floor a drop below, round a
    /// wall or by stairs is further than it counts.
    pub(crate) fn step_out_routes(&self, ask: &StepOut<'_>, far_m: f32) -> Option<(Vec3, StepOutPick)> {
        let &StepOut { from, reach_m, access, filter, .. } = ask;
        let grid = &self.world.grid;
        let scan = self.step_out_scan(&StepOut { reach_m: reach_m.max(far_m), ..*ask }, STEP_OUT_CANDIDATES, false);
        for (k, &node) in scan.outside.iter().enumerate() {
            let fits = node == from
                || self
                    .route_nodes(from, node, access, filter)
                    .is_some_and(|route| route.length() <= reach_m);
            if fits {
                return Some((grid.position(node), if k == 0 { StepOutPick::Nearest } else { StepOutPick::Later }));
            }
        }
        scan.farthest
            .filter(|&(_, far)| far > scan.start_far + STEP_OUT_GAIN_M)
            .map(|(node, _)| (grid.position(node), StepOutPick::Farthest))
    }

    /// The breadth-first search of [`Self::step_out`] over the floors within `reach_m` of walking: the floors outside `radius`
    /// (chest to `rest`) it finds, in order, up to `want` of them, and the floor in reach farthest from `rest`.
    pub(super) fn step_out_scan(&self, ask: &StepOut<'_>, want: usize, never_nearer: bool) -> StepOutScan {
        use super::super::view::CHEST;
        let &StepOut { from, rest, radius, reach_m, access, filter } = ask;
        let Access { time, side, objective } = access;
        let grid = &self.world.grid;
        let up = Vec3::new(0.0, CHEST, 0.0);
        let far = |n: NodeId| (grid.position(n) + up - rest).length();
        let nearest_allowed = if never_nearer { far(from) - STEP_OUT_GAIN_M } else { f32::NEG_INFINITY };
        let open = |n: NodeId| self.allowed(n, time, side, objective);
        let mut seen = std::collections::HashSet::from([from]);
        let mut queue = std::collections::VecDeque::from([(from, 0.0f32)]);
        let mut scan = StepOutScan { outside: Vec::new(), farthest: None, start_far: far(from) };
        while let Some((a, d)) = queue.pop_front() {
            let (here, ok) = (far(a), open(a));
            if ok && here >= radius {
                scan.outside.push(a);
                if scan.outside.len() >= want {
                    break;
                }
            } else if ok && scan.farthest.is_none_or(|(_, best)| here > best) {
                scan.farthest = Some((a, here));
            }
            if seen.len() > STEP_OUT_FLOORS {
                break;
            }
            let at = grid.position(a);
            for (b, _) in grid.links(a) {
                // Once on an open floor (`ok`), never expand through active zones/closed floors;
                // a body already starting inside a zone (`!ok`) may traverse zone floors until leaving.
                if !grid.plans(a, b)
                    || !filter.step_open(grid, a, b)
                    || (ok && !open(b))
                    || seen.contains(&b)
                    || far(b) < nearest_allowed
                {
                    continue;
                }
                let next = d + grid.position(b).distance_xz(at);
                if next <= reach_m {
                    seen.insert(b);
                    queue.push_back((b, next));
                }
            }
        }
        scan
    }

    /// The bench's counts of what a way out passes ([`escapes::counts`]): a
    /// zone stronger than the one it starts in (sampled every half metre
    /// along the route), and a drop that lands on a floor a zone marks.
    #[cfg(test)]
    fn count_escape_route(
        &self,
        route: &Route,
        from: NodeId,
        access: Access,
    ) {
        let Access { time, side, objective } = access;
        let grid = &self.world.grid;
        let start_hit = self.hazards.hit_per_s(from).min(ESCAPE_HIT_CAP);
        let bad = |n: NodeId| {
            !self.hazards.set_of(n).is_none()
                && !self.allowed(n, time, side, objective)
                && self.hazards.hit_per_s(n).min(ESCAPE_HIT_CAP) > start_hit + 1e-6
        };
        let mut s = 0.0;
        let mut crossed = false;
        while s <= route.length() {
            crossed |= grid.locate(route.point_at(s), 1.0).is_some_and(bad);
            s += 0.5;
        }
        let dropped = route
            .points()
            .windows(2)
            .any(|w| w[0].at.y - w[1].at.y >= 1.0 && bad(w[1].node));
        escapes::count_route(crossed, dropped);
    }

    /// The floor no zone marks that the exit field leads to from `from`, a
    /// floor a zone marks: the field is a breadth-first search inward from
    /// the unmarked floors at the zones' edges over the marked ones, made
    /// once a match when first wanted (a few ms on the largest maps' tens
    /// of thousands of marked floors). For a body deeper in a zone than
    /// [`Self::escape`]'s search reaches (the Cologne bench's run 5: 25 m
    /// into a big zone, 73 escapes found nothing and it stood 37 s).
    /// [zone exit clear] The floor it leads to is clear by [`EXIT_CLEAR_M`] of the zones' floors and of the spawn areas a
    /// body of `side` may not enter ([`Self::spawn_ok`]), where the zone has one: an end any route may have.
    pub(super) fn exit_of(&self, from: NodeId, side: Option<i32>, objective: bool) -> Option<NodeId> {
        // The field is made of the baked marks alone; a floor only a live field marks has its own way out.
        if self.hazards.set_of(from).baked() == 0 {
            return self.live_exit_of(from, side, objective);
        }
        let rule = side.filter(|_| !objective);
        // [exit fields at load] The base's, made with the map; a rule it has none for (a side with no spawn) at first want.
        if let Some((_, field)) = self.base.exit_fields.fields.iter().find(|(r, _)| *r == rule) {
            return field.get(&from).copied();
        }
        let field = {
            let mut cache = self
                .exit_field
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            cache
                .entry(rule)
                .or_insert_with(|| Arc::new(self.base.exit_field(rule, &self.base.exit_field_edge())))
                .clone()
        };
        field.get(&from).copied()
    }

    /// The floor no zone marks that a breadth-first walk from `from`, a floor only live fields mark (`Hazards::live`),
    /// first comes to over the marked floors, within [`LIVE_EXIT_FLOORS`] (the live fields come and go, so there is
    /// no field kept as for the baked zones). None when no live field lies on `from`.
    fn live_exit_of(&self, from: NodeId, side: Option<i32>, objective: bool) -> Option<NodeId> {
        if self.hazards.live.set_of(from) == 0 {
            return None;
        }
        let grid = &self.world.grid;
        let mut seen = std::collections::HashSet::from([from]);
        let mut queue = std::collections::VecDeque::from([from]);
        while let Some(a) = queue.pop_front() {
            for (b, _) in grid.links(a) {
                if !grid.plans(a, b) || !seen.insert(b) {
                    continue;
                }
                // [zone exit clear] The first floor no field marks that is clear of the marked ones and of the refused
                // spawn floors by EXIT_CLEAR_M.
                let refused = |n: NodeId| !self.hazards.set_of(n).is_none() || !self.spawn_ok(n, side, objective);
                if !refused(b) && self.clear_of(b, refused) {
                    return Some(b);
                }
                if seen.len() < LIVE_EXIT_FLOORS {
                    queue.push_back(b);
                }
            }
        }
        None
    }

    /// [zone exit clear] Whether no floor `marked` takes lies within [`EXIT_CLEAR_M`] across of `end` (the floors its links
    /// reach within it): a body arrived at `end` ([`ARRIVE_M`]) stands on none.
    pub(super) fn clear_of(&self, end: NodeId, marked: impl Fn(NodeId) -> bool) -> bool {
        let grid = &self.world.grid;
        let at = grid.position(end);
        let mut seen = vec![end];
        let mut next = 0;
        while let Some(&a) = seen.get(next) {
            next += 1;
            if marked(a) {
                return false;
            }
            for (b, _) in grid.links(a) {
                if grid.position(b).distance_xz(at) <= EXIT_CLEAR_M && !seen.contains(&b) {
                    seen.push(b);
                }
            }
        }
        true
    }
}

/// [zone exit clear] How [`Tactics::escape_way`] found its way out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EscapeEnd {
    /// The breadth-first search's way out.
    Searched,
    /// The exit field's ([`Tactics::exit_of`]): the search stopped at [`ESCAPE_FLOORS`] with none.
    FieldPastSearch,
    /// The exit field's: the search found none within its reach.
    FieldNoneFound,
}

impl EscapeEnd {
    /// The nav log's words for a way out from the exit field; none for a searched one.
    pub(crate) fn field_line(self) -> Option<&'static str> {
        match self {
            Self::Searched => None,
            Self::FieldPastSearch => Some("zone way out from the exit field: the zone is wider than the search reaches"),
            Self::FieldNoneFound => Some("zone way out from the exit field: the search found none"),
        }
    }
}

/// [bot CPU] [`Tactics::escape`]'s search state kept between calls on a thread: a stamp a floor for the floors seen (a floor is seen
/// when its stamp is this call's) and the queue's buffer. A call's set and queue answer as the fresh `HashSet` and `VecDeque` did: the
/// same floors inserted, in the same order, and the same count.
pub(super) struct EscapeScratch {
    stamps: Vec<u32>,
    stamp: u32,
    queue: std::collections::VecDeque<(NodeId, f32)>,
}

/// The floors one search has seen ([`EscapeScratch`]).
pub(super) struct EscapeSeen<'a> {
    stamps: &'a mut [u32],
    stamp: u32,
    len: usize,
}

impl EscapeSeen<'_> {
    /// Marks `node` seen: true when it was not yet (`HashSet::insert`).
    pub(super) fn insert(&mut self, node: NodeId) -> bool {
        let slot = &mut self.stamps[node as usize];
        if *slot == self.stamp {
            return false;
        }
        *slot = self.stamp;
        self.len += 1;
        true
    }

    /// How many floors are seen (`HashSet::len`).
    fn len(&self) -> usize {
        self.len
    }
}

thread_local! {
    static ESCAPE_SCRATCH: std::cell::RefCell<EscapeScratch> =
        const { std::cell::RefCell::new(EscapeScratch { stamps: Vec::new(), stamp: 0, queue: std::collections::VecDeque::new() }) };
}

/// Frees the thread-local escape BFS scratch buffer when no bot matches remain, returning reclaimed bytes.
pub(crate) fn clear_escape_scratch() -> usize {
    ESCAPE_SCRATCH.with(|cell| {
        let mut scratch = cell.borrow_mut();
        let bytes = scratch.stamps.capacity() * std::mem::size_of::<u32>()
            + scratch.queue.capacity() * std::mem::size_of::<(NodeId, f32)>();
        scratch.stamps = Vec::new();
        scratch.stamp = 0;
        scratch.queue = std::collections::VecDeque::new();
        bytes
    })
}

impl EscapeScratch {
    /// Runs `search` with a set holding only `from` and a queue holding only `(from, 0)`, on a grid of `floors` floors.
    pub(super) fn with<R>(
        floors: usize,
        from: NodeId,
        search: impl FnOnce(&mut EscapeSeen<'_>, &mut std::collections::VecDeque<(NodeId, f32)>) -> R,
    ) -> R {
        ESCAPE_SCRATCH.with(|cell| {
            let mut guard = cell.borrow_mut();
            let scratch = &mut *guard;
            if scratch.stamps.len() != floors {
                scratch.stamps = vec![0; floors];
                scratch.stamp = 0;
            }
            // A new stamp a call; at the wrap every floor is cleared once.
            scratch.stamp = scratch.stamp.wrapping_add(1);
            if scratch.stamp == 0 {
                scratch.stamps.fill(0);
                scratch.stamp = 1;
            }
            scratch.queue.clear();
            scratch.queue.push_back((from, 0.0));
            let mut seen = EscapeSeen { stamps: &mut scratch.stamps, stamp: scratch.stamp, len: 0 };
            seen.insert(from);
            search(&mut seen, &mut scratch.queue)
        })
    }
}

/// The bench's counts of [`Tactics::escape`] (all matches of the run): the
/// ways out it found, of them not the nearest (on toward the goal), and
/// none found in its search.
#[cfg(test)]
pub(crate) mod escapes {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTS: [AtomicU64; 7] = [const { AtomicU64::new(0) }; 7];

    /// [zone exit clear] A way out taken from the exit field: past the search's reach, or none found within it.
    pub(super) fn count_field(end: super::EscapeEnd) {
        let k = match end {
            super::EscapeEnd::Searched => return,
            super::EscapeEnd::FieldPastSearch => 5,
            super::EscapeEnd::FieldNoneFound => 6,
        };
        COUNTS[k].fetch_add(1, Ordering::Relaxed);
    }

    /// A way out passed a stronger zone than its start's, or dropped onto a
    /// floor a zone marks.
    pub(super) fn count_route(crossed: bool, dropped: bool) {
        COUNTS[3].fetch_add(u64::from(crossed), Ordering::Relaxed);
        COUNTS[4].fetch_add(u64::from(dropped), Ordering::Relaxed);
    }

    pub(super) fn count(found: bool, on: bool) {
        let k = if !found { 2 } else { usize::from(on) };
        COUNTS[k].fetch_add(1, Ordering::Relaxed);
    }

    /// (back the nearest way, on toward the goal, none in the search, over
    /// a stronger zone, a drop onto a zone's floor, the exit field's way past the search's reach, the exit field's way with
    /// none found in the search).
    pub(crate) fn counts() -> [u64; 7] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

/// [`HazardTuning::leave_islands`](super::super::tuning::HazardTuning) The bench's counts of the dry islands, in the thread of the match
/// (the grid owner topic's `islands`): route plans a body made from a dry island floor (it walked off it), and the ways out of
/// zones a dry island would have ended ([`Tactics::escape`], once a search).
#[cfg(test)]
pub(crate) mod islands {
    use std::cell::Cell;

    pub(crate) const PLANS: usize = 0;
    pub(super) const OUTS_SKIPPED: usize = 1;

    thread_local! {
        static COUNTS: Cell<[u64; 2]> = const { Cell::new([0; 2]) };
    }

    pub(crate) fn count(k: usize) {
        COUNTS.with(|counts| {
            let mut now = counts.get();
            now[k] += 1;
            counts.set(now);
        });
    }

    pub(crate) fn counts() -> [u64; 2] {
        COUNTS.with(Cell::get)
    }
}
