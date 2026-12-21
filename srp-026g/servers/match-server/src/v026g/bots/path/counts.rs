//! What the bench counts of the searches and the routes (test builds; no decision reads it): the searches, their time and
//! floors, by stage, by asker and by tag; the requests by outcome; the ticks with a goal and no route, by why ([`NoRoute`]).

#[cfg(test)]
use mapdata::Search;
#[cfg(test)]
use mapdata::regions::Stage;
use super::super::side::Side;
#[cfg(test)]
use super::super::side::two_teams;

/// The searches of this thread so far, for the tests' counts.
#[cfg(test)]
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Searches {
    pub(crate) searches: u64,
    pub(crate) failed: u64,
    pub(crate) us: f64,
    /// [CPU] The same searches' µs on the thread's CPU (`cpu_time`), beside their wall µs.
    pub(crate) cpu_us: f64,
    /// [CPU] The searches' thread CPU as each slice ends, µs (a search over several polls is in `cpu_us` once it ends, here as it
    /// runs): the bench's split of a poll (`bench_cpu`).
    pub(crate) spent_cpu_us: f64,
    /// By [`mapdata::regions::Stage`]: how many, and their µs (wall, and the thread's CPU).
    pub(crate) stages: [u64; 4],
    pub(crate) stage_us: [f64; 4],
    pub(crate) stage_cpu_us: [f64; 4],
    pub(crate) worst_us: f64,
    /// Floors expanded, in all and by the largest search.
    pub(crate) expanded: u64,
    pub(crate) worst_expanded: u64,
    /// Searches by floors expanded ([`EXPANDED_BUCKETS`]).
    pub(crate) by_expanded: [u64; 8],
    /// Searches that ran over more than one slice, and the slices.
    pub(crate) sliced: u64,
    pub(crate) slices: u64,
    /// Paths pulled straight ([`pull`]), their µs, the floors in them and
    /// the straight-line checks made.
    pub(crate) pulls: u64,
    pub(crate) pull_us: f64,
    /// [CPU] The pulls' µs on the thread's CPU.
    pub(crate) pull_cpu_us: f64,
    pub(crate) pull_floors: u64,
    pub(crate) straight_checks: u64,
}

#[cfg(test)]
thread_local! {
    pub(super) static SEARCHES: std::cell::Cell<Searches> = const {
        std::cell::Cell::new(Searches {
            searches: 0,
            failed: 0,
            us: 0.0,
            cpu_us: 0.0,
            spent_cpu_us: 0.0,
            stages: [0; 4],
            stage_us: [0.0; 4],
            stage_cpu_us: [0.0; 4],
            worst_us: 0.0,
            expanded: 0,
            worst_expanded: 0,
            by_expanded: [0; 8],
            sliced: 0,
            slices: 0,
            pulls: 0,
            pull_us: 0.0,
            pull_cpu_us: 0.0,
            pull_floors: 0,
            straight_checks: 0,
        })
    };
}

#[cfg(test)]
pub(crate) fn searches() -> Searches {
    SEARCHES.with(|s| s.get())
}

/// Why a bot with a goal to walk to had no route at a tick (the drive's
/// `drive_tick`), for the tests' counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NoRoute {
    /// A search lately found no way there.
    NoWay,
    /// Its own search goes on over several polls (no way so far yet).
    Searching,
    /// No search left to the poll, or another bot's goes on.
    Starved,
    /// The search it just made found none (or an end is on no floor).
    Searched,
    /// Its route ended this tick: arrived, or off it.
    Ended,
    /// Given up in its pocket (`think.shut_in_gate`): no search is asked for a goal outside
    /// it, and `NoWay` stays the count of failed searches.
    ShutIn,
}

#[cfg(test)]
thread_local! {
    static NO_ROUTE: std::cell::Cell<[u64; 6]> = const { std::cell::Cell::new([0; 6]) };
    static NO_ROUTE_BY_TEAM: std::cell::Cell<[[u64; 6]; 2]> = const { std::cell::Cell::new([[0; 6]; 2]) };
    /// The last [`no_route`]'s why, for the bench's measure of a respawn's pause (`life_start`).
    static LAST_NO_ROUTE: std::cell::Cell<Option<NoRoute>> = const { std::cell::Cell::new(None) };
}

/// The why of the last [`no_route`] since the last call, taken.
#[cfg(test)]
pub(crate) fn take_last_no_route() -> Option<NoRoute> {
    LAST_NO_ROUTE.with(|c| c.take())
}

/// A tick of a bot with a goal and no route, counted by why.
#[cfg(test)]
pub(crate) fn no_route(side: Side, why: NoRoute) {
    LAST_NO_ROUTE.with(|c| c.set(Some(why)));
    NO_ROUTE.with(|c| {
        let mut n = c.get();
        n[why as usize] += 1;
        c.set(n);
    });
    NO_ROUTE_BY_TEAM.with(|c| {
        let mut n = c.get();
        n[two_teams::index(side)][why as usize] += 1;
        c.set(n);
    });
}

#[cfg(not(test))]
pub(crate) fn no_route(_: Side, _: NoRoute) {}

/// The ticks counted by [`no_route`] so far, by team and [`NoRoute`] in order.
#[cfg(test)]
pub(crate) fn no_routes_by_team() -> [[u64; 6]; 2] {
    NO_ROUTE_BY_TEAM.with(|c| c.get())
}

/// The ticks counted by [`no_route`] so far, by [`NoRoute`] in order.
#[cfg(test)]
pub(crate) fn no_routes() -> [u64; 6] {
    NO_ROUTE.with(|c| c.get())
}

/// How far apart in height a search's start floor and goal floor are, for
/// the tests' counts ([`request_gap`]): a storey or more
/// (`plays::memo::STOREY_GAP_M`) above or below, or one level.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Gap {
    Same,
    Above,
    Below,
}

#[cfg(test)]
impl Gap {
    /// The gap from a start floor to a goal floor `dy` metres above it.
    pub(crate) fn of(dy: f32) -> Gap {
        if dy >= super::super::plays::memo::STOREY_GAP_M {
            Gap::Above
        } else if dy <= -super::super::plays::memo::STOREY_GAP_M {
            Gap::Below
        } else {
            Gap::Same
        }
    }
}

#[cfg(test)]
thread_local! {
    static REQUEST_GAP: std::cell::Cell<[u64; 6]> = const { std::cell::Cell::new([0; 6]) };
}

/// A route request that ended in its own poll (a search made and finished
/// there, with both ends on floors and the bot not escaping), counted by
/// whether it found a route and by the [`Gap`] between its floors.
#[cfg(test)]
pub(crate) fn request_gap(found: bool, gap: Gap) {
    REQUEST_GAP.with(|c| {
        let mut n = c.get();
        n[usize::from(!found) * 3 + gap as usize] += 1;
        c.set(n);
    });
}

/// The requests counted by [`request_gap`] so far: found (same level,
/// above, below), then failed (same, above, below).
#[cfg(test)]
pub(crate) fn request_gaps() -> [u64; 6] {
    REQUEST_GAP.with(|c| c.get())
}

/// The worst search's time and floors forgotten: a run's own from here.
#[cfg(test)]
pub(crate) fn reset_worst() {
    slowest::reset();
    SEARCHES.with(|s| {
        let mut c = s.get();
        c.worst_us = 0.0;
        c.worst_expanded = 0;
        s.set(c);
    });
}

/// [goal check] The bench's count of the plain searches ([`plan_start_keeping`], [`plan_start_known`]) the regions answered "no
/// way" before a floor was searched, by which of `Regions::start_route_search_reaching`'s checks refused: the two floors in
/// different pieces, no floor let through linking into the goal (entry), no chain of regions let through (corridor; or the
/// corridor's widening). Test builds; logging only.
#[cfg(test)]
pub(crate) mod region_refusals {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

    use mapdata::{NodeId, Search, WalkGrid};

    static COUNTS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

    pub(crate) fn count(grid: &WalkGrid, from: NodeId, to: NodeId, allowed: &impl Fn(NodeId) -> bool, found: &Search) {
        if !matches!(found, Search::NoWay) {
            return;
        }
        let n = grid.len();
        let case = if from as usize >= n || to as usize >= n || !grid.may_reach(from, to) {
            0
        } else if from != to && !grid.entered_from(to, |b| b == from || allowed(b)) {
            1
        } else {
            2
        };
        COUNTS[case].fetch_add(1, Relaxed);
    }

    /// Pieces, entry, corridor (or its widening).
    pub(crate) fn counts() -> [u64; 3] {
        std::array::from_fn(|k| COUNTS[k].load(Relaxed))
    }
}

/// [bot CPU] The bench's counts of [`Exhausted`] searches kept and asked again (test builds; logging only).
#[cfg(test)]
pub(crate) mod noway_memo {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    /// Kept; answered again with no floor searched; the floors those would have expanded; refused (a floor's answer changed).
    pub(crate) const KEPT: usize = 0;
    pub(crate) const HITS: usize = 1;
    pub(crate) const FLOORS_SAVED: usize = 2;
    pub(crate) const REFUSED: usize = 3;
    static COUNTS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
    pub(crate) fn count(what: usize, n: u64) {
        COUNTS[what].fetch_add(n, Relaxed);
    }
    pub(crate) fn counts() -> [u64; 4] {
        std::array::from_fn(|k| COUNTS[k].load(Relaxed))
    }
}

/// [CPU] The thread's CPU since `started` (a [`super::cpu_time::thread`] read), µs.
#[cfg(test)]
pub(super) fn cpu_us_since(started: std::time::Duration) -> f64 {
    super::super::cpu_time::thread().saturating_sub(started).as_secs_f64() * 1e6
}

/// [CPU] A search's slice (or its start) ended: its thread CPU since `started`, µs, counted at once as spent
/// ([`Searches::spent_cpu_us`]).
#[cfg(test)]
pub(crate) fn spent(started: std::time::Duration) -> f64 {
    let us = cpu_us_since(started);
    SEARCHES.with(|s| {
        let mut c = s.get();
        c.spent_cpu_us += us;
        s.set(c);
    });
    us
}

/// A search ended, into the thread's counts: its wall µs and its µs on the thread's CPU.
#[cfg(test)]
pub(crate) fn count(found: &Search, stage: Stage, us: f64, cpu_us: f64, expanded: u64, slices: u64) {
    SEARCHES.with(|s| {
        let mut c = s.get();
        c.searches += 1;
        c.failed += u64::from(!matches!(found, Search::Found(_)));
        tag::ended(!matches!(found, Search::Found(_)), expanded);
        c.us += us;
        c.cpu_us += cpu_us;
        c.stages[stage as usize] += 1;
        c.stage_us[stage as usize] += us;
        c.stage_cpu_us[stage as usize] += cpu_us;
        c.worst_us = c.worst_us.max(us);
        slowest::ended(us, cpu_us, expanded, stage as usize, slices);
        c.expanded += expanded;
        super::super::bench_work::add(super::super::bench_work::Work::Floors, expanded);
        c.worst_expanded = c.worst_expanded.max(expanded);
        let bucket = EXPANDED_BUCKETS
            .iter()
            .position(|&top| expanded <= top)
            .unwrap_or(EXPANDED_BUCKETS.len());
        c.by_expanded[bucket] += 1;
        c.sliced += u64::from(slices > 1);
        c.slices += slices;
        s.set(c);
    });
}

/// [CPU spikes] The slowest search of a run, and where it came from (TEST ONLY: logging, no decision reads it): its wall and CPU
/// µs, floors expanded, the stage it ended in, its slices, the code that asked for it (the first caller outside `Tactics`'s
/// search entry points, which are `#[track_caller]` in test builds, or a label where a closure asks), and the bench poll's part
/// it ended in ([`slowest::part`]). A poll's worst is a commander's or a bot's whole-grid search: this names which.
#[cfg(test)]
pub(crate) mod slowest {
    use std::cell::Cell;
    use std::panic::Location;

    /// Who asked for the search under way.
    #[derive(Clone, Copy, Debug)]
    pub(crate) enum Asker {
        /// A search no tagged entry point made.
        Untagged,
        At(&'static Location<'static>),
        Label(&'static str),
    }

    impl std::fmt::Display for Asker {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            match self {
                Asker::Untagged => write!(f, "untagged"),
                Asker::At(at) => write!(f, "{}:{}", at.file(), at.line()),
                Asker::Label(label) => write!(f, "{label}"),
            }
        }
    }

    /// The slowest search so far.
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct Worst {
        pub(crate) us: f64,
        pub(crate) cpu_us: f64,
        pub(crate) expanded: u64,
        pub(crate) stage: usize,
        pub(crate) slices: u64,
        pub(crate) asker: Asker,
        pub(crate) part: &'static str,
    }

    thread_local! {
        static ASKER: Cell<Asker> = const { Cell::new(Asker::Untagged) };
        static PART: Cell<&'static str> = const { Cell::new("outside a poll") };
        static WORST: Cell<Option<Worst>> = const { Cell::new(None) };
    }

    /// The asker from now until it drops (the one before then again).
    pub(crate) struct Scope(Asker);

    impl Scope {
        pub(crate) fn at(at: &'static Location<'static>) -> Self {
            Self(ASKER.with(|a| a.replace(Asker::At(at))))
        }

        pub(crate) fn label(label: &'static str) -> Self {
            Self(ASKER.with(|a| a.replace(Asker::Label(label))))
        }
    }

    impl Drop for Scope {
        fn drop(&mut self) {
            ASKER.with(|a| a.set(self.0));
        }
    }

    /// The bench poll's part from now on (`view`, `commander`, `bots`, `outside a poll`).
    pub(crate) fn part(part: &'static str) {
        PART.with(|p| p.set(part));
    }

    /// A search ended (`count`): kept if it is the slowest by wall time.
    pub(super) fn ended(us: f64, cpu_us: f64, expanded: u64, stage: usize, slices: u64) {
        WORST.with(|w| {
            if w.get().is_none_or(|worst| us > worst.us) {
                w.set(Some(Worst { us, cpu_us, expanded, stage, slices, asker: ASKER.with(Cell::get), part: PART.with(Cell::get) }));
            }
        });
    }

    /// The slowest search since the last [`reset`].
    pub(crate) fn worst() -> Option<Worst> {
        WORST.with(Cell::get)
    }

    pub(super) fn reset() {
        WORST.with(|w| w.set(None));
    }

    /// The stages' names ([`mapdata::regions::Stage`] in order, as the bench's by-stage row).
    pub(crate) const STAGES: [&str; 4] = ["no way", "corridor", "widened", "whole"];
}

/// The bench's grid searches by why they ran (the threat answer's work,
/// `tests/tallies/owner/threat_answer.rs`): a thread's tag, set by the
/// drive around a bot's search and by the poll around its resumed one;
/// each ended search adds its count, failure and floors to its tag's.
#[cfg(test)]
pub(crate) mod tag {
    use std::cell::Cell;

    /// The tags: another search; K1's whole-route search; an A3 replan's
    /// search for the cover alone; a K2 job play's search.
    pub(crate) const OTHER: u8 = 0;
    pub(crate) const K1: u8 = 1;
    pub(crate) const REPLAN: u8 = 2;
    pub(crate) const JOB: u8 = 3;
    pub(crate) const NAMES: [&str; 4] = ["other", "k1", "replan", "job"];

    thread_local! {
        static TAG: Cell<u8> = const { Cell::new(OTHER) };
        static BY_TAG: Cell<[[u64; 3]; 4]> = const { Cell::new([[0; 3]; 4]) };
    }

    /// The tag from now until it drops (the one before then again).
    pub(crate) struct Scope(u8);

    impl Scope {
        pub(crate) fn new(tag: u8) -> Self {
            Self(TAG.with(|t| t.replace(tag)))
        }
    }

    impl Drop for Scope {
        fn drop(&mut self) {
            TAG.with(|t| t.set(self.0));
        }
    }

    /// An ended search: failed or not, its floors.
    pub(super) fn ended(failed: bool, expanded: u64) {
        let tag = usize::from(TAG.with(Cell::get));
        BY_TAG.with(|c| {
            let mut all = c.get();
            all[tag][0] += 1;
            all[tag][1] += u64::from(failed);
            all[tag][2] += expanded;
            c.set(all);
        });
    }

    /// Searches, failed, floors by tag so far.
    pub(crate) fn counted() -> [[u64; 3]; 4] {
        BY_TAG.with(Cell::get)
    }
}

/// The tops of the counts of searches by floors expanded
/// ([`Searches::by_expanded`]); the last count is those above.
#[cfg(test)]
pub(crate) const EXPANDED_BUCKETS: [u64; 7] = [1_000, 5_000, 10_000, 20_000, 50_000, 100_000, 500_000];

/// The bench's count of the ticks a body was off its route only by the
/// walked-leg rule ([`OFF_WALK_BELOW_M`]): under the old rule it was on.
#[cfg(test)]
pub(crate) mod below_walk {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNT: AtomicU64 = AtomicU64::new(0);

    pub(crate) fn count() {
        COUNT.fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn counts() -> u64 {
        COUNT.load(Ordering::Relaxed)
    }
}

/// The bench's count of the legs [`PastDrop::Landed`] kept a body off (the window back to the last drop's landing): with
/// [`PastDrop::Window`] it would have been on them, past a drop it had not gone down.
#[cfg(test)]
pub(crate) mod past_drop {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNT: AtomicU64 = AtomicU64::new(0);

    pub(crate) fn count() {
        COUNT.fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn counts() -> u64 {
        COUNT.load(Ordering::Relaxed)
    }
}
