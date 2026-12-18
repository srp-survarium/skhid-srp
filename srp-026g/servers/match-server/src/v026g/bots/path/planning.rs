//! The search of a route: [`plan`] and its kin, a search over several polls ([`Planning`]), a search known to find no way, and how
//! the last one ended ([`SearchEnd`]).

use mapdata::{NodeId, Search, Vec3, WalkGrid};
use mapdata::regions::{Regions, RouteSearch};

use super::Route;
use super::pull::pull;
#[cfg(test)]
use super::counts::{count, noway_memo, region_refusals, spent};

/// How often at most a bot notes that its searches were dropped (its goal
/// moved on before the search over several polls came to an answer). GUESS:
/// a carrier chasing a moving teammate drops one a second or so; one note in
/// 5 s keeps the log readable and still shows it (`player_bots_stuck.md` §8).
pub(crate) const DROPPED_NOTE_MS: u32 = 5_000;

/// A bot's searches dropped since its last note of them.
#[derive(Debug, Default)]
pub(crate) struct Dropped {
    count: u32,
    noted_at: Option<u32>,
    due: Option<String>,
}

impl Dropped {
    /// Its search under way to `old` was dropped at `time` for a goal at
    /// `new`: a note is due if none was made in the last
    /// [`DROPPED_NOTE_MS`].
    pub(crate) fn dropped(&mut self, time: u32, old: Vec3, new: Vec3) {
        self.count += 1;
        if self.noted_at.is_some_and(|at| time < at + DROPPED_NOTE_MS) {
            return;
        }
        self.due = Some(format!(
            "dropped its route search to {old:?}: the goal moved {:.1} m to {new:?} ({} dropped since the last note)",
            old.distance_xz(new),
            self.count
        ));
        self.noted_at = Some(time);
        self.count = 0;
    }

    /// The note due, once.
    pub(crate) fn take(&mut self) -> Option<String> {
        self.due.take()
    }
}

/// The ground a route is searched on ([`plan_start`], [`Planning::resume`]): the grid, its regions, and its links as the search
/// reads them.
#[derive(Clone, Copy)]
pub(crate) struct Ground<'a> {
    pub(crate) grid: &'a WalkGrid,
    pub(crate) regions: &'a Regions,
    pub(crate) hot: &'a mapdata::grid::HotIndex,
}

/// What a search may take and what it costs, over the floors let through ([`plan_start`]).
pub(crate) struct Limits<'a> {
    /// What the body takes of the grid's own links ([`mapdata::Reach`]).
    pub(crate) reach: mapdata::Reach,
    /// A cost on each floor (at least 1, [`mapdata::SlicedSearch::step`]); none, the plain search.
    pub(crate) weight: Option<&'a dyn Fn(NodeId) -> f32>,
    /// The walk steps shut to it one way ([`mapdata::regions::ShutWalks`]); none, or an empty set, none shut.
    pub(crate) shut: Option<std::sync::Arc<mapdata::regions::ShutWalks>>,
    /// Once-failed match dead-link landings (`DeadLinks::failing_landings`), for the links' bias.
    pub(crate) failing: Option<std::sync::Arc<[(f32, f32, f32)]>>,
}

impl Limits<'_> {
    /// The plain search of a body that takes every link of the grid.
    pub(crate) const FULL: Self = Self { reach: mapdata::Reach::FULL, weight: None, shut: None, failing: None };
}

/// The route from one floor to another, if there is one.
#[cfg(test)]
pub(crate) fn plan(grid: &WalkGrid, from: NodeId, to: NodeId) -> Option<Route> {
    plan_where(grid, from, to, |_| true)
}

/// [`plan`] over the floors `allowed` lets through (an anomaly's, a spawn
/// area's are not): the A* keeps off them, and so do the straight legs.
/// The search covers the whole grid; [`plan_in`] goes by regions.
pub(crate) fn plan_where(
    grid: &WalkGrid,
    from: NodeId,
    to: NodeId,
    allowed: impl Fn(NodeId) -> bool,
) -> Option<Route> {
    plan_where_reaching(grid, from, to, allowed, mapdata::Reach::FULL)
}

/// [S6] [`plan_where`] for a body that may take less than the grid's own links (`reach`, [`mapdata::Reach`]).
pub(crate) fn plan_where_reaching(
    grid: &WalkGrid,
    from: NodeId,
    to: NodeId,
    allowed: impl Fn(NodeId) -> bool,
    reach: mapdata::Reach,
) -> Option<Route> {
    #[cfg(test)]
    let started_cpu = super::super::cpu_time::thread();
    let path = grid.path_where_reaching(from, to, &allowed, reach);
    #[cfg(test)]
    let _ = spent(started_cpu);
    let path = path?;
    Some(pull(grid, path, allowed, None))
}

/// [`plan_where`] toward a goal that may have no way to it: the route there, or else the route to the floor the search
/// reached nearest the goal (by its heuristic, [`mapdata::SlicedSearch::partial`]): the way toward the goal as far as the
/// allowed floors go. A goal is shut off by more than the bots' own limits: a floor inside a closed prop, a raised spawn
/// left by a drop that no way climbs. None only where the search cannot start (a floor out of the grid, the ends in
/// pieces of the grid no link joins). Where the goal has a way, the route is [`plan_where`]'s: the same search.
pub(crate) fn plan_toward_where(
    grid: &WalkGrid,
    from: NodeId,
    to: NodeId,
    allowed: impl Fn(NodeId) -> bool,
) -> Option<Route> {
    let path = match grid.start_search_reaching(from, to, usize::MAX, mapdata::Reach::FULL) {
        Err(Search::Found(path)) => path,
        Err(Search::NoWay | Search::TooFar) => return None,
        Ok(mut search) => {
            let mut iters = usize::MAX;
            match search.step(grid, &allowed, |_| 1.0, &mut iters).expect("an unbounded step ends the search") {
                Search::Found(path) => path,
                Search::NoWay | Search::TooFar => search.partial(grid),
            }
        }
    };
    Some(pull(grid, path, allowed, None))
}

/// [`plan_where`] by `regions` first ([`Regions::route_search`]): a goal
/// with no way is known at once, and a way is searched in a corridor of
/// the grid, not the whole of it. `region_ok` shuts a region whose floors
/// `allowed` shuts (the tactics' labels make them agree).
#[cfg(test)]
pub(crate) fn plan_in(
    ground: Ground<'_>,
    from: NodeId,
    to: NodeId,
    allowed: impl Fn(NodeId) -> bool,
    region_ok: impl Fn(u32) -> bool,
) -> Option<Route> {
    let mut iters = usize::MAX;
    match plan_start(ground, from, to, allowed, region_ok, Limits::FULL, &mut iters) {
        Ok(route) => route,
        Err(_) => unreachable!("an unbounded search ends"),
    }
}

/// A [`plan_in`] under way ([`plan_start`]), as Detour's sliced path
/// queries: it goes on in [`Planning::resume`].
pub(crate) struct Planning {
    search: RouteSearch,
    /// Its floors are weighed (a cost search, `RouteFilter::weight`): its
    /// route is pulled straight over floors of weight 1 only ([`finish`]).
    /// Set once, at its start: [`Self::resume`] reads the weight it is given
    /// only then.
    weighted: bool,
    /// [CPU] Its floor test's answers so far ([`FloorTests`]).
    tested: FloorTests,
    /// [CPU hot paths] Its open list, a radix heap ([`mapdata::grid::HotOpen`]), kept across slices.
    queue: PooledOpen,
    /// [bot CPU] Ended over the whole grid with no way, every floor it may walk tried: its floor tests ([`Exhausted`]), for
    /// [`Self::take_exhausted`].
    exhausted: Option<Exhausted>,
    /// [held fail-fast] The walk steps shut to it, one way ([`mapdata::regions::ShutWalks`]): every slice and its pull keep off them.
    shut: Option<std::sync::Arc<mapdata::regions::ShutWalks>>,
    /// Once-failed match dead-link landings (`DeadLinks::failing_landings`), passed to runtime `LinkBias` on every slice.
    failing: Option<std::sync::Arc<[(f32, f32, f32)]>>,
    #[cfg(test)]
    us: f64,
    #[cfg(test)]
    cpu_us: f64,
    #[cfg(test)]
    slices: u64,
}

/// [`plan_in`] for a body that may take less than the grid's own links ([`Limits`]), for at most `iters` floors expanded (taken off it): the
/// route, or none, once the search ends within them; else the search,
/// to go on with the same `allowed`, `region_ok` and `weight`. A search
/// that ends within them gives what [`plan_in`] gives.
// The Err is the search under way, which the bot keeps: not an error to box.
#[allow(clippy::result_large_err)]
pub(crate) fn plan_start(
    ground: Ground<'_>,
    from: NodeId,
    to: NodeId,
    allowed: impl Fn(NodeId) -> bool,
    region_ok: impl Fn(u32) -> bool,
    limits: Limits<'_>,
    iters: &mut usize,
) -> Result<Option<Route>, Planning> {
    plan_start_keeping(ground, from, to, allowed, region_ok, limits, iters).0
}

/// [`plan_start`], with its [`Exhausted`] when the search ended within this slice over the whole grid with no way. A search
/// with steps shut ([`Limits::shut`]) keeps no
/// [`Exhausted`]: its floor tests do not say what its shut steps took out.
#[allow(clippy::result_large_err)]
pub(crate) fn plan_start_keeping(
    ground: Ground<'_>,
    from: NodeId,
    to: NodeId,
    allowed: impl Fn(NodeId) -> bool,
    region_ok: impl Fn(u32) -> bool,
    limits: Limits<'_>,
    iters: &mut usize,
) -> (Result<Option<Route>, Planning>, Option<Exhausted>) {
    let Ground { grid, regions, .. } = ground;
    let Limits { reach, weight, shut, failing } = limits;
    let shut = shut.filter(|shut| !shut.shut_walks_none());
    let failing = failing.filter(|f| !f.is_empty());
    #[cfg(test)]
    let (started, started_cpu) = (std::time::Instant::now(), super::super::cpu_time::thread());
    match regions.start_route_search_reaching(grid, from, to, &allowed, &region_ok, usize::MAX, reach) {
        Err((found, _stage)) => {
            #[cfg(test)]
            {
                let cpu_us = spent(started_cpu);
                count(&found, _stage, started.elapsed().as_secs_f64() * 1e6, cpu_us, 0, 1);
                region_refusals::count(grid, from, to, &allowed, &found);
            }
            (Ok(answered_before_search(grid, found, allowed, weight, shut.as_deref())), None)
        }
        Ok(search) => {
            let mut planning = Planning {
                search,
                weighted: weight.is_some(),
                tested: FloorTests::new(grid.len()),
                queue: PooledOpen::take(),
                exhausted: None,
                shut,
                failing,
                #[cfg(test)]
                us: started.elapsed().as_secs_f64() * 1e6,
                #[cfg(test)]
                cpu_us: spent(started_cpu),
                #[cfg(test)]
                slices: 0,
            };
            match planning.resume(ground, allowed, region_ok, weight.unwrap_or(&|_| 1.0), iters) {
                Some(route) => {
                    let exhausted = planning.take_exhausted();
                    (Ok(route), exhausted)
                }
                None => (Err(planning), None),
            }
        }
    }
}

/// A search the regions (or the goal's links in) answered before a floor was searched: its route, and the ends as such.
fn answered_before_search(
    grid: &WalkGrid,
    found: Search,
    allowed: impl Fn(NodeId) -> bool,
    weight: Option<&dyn Fn(NodeId) -> f32>,
    shut: Option<&mapdata::regions::ShutWalks>,
) -> Option<Route> {
    let ended = finish(grid, found, allowed, weight, shut);
    // Answered before a floor was searched: the regions (or the goal's links in) rule the way out.
    if ended.is_none() {
        LAST_END.with(|e| e.set(Some(SearchEnd::Regions)));
        END_SINCE_MARK.with(|e| e.set(Some(SearchEnd::Regions)));
    }
    ended
}

/// [bot CPU] A search's start answered by one that ended over the whole grid with no way (`known`, [`Exhausted`]): the
/// regions' checks before a floor is searched run as [`plan_start`] runs them (their answer, as theirs); past them the
/// search would be the one that ended, floor for floor, so it ends the same: no way over the allowed floors, with no floor
/// searched. The caller holds that the floor test gives every floor `known` tested the same answer ([`Exhausted::holds`]).
pub(crate) fn plan_start_known(
    ground: Ground<'_>,
    from: NodeId,
    to: NodeId,
    allowed: impl Fn(NodeId) -> bool,
    region_ok: impl Fn(u32) -> bool,
    reach: mapdata::Reach,
    known: &Exhausted,
) -> Option<Route> {
    let Ground { grid, regions, .. } = ground;
    match regions.start_route_search_reaching(grid, from, to, &allowed, &region_ok, usize::MAX, reach) {
        Err((found, _stage)) => {
            #[cfg(test)]
            region_refusals::count(grid, from, to, &allowed, &found);
            answered_before_search(grid, found, allowed, None, None)
        }
        Ok(_) => {
            #[cfg(test)]
            noway_memo::count(noway_memo::HITS, 1);
            #[cfg(test)]
            noway_memo::count(noway_memo::FLOORS_SAVED, known.floors as u64);
            let _ = known;
            finish(grid, Search::NoWay, allowed, None, None)
        }
    }
}

/// [bot CPU] A search that ended over the whole grid with no way, every floor it may walk tried (`Search::NoWay` in
/// `Stage::Whole`): its floor test's answers on every floor it tested ([`FloorTests`]) and the floors it expanded. The floors
/// it reached from its start are closed under its links and its test, and the goal is not among them: the same search
/// (start, goal, reach, no weight) whose floor test gives each of these floors the same answer tests the same floors, expands
/// the same ones, and ends the same ([`Self::holds`]).
pub(crate) struct Exhausted {
    answers: Box<[(NodeId, bool)]>,
    #[cfg_attr(not(test), expect(dead_code, reason = "the tests and the bench read it"))]
    floors: usize,
}

impl Exhausted {
    /// Whether `allowed` gives every floor this search tested the answer it gave.
    pub(crate) fn holds(&self, allowed: impl Fn(NodeId) -> bool) -> bool {
        self.answers.iter().all(|&(node, open)| allowed(node) == open)
    }
}

/// [bot CPU] A search's start whose way is proven not to exist (`Tactics::never_open_no_way`): the regions' checks before a
/// floor is searched run as [`plan_start`] runs them (their answer, as theirs); past them the search would expand floors until
/// none is left and end with no way over the allowed floors, so it ends so here, with no floor searched.
pub(crate) fn plan_start_proven_no_way(
    ground: Ground<'_>,
    from: NodeId,
    to: NodeId,
    allowed: impl Fn(NodeId) -> bool,
    region_ok: impl Fn(u32) -> bool,
    reach: mapdata::Reach,
) -> Option<Route> {
    let Ground { grid, regions, .. } = ground;
    match regions.start_route_search_reaching(grid, from, to, &allowed, &region_ok, usize::MAX, reach) {
        Err((found, _stage)) => answered_before_search(grid, found, allowed, None, None),
        Ok(_) => finish(grid, Search::NoWay, allowed, None, None),
    }
}

/// [bot traps] Whether [`plan_start`]'s search, run to its end, finds a way: the search alone. No route is made of it, so
/// none is pulled straight (a pull spends the thread's walk ticks, `mapdata::set_pull_walk_budget`, which the poll's routes
/// share: a check that pulled its route changed other bots' routes), and no end is left for the log's line ([`last_end`]).
/// The plain search (no weight): a weight changes which way is found, never whether one is. Counted as a search for the
/// bench.
pub(crate) fn way_exists(
    ground: Ground<'_>,
    from: NodeId,
    to: NodeId,
    allowed: impl Fn(NodeId) -> bool,
    region_ok: impl Fn(u32) -> bool,
    reach: mapdata::Reach,
    shut: Option<&mapdata::regions::ShutWalks>,
) -> bool {
    let Ground { grid, regions, hot } = ground;
    #[cfg(test)]
    let (started, started_cpu) = (std::time::Instant::now(), super::super::cpu_time::thread());
    let (found, _stage, _expanded) =
        match regions.start_route_search_reaching(grid, from, to, &allowed, &region_ok, usize::MAX, reach) {
            Err((found, stage)) => (found, stage, 0),
            Ok(mut search) => {
                let tested = FloorTests::new(grid.len());
                let allowed = tested.kept(&allowed);
                let mut queue = PooledOpen::take();
                let mut iters = usize::MAX;
                let (found, stage) = search
                    .step_hot(regions, grid, hot, &mut queue.0, &allowed, region_ok, |_| 1.0, shut, None, &mut iters)
                    .expect("an unbounded search ends");
                (found, stage, search.expanded() as u64)
            }
        };
    #[cfg(test)]
    count(&found, _stage, started.elapsed().as_secs_f64() * 1e6, spent(started_cpu), _expanded, 1);
    matches!(found, Search::Found(_))
}

/// Pooled backing buffers for [`FloorTests`]: always all-zero when parked in the thread-local pool.
struct FloorTestsBuf {
    words: Vec<std::cell::Cell<u64>>,
    touched: Vec<u32>,
}

const FLOOR_TESTS_POOL_MAX: usize = 4;

thread_local! {
    static FLOOR_TESTS_POOL: std::cell::RefCell<Vec<FloorTestsBuf>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// [CPU] A search's floor test (`allowed`), asked once a floor for the search's life: two bits a floor (asked, open). The
/// grid's search tests a floor at every link into it until it is closed (`mapdata::SlicedSearch::step`), several times a
/// floor with the same answer, and the bots' tests (`Tactics::route_floor_open`: the hazards, the spawn areas, the
/// filter's shut landings and floors) were a fifth of the searches' CPU (16-26 % on the gate bench's maps of 2026-11-23).
/// The answers are the test's own: a search's `allowed` lets through the same floors at every slice ([`plan_start`]), so
/// a kept answer is the one it would give again.
///
/// Backed by a thread-local pool with touched-word zeroing on drop so each search avoids allocating and zeroing 60-125 KB.
pub(super) struct FloorTests {
    words: Vec<std::cell::Cell<u64>>,
    /// Active word count for the current grid (`floors.div_ceil(32)`).
    len: usize,
    /// Indices in `0..len` whose word transitioned from `0` to non-zero (unique).
    touched: std::cell::RefCell<Vec<u32>>,
}

impl FloorTests {
    /// None asked yet, for a grid of `floors` floors.
    pub(super) fn new(floors: usize) -> Self {
        let len = floors.div_ceil(32);
        if len == 0 {
            return Self {
                words: Vec::new(),
                len: 0,
                touched: std::cell::RefCell::new(Vec::new()),
            };
        }
        let pooled = FLOOR_TESTS_POOL
            .try_with(|pool| pool.try_borrow_mut().ok().and_then(|mut p| p.pop()))
            .ok()
            .flatten();
        let (mut words, touched) = match pooled {
            Some(buf) => (buf.words, buf.touched),
            None => (Vec::new(), Vec::new()),
        };
        if words.len() < len {
            words.resize_with(len, || std::cell::Cell::new(0));
        }
        Self {
            words,
            len,
            touched: std::cell::RefCell::new(touched),
        }
    }

    /// The floors asked, with their answers, in floor order.
    pub(super) fn answers(&self) -> impl Iterator<Item = (NodeId, bool)> {
        let mut touched = self.touched.borrow().clone();
        touched.sort_unstable();
        let mut out = Vec::with_capacity(touched.len() * 4);
        for w in touched {
            let word = self.words[w as usize].get();
            for k in 0..32u32 {
                let bits = word >> (k * 2);
                if bits & 1 != 0 {
                    out.push((w * 32 + k, bits & 2 != 0));
                }
            }
        }
        out.into_iter()
    }

    /// Whether `node` was asked and found open: a floor the search reached.
    fn open(&self, node: NodeId) -> bool {
        self.words[..self.len].get(node as usize / 32).is_some_and(|word| (word.get() >> ((node % 32) * 2)) & 3 == 3)
    }

    /// `allowed`, with each floor's answer kept the first time it is asked (a floor past the grid's, asked each time).
    pub(super) fn kept<'a>(&'a self, allowed: &'a impl Fn(NodeId) -> bool) -> impl Fn(NodeId) -> bool + 'a {
        move |node| {
            let idx = node as usize / 32;
            let Some(word) = self.words[..self.len].get(idx) else {
                return allowed(node);
            };
            let shift = (node % 32) * 2;
            let cur = word.get();
            let bits = cur >> shift;
            if bits & 1 != 0 {
                return bits & 2 != 0;
            }
            let open = allowed(node);
            if cur == 0 {
                self.touched.borrow_mut().push(idx as u32);
            }
            word.set(cur | (1 | u64::from(open) << 1) << shift);
            open
        }
    }
}

/// [CPU] A search's open list ([`mapdata::grid::HotOpen`]) from a thread-local pool, given back when the search ends: a
/// search's radix heap grows its 65 buckets afresh otherwise (an allocation each time a bucket outgrows its room, the most
/// a search held freed at its end). Taken out cleared ([`mapdata::grid::HotOpen::hot_clear`]): no key, no side key, the
/// last key 0, the state [`mapdata::grid::HotOpen::hot_open_empty`] makes, only the buckets' memory kept. The order of the
/// keys popped is the keys' own (they are unique, [`mapdata::grid::HotOpen`]), so a pooled list pops what a new one pops.
struct PooledOpen(mapdata::grid::HotOpen);

/// The open lists kept for the next searches, a thread.
const HOT_OPEN_POOL_MAX: usize = 2;

thread_local! {
    static HOT_OPEN_POOL: std::cell::RefCell<Vec<mapdata::grid::HotOpen>> = const { std::cell::RefCell::new(Vec::new()) };
}

impl PooledOpen {
    /// An empty open list: a pooled one cleared, else a new one.
    fn take() -> Self {
        let pooled = HOT_OPEN_POOL.try_with(|pool| pool.try_borrow_mut().ok().and_then(|mut p| p.pop())).ok().flatten();
        Self(match pooled {
            Some(mut open) => {
                open.hot_clear();
                open
            }
            None => mapdata::grid::HotOpen::hot_open_empty(),
        })
    }
}

impl Drop for PooledOpen {
    fn drop(&mut self) {
        let open = std::mem::replace(&mut self.0, mapdata::grid::HotOpen::hot_open_empty());
        let _ = HOT_OPEN_POOL.try_with(|pool| {
            if let Ok(mut pool) = pool.try_borrow_mut()
                && pool.len() < HOT_OPEN_POOL_MAX
            {
                pool.push(open);
            }
        });
    }
}

impl Drop for FloorTests {
    fn drop(&mut self) {
        if self.words.is_empty() {
            return;
        }
        let mut touched = std::mem::take(self.touched.get_mut());
        for &idx in &touched {
            self.words[idx as usize].set(0);
        }
        touched.clear();
        let words = std::mem::take(&mut self.words);
        let _ = FLOOR_TESTS_POOL.try_with(|pool| {
            if let Ok(mut pool) = pool.try_borrow_mut()
                && pool.len() < FLOOR_TESTS_POOL_MAX
            {
                pool.push(FloorTestsBuf { words, touched });
            }
        });
    }
}

impl Planning {
    /// Goes on for at most `iters` floors expanded (taken off it): the
    /// route, or none, once the search ends; `None` while it goes on.
    /// `weight`: the filter's (`RouteFilter::weight`), read only by a search
    /// that started weighed, so a plain search stays plain whatever it is.
    pub(crate) fn resume(
        &mut self,
        ground: Ground<'_>,
        allowed: impl Fn(NodeId) -> bool,
        region_ok: impl Fn(u32) -> bool,
        weight: &dyn Fn(NodeId) -> f32,
        iters: &mut usize,
    ) -> Option<Option<Route>> {
        let Ground { grid, regions, hot } = ground;
        let weight = self.weighted.then_some(weight);
        #[cfg(test)]
        let (started, started_cpu) = (std::time::Instant::now(), super::super::cpu_time::thread());
        let allowed = self.tested.kept(&allowed);
        // The plain search keeps its own loop (no call through the weight).
        let bias = mapdata::grid::LinkBias::link_bias_with_failing(self.failing.as_deref().unwrap_or(&[]));
        let ended = match weight {
            Some(w) => self.search.step_hot(regions, grid, hot, &mut self.queue.0, &allowed, region_ok, w, self.shut.as_deref(), Some(&bias), iters),
            None => self.search.step_hot(regions, grid, hot, &mut self.queue.0, &allowed, region_ok, |_| 1.0, self.shut.as_deref(), Some(&bias), iters),
        };
        #[cfg(test)]
        {
            self.us += started.elapsed().as_secs_f64() * 1e6;
            self.cpu_us += spent(started_cpu);
            self.slices += 1;
        }
        let (found, stage) = ended?;
        #[cfg(test)]
        count(
            &found,
            stage,
            self.us,
            self.cpu_us,
            self.search.expanded() as u64,
            self.slices,
        );
        let exhaustive = matches!(found, Search::NoWay) && matches!(stage, mapdata::regions::Stage::Whole) && self.shut.is_none();
        let route = finish(grid, found, allowed, weight, self.shut.as_deref());
        if exhaustive {
            let answers: Box<[(NodeId, bool)]> = self.tested.answers().collect();
            self.exhausted = Some(Exhausted { answers, floors: self.search.expanded() });
        }
        Some(route)
    }

    /// [shut links] Whether the search reached `node`: its floor test asked it and let it through (a floor a link into it
    /// was tried at; a search that ended with no way expanded every such floor).
    pub(crate) fn reached(&self, node: NodeId) -> bool {
        self.tested.open(node)
    }

    /// [bot CPU] The search's [`Exhausted`], once it ended over the whole grid with no way (taken).
    pub(crate) fn take_exhausted(&mut self) -> Option<Exhausted> {
        self.exhausted.take()
    }

    /// The way so far toward the goal, pulled straight, as Detour's
    /// partial paths: a body heads that way while the search goes on.
    /// None till a floor past the start was expanded.
    pub(crate) fn partial(&self, grid: &WalkGrid, allowed: impl Fn(NodeId) -> bool) -> Option<Route> {
        let path = self.search.partial(grid)?;
        (path.nodes.len() >= 2).then(|| pull(grid, path, allowed, self.shut.as_deref()))
    }
}

/// [owner-5] How the last route search on this thread ended without a way: read at once by the caller that ran the search
/// ([`last_end`]), for the log's "no way" line (`nav_log::Kind::Route`). [bot traps] And by a decision: an end that is
/// [`Self::exhaustive`] puts the goal on cool-down (`unreachable::note` after a search that ended in the poll's queue, and
/// `unreachable::after_drive` by [`end_since_mark`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SearchEnd {
    /// A way was found.
    Found,
    /// No way over the floors the filter lets through (the search ran out of floors).
    NoWay,
    /// The search's budget of floors ran out first.
    Budget,
    /// Answered without a floor searched: the regions, or no allowed floor links into the goal.
    Regions,
    /// [bot traps] Out of a floor it may not stand on, no way out: the escape's flood found none and the zones' exit field has none
    /// from the floor (`Tactics::escape_way`), so no goal is reached from there ([`mark_no_exit`]).
    NoExit,
}

impl SearchEnd {
    fn of(found: &Search) -> Self {
        match found {
            Search::Found(_) => Self::Found,
            Search::NoWay => Self::NoWay,
            Search::TooFar => Self::Budget,
        }
    }

    /// [bot traps] Every floor the search's filter lets through from its start was tried, or the regions answered at once: the
    /// same search from there ends the same.
    pub(crate) fn exhaustive(self) -> bool {
        matches!(self, Self::NoWay | Self::Regions | Self::NoExit)
    }

    /// [goal check] A word for the bench's rows.
    #[cfg(test)]
    pub(crate) fn short(self) -> &'static str {
        match self {
            Self::Found => "found",
            Self::NoWay => "no way",
            Self::Budget => "budget",
            Self::Regions => "regions",
            Self::NoExit => "no exit",
        }
    }

    pub(crate) fn word(self) -> &'static str {
        match self {
            Self::Found => "found",
            Self::NoWay => "no way over the allowed floors",
            Self::Budget => "the search's budget ran out",
            Self::Regions => "the regions rule it out",
            Self::NoExit => "no way out of the zones from its floor",
        }
    }
}

thread_local! {
    pub(super) static LAST_END: std::cell::Cell<Option<SearchEnd>> = const { std::cell::Cell::new(None) };
    /// [bot traps] The same, kept apart from [`LAST_END`] (whose readers take it): [`mark_ends`], [`end_since_mark`].
    pub(super) static END_SINCE_MARK: std::cell::Cell<Option<SearchEnd>> = const { std::cell::Cell::new(None) };
}

/// [bot traps] Forgets the searches ended so far on this thread: [`end_since_mark`] reads only those that end after.
pub(crate) fn mark_ends() {
    END_SINCE_MARK.with(|e| e.set(None));
}

/// [bot traps] How the last route search that ended on this thread since [`mark_ends`] ended (none: none ended).
pub(crate) fn end_since_mark() -> Option<SearchEnd> {
    END_SINCE_MARK.with(std::cell::Cell::take)
}

/// [`end_since_mark`] read and left in place, for the bench's rows: the decision still finds it.
#[cfg(test)]
pub(crate) fn peek_end_since_mark() -> Option<SearchEnd> {
    END_SINCE_MARK.with(std::cell::Cell::get)
}

/// [bot traps] The escape found no way out of the floor the bot may not stand on ([`SearchEnd::NoExit`]): the drive's proof for
/// [`end_since_mark`], as a search's end would be.
pub(crate) fn mark_no_exit() {
    END_SINCE_MARK.with(|e| e.set(Some(SearchEnd::NoExit)));
}

/// [bot traps] How the searches so far on this thread ended ([`last_end`], [`end_since_mark`]), kept by [`ends_kept`] while a
/// crossing's search runs and put back by [`EndsKept::put_back`]: a crossing found and refused is not the plain search's
/// failure, which stays the proof of a no-way (the plain search's own end: exhaustive or not).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use]
pub(crate) struct EndsKept {
    last: Option<SearchEnd>,
    marked: Option<SearchEnd>,
}

/// [bot traps] The ends so far, kept (read, not taken): [`EndsKept`].
pub(crate) fn ends_kept() -> EndsKept {
    EndsKept { last: LAST_END.with(std::cell::Cell::get), marked: END_SINCE_MARK.with(std::cell::Cell::get) }
}

impl EndsKept {
    /// Puts the kept ends back: the searches since read as not run.
    pub(crate) fn put_back(self) {
        LAST_END.with(|e| e.set(self.last));
        END_SINCE_MARK.with(|e| e.set(self.marked));
    }
}

/// [owner-5] How the last route search on this thread ended ([`SearchEnd`]), taken (the next read is the next search's).
pub(crate) fn last_end() -> Option<SearchEnd> {
    LAST_END.with(std::cell::Cell::take)
}

/// The route of a search that ended. A weighed search's path is pulled
/// straight only across floors of weight 1 or its own: a line pulled across
/// a costly floor it went round would undo the way round.
pub(super) fn finish(
    grid: &WalkGrid,
    found: Search,
    allowed: impl Fn(NodeId) -> bool,
    weight: Option<&dyn Fn(NodeId) -> f32>,
    shut: Option<&mapdata::regions::ShutWalks>,
) -> Option<Route> {
    LAST_END.with(|e| e.set(Some(SearchEnd::of(&found))));
    END_SINCE_MARK.with(|e| e.set(Some(SearchEnd::of(&found))));
    match (found, weight) {
        (Search::Found(path), None) => Some(pull(grid, path, allowed, shut)),
        (Search::Found(path), Some(w)) => {
            let own: std::collections::HashSet<NodeId> = path.nodes.iter().copied().collect();
            Some(pull(grid, path, |n| allowed(n) && (w(n) <= 1.0 || own.contains(&n)), shut))
        }
        (Search::NoWay | Search::TooFar, _) => None,
    }
}
