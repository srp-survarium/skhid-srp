//! The route searches: a route now, in slices, over zones on all match, across a zone in its off time, round a field's rim; with
//! the walk's estimate, the ways through a margin's band and the searches kept for the next ask.

use std::sync::Arc;

use mapdata::NodeId;
use mapdata::Vec3;
use mapdata::regions::Regions;

use super::super::hazards::Activity;
use super::super::path::Route;
use super::super::path;
use super::super::route_filter::RouteFilter;
use super::{LOCATE_M, Tactics};
#[cfg(test)]
use super::TRACED;
#[cfg(test)]
use super::never_open_counts;

/// [sliced way-in] Floors the camper job's search for one place's way in pops at most in one commander pass
/// ([`Tactics::route_all_match_ask`], `traps::camper_tick`): the old cap of the whole search, so a pass costs a place no more than
/// one search did (about 10 ms of a core on the test PC), and a way found within it is found in the same pass as before. A
/// pass runs every 500 ms (`think.commander_ms`): a search of twice as many floors ends in the second pass. Before, the search
/// was cut there for good and the place kept as one with no way in.
pub const ROUTE_ALL_MATCH_SLICE: usize = 24_000;
/// [sliced way-in] Floors one team's commander pass pops at most over all its places' way-in searches, shared fairly
/// ([`way_in_share`]): a pass never costs more than two slices whatever the places held.
pub const ROUTE_ALL_MATCH_PASS: usize = 2 * ROUTE_ALL_MATCH_SLICE;
/// [sliced way-in] The smallest share of a pass a place asks with ([`way_in_share`]): with more places than the pass gives this
/// many floors each, they take turns.
pub const ROUTE_ALL_MATCH_MIN_SHARE: usize = 4_000;
/// [sliced way-in] Of the [`ROUTE_ALL_MATCH_KEPT`] slots, the most one team's searches hold: one team's backlog never starves
/// the other's.
pub(super) const ROUTE_ALL_MATCH_KEPT_TEAM: usize = 2;

/// [sliced way-in] A pass's share for each of `asking` places: `(floors each, how many places ask this pass)`. Every asking place
/// gets the same share of [`ROUTE_ALL_MATCH_PASS`], at most [`ROUTE_ALL_MATCH_SLICE`] and at least
/// [`ROUTE_ALL_MATCH_MIN_SHARE`]; past `ROUTE_ALL_MATCH_PASS / ROUTE_ALL_MATCH_MIN_SHARE` places, that many ask a pass in
/// turn. A place behind long searches is not held at none: a short way is found in the first pass.
pub fn way_in_share(asking: usize) -> (usize, usize) {
    let share = (ROUTE_ALL_MATCH_PASS / asking.max(1)).clamp(ROUTE_ALL_MATCH_MIN_SHARE, ROUTE_ALL_MATCH_SLICE);
    (share, ROUTE_ALL_MATCH_PASS / share)
}
/// [sliced way-in] Searches [`Tactics::route_all_match_ask`] keeps under way at most (both teams): each holds the grid's search
/// arrays (8 bytes a floor, 5.6 MB on the largest grid, `mapdata::grid::SlicedSearch`). A search under way is never dropped for
/// a new one: a new one that does not end in its ask is not kept and starts again later ([`AllMatchAsk::Waiting`]); a team's
/// searches for places it no longer asks are freed ([`Tactics::route_all_match_keep`]).
const ROUTE_ALL_MATCH_KEPT: usize = 4;
/// [sliced way-in] [`Tactics::route_all_match_ask`]'s answer.
#[derive(Debug)]
pub enum AllMatchAsk {
    /// The search ended: the route (none: no way), the asks it took and the floors it popped in all.
    Ended {
        route: Option<Route>,
        asks: u32,
        popped: usize,
    },
    /// It goes on at the next ask.
    Pending,
    /// Not kept: the team's slots are taken by its searches under way ([`ROUTE_ALL_MATCH_KEPT_TEAM`]), and its ask's floors did
    /// not end it (or, having tried once, it waits with no floors); it starts again once a slot is free or its share grows.
    Waiting,
}

/// [sliced way-in] A [`Tactics::route_all_match`] search under way: its ends (start, goal, side), the team that asked it, the
/// search, the asks so far and the floors they popped.
pub(super) struct AllMatchSearch {
    ends: (NodeId, NodeId, Option<i32>),
    owner: u8,
    planning: path::Planning,
    asks: u32,
    popped: usize,
}

/// [A395a] The floors of the margin's band on the shortest way between a band floor and the floors out of every zone's
/// margin ([`Tactics::band_way`]), the band floor first; empty where none is found.
pub(super) type BandWay = Arc<[NodeId]>;

/// [A395a] Which way a band way goes ([`Tactics::band_way`]): in to a route's goal on the band, or out from its start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BandEnd {
    In,
    Out,
}

/// [A395a] [`Tactics::band_way`] keeps this many ways: a match's goals and starts on the band are a handful.
const BAND_WAYS_KEPT: usize = 32;

/// [A395a] [`Tactics::band_way`] expands at most this many floors: a band is a metre wide round a zone and a zone's flat
/// top under it (the Vector Laboratory battery floor over its pit, about 100 m2: 1600 floors of 0.25 m).
const BAND_WAY_FLOORS: usize = 8192;

/// [A395a] The band floors a plain route may walk ([`Tactics::band_legs`]): the way out from its start and the way in to
/// its goal, each where that end is on the band.
pub struct BandLegs {
    pub(super) ways: [Option<BandWay>; 2],
}

impl BandLegs {
    /// The floors of both ways.
    pub(super) fn floors(&self) -> impl Iterator<Item = NodeId> + '_ {
        self.ways.iter().flatten().flat_map(|way| way.iter().copied())
    }

    /// Whether `node` is a floor of either way.
    pub fn has(&self, node: NodeId) -> bool {
        self.ways.iter().flatten().any(|way| way.contains(&node))
    }

    /// Whether either way walks a floor of `region`.
    fn crosses(&self, regions: &Regions, region: u32) -> bool {
        self.ways.iter().flatten().any(|way| way.iter().any(|&node| regions.of(node) == region))
    }
}

/// [bot traps] Why [`Tactics::gate_walk`] finds no gate to wait for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NoGate {
    /// No way over the side's floors at all (or no floor at an end).
    NoWay,
    /// The first floor of the way the schedule does not open: why ([`Hazards::no_gate_why`]), and the soonest switch the
    /// boards know there.
    At { at: Vec3, why: &'static str, next_switch: Option<u32> },
}

/// [bot CPU] How many [`SoftNoWays`] a match keeps (a bot stuck asking keeps one; the oldest goes first).
const SOFT_NOWAYS_KEPT: usize = 8;

/// [bot CPU] The route searches with a soft part in their filter ([`RouteFilter::has_soft`]: the spots a body got stuck at, the
/// traps it noticed, a held threat's lanes, all shut) that ended over the whole grid with no way: by start, goal and the body's
/// reach, the floor test's answers on every floor the search tested ([`path::Exhausted`]). Such a search costs the whole grid
/// (290,000-520,000 floors on the bench's Mamayev and Chemical Plant cells, 70-200 ms), and the poll then searches through the
/// soft part and finds the way, so a bot standing there asks the same failing search again at its next ask (59 times in 31 s for
/// one bot of tdm m6 s2). The search asked again from the same start to the same goal with the same reach, unweighed, whose
/// floor test gives each of those floors the same answer, tests and expands the same floors and ends the same: it is answered
/// with no floor searched ([`path::plan_start_known`]). Any floor whose answer changed (a zone that switched, a spot or a trap
/// more or less, another side or objective) refuses it, and the search runs.
#[derive(Default)]
pub(super) struct SoftNoWays(Vec<(SoftNoWayKey, path::Exhausted)>);

/// [`SoftNoWays`]' key: the start floor, the goal floor, and the body's reach.
#[derive(Clone, Copy, PartialEq)]
struct SoftNoWayKey {
    start: NodeId,
    goal: NodeId,
    reach: mapdata::Reach,
}

impl SoftNoWays {
    /// The key of a search with `filter`: none for a filter with no soft part, or a weighed one (a weight may shut a floor).
    fn key(start: NodeId, goal: NodeId, filter: &RouteFilter) -> Option<SoftNoWayKey> {
        // [held fail-fast] Not with walk steps shut: a kept search's floor tests do not say what its shut steps took out.
        (filter.has_soft() && !filter.weighs() && filter.walks().is_none()).then(|| SoftNoWayKey { start, goal, reach: filter.reach() })
    }

    /// The kept search of `key` whose every tested floor `allowed` answers the same; one that does not is dropped.
    fn known(&mut self, key: SoftNoWayKey, allowed: impl Fn(NodeId) -> bool) -> Option<&path::Exhausted> {
        let i = self.0.iter().position(|(k, _)| *k == key)?;
        if self.0[i].1.holds(&allowed) {
            return Some(&self.0[i].1);
        }
        #[cfg(test)]
        path::noway_memo::count(path::noway_memo::REFUSED, 1);
        self.0.remove(i);
        None
    }

    /// Keeps `exhausted` for `key`, in place of the one kept for it.
    fn keep(&mut self, key: SoftNoWayKey, exhausted: path::Exhausted) {
        #[cfg(test)]
        path::noway_memo::count(path::noway_memo::KEPT, 1);
        self.0.retain(|(k, _)| *k != key);
        if self.0.len() >= SOFT_NOWAYS_KEPT {
            self.0.remove(0);
        }
        self.0.push((key, exhausted));
    }
}

/// How many goal regions' distances [`Tactics::walk_estimate`] keeps: each is
/// one `f32` a region (823-4,477 on the offered maps, 3-18 KB), so at most
/// 9.2 MB a map, against 80 MB for all of them. [map tables] A map's, shared by its matches (128 a match before): a
/// match asked 269-316 goals (batt-m3-s11, batt-m4-s14 of the rev-75 data, 2026-11-29), and 205-222 of them were made
/// again after the 128 put them out.
pub const WALKS_MOST: usize = 512;

/// The kept distances to goal regions, oldest first out, and how often
/// they served ([`Tactics::walk_stats`]).
#[derive(Default)]
pub(super) struct WalkCache {
    pub(super) kept: std::collections::HashMap<u32, Arc<Vec<f32>>>,
    pub(super) order: std::collections::VecDeque<u32>,
}

impl WalkCache {
    /// Keeps `walks` for `goal`, the oldest of more than `most` going out.
    pub(super) fn keep(&mut self, goal: u32, walks: Arc<Vec<f32>>, most: usize) {
        if self.kept.insert(goal, walks).is_none() {
            self.order.push_back(goal);
            while self.order.len() > most {
                if let Some(old) = self.order.pop_front() {
                    self.kept.remove(&old);
                }
            }
        }
    }
}

/// What the walk cache has done: hits and misses, goals kept now, and the
/// bytes they hold.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WalkStats {
    pub hits: u64,
    pub misses: u64,
    pub kept: usize,
    pub bytes: usize,
}

/// The grid's own A* over the regions' costs, in metres: the mean of its
/// length over the regions' sum, measured on School's walks to a battery a
/// storey up (1.10, 1.14, 1.00, 1.04, 1.18).
pub const REGION_WALK_FACTOR: f32 = 1.1;

/// The cost of a walk from each region to `goal` along the directed links:
/// a Dijkstra on the reversed graph, infinite where no way leads.
fn region_walks_to(regions: &Regions, goal: u32) -> Vec<f32> {
    use std::cmp::Reverse;
    let mut dist = vec![f32::INFINITY; regions.len()];
    dist[goal as usize] = 0.0;
    let mut heap = std::collections::BinaryHeap::new();
    heap.push(Reverse((0f32.to_bits(), goal)));
    while let Some(Reverse((bits, r))) = heap.pop() {
        let d = f32::from_bits(bits);
        if d > dist[r as usize] {
            continue;
        }
        for &p in regions.into(r) {
            let cost = regions
                .out(p)
                .iter()
                .filter(|&&(to, _)| to == r)
                .map(|&(_, cost)| cost)
                .fold(f32::INFINITY, f32::min);
            let next = d + cost;
            if next < dist[p as usize] {
                dist[p as usize] = next;
                heap.push(Reverse((next.to_bits(), p)));
            }
        }
    }
    dist
}

impl Tactics {
    /// What the walk cache has done so far.
    pub fn walk_stats(&self) -> WalkStats {
        let cache = self.base.walks.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        WalkStats {
            hits: self.walk_hits.load(std::sync::atomic::Ordering::Relaxed),
            misses: self.walk_misses.load(std::sync::atomic::Ordering::Relaxed),
            kept: cache.kept.len(),
            bytes: cache.kept.values().map(|w| w.len() * 4).sum(),
        }
    }

    /// The walk from floor `from` to floor `to` in metres, over the
    /// regions' directed links (a drop is short one way and long the
    /// other), times [`REGION_WALK_FACTOR`]: coarse (a region is a block of
    /// 32 cells), for telling a battery a storey up from one on the ground,
    /// not for a route. `None`: no way over the regions.
    pub fn walk_estimate(&self, from: NodeId, to: NodeId) -> Option<f32> {
        let regions = &self.base.regions;
        let goal = regions.of(to);
        let known = self.base.walks.lock().unwrap_or_else(std::sync::PoisonError::into_inner).kept.get(&goal).cloned();
        let asks = if known.is_some() { &self.walk_hits } else { &self.walk_misses };
        asks.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        // Worked out with nothing locked, then kept.
        #[cfg(test)]
        let cpu_from = known.is_none().then(|| {
            let mut t = self.map_tables_trace.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if t.walk_missed.len() < TRACED && !t.walk_missed.contains(&goal) {
                t.walk_missed.push(goal);
            }
            if t.walk_goals.contains(&goal) {
                t.walk_remade += 1;
            } else {
                t.walk_goals.push(goal);
            }
            super::super::cpu_time::thread()
        });
        let walks = known.unwrap_or_else(|| {
            let made = Arc::new(region_walks_to(regions, goal));
            #[cfg(test)]
            if let Some(from) = cpu_from {
                let mut t = self.map_tables_trace.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                t.walk_cpu_ns += super::super::cpu_time::thread().saturating_sub(from).as_nanos() as u64;
            }
            let mut cache = self.base.walks.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            cache.keep(goal, made.clone(), WALKS_MOST);
            made
        });
        let d = walks[regions.of(from) as usize];
        d.is_finite().then_some(d * REGION_WALK_FACTOR)
    }

    /// [A395a] For a floor of the margin's band a route may end on (`BandEnd::In`) or start from (`BandEnd::Out`)
    /// ([`Hazards::band_end`]): the band floors of the shortest way between it and the floors out of every zone's margin,
    /// it first. Inside the band the way walks (walk links, which join both ways: no jump or drop along a zone's rim,
    /// where the A395a bench's bodies fell and landed on hurt floors); its last floor is the one a link of any kind
    /// joins to a floor out of the margin, from it (`Out`) or into it (`In`: a drop onto Vector Laboratory's battery
    /// floor). A route walks the band over these floors and no others ([`Self::band_legs`]). None for any other floor;
    /// empty where no such way is found within [`BAND_WAY_FLOORS`].
    pub fn band_way(&self, node: NodeId, end: BandEnd) -> Option<BandWay> {
        if !self.hazards.band_end(node) {
            return None;
        }
        let mut kept = self.band_ways.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, _, way)) = kept.iter().find(|(at, e, _)| *at == node && *e == end) {
            return Some(way.clone());
        }
        let way = self.find_band_way(node, end);
        if kept.len() >= BAND_WAYS_KEPT {
            kept.remove(0);
        }
        kept.push((node, end, way.clone()));
        Some(way)
    }

    /// [`Self::band_way`] searched: a Dijkstra over walk links from `from` through band floors only
    /// ([`Hazards::in_band`]), to the first floor joined to one out of the margin the way `end` asks.
    fn find_band_way(&self, from: NodeId, end: BandEnd) -> BandWay {
        use std::cmp::Reverse;
        use std::collections::{BinaryHeap, HashMap};
        let grid = &self.world.grid;
        let hazards = &self.hazards;
        let outside = |node: NodeId| hazards.zone_of(node).is_none();
        let joined = |a: NodeId| match end {
            BandEnd::Out => grid.links(a).any(|(b, _)| outside(b)),
            BandEnd::In => grid.entered_from(a, outside),
        };
        let mut best: HashMap<NodeId, (f32, Option<NodeId>)> = HashMap::from([(from, (0.0, None))]);
        let mut open = BinaryHeap::from([(Reverse(0.0f32.to_bits()), from)]);
        let mut expanded = 0;
        while let Some((Reverse(bits), a)) = open.pop() {
            let price = f32::from_bits(bits);
            if best.get(&a).is_some_and(|&(p, _)| price > p) {
                continue;
            }
            if joined(a) {
                let mut way = Vec::new();
                let mut at = Some(a);
                while let Some(node) = at {
                    way.push(node);
                    at = best[&node].1;
                }
                way.reverse();
                return way.into();
            }
            expanded += 1;
            if expanded > BAND_WAY_FLOORS {
                break;
            }
            for (b, kind) in grid.links(a) {
                if kind != mapdata::grid::LinkKind::Walk || !hazards.in_band(b) {
                    continue;
                }
                let step = grid.link_cost(a, b, kind);
                if !step.is_finite() {
                    continue;
                }
                let through = price + step;
                if best.get(&b).is_none_or(|&(p, _)| through < p) {
                    best.insert(b, (through, Some(a)));
                    open.push((Reverse(through.to_bits()), b));
                }
            }
        }
        Arc::from([])
    }

    /// [A395a] Whether `node` is on the margin's band and its shortest way in ([`Self::band_way`], [`BandEnd::In`]) is
    /// entered from a floor `enters` lets through: a goal there is reached from such a floor by the band's way in.
    pub fn band_way_from(&self, node: NodeId, enters: impl Fn(NodeId) -> bool) -> bool {
        self.band_way(node, BandEnd::In)
            .and_then(|way| way.last().copied())
            .is_some_and(|last| self.world.grid.entered_from(last, enters))
    }

    /// [A395a] The band floors a route from `start` to `goal` may walk ([`Self::band_way`] of each end): the first leg
    /// out from a start on the band, the last leg in to a goal on it. Empty for ends off the band.
    pub fn band_legs(&self, start: NodeId, goal: NodeId) -> BandLegs {
        BandLegs { ways: [self.band_way(start, BandEnd::Out), self.band_way(goal, BandEnd::In)] }
    }

    /// [bot traps] The route from `start` to `goal` for a body of map side `side` with the zones that switch counted off and
    /// those on all match shut (but for the floors of the band legs, `Self::band_legs`), off the other sides' spawn areas: the
    /// way a body walks at a time not known yet (the camper trap job's way in to a held place, for his next walk there). One
    /// whole search ([`Self::route_all_match_ask`] with no bound on its floors): for the tools and the tests; the camper job
    /// asks it in slices.
    pub fn route_all_match(&self, start: NodeId, goal: NodeId, side: Option<i32>) -> Option<Route> {
        let mut iters = usize::MAX;
        match self.route_all_match_ask(start, goal, side, 0, &mut iters) {
            AllMatchAsk::Ended { route, .. } => route,
            // An ask with no bound on its floors ends its search, and needs no slot.
            AllMatchAsk::Pending | AllMatchAsk::Waiting => None,
        }
    }

    /// [sliced way-in] Frees `owner`'s searches under way whose ends (start, goal) are not in `wanted`: the places it no longer
    /// asks (no longer held, or answered). The other team's are kept.
    pub fn route_all_match_keep(&self, owner: u8, wanted: &[(NodeId, NodeId)]) -> usize {
        self.all_match_waits
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|&(o, start, goal, _)| o != owner || wanted.contains(&(start, goal)));
        self.all_match_tried
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|&(o, start, goal, _)| o != owner || wanted.contains(&(start, goal)));
        let mut kept = self.all_match_searches.lock().unwrap_or_else(|e| e.into_inner());
        let before = kept.len();
        kept.retain(|s| s.owner != owner || wanted.contains(&(s.ends.0, s.ends.1)));
        before - kept.len()
    }

    /// [sliced way-in] Whether `owner`'s search between `ends` is kept under way.
    pub fn route_all_match_under_way(&self, owner: u8, ends: (NodeId, NodeId)) -> bool {
        self.all_match_searches
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .any(|s| s.owner == owner && (s.ends.0, s.ends.1) == ends)
    }

    /// [sliced way-in] The passes `owner`'s search between `ends` has waited (not kept for want of a slot, or out of its turn for
    /// the pass's floors): one more when `waited`. For the camper job's trace.
    pub fn route_all_match_waits(&self, owner: u8, ends: (NodeId, NodeId), waited: bool) -> u32 {
        let mut waits = self.all_match_waits.lock().unwrap_or_else(|e| e.into_inner());
        let at = waits.iter().position(|&(o, start, goal, _)| (o, start, goal) == (owner, ends.0, ends.1));
        match (at, waited) {
            (Some(at), true) => {
                waits[at].3 += 1;
                waits[at].3
            }
            (None, true) => {
                waits.push((owner, ends.0, ends.1, 1));
                1
            }
            // A pass with floors popped leaves the count as it is (a place taking turns is not traced anew each turn); it is
            // dropped once the place is no longer asked (`route_all_match_keep`).
            (Some(at), false) => waits[at].3,
            (None, false) => 0,
        }
    }

    /// [sliced way-in] [`Self::route_all_match`] in slices: at most `iters` floors popped this ask (taken off it), the search
    /// kept under way for the next ask of the same ends by `owner` (a team). [`AllMatchAsk::Pending`] while it goes on, and at
    /// once with `iters` spent (no search is started then). [`AllMatchAsk::Waiting`] when a new search did not end in its
    /// ask's floors and its team's slots hold searches under way: none is dropped for it, so each of them ends in its own asks. The
    /// same floors in the same order as one search ([`path::Planning::resume`]), so the same route. An ask with no bound on
    /// its floors ends its search and needs no slot.
    ///
    /// Before, one search was cut at 24,000 floors and the place kept as one with no way in while held, though a longer search
    /// finds the way a human walks.
    pub fn route_all_match_ask(
        &self,
        start: NodeId,
        goal: NodeId,
        side: Option<i32>,
        owner: u8,
        iters: &mut usize,
    ) -> AllMatchAsk {
        let regions = &self.base.regions;
        let legs = self.band_legs(start, goal);
        let floor_ok = |node: NodeId| (!self.hazards.fixed_at(node) || legs.has(node)) && self.spawn_ok(node, side, false);
        let region_ok = |region: u32| {
            let middle = regions.middle(region);
            (!self.hazards.fixed_at(middle) && self.spawn_ok(middle, side, false)) || legs.crosses(regions, region)
        };
        let ends = (start, goal, side);
        let given = *iters;
        let kept = {
            let mut kept = self
                .all_match_searches
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            // A new search with no slot of its team's free still runs this ask's floors once: a short way ends in them. Kept
            // only when a slot is free (below), so none under way is ever dropped for it. Not ended in them, it gets no floors
            // until a slot is free or its share is larger than the one it had (`all_match_tried`).
            let at = kept.iter().position(|s| s.ends == ends && s.owner == owner);
            let slot_free = kept.len() < ROUTE_ALL_MATCH_KEPT
                && kept.iter().filter(|s| s.owner == owner).count() < ROUTE_ALL_MATCH_KEPT_TEAM;
            if at.is_none()
                && !slot_free
                && given != usize::MAX
                && self
                    .all_match_tried
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .iter()
                    .any(|&(o, s, g, tried)| (o, s, g) == (owner, start, goal) && tried >= given)
            {
                return AllMatchAsk::Waiting;
            }
            at.map(|at| kept.remove(at))
        };
        let search = match kept {
            // Nothing to pop this ask: kept as it is.
            Some(search) if *iters == 0 => search,
            Some(mut search) => {
                let before = *iters;
                let ended = search.planning.resume(
                    &self.world.grid,
                    regions,
                    &self.base.hot,
                    floor_ok,
                    region_ok,
                    &|_| 1.0,
                    iters,
                );
                search.popped += before - *iters;
                search.asks += 1;
                if let Some(route) = ended {
                    return AllMatchAsk::Ended {
                        route,
                        asks: search.asks,
                        popped: search.popped,
                    };
                }
                search
            }
            None => {
                if *iters == 0 {
                    return AllMatchAsk::Pending;
                }
                // Fast-path: when every `Activity::Always` zone is also fixed (never switches), `never_open_no_way`
                // proves unreachable goals with zero floor expansions.
                if self
                    .hazards
                    .zones
                    .iter()
                    .all(|z| z.activity != Activity::Always || !z.switches())
                    && self.never_open_no_way(start, goal)
                {
                    #[cfg(test)]
                    never_open_counts::count(never_open_counts::PROVEN, 1);
                    let route = path::plan_start_proven_no_way(
                        &self.world.grid,
                        regions,
                        start,
                        goal,
                        floor_ok,
                        region_ok,
                        mapdata::Reach::FULL,
                    );
                    return AllMatchAsk::Ended {
                        route,
                        asks: 1,
                        popped: 0,
                    };
                }
                let before = *iters;
                match path::plan_start(
                    &self.world.grid,
                    regions,
                    &self.base.hot,
                    start,
                    goal,
                    floor_ok,
                    region_ok,
                    mapdata::Reach::FULL,
                    None,
                    None,
                    iters,
                ) {
                    Ok(route) => {
                        return AllMatchAsk::Ended {
                            route,
                            asks: 1,
                            popped: before - *iters,
                        };
                    }
                    Err(planning) => AllMatchSearch {
                        ends,
                        owner,
                        planning,
                        asks: 1,
                        popped: before - *iters,
                    },
                }
            }
        };
        let mut kept = self
            .all_match_searches
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let mut tried = self.all_match_tried.lock().unwrap_or_else(|e| e.into_inner());
        tried.retain(|&(o, s, g, _)| (o, s, g) != (owner, start, goal));
        // No slot of its team's free (or another ask took the last one meanwhile): not kept, it starts again at a later ask,
        // once a slot is free or with a larger share than this one.
        if kept.len() >= ROUTE_ALL_MATCH_KEPT || kept.iter().filter(|s| s.owner == owner).count() >= ROUTE_ALL_MATCH_KEPT_TEAM {
            tried.push((owner, start, goal, given));
            return AllMatchAsk::Waiting;
        }
        kept.push(search);
        AllMatchAsk::Pending
    }

    /// The route from `from` to `to` for a body of map side `side`, off
    /// their spawn area.
    #[cfg_attr(test, track_caller)]
    pub fn route(&self, from: Vec3, to: Vec3, time: u32, side: Option<i32>) -> Option<Route> {
        self.route_for(from, to, time, side, false)
    }

    /// [`Self::route`], into their base if `objective`.
    #[cfg_attr(test, track_caller)]
    pub fn route_for(
        &self,
        from: Vec3,
        to: Vec3,
        time: u32,
        side: Option<i32>,
        objective: bool,
    ) -> Option<Route> {
        let (start, goal) = self.route_endpoints(from, to)?;
        self.route_nodes(start, goal, time, side, objective, &RouteFilter::open())
    }

    /// When the way from `from` to `to` opens, if only zones that switch shut it: the way a plain search keeps off no zone
    /// ([`path::plan_where`] over the spawn rule alone) is walked in 1 m steps, and each floor on it a zone shuts at `time`
    /// ([`Hazards::allowed`]) gives the soonest the schedule opens it ([`Hazards::gate_end`]); the latest of them is the
    /// answer. None when the way has no shut floor now (the failure is not a zone's), no way exists even with the zones
    /// open, or some floor on it is shut by a zone that does not switch, a live field, or a span the prediction does not
    /// end (no gate to wait for). It is one search over the whole grid: asked once by a bot that stands, not every tick.
    pub fn gate_opens(&self, from: Vec3, to: Vec3, time: u32, side: Option<i32>) -> Option<u32> {
        self.gate_walk(from, to, time, side).ok().filter(|&opens| opens > time)
    }

    /// [`Self::gate_opens`]'s walk: the latest opening of the way's floors (`time` when none is shut), or why there is none
    /// to wait for ([`NoGate`]).
    pub fn gate_walk(&self, from: Vec3, to: Vec3, time: u32, side: Option<i32>) -> Result<u32, NoGate> {
        let grid = &self.world.grid;
        let (Some(a), Some(b)) = (grid.locate(from, 1.5), grid.locate(to, LOCATE_M)) else {
            return Err(NoGate::NoWay);
        };
        let route = path::plan_where(grid, a, b, |node| self.spawn_ok(node, side, false)).ok_or(NoGate::NoWay)?;
        let mut opens = time;
        let mut prev = from;
        for waypoint in route.points() {
            let (here, there) = (prev, waypoint.at);
            let steps = (here.distance_xz(there).ceil() as u32).max(1);
            for step in 0..=steps {
                let t = step as f32 / steps as f32;
                let at = Vec3::new(
                    here.x + (there.x - here.x) * t,
                    here.y + (there.y - here.y) * t,
                    here.z + (there.z - here.z) * t,
                );
                if let Some(node) = grid.locate(at, 1.0) {
                    match self.hazards.gate_end(node, time) {
                        Some(end) => opens = opens.max(end),
                        None => {
                            let (why, next_switch) = self.hazards.no_gate_why(node, time).unwrap_or(("no gate", None));
                            return Err(NoGate::At { at, why, next_switch });
                        }
                    }
                }
            }
            prev = there;
        }
        Ok(opens)
    }

    /// [`Self::route_for`] between floors, keeping off what `filter` keeps
    /// out too (the spots a bot got stuck at, the landings of the jumps it
    /// gave up).
    #[cfg_attr(test, track_caller)]
    pub fn route_nodes(
        &self,
        start: NodeId,
        goal: NodeId,
        time: u32,
        side: Option<i32>,
        objective: bool,
        filter: &RouteFilter,
    ) -> Option<Route> {
        // [bot CPU] A goal no walk reaches over the floors a zone may open: the unbounded search would expand every floor it may
        // walk to find that out (a camper job's held spot under a zone always on: 490,207-777,728 floors, 97-178 ms in one
        // commander poll); it ends so with no floor searched ([`Self::never_open_no_way`]).
        if self.never_open_no_way(start, goal) {
            #[cfg(test)]
            never_open_counts::count(never_open_counts::PROVEN, 1);
            let grid = &self.world.grid;
            let at = grid.position(start);
            let legs = self.band_legs(start, goal);
            return path::plan_start_proven_no_way(
                grid,
                &self.base.regions,
                start,
                goal,
                |node| self.route_floor_open(node, time, side, objective, at, filter, &legs),
                |region| self.route_region_open(region, time, side, objective, at, filter, &legs),
                filter.reach(),
            );
        }
        let mut iters = usize::MAX;
        match self.start_route(start, goal, time, side, objective, filter, &mut iters) {
            Ok(route) => route,
            Err(_) => unreachable!("an unbounded search ends"),
        }
    }

    /// [`Self::route_nodes`] capped at `max_iters` floor expansions (with the same `never_open_no_way` fast-path),
    /// returning `None` if no route is found within the budget.
    #[allow(clippy::too_many_arguments)]
    #[cfg_attr(test, track_caller)]
    pub fn route_nodes_bounded(
        &self,
        start: NodeId,
        goal: NodeId,
        time: u32,
        side: Option<i32>,
        objective: bool,
        filter: &RouteFilter,
        max_iters: usize,
    ) -> Option<Route> {
        if self.never_open_no_way(start, goal) {
            #[cfg(test)]
            never_open_counts::count(never_open_counts::PROVEN, 1);
            let grid = &self.world.grid;
            let at = grid.position(start);
            let legs = self.band_legs(start, goal);
            return path::plan_start_proven_no_way(
                grid,
                &self.base.regions,
                start,
                goal,
                |node| self.route_floor_open(node, time, side, objective, at, filter, &legs),
                |region| self.route_region_open(region, time, side, objective, at, filter, &legs),
                filter.reach(),
            );
        }
        let mut iters = max_iters;
        match self.start_route(start, goal, time, side, objective, filter, &mut iters) {
            Ok(route) => route,
            Err(_) => {
                log::debug!(
                    "tactics: route_nodes_bounded capped at {max_iters} iters ({start} -> {goal}, side {side:?})"
                );
                None
            }
        }
    }

    /// [`Self::route_nodes`] for at most `iters` floors expanded (taken off
    /// it, [`path::plan_start`]): the route, or none, once the search ends
    /// within them; else the search, to go on with in
    /// [`Self::resume_route`] with the same arguments.
    #[allow(clippy::too_many_arguments)]
    // The Err is the search under way (`path::plan_start`).
    #[allow(clippy::result_large_err)]
    #[cfg_attr(test, track_caller)]
    pub fn start_route(
        &self,
        start: NodeId,
        goal: NodeId,
        time: u32,
        side: Option<i32>,
        objective: bool,
        filter: &RouteFilter,
        iters: &mut usize,
    ) -> Result<Option<Route>, path::Planning> {
        #[cfg(test)]
        let _asker = path::slowest::Scope::at(std::panic::Location::caller());
        #[cfg(test)]
        if super::super::intent_counts::stale() {
            super::super::intent_counts::count(super::super::intent_counts::SEARCHES);
        }
        let grid = &self.world.grid;
        let at = grid.position(start);
        let weighs = filter.weighs();
        let weight = |node| filter.weight(grid, node);
        let legs = self.band_legs(start, goal);
        let allowed = |node| self.route_floor_open(node, time, side, objective, at, filter, &legs);
        let region_ok = |region| self.route_region_open(region, time, side, objective, at, filter, &legs);
        // [bot CPU] A soft-filtered search that ended over the whole grid with no way lately, from this start to this goal: when
        // the floor test gives every floor it tested the same answer now, it would end the same ([`SoftNoWays`]).
        let key = SoftNoWays::key(start, goal, filter);
        if let Some(key) = key {
            let mut kept = self.soft_noways.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(known) = kept.known(key, allowed) {
                return Ok(path::plan_start_known(grid, &self.base.regions, start, goal, allowed, region_ok, filter.reach(), known));
            }
        }
        let (started, exhausted) = path::plan_start_keeping(
            grid,
            &self.base.regions,
            &self.base.hot,
            start,
            goal,
            allowed,
            region_ok,
            filter.reach(),
            weighs.then_some(&weight as &dyn Fn(NodeId) -> f32),
            filter.walks(),
            filter.failing(),
            iters,
        );
        if let (Some(key), Some(exhausted)) = (key, exhausted) {
            self.soft_noways.lock().unwrap_or_else(|e| e.into_inner()).keep(key, exhausted);
        }
        started
    }

    /// A plain route's floor test ([`Self::start_route`], [`Self::resume_route`], [`Self::partial_route`]):
    /// [`Self::allowed_from`], or a floor of its band legs ([`Self::band_legs`]) off another side's spawn area; and open
    /// by `filter`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn route_floor_open(
        &self,
        node: NodeId,
        time: u32,
        side: Option<i32>,
        objective: bool,
        at: Vec3,
        filter: &RouteFilter,
        legs: &BandLegs,
    ) -> bool {
        (self.allowed_from(node, time, side, objective, at) || (legs.has(node) && self.spawn_ok(node, side, objective)))
            && filter.floor_open(&self.world.grid, node)
    }

    /// A plain route's region test: [`Self::region_allowed_from`] and open by `filter`, or a region a band leg walks
    /// through ([`Self::band_legs`]: its floors decide).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn route_region_open(
        &self,
        region: u32,
        time: u32,
        side: Option<i32>,
        objective: bool,
        at: Vec3,
        filter: &RouteFilter,
        legs: &BandLegs,
    ) -> bool {
        (self.region_allowed_from(region, time, side, objective, at) && filter.region_open(region))
            || legs.crosses(&self.base.regions, region)
    }

    /// The way so far of a [`Self::start_route`] search under way
    /// ([`path::Planning::partial`]), with the arguments it started with
    /// (`start`: its start floor).
    pub fn partial_route(
        &self,
        planning: &path::Planning,
        (start, goal): (NodeId, NodeId),
        time: u32,
        side: Option<i32>,
        objective: bool,
        filter: &RouteFilter,
    ) -> Option<Route> {
        let grid = &self.world.grid;
        let at = grid.position(start);
        let legs = self.band_legs(start, goal);
        planning.partial(grid, |node| self.route_floor_open(node, time, side, objective, at, filter, &legs))
    }

    /// A [`Self::start_route`] search goes on: the route, or none, once it
    /// ends; `None` while it goes on. The floors let through must be those
    /// it started with: the same arguments (`start`: its start floor), and
    /// the hazards as they were ([`Hazards::version`]).
    #[allow(clippy::too_many_arguments)]
    #[cfg_attr(test, track_caller)]
    pub fn resume_route(
        &self,
        planning: &mut path::Planning,
        (start, goal): (NodeId, NodeId),
        time: u32,
        side: Option<i32>,
        objective: bool,
        filter: &RouteFilter,
        iters: &mut usize,
    ) -> Option<Option<Route>> {
        #[cfg(test)]
        let _asker = path::slowest::Scope::at(std::panic::Location::caller());
        #[cfg(test)]
        if super::super::intent_counts::stale() {
            super::super::intent_counts::count(super::super::intent_counts::SEARCHES);
        }
        let grid = &self.world.grid;
        let at = grid.position(start);
        let weight = |node| filter.weight(grid, node);
        let legs = self.band_legs(start, goal);
        let ended = planning.resume(
            grid,
            &self.base.regions,
            &self.base.hot,
            |node| self.route_floor_open(node, time, side, objective, at, filter, &legs),
            |region| self.route_region_open(region, time, side, objective, at, filter, &legs),
            &weight,
            iters,
        );
        // [bot CPU] A soft-filtered search that ended over the whole grid with no way, kept for the next ask ([`SoftNoWays`]).
        if let (Some(key), Some(exhausted)) = (SoftNoWays::key(start, goal, filter), planning.take_exhausted()) {
            self.soft_noways.lock().unwrap_or_else(|e| e.into_inner()).keep(key, exhausted);
        }
        ended
    }

    /// [`Self::start_route`] with the floors `crossable` gives open as well
    /// (floors of zones on all match a bot may walk across,
    /// `crossing::crossable`), off another side's spawn area all the same: a
    /// crossing's search, after the plain one found no way or a long one
    /// (`crossing.rs`). Regions are let through but for another side's spawn
    /// area: the floors decide. Every floor is also one `hard` keeps open (the search filter's hard part,
    /// `RouteFilter::hard_open`: the landings this body gave up), as for the plain search ([`Self::crossing_allowed`]).
    #[allow(clippy::too_many_arguments)]
    #[allow(clippy::result_large_err)]
    #[cfg_attr(test, track_caller)]
    pub fn start_crossing(
        &self,
        start: NodeId,
        goal: NodeId,
        time: u32,
        side: Option<i32>,
        objective: bool,
        hard: impl Fn(NodeId) -> bool,
        crossable: impl Fn(NodeId) -> bool,
        reach: mapdata::Reach,
        walks: Option<Arc<mapdata::regions::ShutWalks>>,
        iters: &mut usize,
    ) -> Result<Option<Route>, path::Planning> {
        self.start_crossing_weighted(start, goal, time, side, objective, hard, crossable, None, reach, walks, iters)
    }

    /// [`Self::start_crossing`] with an optional per-floor A* weight (`weight >= 1.0`):
    /// used strictly for `Collect` battery crossings (`CrossBody::battery_hurt`) so motor routing
    /// follows the same low-intensity fringe route as `collect::routed_crossing_on`.
    #[allow(clippy::too_many_arguments)]
    #[allow(clippy::result_large_err)]
    #[cfg_attr(test, track_caller)]
    pub fn start_crossing_weighted(
        &self,
        start: NodeId,
        goal: NodeId,
        time: u32,
        side: Option<i32>,
        objective: bool,
        hard: impl Fn(NodeId) -> bool,
        crossable: impl Fn(NodeId) -> bool,
        weight: Option<&dyn Fn(NodeId) -> f32>,
        reach: mapdata::Reach,
        walks: Option<Arc<mapdata::regions::ShutWalks>>,
        iters: &mut usize,
    ) -> Result<Option<Route>, path::Planning> {
        #[cfg(test)]
        let _asker = path::slowest::Scope::at(std::panic::Location::caller());
        #[cfg(test)]
        if super::super::intent_counts::stale() {
            super::super::intent_counts::count(super::super::intent_counts::SEARCHES);
        }
        let at = self.world.grid.position(start);
        path::plan_start(
            &self.world.grid,
            &self.base.regions,
            &self.base.hot,
            start,
            goal,
            |node| self.crossing_allowed(node, time, side, objective, at, &hard, &crossable),
            |region| self.spawn_ok(self.base.regions.middle(region), side, objective),
            reach,
            weight,
            walks,
            iters,
        )
    }

    /// A [`Self::start_crossing`] search goes on, as
    /// [`Self::resume_route`] (the same arguments, `hard` and `crossable` too).
    #[allow(clippy::too_many_arguments)]
    #[cfg_attr(test, track_caller)]
    pub fn resume_crossing(
        &self,
        planning: &mut path::Planning,
        start: NodeId,
        time: u32,
        side: Option<i32>,
        objective: bool,
        hard: impl Fn(NodeId) -> bool,
        crossable: impl Fn(NodeId) -> bool,
        iters: &mut usize,
    ) -> Option<Option<Route>> {
        self.resume_crossing_weighted(planning, start, time, side, objective, hard, crossable, &|_| 1.0, iters)
    }

    /// A [`Self::start_crossing_weighted`] search goes on with `weight`.
    #[allow(clippy::too_many_arguments)]
    #[cfg_attr(test, track_caller)]
    pub fn resume_crossing_weighted(
        &self,
        planning: &mut path::Planning,
        start: NodeId,
        time: u32,
        side: Option<i32>,
        objective: bool,
        hard: impl Fn(NodeId) -> bool,
        crossable: impl Fn(NodeId) -> bool,
        weight: &dyn Fn(NodeId) -> f32,
        iters: &mut usize,
    ) -> Option<Option<Route>> {
        #[cfg(test)]
        let _asker = path::slowest::Scope::at(std::panic::Location::caller());
        #[cfg(test)]
        if super::super::intent_counts::stale() {
            super::super::intent_counts::count(super::super::intent_counts::SEARCHES);
        }
        let at = self.world.grid.position(start);
        planning.resume(
            &self.world.grid,
            &self.base.regions,
            &self.base.hot,
            |node| self.crossing_allowed(node, time, side, objective, at, &hard, &crossable),
            |region| self.spawn_ok(self.base.regions.middle(region), side, objective),
            weight,
            iters,
        )
    }

    /// A crossing's floors: [`Self::allowed_from`]'s, and those `crossable`
    /// gives off another side's spawn area; every one of them open by `hard` (the search filter's hard part). Before,
    /// `hard` reached the zone floors alone (inside `crossable`): an ordinary floor was open to the crossing whatever the
    /// body had shut, so a jump's landing it gave up was routed onto again by the crossing that follows the plain
    /// search's "no way", and the motor, out of tries at the link, failed it on its first tick, every tick (the bench's
    /// Mamayev Kurgan batteries, seed 3: 1,146 failures of one link by one bot, `drive` setting the crossing's route).
    #[allow(clippy::too_many_arguments)]
    fn crossing_allowed(
        &self,
        node: NodeId,
        time: u32,
        side: Option<i32>,
        objective: bool,
        from: Vec3,
        hard: &impl Fn(NodeId) -> bool,
        crossable: &impl Fn(NodeId) -> bool,
    ) -> bool {
        hard(node) && (self.allowed_from(node, time, side, objective, from) || (crossable(node) && self.spawn_ok(node, side, objective)))
    }

    /// Whether the floors a body on `from` may walk to
    /// ([`Self::allowed_from`]) are at most `max` and walled by zones on all
    /// match: every floor refused at their edge is one only such zones mark
    /// ([`Hazards::only_fixed_at`]), none another side's spawn area or a zone
    /// that switches. A bot that fell or was pushed into such a patch has no
    /// route anywhere (Mamayev Kurgan's fire soft damage, 0.04 a second,
    /// rings 92 floors below a Cut spot).
    pub fn ringed(
        &self,
        from: NodeId,
        time: u32,
        side: Option<i32>,
        objective: bool,
        max: usize,
    ) -> bool {
        self.ringed_for(from, time, side, objective, max, |_| true)
    }

    /// [no-way crossing] [`Self::ringed`] for a body that takes no link onto a floor `open` shuts (the landings of the jumps
    /// and drops it gave up, the team's dead links: `RouteFilter::hard_open`): such a link is no way out of the patch, nor
    /// its wall. Mamayev Kurgan's pit: its ways out of the fire's ring are gap jumps the client does not make from rest; with
    /// them shut the body is ringed, with them open it is not.
    #[allow(clippy::too_many_arguments)]
    pub fn ringed_for(
        &self,
        from: NodeId,
        time: u32,
        side: Option<i32>,
        objective: bool,
        max: usize,
        open: impl Fn(NodeId) -> bool,
    ) -> bool {
        let grid = &self.world.grid;
        let at = grid.position(from);
        let mut seen = std::collections::HashSet::from([from]);
        let mut queue = vec![from];
        let mut walled = false;
        while let Some(n) = queue.pop() {
            for (b, _) in grid.links(n) {
                if seen.contains(&b) || !open(b) {
                    continue;
                }
                if self.allowed_from(b, time, side, objective, at) {
                    if seen.len() >= max {
                        return false;
                    }
                    seen.insert(b);
                    queue.push(b);
                } else if self.hazards.only_fixed_at(b) && self.spawn_ok(b, side, objective) {
                    walled = true;
                } else {
                    return false;
                }
            }
        }
        walled
    }
}
