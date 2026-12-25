use super::side::{Crew, Scope};
use super::side_states::SideStates;
use super::tactics::Access;
use super::{Bot, Bots, MATCHES_WITH_BOTS, MatchView, NodeId, Place, RouteFilter, Vec3, crossing, path};

/// A goal no way was found to is not planned to again for this long, ms.
pub(super) const NO_WAY_RETRY_MS: u32 = 500;

/// How long the plays leave a goal no way was found to (`Bot::no_ways`):
/// a zone on a timer may open meanwhile, and the bot does something else.
pub(super) const NO_WAY_KEEP_MS: u32 = 20_000;

/// How long the whole team leaves a goal one of its bots proved no way to
/// (`CrewGround::no_ways`): in the owner's match of 2026-10-16 all six
/// bots tried one battery 183 times, each learning on its own, for 20 s.
/// A pocket that zones on all match close is left for the match anyway
/// (`Ctx::reachable`); this is for the rest (a switching zone's, a spawn
/// area's).
pub(super) const TEAM_NO_WAY_KEEP_MS: u32 = 60_000;

/// Grid searches a poll may make for all the match's bots: a search costs
/// up to tens of ms on the host, and the match loop is the server's one
/// thread. A bot left without one plans at its next tick, its old route
/// meanwhile. The floors they expand are bounded too
/// ([`tuning::ThinkTuning::search_floors_per_poll`], [`Searching`]).
const SEARCHES_PER_POLL: u32 = 2;

/// A poll's route searches for the bots' drive, as Detour's crowd runs its
/// path queue: at most [`SEARCHES_PER_POLL`] searches and `floors` floors
/// expanded a poll. A search that runs past its floors is left under way
/// and goes on first at the next polls, its bot walking the way so far; while
/// its lane holds as many as it may ([`Self::cap`]), no other search of the
/// lane starts. The floors are counted, not timed, so the bots stay
/// deterministic. (The plays' own route questions, such as
/// `Tactics::route`, are not drawn from it.)
///
/// The one owner of the drive's budget: a search starts only through
/// [`Self::grant`], goes on only through [`Self::resume`], and the floors it
/// spends are booked when its [`Grant`] drops. The poll's searches are the
/// match's, shared by crew ([`Crew`]): a lane a crew, two where two teams
/// play, one where every player is alone. The bots go in turn by lane, one of
/// each, the lane after the one of the last grant first, and each lane round
/// robin from the bot after its last served one (a bot that keeps asking is
/// served within its crew's size of grants); the floors are each lane's by its
/// crew's living bots (a crew's costly searches starve only its own bots), a
/// lane whose bots have all gone lending the rest to the others. The lanes
/// together never hold more searches under way than a poll has searches, so
/// each of them goes on at every poll's start, and again after the poll's bots
/// with what the lanes left: no lane holds another back.
pub(super) struct Searching {
    /// The poll's searches left (the match's).
    left: u32,
    /// A lane a crew of the match, by [`Crew::index`]. None before the match's first poll, which makes them
    /// ([`Self::new_poll`]).
    lanes: Vec<Lane>,
    /// The lane that goes first (the one after the lane of the last grant): its place in `lanes`.
    first: usize,
}

/// A crew's part of a fair queue.
struct Lane {
    /// Its floors left this poll.
    floors: usize,
    /// Its searches under way, the oldest first, at most [`Searching::cap`].
    under_way: Vec<Pending>,
    /// The place after its last served bot: its round robin goes on there.
    cursor: usize,
    /// Whether its bots have all gone this poll (its rest is the other lanes').
    going: Going,
    /// The bench's: a bot of it wanted a search this poll and had none.
    #[cfg(test)]
    starved: bool,
}

impl Lane {
    fn new() -> Self {
        Self {
            floors: 0,
            under_way: Vec::new(),
            cursor: 0,
            going: Going::Going,
            #[cfg(test)]
            starved: false,
        }
    }
}

/// Whether a lane's bots still go this poll.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Going {
    Going,
    Done,
}

/// The bench's counts of the queue, by crew (`tests/tallies/owner/search_queue.rs`):
/// - searches granted (started on a grant), bot ticks starved (a search wanted and none to be had), floors spent
///   (by the lane of the search's bot, each slice), the polls a bot waited before its search (their sum, and the
///   grants after a wait);
/// - floors handed over (drawn from another lane's rest once its bots had all gone); floors left idle at a poll's
///   end while the lane had a starved bot or a search under way;
/// - searches under way dropped: their goal moved, the hazards changed, their bot left;
/// - drive ticks walked on a search's way so far (a partial route); unstick jumps, and those within 5 s of walking a
///   partial route;
/// - floors overdrawn: spent past a grant by a search with floors of its own (K1's whole-route search,
///   `ThreatTuning::whole_route_floors`), booked to the poll; and those past every lane's floors (past the poll's cap).
#[cfg(test)]
pub(super) mod queue {
    use std::cell::Cell;

    use super::super::side::Crew;

    pub(crate) const GRANTED: usize = 0;
    pub(crate) const STARVED: usize = 1;
    pub(super) const FLOORS: usize = 2;
    pub(crate) const WAITED_POLLS: usize = 3;
    pub(crate) const WAITED: usize = 4;
    pub(super) const HANDED_OVER: usize = 5;
    pub(super) const IDLE_WITH_DEMAND: usize = 6;
    pub(super) const DROPPED_MOVED: usize = 7;
    pub(super) const DROPPED_HAZARDS: usize = 8;
    pub(super) const DROPPED_GONE: usize = 9;
    pub(crate) const PARTIAL_TICKS: usize = 10;
    pub(crate) const UNSTICKS: usize = 11;
    pub(crate) const UNSTICKS_PARTIAL: usize = 12;
    pub(super) const OVERDRAWN: usize = 13;
    pub(super) const OVER_POLL: usize = 14;
    pub(crate) const NAMES: [&str; 15] = [
        "granted",
        "starved",
        "floors",
        "waited_polls",
        "waited",
        "handed_over",
        "idle_with_demand",
        "dropped_moved",
        "dropped_hazards",
        "dropped_gone",
        "partial_ticks",
        "unsticks",
        "unsticks_partial",
        "overdrawn",
        "over_poll",
    ];
    /// An unstick jump within this of walking a partial route counts as on one, ms.
    pub(crate) const PARTIAL_RECENT_MS: u32 = 5_000;

    thread_local! {
        static COUNTS: Cell<[[u64; 15]; Crew::MOST]> = const { Cell::new([[0; 15]; Crew::MOST]) };
    }

    /// `n` of count `what` for a bot of `crew` (the bench's probe).
    pub(crate) fn add(crew: Crew, what: usize, n: u64) {
        add_at(crew.index(), what, n);
    }

    /// `n` of count `what` for the lane at `lane` (its place in `Searching::lanes`, its crew's index).
    pub(super) fn add_at(lane: usize, what: usize, n: u64) {
        COUNTS.with(|c| {
            let mut all = c.get();
            all[lane][what] += n;
            c.set(all);
        });
    }

    /// The counts so far, by crew.
    pub(crate) fn counted() -> [[u64; 15]; Crew::MOST] {
        COUNTS.with(Cell::get)
    }
}

/// Before the match's first poll: no lane, nothing to start.
impl Default for Searching {
    fn default() -> Self {
        Self { left: SEARCHES_PER_POLL, lanes: Vec::new(), first: 0 }
    }
}

/// A search granted on a [`Searching`]: the floors it may expand
/// ([`Self::floors`], spent as the search runs); left under way with
/// [`Self::leave_under_way`]. When it drops, what it spent is taken off its
/// lane's floors first, then the other lanes'.
pub(super) struct Grant<'a> {
    searching: &'a mut Searching,
    /// Its lane: its place in `Searching::lanes`.
    lane: usize,
    lent: usize,
    pub(super) floors: usize,
    /// Floors spent past `floors` by a search with a budget of its own
    /// ([`Overdraft::spend`]), booked when it drops with the rest.
    pub(super) overdraft: Overdraft,
    /// The search it leaves under way, put in its lane when it drops: a grant leaves one at most.
    leaves: Option<Box<Pending>>,
}

/// Floors a grant's search spent past what the grant lent it.
#[derive(Default)]
pub(super) struct Overdraft(usize);

impl Overdraft {
    /// `spent` floors of a search with its own budget: off `floors` first,
    /// the rest past the grant.
    pub(super) fn spend(&mut self, floors: &mut usize, spent: usize) {
        let own = spent.min(*floors);
        *floors -= own;
        self.0 += spent - own;
    }
}

impl Grant<'_> {
    /// Its search goes on at the next polls, in its lane (the newest there, once the grant drops).
    pub(super) fn leave_under_way(&mut self, pending: Pending) {
        self.leaves = Some(Box::new(pending));
    }
}

impl Drop for Grant<'_> {
    fn drop(&mut self) {
        let spent = self.lent - self.floors.min(self.lent) + self.overdraft.0;
        let own = self.lane;
        #[cfg(test)]
        {
            queue::add_at(own, queue::FLOORS, spent as u64);
            queue::add_at(own, queue::OVERDRAWN, self.overdraft.0 as u64);
        }
        let lanes = &mut self.searching.lanes;
        let from_own = spent.min(lanes[own].floors);
        lanes[own].floors -= from_own;
        // The rest off the other lanes in lane order, whether their bots have all gone or not.
        let mut rest = spent - from_own;
        for (_, lane) in lanes.iter_mut().enumerate().filter(|&(k, _)| k != own) {
            let taken = rest.min(lane.floors);
            lane.floors -= taken;
            rest -= taken;
        }
        bench!(queue::add_at(own, queue::HANDED_OVER, (spent - from_own - rest) as u64));
        // Past every lane's floors: past the poll's cap (the bench's count).
        bench!(queue::add_at(own, queue::OVER_POLL, rest as u64));
        // In the lane's room: a grant was given while its lane held fewer than its cap, or its search was taken out to go on.
        if let Some(pending) = self.leaves.take() {
            lanes[own].under_way.push(*pending);
        }
    }
}

impl Searching {
    /// A new poll's searches and `floors`, shared by the living bots of each
    /// crew (`living`, in crew order: [`living`]); the last lane with a living
    /// bot takes what the division left. A lane with none, such as the humans'
    /// team's in a match against bots, has no floors and is done. The match's
    /// first poll makes a lane a crew.
    pub(super) fn new_poll(&mut self, floors: usize, living: &[usize]) {
        self.left = SEARCHES_PER_POLL;
        if self.lanes.is_empty() {
            self.lanes = living.iter().map(|_| Lane::new()).collect();
        }
        assert_eq!(self.lanes.len(), living.len(), "a match has the same crews at every poll");
        let all: usize = living.iter().sum();
        let last = living.iter().rposition(|&n| n > 0);
        let mut given = 0;
        for (k, (lane, &n)) in self.lanes.iter_mut().zip(living).enumerate() {
            lane.floors = if Some(k) == last { floors - given } else { (floors * n).checked_div(all).unwrap_or(0) };
            given += lane.floors;
            lane.going = if n == 0 { Going::Done } else { Going::Going };
            #[cfg(test)]
            {
                lane.starved = false;
            }
        }
    }

    /// The places of `bots` in the order the poll takes them: in turn by lane,
    /// one bot of each, the lane that goes first first, each lane from its round
    /// robin's place on. A bot's lane is its crew's (`sides`).
    pub(super) fn order(&self, bots: &[Option<Bot>], sides: &SideStates) -> Vec<usize> {
        let crews: Vec<Option<Crew>> = bots.iter().map(|b| b.as_ref().map(|b| sides.of(b.scope()).crew)).collect();
        self.order_of(&crews)
    }

    /// [`Self::order`] for each place's crew (`None`: no bot there).
    fn order_of(&self, place_crews: &[Option<Crew>]) -> Vec<usize> {
        let mut by_lane: Vec<Vec<usize>> = vec![Vec::new(); self.lanes.len()];
        for (place, crew) in place_crews.iter().enumerate() {
            if let Some(crew) = crew {
                by_lane[crew.index()].push(place);
            }
        }
        for (places, lane) in by_lane.iter_mut().zip(&self.lanes) {
            let k = places.iter().position(|&p| p >= lane.cursor).unwrap_or(0);
            places.rotate_left(k);
        }
        let n = by_lane.len();
        let in_turn: Vec<&Vec<usize>> = (0..n).map(|i| &by_lane[(self.first + i) % n]).collect();
        let mut order = Vec::with_capacity(place_crews.len());
        for i in 0..in_turn.iter().map(|places| places.len()).max().unwrap_or(0) {
            for places in &in_turn {
                order.extend(places.get(i));
            }
        }
        order
    }

    /// `crew`'s bots have all gone this poll: its lane's rest is the other lanes' to draw on.
    pub(super) fn crew_done(&mut self, crew: Crew) {
        self.lanes[crew.index()].going = Going::Done;
    }

    /// The places of the lanes, in order. It borrows nothing.
    fn lanes(&self) -> std::ops::Range<usize> {
        0..self.lanes.len()
    }

    /// The most searches a lane holds under way: the poll's searches shared by the lanes (one each for two crews, two for one
    /// crew), so that every search under way goes on at every poll.
    fn cap(&self) -> usize {
        SEARCHES_PER_POLL as usize / self.lanes.len()
    }

    /// The floors a search in the lane at `lane` may draw now: its own, with
    /// the rest of every other lane whose bots have all gone.
    fn available(&self, lane: usize) -> usize {
        let lent: usize = self.lanes.iter().enumerate()
            .filter(|&(k, other)| k != lane && other.going == Going::Done)
            .map(|(_, other)| other.floors)
            .sum();
        self.lanes[lane].floors + lent
    }

    /// Whether a search of a bot of `crew` may start now: a search and floors
    /// left to it, and room in its lane for one more under way.
    pub(super) fn may_start(&self, crew: Crew) -> bool {
        let lane = crew.index();
        self.left > 0 && self.available(lane) > 0 && self.lanes[lane].under_way.len() < self.cap()
    }

    /// A search for the bot of `crew` at `place`, if one may start
    /// ([`Self::may_start`]): one of the poll's searches is taken, its lane's
    /// round robin moves past `place`, and the next lane goes first next.
    pub(super) fn grant(&mut self, crew: Crew, place: Place) -> Option<Grant<'_>> {
        if !self.may_start(crew) {
            return None;
        }
        let lane = crew.index();
        self.left -= 1;
        self.lanes[lane].cursor = place + 1;
        self.first = (lane + 1) % self.lanes.len();
        let lent = self.available(lane);
        Some(Grant { searching: self, lane, lent, floors: lent, overdraft: Overdraft::default(), leaves: None })
    }

    /// The searches under way in the lane at `lane`, the oldest first, taken out to go on.
    fn take_under_way(&mut self, lane: usize) -> Vec<Pending> {
        std::mem::take(&mut self.lanes[lane].under_way)
    }

    /// A search under way of the lane at `lane`, taken back when there is no
    /// search left to this poll, else given one of the poll's searches and its
    /// lane's floors to go on with.
    fn resume(&mut self, lane: usize, pending: Pending) -> Option<(Pending, Grant<'_>)> {
        if self.left == 0 {
            self.lanes[lane].under_way.push(pending);
            return None;
        }
        self.left -= 1;
        let lent = self.available(lane);
        Some((pending, Grant { searching: self, lane, lent, floors: lent, overdraft: Overdraft::default(), leaves: None }))
    }

    /// The search under way of `crew`'s lane for the bot at `place`, if it has one: its goal.
    pub(super) fn own_under_way(&self, crew: Crew, place: Place) -> Option<Vec3> {
        self.lanes[crew.index()].under_way.iter().find(|p| p.place == place).map(|p| p.goal)
    }

    /// The search under way of the bot at `place` (of `crew`'s lane) is dropped (its goal moved on).
    pub(super) fn drop_own(&mut self, crew: Crew, place: Place) {
        self.lanes[crew.index()].under_way.retain(|p| p.place != place);
        bench!(queue::add_at(crew.index(), queue::DROPPED_MOVED, 1));
    }

    /// The bench's: a bot of `crew` wanted a search and had none, unless its own goes on (`waiting`).
    #[cfg(test)]
    pub(super) fn starved(&mut self, waiting: bool, crew: Crew) {
        if !waiting {
            self.lanes[crew.index()].starved = true;
        }
    }

    /// The bench's count at a poll's end: floors left while a lane had demand.
    #[cfg(test)]
    pub(super) fn count_idle(&self) {
        for (k, lane) in self.lanes.iter().enumerate() {
            if lane.floors > 0 && (lane.starved || !lane.under_way.is_empty()) {
                queue::add_at(k, queue::IDLE_WITH_DEMAND, lane.floors as u64);
            }
        }
    }

    /// Whether the poll's end gives the searches under way another go on
    /// what the lanes left.
    pub(super) fn goes_on_at_poll_end(&self) -> bool {
        true
    }
}

/// The living bots of each crew (entered, alive in `view`), in crew order, for the poll's fair shares.
pub(super) fn living(bots: &[Option<Bot>], sides: &SideStates, view: &MatchView) -> Vec<usize> {
    let mut n = vec![0usize; sides.crews().count()];
    for bot in bots.iter().flatten() {
        if bot.life.entered.is_some() && view.place(bot.place).is_some_and(|p| p.alive) {
            n[sides.of(bot.scope()).crew.index()] += 1;
        }
    }
    n
}

/// A match's hold on its thread's search arrays (8 bytes a floor of the
/// largest grid searched, twice while a search is left under way): when
/// the thread's last match with bots ends, they are given back
/// ([`mapdata::free_search_memory`]), so the match loop keeps none between
/// matches with bots.
pub(super) struct SearchMemory;

impl SearchMemory {
    pub(super) fn hold() -> Self {
        let _ = MATCHES_WITH_BOTS.try_with(|n| n.set(n.get() + 1));
        Self
    }
}

impl Drop for SearchMemory {
    fn drop(&mut self) {
        let left = MATCHES_WITH_BOTS.try_with(|n| {
            n.set(n.get().saturating_sub(1));
            n.get()
        });
        if left == Ok(0) {
            let rests = super::body::clear_rests();
            let sweeps = mapdata::controller::sweep_memo::clear_table();
            let escape_bytes = super::tactics::clear_escape_scratch();
            let bytes = mapdata::search_memory_bytes();
            mapdata::free_search_memory();
            // [marked walk] A log's only, once the last match with bots ends: how often the marked walks' price (a link the
            // client's walk tick does not walk, priced as no press makes) raised a link's price in the searches and fields, and
            // how many routes still took one (no other way went).
            let (priced, taken) = (mapdata::grid::take_marked_walk_priced(), path::take_marked_walk_routes());
            if priced > 0 || taken > 0 {
                log::info!("Bots' marked walks since the last such line: priced up {priced} times, taken by {taken} routes");
            }
            // [A334] And the pulled legs held back unwalked because the poll's walk budget was spent.
            let unknown = path::take_pull_walk_unknown();
            if unknown > 0 {
                log::info!("Bots' pulled legs held back unwalked (walk budget spent) since the last such line: {unknown}");
            }
            if bytes > 0 || escape_bytes > 0 || rests > 0 || sweeps > 0 {
                log::info!(
                    "No match with bots left: search arrays given back ({:.1} MB), escape scratch ({:.1} MB), cleared {rests} client-rest and {sweeps} sweep-memo entries",
                    bytes as f64 / 1e6,
                    escape_bytes as f64 / 1e6
                );
            }
            mapdata::trim_freed_memory();
        }
    }
}

/// Frees the thread-local search scratch and caches held by a match-poll worker thread once no bot
/// matches remain on the server (the main thread's own thread-locals are freed by [`SearchMemory`]).
#[allow(dead_code)]
fn free_worker_thread_memory() {
    let rests = super::body::clear_rests();
    let sweeps = mapdata::controller::sweep_memo::clear_table();
    let escape_bytes = super::tactics::clear_escape_scratch();
    let bytes = mapdata::search_memory_bytes();
    mapdata::free_search_memory();
    if bytes > 0 || escape_bytes > 0 || rests > 0 || sweeps > 0 {
        log::info!(
            "Match worker idle: search arrays given back ({:.1} MB), escape scratch ({:.1} MB), cleared {rests} client-rest and {sweeps} sweep-memo entries",
            bytes as f64 / 1e6,
            escape_bytes as f64 / 1e6
        );
    }
    mapdata::trim_freed_memory();
}

/// [S6] Scopes `mapdata`'s thread-local `FALLS_CLOSED` list to one bot's search work on one grid:
/// clears any stale entries on entry and drops any unconsumed entries on every exit path, so a
/// paused slice or early return on one match's grid can never leak raw `NodeId`s into another
/// match's grid on the same thread.
pub(super) struct FallsClosedScope;

impl FallsClosedScope {
    pub(super) fn enter() -> Self {
        drop(mapdata::take_falls_closed());
        Self
    }
}

impl Drop for FallsClosedScope {
    fn drop(&mut self) {
        drop(mapdata::take_falls_closed());
    }
}

/// A route search left under way, and what it is for: it lets through the
/// floors it started with ([`Tactics::resume_route`]).
pub(super) struct Pending {
    pub(super) place: Place,
    pub(super) goal: Vec3,
    pub(super) time: u32,
    pub(super) side: Option<i32>,
    pub(super) objective: bool,
    /// From and to.
    pub(super) ends: (NodeId, NodeId),
    /// What it keeps out: with the spots the body got stuck at as its soft
    /// part for the first search of two (the second goes through them,
    /// [`RouteFilter::without_soft`]), and the landings of jumps it gave up
    /// ([`Stuck::shut_landings`]) as its hard part for both.
    pub(super) filter: RouteFilter,
    /// [`hazards::Hazards::version`] when it started.
    pub(super) hazards: u64,
    pub(super) planning: path::Planning,
    /// The bot's body when it started, for a crossing's search (its health and spend, `crossing::CrossBody`).
    pub(super) body: crossing::CrossBody,
    /// A crossing's search, after the plain one (`crossing.rs`).
    pub(super) second: Option<crossing::Second>,
    /// [unstick.drop_shut_last_resort] Retry filter with the body's shut drops/walks opened again if the main search finds no way.
    pub(super) unshut: Option<RouteFilter>,
    /// Whether this search ran on the unshut filter, making a no-way answer proof for the plays.
    pub(super) was_unshut: bool,
    /// [S6] Lethal drops closed across slices of this search (kept per-search so concurrent matches on
    /// the same thread never share raw `NodeId`s through `mapdata`'s thread-local buffer).
    pub(super) falls_closed: Vec<mapdata::FallClosed>,
}

impl Pending {
    /// [S6] Moves any closed drops recorded during the slice that just ran on this search's grid
    /// out of `mapdata`'s thread-local buffer into `self.falls_closed`, bounded and deduplicated.
    fn absorb_falls_closed(&mut self) {
        const KEPT: usize = 32;
        for closed in mapdata::take_falls_closed() {
            if self.falls_closed.len() >= KEPT {
                break;
            }
            if !self
                .falls_closed
                .iter()
                .any(|c| c.from == closed.from && c.to == closed.to)
            {
                self.falls_closed.push(closed);
            }
        }
    }
}

impl Bots {
    /// The route searches left under way go on, first in the poll (as
    /// Detour's path queue goes on with its head), lane by lane, the oldest
    /// first in a lane: each answer to its bot, for its next tick. One is
    /// dropped when its bot left or the hazards changed.
    pub(super) fn go_on_searching(&mut self) {
        for lane in self.features.searching.lanes() {
            for pending in self.features.searching.take_under_way(lane) {
                let scope = self.bots.get(pending.place).and_then(Option::as_ref).map(Bot::scope);
                // TEST ONLY: the work counters count a pending search for the team of the bot it is for.
                #[cfg(test)]
                if let Some(scope) = scope {
                    super::bench_work::set(super::bench_work::Who::Side(scope.side()));
                }
                self.go_on_searching_with(lane, scope, pending);
                bench!(super::bench_work::set(super::bench_work::Who::Shared));
            }
        }
    }

    /// A search under way of the lane at `lane` (`bot_scope` its bot's, none when
    /// the bot left) goes on, on a search and the floors its grant lends. A bot
    /// keeps its scope for the match (a place that joins late is never a bot's),
    /// so its lane is the lane of the search it asked for.
    fn go_on_searching_with(&mut self, lane: usize, bot_scope: Option<Scope>, pending: Pending) {
        // [S6] Isolate `mapdata`'s thread-local closed-falls buffer to this slice on this grid so a
        // paused slice or early return cannot leak raw `NodeId`s into another match on the same thread.
        let _falls_scope = FallsClosedScope::enter();
        let Some(tactics) = self.tactics.as_ref() else {
            return;
        };
        let Some(bot_scope) = bot_scope else {
            bench!(queue::add_at(lane, queue::DROPPED_GONE, 1));
            return;
        };
        if tactics.hazards.version() != pending.hazards {
            bench!(queue::add_at(lane, queue::DROPPED_HAZARDS, 1));
            return;
        }
        let Some((mut pending, mut grant)) = self.features.searching.resume(lane, pending) else {
            return;
        };
        let floors = &mut grant.floors;
        let (time, side, objective) = (pending.time, pending.side, pending.objective);
        let access = Access { time, side, objective };
        let mut filter = pending.filter.clone();
        let start = pending.ends.0;
        let body = pending.body.clone();
        #[cfg(test)]
        let _tag = path::tag::Scope::new(
            self.bots
                .get(pending.place)
                .and_then(Option::as_ref)
                .map_or(path::tag::OTHER, |bot| bot.features.threat.search_tag),
        );
        let ended = if pending.second.is_some() {
            crossing::resume(
                tactics,
                &mut pending.planning,
                start,
                access,
                &body,
                &filter,
                floors,
            )
        } else {
            tactics.resume_route(
                &mut pending.planning,
                pending.ends,
                access,
                &filter,
                floors,
            )
        };
        pending.absorb_falls_closed();
        let Some(mut route) = ended else {
            grant.leave_under_way(pending);
            return;
        };
        let mut crossed = false;
        let mut kept = false;
        // The log's line of a crossing found and not taken (`crossing::choose`).
        let mut crossing_line: Option<String> = None;
        let (from, to) = pending.ends;
        let long_kept = self
            .bots
            .get(pending.place)
            .and_then(|bot| bot.as_ref())
            .is_some_and(|bot| long_kept(bot.features.crossing.long_kept, pending.goal, time));
        // [no-way crossing] A crossing taken for a no-way its shut landings may make (`crossing::wanted_past_shuts`), or one
        // asked that took nothing.
        let mut past_shuts_taken = false;
        let mut past_shuts_nothing = false;
        let held_off = self
            .bots
            .get(pending.place)
            .and_then(|bot| bot.as_ref())
            .is_some_and(|bot| crossing::past_shuts_held_off(&bot.features.crossing, time));
        if let Some(second) = pending.second.take() {
            #[cfg(test)]
            if second.past_shuts && route.is_some() {
                crossing::past_shuts::count(crossing::past_shuts::FOUND);
            }
            let past_shuts = second.past_shuts;
            (route, crossed, kept, crossing_line) = crossing::choose(
                tactics,
                from,
                second.plain,
                route,
                &body,
                access,
                &filter,
            );
            // [bot traps] The plain search's end, from the poll it ended in, stays the proof of a no-way.
            second.plain_ends.put_back();
            past_shuts_taken = past_shuts && route.is_some();
            past_shuts_nothing = past_shuts && route.is_none();
        } else {
            // None round the spots it got stuck at: through them.
            if route.is_none() && filter.has_soft() {
                let through = filter.without_soft();
                let found = tactics.start_route(from, to, access, &through, floors);
                pending.absorb_falls_closed();
                match found {
                    Ok(found) => {
                        route = found;
                        filter = through;
                    }
                    Err(planning) => {
                        pending.planning = planning;
                        pending.filter = through;
                        grant.leave_under_way(pending);
                        return;
                    }
                }
            }
            // [unstick.drop_shut_last_resort] A275: no way with the drops/walks it shut, so retry with them opened again.
            if route.is_none()
                && let Some(unshut) = pending.unshut.take()
            {
                let found = tactics.start_route(from, to, access, &unshut, floors);
                pending.absorb_falls_closed();
                bench!(super::stuck::drop_shuts::count(match found {
                    Ok(Some(_)) => super::stuck::drop_shuts::UNSHUT_FOUND,
                    Ok(None) => super::stuck::drop_shuts::UNSHUT_NONE,
                    Err(_) => super::stuck::drop_shuts::UNSHUT_LEFT,
                }));
                match found {
                    Ok(found) => {
                        log::debug!(
                            "bot {} pending search unshut retry toward {:?}: {}",
                            pending.place,
                            pending.goal,
                            if found.is_some() { "found" } else { "none" }
                        );
                        route = found;
                        filter = unshut;
                        pending.was_unshut = true;
                    }
                    Err(planning) => {
                        log::debug!(
                            "bot {} pending search continuing unshut multi-poll toward {:?}",
                            pending.place,
                            pending.goal
                        );
                        pending.planning = planning;
                        pending.filter = unshut;
                        pending.was_unshut = true;
                        grant.leave_under_way(pending);
                        return;
                    }
                }
            }
            // No way, or a long one past zones on all match: a crossing's
            // search (`crossing.rs`).
            let mut past_shuts = false;
            if !(route.is_some() && long_kept)
                && (crossing::wanted(tactics, route.as_ref(), from, to, side, objective, &body) || {
                    past_shuts = crossing::wanted_past_shuts(tactics, route.as_ref(), from, to, access, &filter, held_off);
                    past_shuts
                })
            {
                #[cfg(test)]
                if past_shuts {
                    crossing::past_shuts::count(crossing::past_shuts::ASKED);
                }
                // [bot traps] The plain search's end stays the proof of a no-way: a crossing found and refused is not it.
                let plain_ends = path::ends_kept();
                let found = crossing::start(
                    tactics, from, to, access, &body, &filter, floors,
                );
                pending.absorb_falls_closed();
                match found {
                    Ok(crossing_route) => {
                        #[cfg(test)]
                        if past_shuts && crossing_route.is_some() {
                            crossing::past_shuts::count(crossing::past_shuts::FOUND);
                        }
                        (route, crossed, kept, crossing_line) = crossing::choose(
                            tactics,
                            from,
                            route,
                            crossing_route,
                            &body,
                            access,
                            &filter,
                        );
                        past_shuts_taken = past_shuts && route.is_some();
                        past_shuts_nothing = past_shuts && route.is_none();
                        plain_ends.put_back();
                    }
                    Err(planning) => {
                        pending.planning = planning;
                        pending.second = Some(crossing::Second {
                            plain: route,
                            past_shuts,
                            plain_ends,
                        });
                        grant.leave_under_way(pending);
                        return;
                    }
                }
            }
        }
        // [owner-5] How the last of its searches ended, for the log's line if it found no way.
        let last_end = super::path::last_end();
        // [lane draw] A search kept to a drawn lane's room (`lane_draw`) that found no way proves nothing of the goal: its bot
        // takes L1 for the goal and plans again at its next tick (no no-way line, no cool-down, no answer).
        let lane_set = self.sides.tuning_of(bot_scope).spacing.lane_draw;
        if route.is_none()
            && let (Some(set), Some(Some(bot))) = (lane_set, self.bots.get_mut(pending.place))
            && bot.features.lane.second_for(pending.goal, set.away_m.get())
        {
            bot.features.lane.drop_lane();
            bot.end_route(super::route_end::RouteEnd::Replanned, time);
            return;
        }
        if let Some(Some(bot)) = self.bots.get_mut(pending.place) {
            // [S6] The drops this search closed as lethal across all its slices on this grid.
            pending.absorb_falls_closed();
            for closed in &pending.falls_closed {
                let line = super::nav_log::fall_closed_line(&tactics.world.grid, closed);
                bot.logs.nav_log.push_once(super::nav_log::Kind::Route, super::nav_log::fall_closed_key(closed), time, line);
            }
            if route.is_none() {
                let retried = super::drive::NoWayRetries {
                    stuck_spots: filter.has_soft(),
                    drop_shuts: pending.was_unshut,
                    unshut_proof: pending.was_unshut,
                    on_foot: !bot.may_leap(),
                    reach: filter.reach(),
                };
                super::drive::no_way_line(bot, tactics, (Some(from), Some(to)), pending.goal, last_end, retried, (time, side, objective));
                // [bot traps] An exhaustive failure (no budget cut it short): the goal on cool-down for this bot while it stays
                // where the search could walk from.
                if let Some(end) = last_end.filter(|end| end.exhaustive()) {
                    super::unreachable::note(bot, tactics, pending.goal, from, end, time);
                }
            }
            if kept {
                bot.features.crossing.long_kept = Some((pending.goal, time + crossing::LONG_RETRY_MS));
            }
            if let Some(line) = crossing_line.take() {
                bot.logs.nav_log.push(super::nav_log::Kind::Route, time, line);
            }
            if past_shuts_nothing {
                crossing::past_shuts_took_nothing(&mut bot.features.crossing, time);
            }
            if past_shuts_taken && let Some(taken) = route.as_ref() {
                let from_at = tactics.world.grid.position(from);
                let line = crossing::past_shuts_taken(
                    &mut bot.features.crossing,
                    taken,
                    pending.goal,
                    body.health(),
                    from_at,
                    filter.landings().len(),
                    time,
                );
                bot.logs.nav_log.push(super::nav_log::Kind::Route, time, line);
            }
            bench!(bot.bench.ring_found(crossed));
            // [shut links] The search it finished on reached a shut trap link (the plain search's floors when a search in this
            // poll ended it: those are a part of what a search with more opened reaches).
            let trap_links_shut = route.is_none() && filter.met_trap_links(|node| pending.planning.reached(node));
            bot.features.crossing.found = Some(crossing::Found {
                goal: pending.goal,
                route,
                crossed,
                was_unshut: pending.was_unshut,
                trap_links_shut,
            });
        }
    }
}

/// Whether a crossing's search for a long route to `goal` kept the plain
/// one lately (`Bot::long_kept`, `crossing::LONG_RETRY_MS`).
pub(super) fn long_kept(kept: Option<(Vec3, u32)>, goal: Vec3, now: u32) -> bool {
    kept.is_some_and(|(to, until)| now < until && to.distance_xz(goal) <= crossing::LONG_RETRY_M)
}

/// The bench's counts of the route searches a drive makes ([`asks::searched`]):
/// all, those from a start floor in a pocket, those within a second of the
/// bot's last, and the asks a bot given up in its pocket was spared
/// ([`Ask::Skipped`], in drive ticks) and the episodes of a bot shut in ([`Ask::Episodes`]).
#[cfg(test)]
pub(super) mod asks {
    use std::sync::atomic::{AtomicU64, Ordering};

    #[derive(Clone, Copy)]
    pub(crate) enum Ask {
        All,
        Pocket,
        Again,
        Skipped,
        Episodes,
    }

    /// One bot's own: when its last search was, and how many it made.
    #[derive(Clone, Copy, Debug, Default)]
    pub(crate) struct Asked {
        last: u32,
        pub(crate) total: u32,
    }

    static COUNTS: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];

    pub(crate) fn count(kind: Ask) {
        COUNTS[kind as usize].fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn counts() -> [u64; 5] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }

    /// A search at `time` by a bot (`asked`); from a pocket's floor or not.
    pub(crate) fn searched(asked: &mut Asked, time: u32, in_pocket: bool) {
        count(Ask::All);
        if in_pocket {
            count(Ask::Pocket);
        }
        if asked.total != 0 && time.saturating_sub(asked.last) <= 1_000 {
            count(Ask::Again);
        }
        asked.last = time;
        asked.total += 1;
    }
}

#[cfg(test)]
mod queue_tests {
    use std::sync::Arc;

    use super::super::side::Side;
    use super::super::tuning::{CrewTunings, Tuning};
    use super::*;

    /// The crews of a match of two teams, the first team's and the second's, as `SideStates` makes them.
    fn two_crews() -> [Crew; 2] {
        let states = SideStates::new(&[(Side::FIRST, true), (Side::SECOND, true)], CrewTunings::new(Arc::new(Tuning::default())));
        [Scope::FIRST, Scope::SECOND].map(|scope| states.of(scope).crew)
    }

    /// Fair: the floors by living bots; a team's rest lent once its bots are done; a botless team none; a grant books
    /// its floors off its own first.
    #[test]
    fn fair_shares_by_the_living_and_lends_a_done_teams_rest() {
        let [first, second] = two_crews();
        let mut s = Searching::default();
        s.new_poll(10_000, &[3, 7]);
        assert_eq!((s.available(first.index()), s.available(second.index())), (3_000, 7_000));
        let mut g = s.grant(first, 0).expect("team 0");
        assert_eq!(g.floors, 3_000);
        g.floors = 0;
        drop(g);
        assert_eq!(s.available(first.index()), 0);
        s.crew_done(second);
        assert_eq!(s.available(first.index()), 7_000, "team 1 done: its rest is team 0's to draw");
        let mut g = s.grant(first, 1).expect("team 0 again, on team 1's rest");
        g.floors -= 500;
        drop(g);
        assert_eq!(s.available(second.index()), 6_500, "taken off team 1's rest");
        assert!(!s.may_start(first) && !s.may_start(second), "both searches spent");
        // A botless team (the humans' side of a PvB match): the other's floors are the whole, and it is done.
        s.new_poll(10_000, &[4, 0]);
        assert_eq!((s.available(first.index()), s.available(second.index())), (10_000, 0), "a botless team never draws");
    }

    /// Fair, round robin by grant: with every bot asking at every drive poll, each team's bots are served in turn (a
    /// bot within its team's size of grants), and the teams alternate first, for team sizes 1 to 10 each.
    #[test]
    fn fair_serves_every_bot_within_its_teams_size_of_grants() {
        let [first, second] = two_crews();
        for n0 in 1..=10usize {
            for n1 in 1..=10usize {
                let mut place_crews = vec![Some(first); n0];
                place_crews.extend(vec![Some(second); n1]);
                let mut s = Searching::default();
                let mut served: [Vec<usize>; 2] = [Vec::new(), Vec::new()];
                for _ in 0..2 * (n0 + n1) {
                    s.new_poll(10_000, &[n0, n1]);
                    for place in s.order_of(&place_crews) {
                        let crew = place_crews[place].unwrap();
                        if let Some(mut g) = s.grant(crew, place) {
                            g.floors -= 1;
                            served[crew.index()].push(place);
                        }
                    }
                }
                for (t, n) in [(0usize, n0), (1, n1)] {
                    for window in served[t].windows(n) {
                        let mut seen = window.to_vec();
                        seen.sort_unstable();
                        seen.dedup();
                        assert_eq!(seen.len(), n, "team {t} of {n} (other {}): {:?}", if t == 0 { n1 } else { n0 }, served[t]);
                    }
                }
                // Equal claims: each team about half of the grants.
                let (g0, g1) = (served[0].len() as i64, served[1].len() as i64);
                assert!((g0 - g1).abs() <= 1, "{n0} v {n1}: {g0} vs {g1}");
                // Each grant's floor is booked to its team when it drops.
                let floors = queue::counted();
                assert!(floors[0][queue::FLOORS] >= g0 as u64 && floors[1][queue::FLOORS] >= g1 as u64);
            }
        }
    }

    /// The pending slot of team t holds only team t's search; its search under way holds only its own team.
    #[test]
    fn fair_starts_with_each_teams_slot_free() {
        let [first, second] = two_crews();
        let mut s = Searching::default();
        s.new_poll(10_000, &[2, 2]);
        assert!(s.own_under_way(first, 0).is_none() && s.may_start(first) && s.may_start(second));
    }

    /// Searches to leave under way in the property test: a real route search on a small grid, stopped after its first floor.
    struct Searches {
        tactics: super::super::tactics::Tactics,
        ends: (NodeId, NodeId),
    }

    impl Searches {
        fn new() -> Self {
            let (a, b, c, d) = (Vec3::new(0.0, 0.0, 0.0), Vec3::new(12.0, 0.0, 0.0), Vec3::new(12.0, 0.0, 12.0), Vec3::new(0.0, 0.0, 12.0));
            let tris = [
                mapdata::Triangle { v: [a, c, b], walker: mapdata::WalkerBehaviour::default() },
                mapdata::Triangle { v: [a, d, c], walker: mapdata::WalkerBehaviour::default() },
            ];
            let grid = mapdata::WalkGrid::build(&tris, [0.0, 0.0, 12.0, 12.0], 1.0, mapdata::Body::default());
            let sight = mapdata::RayTree::build(&tris);
            let world = Arc::new(mapdata::World::assemble(mapdata::MapData::default(), grid.into(), sight.into()));
            let ends = (world.grid.locate(Vec3::new(2.0, 0.0, 6.0), 1.0).unwrap(), world.grid.locate(Vec3::new(10.0, 0.0, 6.0), 1.0).unwrap());
            Self { tactics: super::super::tactics::Tactics::new(world, 1.0), ends }
        }

        /// A search for the bot at `place`, left under way.
        fn under_way(&self, place: Place) -> Pending {
            let access = Access { time: 0, side: Some(0), objective: false };
            let mut one = 1;
            let planning = self
                .tactics
                .start_route(self.ends.0, self.ends.1, access, &RouteFilter::open(), &mut one)
                .expect_err("one floor leaves the search under way");
            Pending {
                place,
                goal: self.tactics.world.grid.position(self.ends.1),
                time: 0,
                side: Some(0),
                objective: false,
                ends: self.ends,
                filter: RouteFilter::open(),
                hazards: 0,
                planning,
                body: crossing::CrossBody::searched(),
                second: None,
                unshut: None,
                was_unshut: false,
                falls_closed: Vec::new(),
            }
        }
    }

    /// A bot of the property test: its crew, the polls its search under way still goes on for, and the grants that went to
    /// other bots of its crew while it asked for one.
    struct Asker {
        crew: Crew,
        polls_left: u32,
        passed: usize,
        granted: usize,
    }

    /// The searches under way, in all and in the lane that holds the most.
    fn under_way(s: &Searching) -> (usize, usize) {
        let each = s.lanes.iter().map(|lane| lane.under_way.len());
        (each.clone().sum(), each.max().unwrap_or(0))
    }

    /// Every search under way of `s` goes on if a search is left to the poll ([`Searching::resume`]), spending a floor and
    /// a poll of its bot's; the count of those that went on is added to `spent`.
    fn go_on(s: &mut Searching, askers: &mut [Asker], spent: &mut usize) {
        for lane in s.lanes() {
            for pending in s.take_under_way(lane) {
                if let Some((pending, mut grant)) = s.resume(lane, pending) {
                    *spent += 1;
                    grant.floors -= grant.floors.min(1);
                    let asker = &mut askers[pending.place];
                    asker.polls_left -= 1;
                    if asker.polls_left > 0 {
                        grant.leave_under_way(pending);
                    }
                }
            }
        }
    }

    /// One match's polls on the queue alone: every bot asks for a search whenever its own is not under way. `draws` gives each
    /// grant the polls its search stays under way (0: it ends inside the grant) and the floors it spends. `in_turn`: the floors
    /// never run out, so a bot that asks is granted before its crew's other bots get as many grants as there are of them (where a
    /// lane's floors run out, a lane whose bots have all gone may lend it more after a bot was turned down, as before crews).
    fn play(
        s: &mut Searching,
        askers: &mut [Asker],
        living: &[usize],
        searches: &Searches,
        in_turn: bool,
        mut draws: impl FnMut() -> (u32, usize),
    ) {
        const FLOORS: usize = 10_000;
        let all: usize = living.iter().sum();
        let place_crews: Vec<Option<Crew>> = askers.iter().map(|asker| Some(asker.crew)).collect();
        for poll in 0..240 {
            s.new_poll(FLOORS, living);
            let cap = s.cap();
            let shares: Vec<usize> = s.lanes.iter().map(|lane| lane.floors).collect();
            assert_eq!(shares.iter().sum::<usize>(), if all > 0 { FLOORS } else { 0 }, "the shares are the poll's floors: {living:?}");
            let last = living.iter().rposition(|&n| n > 0);
            for (k, &n) in living.iter().enumerate().filter(|&(k, _)| Some(k) != last) {
                assert_eq!(shares[k], FLOORS * n / all, "lane {k} of {living:?}: its living bots' part");
            }
            // The poll's start: every search under way goes on, on one of the poll's searches.
            let (at_start, most) = under_way(s);
            assert!(at_start <= SEARCHES_PER_POLL as usize && most <= cap, "poll {poll}: {at_start} under way, {most} in a lane");
            let mut spent = 0;
            go_on(s, askers, &mut spent);
            assert_eq!(spent, at_start, "poll {poll}: each search under way went on");
            // The bots, in the queue's order: one that asks is granted, or starved.
            let mut to_go = [0usize; Crew::MOST];
            askers.iter().for_each(|asker| to_go[asker.crew.index()] += 1);
            for place in s.order_of(&place_crews) {
                let crew = askers[place].crew;
                let waiting = s.own_under_way(crew, place).is_some();
                assert_eq!(waiting, askers[place].polls_left > 0, "bot {place}: its own search is under way while it goes on");
                if !waiting && let Some(mut grant) = s.grant(crew, place) {
                    spent += 1;
                    let (polls, floors) = draws();
                    grant.floors -= grant.floors.min(floors);
                    if polls > 0 {
                        grant.leave_under_way(searches.under_way(place));
                    }
                    drop(grant);
                    askers[place].polls_left = polls;
                    askers[place].granted += 1;
                    let size = askers.iter().filter(|other| other.crew == crew).count();
                    for (other, asker) in askers.iter_mut().enumerate().filter(|&(other, _)| other != place) {
                        if asker.crew == crew && asker.polls_left == 0 {
                            asker.passed += 1;
                            assert!(!in_turn || asker.passed < size, "bot {other} asked through {} grants of its crew of {size}", asker.passed);
                        }
                    }
                    askers[place].passed = 0;
                }
                let (now, most) = under_way(s);
                assert!(now <= SEARCHES_PER_POLL as usize && most <= cap, "poll {poll}, bot {place}: {now} under way, {most} in a lane");
                let left = &mut to_go[crew.index()];
                *left -= 1;
                if *left == 0 {
                    s.crew_done(crew);
                }
            }
            // The poll's end: the searches under way go on with what is left.
            go_on(s, askers, &mut spent);
            assert!(spent <= SEARCHES_PER_POLL as usize, "poll {poll}: {spent} searches");
        }
        for (place, asker) in askers.iter().enumerate() {
            assert!(asker.granted > 0, "bot {place} of {living:?} was never granted a search");
        }
    }

    /// For one crew (every player alone) and two (teams, every split, also a team with no bot), 2 to 10 bots, searches that end
    /// inside their grant or stay under way up to three polls: the lanes' shares are the poll's floors; never more searches under
    /// way than the poll goes on with (two in all, a lane's cap in a lane), and every one of them goes on at each poll's start;
    /// every bot is granted; and while the floors last, an asking bot is granted before its crew's other bots get as many grants
    /// as there are of them.
    #[test]
    fn crews_share_the_polls_searches_by_lane() {
        let searches = Searches::new();
        for n in 2..=10usize {
            let mut rosters: Vec<Vec<Side>> = vec![(0..n).map(Side::Lone).collect()];
            rosters.extend((1..=n).map(|n0| (0..n).map(|place| if place < n0 { Side::FIRST } else { Side::SECOND }).collect()));
            for roster in rosters {
                let places: Vec<(Side, bool)> = roster.iter().map(|&side| (side, true)).collect();
                let states = SideStates::new(&places, CrewTunings::new(Arc::new(Tuning::default())));
                let crews: Vec<Crew> = roster.iter().map(|&side| states.of(Scope::whole(side)).crew).collect();
                let mut living = vec![0; states.crews().count()];
                crews.iter().for_each(|crew| living[crew.index()] += 1);
                for kind in 0..3u64 {
                    let mut s = Searching::default();
                    let mut askers: Vec<Asker> =
                        crews.iter().map(|&crew| Asker { crew, polls_left: 0, passed: 0, granted: 0 }).collect();
                    // A fixed draw a grant (xorshift): searches that end inside it, or long ones, a floor each; or either, spending up
                    // to most of a lane's floors.
                    let mut x = 0x9E37_79B9_7F4A_7C15u64 ^ ((n as u64) << 8) ^ kind;
                    let draws = move || {
                        x ^= x << 13;
                        x ^= x >> 7;
                        x ^= x << 17;
                        match kind {
                            0 => (0, 1),
                            1 => (1 + (x % 3) as u32, 1),
                            _ => ((x % 4) as u32, [1, 2_000, 6_000][((x >> 8) % 3) as usize]),
                        }
                    };
                    play(&mut s, &mut askers, &living, &searches, kind < 2, draws);
                }
            }
        }
    }

    /// Two concurrent matches on the same thread keep warm client-rest and sweep-memo entries when one starts or ends;
    /// both thread caches clear only when the last match with bots drops.
    #[test]
    fn multi_match_search_memory_clears_thread_caches_only_on_last_drop() {
        let _ = super::super::body::clear_rests();
        let _ = mapdata::controller::sweep_memo::clear_table();
        let first = SearchMemory::hold();
        let mut tris = Vec::new();
        let a = mapdata::Vec3::new(0.0, 0.0, 0.0);
        let b = mapdata::Vec3::new(4.0, 0.0, 0.0);
        let c = mapdata::Vec3::new(4.0, 0.0, 4.0);
        let d = mapdata::Vec3::new(0.0, 0.0, 4.0);
        tris.push(mapdata::Triangle { v: [a, b, c], walker: mapdata::WalkerBehaviour::Walk });
        tris.push(mapdata::Triangle { v: [a, c, d], walker: mapdata::WalkerBehaviour::Walk });
        let grid = mapdata::WalkGrid::build(&tris, [0.0, 0.0, 4.0, 4.0], 0.25, mapdata::Body::default());
        let _ = super::super::body::client_rest_at(&grid, mapdata::Vec3::new(2.0, 0.0, 2.0), 0.0);
        let second = SearchMemory::hold();
        let _ = mapdata::controller::sweep_memo::take_counts();
        drop(first);
        // Second match is still live: client-rest cache stays populated if the grid had a client walker.
        let kept_rests = super::super::body::rest_cache_len();
        assert_eq!(kept_rests, usize::from(grid.has_client_walker()));
        drop(second);
        assert_eq!(super::super::body::rest_cache_len(), 0);
        assert_eq!(mapdata::controller::sweep_memo::held_entries(), 0);
    }

    #[test]
    fn pending_search_retries_unshut_and_sets_was_unshut() {
        let world = super::super::tactics::tests::field();
        let tactics = super::super::tactics::Tactics::new(world.clone(), 1.0);
        let grid = &world.grid;
        let from = grid.locate(Vec3::new(15.0, 0.0, 20.0), 1.0).unwrap();
        let to = grid.locate(Vec3::new(35.0, 0.0, 20.0), 1.0).unwrap();
        let goal = grid.position(to);

        // Put a shut vertical band at x = 25 +/- 1.5 m between `from` (x=15) and `to` (x=35) so both endpoints
        // are open, the initial search expands >1 floor (going pending under a 1-floor budget) and then fails
        // exhaustively on resume, while `unshut` is fully open.
        let grid_for_closed = world.grid.clone();
        let closed = RouteFilter::open().with_floors(move |n| (grid_for_closed.position(n).x - 25.0).abs() > 1.5);
        let unshut = RouteFilter::open();

        // Force multi-poll by starting with a 1-floor budget.
        let mut tiny = 1usize;
        let planning = tactics
            .start_route(from, to, Access { time: 1_000, side: Some(0), objective: false }, &closed, &mut tiny)
            .expect_err("1-floor budget leaves search pending");

        let tuning = std::sync::Arc::new(super::super::tuning::Tuning::default());
        let mut bots = Bots::new(
            1,
            survarium::v026g::maps::RuleMode::Batteries,
            1,
            &[Side::FIRST],
            &[true],
            &[None],
            tuning,
            super::super::Trace::none(0),
        );
        bots.tactics = Some(tactics);
        bots.features.searching.new_poll(10_000, &[1, 0]);
        {
            let mut grant = bots.features.searching.grant(bots.sides.of(Scope::FIRST).crew, 0).expect("grant");
            grant.leave_under_way(Pending {
                place: 0,
                goal,
                time: 1_000,
                side: Some(0),
                objective: false,
                ends: (from, to),
                filter: closed.clone(),
                hazards: bots.tactics.as_ref().unwrap().hazards.version(),
                planning,
                body: crossing::CrossBody::searched(),
                second: None,
                unshut: Some(unshut),
                was_unshut: false,
                falls_closed: Vec::new(),
            });
        }
        bots.features.searching.new_poll(50_000, &[1, 0]);
        bots.go_on_searching();
        let found = bots.bots[0]
            .as_mut()
            .unwrap()
            .features
            .crossing
            .found
            .take()
            .expect("pending search finished");
        assert!(found.route.is_some(), "pending search must retry unshut and find the open route");
        assert!(found.was_unshut, "was_unshut must be true after unshut retry");

        // Now test when unshut ALSO finds no way: was_unshut must still be true for no-way proof.
        let mut tiny2 = 1usize;
        let planning2 = bots
            .tactics
            .as_ref()
            .unwrap()
            .start_route(from, to, Access { time: 2_000, side: Some(0), objective: false }, &closed, &mut tiny2)
            .expect_err("1-floor budget leaves search pending");
        bots.features.searching.new_poll(10_000, &[1, 0]);
        {
            let mut grant = bots.features.searching.grant(bots.sides.of(Scope::FIRST).crew, 0).expect("grant");
            grant.leave_under_way(Pending {
                place: 0,
                goal,
                time: 2_000,
                side: Some(0),
                objective: false,
                ends: (from, to),
                filter: closed.clone(),
                hazards: bots.tactics.as_ref().unwrap().hazards.version(),
                planning: planning2,
                body: crossing::CrossBody::searched(),
                second: None,
                unshut: Some(closed),
                was_unshut: false,
                falls_closed: Vec::new(),
            });
        }
        let mut found2 = None;
        for _ in 0..8 {
            bots.features.searching.new_poll(50_000, &[1, 0]);
            bots.go_on_searching();
            if let Some(ans) = bots.bots[0].as_mut().unwrap().features.crossing.found.take() {
                found2 = Some(ans);
                break;
            }
        }
        let found2 = found2.expect("pending unshut-none search finished");
        assert!(found2.route.is_none());
        assert!(found2.was_unshut, "was_unshut must be true even when unshut finds no way");
    }

    #[test]
    fn pending_search_isolates_falls_closed_across_grids() {
        let quad = |x0: f32, z0: f32, x1: f32, z1: f32, y: f32| {
            let a = Vec3::new(x0, y, z0);
            let b = Vec3::new(x1, y, z0);
            let c = Vec3::new(x1, y, z1);
            let d = Vec3::new(x0, y, z1);
            [
                mapdata::Triangle {
                    v: [a, c, b],
                    walker: mapdata::WalkerBehaviour::default(),
                },
                mapdata::Triangle {
                    v: [a, d, c],
                    walker: mapdata::WalkerBehaviour::default(),
                },
            ]
        };
        let make_world = |tris: &[mapdata::Triangle], bounds: [f32; 4], cell: f32, max_drop: f32| {
            let body = mapdata::Body {
                max_drop,
                ..mapdata::Body::default()
            };
            let grid = mapdata::WalkGrid::build(tris, bounds, cell, body);
            let sight = mapdata::RayTree::build(tris);
            std::sync::Arc::new(mapdata::World::assemble(
                mapdata::MapData::default(),
                grid.into(),
                sight.into(),
            ))
        };
        let make_bots = |world: std::sync::Arc<mapdata::World>| {
            let tuning = std::sync::Arc::new(super::super::tuning::Tuning::default());
            let mut bots = Bots::new(
                1,
                survarium::v026g::maps::RuleMode::TeamDeathmatch,
                1,
                &[Side::FIRST],
                &[true],
                &[None],
                tuning,
                super::super::Trace::none(0),
            );
            bots.tactics = Some(super::super::tactics::Tactics::new(world, 1.0));
            bots
        };

        // Small grid (~144 floors) and larger grid (~1500+ floors) with a 7 m ledge on the high-index half.
        let small_tris = quad(0.0, 0.0, 12.0, 12.0, 0.0);
        let small_world = make_world(&small_tris, [0.0, 0.0, 12.0, 12.0], 1.0, 5.0);
        let mut large_tris = quad(0.0, 0.0, 24.0, 16.0, 0.0).to_vec();
        large_tris.extend(quad(18.0, 4.0, 22.0, 12.0, 7.0));
        let large_world = make_world(&large_tris, [0.0, 0.0, 24.0, 16.0], 0.5, 10.0);
        assert!(large_world.grid.len() > small_world.grid.len() * 4);

        let lethal_reach = mapdata::Reach {
            fall: mapdata::FallRoom::Survives(mapdata::FallBody {
                pain: 0.25,
                fall_scale: 1.0,
                jumps: mapdata::JumpEnds {
                    short: mapdata::JumpEnd { rise: 0.0, descent: 0.0 },
                    sprint: mapdata::JumpEnd { rise: 0.0, descent: 0.0 },
                },
                second: mapdata::SecondLanding::Adds,
            }),
            ..mapdata::Reach::FULL
        };

        // Find a real way down on `large_world` (a Drop, or a walk-off GapDrop since S5c) whose `from` NodeId is out of bounds for
        // `small_world`.
        let small_len = small_world.grid.len() as NodeId;
        let (drop_from, drop_to, drop_kind) = (small_len..large_world.grid.len() as NodeId)
            .find_map(|u| {
                large_world.grid.links(u).find_map(|(v, kind)| {
                    let h = large_world.grid.position(u).y - large_world.grid.position(v).y;
                    (matches!(kind, mapdata::LinkKind::Drop | mapdata::LinkKind::GapDrop) && h >= 6.0).then_some((u, v, kind))
                })
            })
            .expect("large grid has a high-index lethal drop link");

        // 1) Simulate a stale `FallClosed` left in the thread-local buffer by a larger map's search,
        //    then finish a pending search on the smaller map on the same thread (reproduces grid.rs:5162).
        drop(mapdata::take_falls_closed());
        let cost = large_world
            .grid
            .link_cost_reaching(drop_from, drop_to, drop_kind, lethal_reach);
        assert!(cost.is_infinite(), "7 m drop must be closed as lethal");

        let mut small_bots = make_bots(small_world.clone());
        let s_from = small_world.grid.locate(Vec3::new(2.0, 0.0, 6.0), 1.0).unwrap();
        let s_to = small_world.grid.locate(Vec3::new(10.0, 0.0, 6.0), 1.0).unwrap();
        let s_goal = small_world.grid.position(s_to);
        let mut tiny = 1usize;
        let s_planning = small_bots
            .tactics
            .as_ref()
            .unwrap()
            .start_route(s_from, s_to, Access { time: 1_000, side: Some(0), objective: false }, &RouteFilter::open(), &mut tiny)
            .expect_err("1-floor budget leaves small search pending");
        small_bots.features.searching.new_poll(10_000, &[1, 0]);
        {
            let mut grant = small_bots.features.searching.grant(small_bots.sides.of(Scope::FIRST).crew, 0).expect("grant");
            grant.leave_under_way(Pending {
                place: 0,
                goal: s_goal,
                time: 1_000,
                side: Some(0),
                objective: false,
                ends: (s_from, s_to),
                filter: RouteFilter::open(),
                hazards: small_bots.tactics.as_ref().unwrap().hazards.version(),
                planning: s_planning,
                body: crossing::CrossBody::searched(),
                second: None,
                unshut: None,
                was_unshut: false,
                falls_closed: Vec::new(),
            });
        }
        small_bots.features.searching.new_poll(50_000, &[1, 0]);
        small_bots.go_on_searching();
        assert!(
            small_bots.bots[0]
                .as_mut()
                .unwrap()
                .features
                .crossing
                .found
                .take()
                .is_some(),
            "small grid pending search must complete without panicking on stale large-grid NodeIds"
        );
        assert!(
            mapdata::take_falls_closed().is_empty(),
            "go_on_searching must leave the thread-local FALLS_CLOSED buffer empty"
        );

        // 2) Verify a paused slice on `large_world` drains its closed drops onto `Pending` (leaving
        //    thread-local FALLS_CLOSED empty for any interleaved smaller match) and logs them when it finishes.
        let mut large_bots = make_bots(large_world.clone());
        let l_to = large_world.grid.locate(Vec3::new(2.0, 0.0, 8.0), 1.0).unwrap();
        let l_goal = large_world.grid.position(l_to);
        let l_filter = RouteFilter::open().with_reach(lethal_reach);
        let mut tiny_l = 1usize;
        let l_planning = large_bots
            .tactics
            .as_ref()
            .unwrap()
            .start_route(drop_from, l_to, Access { time: 2_000, side: Some(0), objective: false }, &l_filter, &mut tiny_l)
            .expect_err("1-floor budget leaves large search pending");
        let initial_closed = mapdata::take_falls_closed();
        large_bots.features.searching.new_poll(10_000, &[1, 0]);
        {
            let mut grant = large_bots.features.searching.grant(large_bots.sides.of(Scope::FIRST).crew, 0).expect("grant");
            grant.leave_under_way(Pending {
                place: 0,
                goal: l_goal,
                time: 2_000,
                side: Some(0),
                objective: false,
                ends: (drop_from, l_to),
                filter: l_filter,
                hazards: large_bots.tactics.as_ref().unwrap().hazards.version(),
                planning: l_planning,
                body: crossing::CrossBody::searched(),
                second: None,
                unshut: None,
                was_unshut: false,
                falls_closed: initial_closed,
            });
        }
        // Step one small slice so the search pauses mid-way on `large_world`.
        large_bots.features.searching.new_poll(8, &[1, 0]);
        large_bots.go_on_searching();
        assert!(
            mapdata::take_falls_closed().is_empty(),
            "paused slice on large grid must not leave NodeIds in thread-local FALLS_CLOSED"
        );
        // Finish `large_world`'s pending search and confirm it finishes cleanly.
        for _ in 0..20 {
            large_bots.features.searching.new_poll(50_000, &[1, 0]);
            large_bots.go_on_searching();
            if large_bots.bots[0]
                .as_mut()
                .unwrap()
                .features
                .crossing
                .found
                .take()
                .is_some()
            {
                break;
            }
        }
        assert!(mapdata::take_falls_closed().is_empty());
    }
}
