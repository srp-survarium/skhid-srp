//! Getting out of pockets: floors a walk from a spawn gets to and no walk
//! gets back from (`WalkGrid::pocket_of`; Cologne CG-3, pit A).
//!
//! A bot on a pocket's floor with a goal outside it has no way by the grid's
//! links: its searches fail and, before this, it stood there aiming for the
//! rest of the match. It now tries the pocket's ways out, jumps up onto a
//! floor that returns (`WalkGrid::pocket_exits`):
//!
//! - each try is a route inside the pocket to the take-off with a jump leg
//!   onto the landing ([`Route::then_jump`]), walked by the motor like a
//!   route's jump (lined up, run up, [`motor::JUMP_TRIES`] presses);
//! - a try worked when the bot stands on a floor out of the pocket; it
//!   failed when the motor gave up on the jump, the route ended in the
//!   pocket, or [`TRY_MS`] went by;
//! - the team's exits that worked are tried first, then the grid's:
//!   standing jumps ([`ExitJump::Standing`], [`STANDING_TRIES`] each, the
//!   shortest across first), then climbs onto steep ground a step up
//!   ([`ExitJump::Steep`], as many, the lowest first: a jump onto it is not
//!   proven to hold, so after the standing ones), then
//!   at most [`SPRINT_EXITS`] sprint-only ones, the lowest first, with one
//!   standing try each (a rounded edge may let it through; no bot sprints
//!   yet);
//! - while it may not jump (a broken leg, a hit's stagger: `motor::Hurt`)
//!   the clocks of the try and of the giving up stand still: the motor
//!   presses no jump then, and the time is not the exit's fault;
//! - with every exit tried, or [`GIVE_UP_MS`] gone, it gives up
//!   ([`Trapped::gave_up`]): it stays and aims, and the plays leave it
//!   (`Ctx::trapped`, `Ctx::teammate_trapped`);
//! - the escape is kept while the bot is in the pocket, its goal in it or
//!   not: a goal that moves into the pocket stops the try under way (not
//!   failed), and a bot that gave up stays given up until it is out (a
//!   play's goal going in and out of the pocket gave up again and again,
//!   each time handing its slot on).
//!
//! Every try is traced (`{"escape": …}`, then `{"escaped": …}`), so the
//! owner's matches show which the client lands.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use mapdata::{ExitJump, ExitReach, NodeId, PocketExit, PocketId, Vec3, WalkGrid};

use super::path::{self, Route};
use super::side::Side;
use super::view::Place;

/// How far a floor may be over the feet and still be theirs, m: a body stands on its floor (the reckoning's feet are the grid's
/// height; a world's within centimetres of it).
const FEET_UNDER_FLOOR_M: f32 = 0.1;

/// A standing-jump exit is tried this many times (the motor presses up to
/// `motor::JUMP_TRIES` times in each). GUESS: the client's standing jump
/// tops at 0.998 m (PROVEN); a second try from a fresh run-up covers a bad
/// line-up.
const STANDING_TRIES: u8 = 2;
/// A sprint-only exit gets one standing try (no bot sprints yet) …
const SPRINT_TRIES: u8 = 1;
/// … at this many of them, the lowest first. GUESS: the owner got 0.96 m
/// up a rounded edge and then a step up; two looks at the lowest rims cover
/// that without walking the pocket's whole rim.
const SPRINT_EXITS: usize = 2;
/// [A347] An exit a body cannot take ([`ExitReach::Walled`]) gets this many tries, after all the others. GUESS: one, as a
/// sprint exit's standing try: the body got out by one now and then (a slide), and each failed try is a match minute's walk.
const WALLED_TRIES: u8 = 1;
/// Exits tried at most before giving up. GUESS.
const EXITS_MOST: usize = 8;
/// A try is given up after this, ms: the walk inside the pocket and the
/// motor's presses. GUESS: a pit's walk is under 10 m (2.5 s) and the
/// presses about 3 s.
pub(super) const TRY_MS: u32 = 12_000;
/// Giving up on the pocket after this from the first try, ms. GUESS.
const GIVE_UP_MS: u32 = 40_000;

/// A bot in a pocket with its goal out of it (`Ctx::trapped`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Trapped {
    /// When it found itself trapped.
    pub(super) since: u32,
    /// Every exit it may take was tried: it stays, aiming.
    pub(super) gave_up: bool,
    /// [shut pocket] The pocket when it is proven shut: no link leads out of it (a pocket), no jump either, walled ones too
    /// ([`WalkGrid::pocket_exits`] empty, [`WalkGrid::in_shut_pocket`]), and the team learned none ([`Board::worked`]).
    pub(super) shut: Option<PocketId>,
}

/// A bot's escape from its pocket (in `Stuck`).
#[derive(Clone, Debug)]
pub(super) struct Escape {
    pocket: PocketId,
    since: u32,
    /// The exits to try, in order, and the tries left at each.
    exits: Vec<(PocketExit, u8)>,
    /// The exit being tried and when the try began.
    at: usize,
    trying: Option<u32>,
    gave_up: bool,
    /// [shut pocket] [`Trapped::shut`].
    shut: Option<PocketId>,
    /// The last tick seen, and the time spent unable to jump since the
    /// first (added to [`GIVE_UP_MS`]).
    last: u32,
    held: u32,
    /// For the bench: hurt (no jump) during the try under way, and since
    /// the first try.
    #[cfg(test)]
    hurt: (bool, bool),
}

impl Escape {
    /// [S6] How many exits it tries (the log's line for a carrier's escape).
    pub(super) fn exits_count(&self) -> usize {
        self.exits.len()
    }

    pub(super) fn trapped(&self) -> Trapped {
        Trapped {
            since: self.since,
            gave_up: self.gave_up,
            shut: self.shut,
        }
    }

    /// Whether a try is under way (its route is the escape's).
    pub(super) fn trying(&self) -> bool {
        self.trying.is_some()
    }

    /// Whether the escape is on the final try (`left == 1`) of its current pocket exit:
    /// allows a pocket-only last-resort blind jump if `press_forecast` found no press.
    pub(super) fn last_resort(&self) -> bool {
        self.trying.is_some() && self.exits.get(self.at).is_some_and(|&(_, left)| left == 1)
    }
}

/// What the escape did this tick, for the trace.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Event {
    /// A try began: the exit, and its try (1, 2).
    Try(PocketExit, u8),
    /// The try in hand ended: it got out, or not.
    Worked(PocketExit),
    Failed(PocketExit),
    /// Every exit tried: it stays.
    GaveUp,
}

/// The team's escapes that worked and its trapped bots, shared through the
/// tactics (for the match).
#[derive(Debug, Default)]
pub(super) struct Board {
    inner: Mutex<Shared>,
}

#[derive(Debug, Default)]
struct Shared {
    /// Exits that got a bot of the team out of a pocket.
    worked: Vec<(Side, PocketId, PocketExit)>,
    trapped: HashMap<Place, Trapped>,
    /// Whether a pocket has a standing exit and a steep one, as asked.
    standing: HashMap<PocketId, (bool, bool)>,
}

impl Board {
    fn shared(&self) -> std::sync::MutexGuard<'_, Shared> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The exits of `pocket` that got a bot of `side` out, latest first.
    fn worked(&self, side: Side, pocket: PocketId) -> Vec<PocketExit> {
        self.shared()
            .worked
            .iter()
            .rev()
            .filter(|&&(s, p, _)| s == side && p == pocket)
            .map(|&(_, _, exit)| exit)
            .collect()
    }

    /// What [`jump_exits`] tells of `pocket`, for tests of a pocket whose
    /// exits a test grid does not make (a steep climb a step up).
    #[cfg(test)]
    pub(super) fn set_jump_exits_for_test(&self, pocket: PocketId, standing: bool, steep: bool) {
        self.shared().standing.insert(pocket, (standing, steep));
    }

    /// [`Self::learn`], for tests of a team that got out by itself.
    #[cfg(test)]
    pub(super) fn learn_for_test(&self, side: Side, pocket: PocketId, exit: PocketExit) {
        self.learn(side, pocket, exit);
    }

    /// [`Self::set_trapped`], for tests of a trapped bot's plays.
    #[cfg(test)]
    pub(super) fn set_trapped_for_test(&self, place: Place, trapped: Option<Trapped>) {
        self.set_trapped(place, trapped);
    }

    fn learn(&self, side: Side, pocket: PocketId, exit: PocketExit) {
        let mut shared = self.shared();
        shared
            .worked
            .retain(|&(s, p, e)| !(s == side && p == pocket && e.to == exit.to));
        shared.worked.push((side, pocket, exit));
    }

    /// `place`'s bot trapped in a pocket, if it is.
    pub(super) fn trapped(&self, place: Place) -> Option<Trapped> {
        self.shared().trapped.get(&place).copied()
    }

    fn set_trapped(&self, place: Place, trapped: Option<Trapped>) {
        let mut shared = self.shared();
        match trapped {
            Some(trapped) => shared.trapped.insert(place, trapped),
            None => shared.trapped.remove(&place),
        };
    }
}

/// Whether a way out of `pocket` is known that a bot takes now: a standing
/// exit, or one the team got out by. Sprint-only exits count for no one
/// yet (no bot sprints); `carrying`: never for a carrier (it cannot sprint,
/// PROVEN), and nor is an exit the team got out by that is not a standing
/// one (a standing try gets out over a sprint rim now and then: 26 such
/// were learned in 12 batt bench runs). A steep exit is not a carrier's
/// either: a jump onto steep ground is not proven to hold, with a battery
/// or without.
pub(super) fn way_out(grid: &WalkGrid, board: &Board, side: Side, pocket: PocketId, carrying: bool) -> bool {
    let (standing, steep) = jump_exits(grid, board, pocket);
    board
        .worked(side, pocket)
        .iter()
        .any(|exit| !carrying || exit.jump == ExitJump::Standing)
        || standing
        || (steep && !carrying)
}

/// Whether `pocket` has an exit a bot's own jump takes: a standing-jump
/// one, or a steep one ([`ExitJump::Steep`]: a jump onto steep ground a
/// step up).
pub(super) fn standing_exit(grid: &WalkGrid, board: &Board, pocket: PocketId) -> bool {
    let (standing, steep) = jump_exits(grid, board, pocket);
    standing || steep
}

/// Whether `pocket` has a standing-jump exit and a steep one (asked once a
/// match).
fn jump_exits(grid: &WalkGrid, board: &Board, pocket: PocketId) -> (bool, bool) {
    if let Some(&known) = board.shared().standing.get(&pocket) {
        return known;
    }
    let exits = grid.pocket_exits(pocket);
    let has = |jump| exits.iter().any(|exit| exit.jump == jump);
    let known = (has(ExitJump::Standing), has(ExitJump::Steep));
    board.shared().standing.insert(pocket, known);
    known
}

/// The exits to try out of the pocket of `from`, in order, with their
/// tries, of those whose take-off `from` walks to inside the pocket (the
/// others' are reached only by drops from elsewhere; left in, they filled
/// [`EXITS_MOST`] ahead of level_06 day 4 (63.85, 83.9)'s one way out): the
/// team's that worked, the standing ones, the steep ones (a
/// jump onto steep ground a step up: not proven to hold, so after the
/// standing), the lowest [`SPRINT_EXITS`] sprint-only ones; [`EXITS_MOST`]
/// at most.
fn exits(
    grid: &WalkGrid,
    board: &Board,
    side: Side,
    pocket: PocketId,
    from: NodeId,
    reach: mapdata::Reach,
) -> Vec<(PocketExit, u8)> {
    let all = grid.pocket_exits(from);
    let worked = board.worked(side, pocket);
    let walked = walked_to(
        grid,
        pocket,
        from,
        all.iter().chain(&worked).map(|exit| exit.from).collect(),
        reach,
    );
    let reached = |exit: &PocketExit| walked.contains(&exit.from);
    let all: Vec<PocketExit> = all.into_iter().filter(reached).collect();
    order(&all, worked.into_iter().filter(reached).collect())
}

/// Of the floors `wanted`, those `from` walks to inside `pocket`: those
/// [`path::plan_where`] finds a way to over the pocket's floors, by the
/// links a way is planned over, in one flood for all the exits, which ends
/// once all are found (a way planned to each cost up to 16 ms in level_06
/// day 4's 4,295-floor pocket).
fn walked_to(
    grid: &WalkGrid,
    pocket: PocketId,
    from: NodeId,
    mut wanted: HashSet<NodeId>,
    reach: mapdata::Reach,
) -> HashSet<NodeId> {
    let mut found = HashSet::new();
    if wanted.remove(&from) {
        found.insert(from);
    }
    let mut seen = HashSet::from([from]);
    let mut queue = vec![from];
    while !wanted.is_empty()
        && let Some(a) = queue.pop()
    {
        for (b, kind) in grid.links(a) {
            if grid.pocket_of(b) == Some(pocket)
                && grid.link_cost_reaching(a, b, kind, reach).is_finite()
                && seen.insert(b)
            {
                if wanted.remove(&b) {
                    found.insert(b);
                }
                queue.push(b);
            }
        }
    }
    found
}

/// [`exits`] from the pocket's exits `all` and those the team got out by,
/// `worked` (latest first).
fn order(all: &[PocketExit], worked: Vec<PocketExit>) -> Vec<(PocketExit, u8)> {
    // [A347] The exits a body cannot take ([`ExitReach::Walled`]) come after all the others, one try each, the shortest across
    // first: the client's body has got out by one (a slide along the wall), but none is sure.
    let (all, mut walled): (Vec<PocketExit>, Vec<PocketExit>) = all.iter().copied().partition(|exit| exit.reach == ExitReach::Takes);
    walled.sort_by(|a, b| (a.across, a.rise).partial_cmp(&(b.across, b.rise)).unwrap_or(std::cmp::Ordering::Equal));
    let all = all.as_slice();
    let mut sprint: Vec<PocketExit> = all
        .iter()
        .copied()
        .filter(|exit| exit.jump == ExitJump::Sprint)
        .collect();
    sprint.sort_by(|a, b| a.rise.total_cmp(&b.rise));
    let mut out: Vec<(PocketExit, u8)> = worked
        .into_iter()
        .map(|exit| {
            let tries = if exit.jump != ExitJump::Sprint {
                STANDING_TRIES
            } else {
                SPRINT_TRIES
            };
            (exit, tries)
        })
        .collect();
    // The shortest jumps first, then the lowest: how far across a jump
    // carries is not measured (the stand-in's 0.6 m is a GUESS), so the
    // surest are the shortest.
    let mut standing: Vec<PocketExit> = all
        .iter()
        .copied()
        .filter(|exit| exit.jump == ExitJump::Standing)
        .collect();
    standing.sort_by(|a, b| {
        (a.across, a.rise)
            .partial_cmp(&(b.across, b.rise))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut steep: Vec<PocketExit> = all
        .iter()
        .copied()
        .filter(|exit| exit.jump == ExitJump::Steep)
        .collect();
    steep.sort_by(|a, b| a.rise.total_cmp(&b.rise));
    let standing = standing
        .into_iter()
        .chain(steep)
        .map(|exit| (exit, STANDING_TRIES));
    let sprint = sprint
        .into_iter()
        .take(SPRINT_EXITS)
        .map(|exit| (exit, SPRINT_TRIES));
    for (exit, tries) in standing.chain(sprint).chain(walled.into_iter().map(|exit| (exit, WALLED_TRIES))) {
        if !out.iter().any(|(e, _)| e.to == exit.to) {
            out.push((exit, tries));
        }
    }
    out.truncate(EXITS_MOST);
    out
}

/// The bot an escape is made for, as it is this tick ([`tick`]).
#[derive(Clone, Copy)]
pub(super) struct Body {
    pub(super) place: Place,
    pub(super) side: Side,
    pub(super) feet: Vec3,
    /// Its legs let it jump now: with none, the try's and the giving up's clocks stand still.
    pub(super) may_jump: bool,
    /// On the ground, not in the air.
    pub(super) grounded: bool,
    /// [S6] What it takes of the grid's links (a carrier: no sprint link without its walking press), for the walks to the exits'
    /// take-offs.
    pub(super) reach: mapdata::Reach,
}

/// What the escape wants this tick.
pub(super) struct Out {
    /// The goal to walk to in place of the play's (an exit's landing): the
    /// route for it is set.
    pub(super) goal: Option<Vec3>,
    pub(super) events: Vec<Event>,
}

/// The escape of the bot `body`, its goal
/// `goal`, at `time`: `escape` is its state, `route` its route and the goal
/// it was planned for. In a pocket its goal is out of, a try's route is
/// set in `route` and its landing given as the goal; out of one, the state
/// is dropped (a try that got it out is learned by the team).
pub(super) fn tick(
    escape: &mut Option<Escape>,
    route: &mut Option<(Route, Vec3)>,
    grid: &WalkGrid,
    board: &Board,
    body: Body,
    goal: Vec3,
    time: u32,
) -> Out {
    #[cfg(test)]
    if counts::OFF.load(std::sync::atomic::Ordering::Relaxed) {
        return Out {
            goal: None,
            events: Vec::new(),
        };
    }
    step(escape, route, grid, board, body, goal, time).counted()
}

fn step(
    escape: &mut Option<Escape>,
    route: &mut Option<(Route, Vec3)>,
    grid: &WalkGrid,
    board: &Board,
    body: Body,
    goal: Vec3,
    time: u32,
) -> Out {
    let Body { place, side, feet, may_jump, grounded, reach } = body;
    let mut events = Vec::new();
    // The floor the feet are on or over, never one over them while mid-air: the reckoned body in a jump's air (`kin.jump_arc`)
    // has its feet over the pit's floor and under the rim's, and the nearest floor (`locate` looks 1 m up) was the rim's: the jump
    // counted as out, and the escape began again at every try. When grounded, fall back to `locate` so a bot sitting 0.1-1.5 m
    // under an isolated pocket floor still engages escape instead of freezing.
    let node = grid
        .locate_within(feet, 1.5, FEET_UNDER_FLOOR_M)
        .or_else(|| grounded.then(|| grid.locate(feet, 1.5)).flatten());
    let pocket = node.and_then(|node| grid.pocket_of(node));
    // Its goal is in the same pocket: nothing to get out of.
    let goal_in =
        pocket.is_some() && path::goal_floor(grid, goal).and_then(|g| grid.pocket_of(g)) == pocket;
    let (Some(node), Some(pocket)) = (node, pocket) else {
        if let Some(old) = escape.take() {
            // Out of the pocket: a try under way got it out when its feet
            // are on a floor that returns.
            if let (Some(_), Some(node)) = (old.trying, node)
                && grid.returns(node)
                && let Some(&(exit, _)) = old.exits.get(old.at)
            {
                board.learn(side, old.pocket, exit);
                events.push(Event::Worked(exit));
            }
            board.set_trapped(place, None);
        }
        return Out { goal: None, events };
    };
    if goal_in {
        // Nothing to get out for, for now: a try under way stops (not
        // failed); the escape is kept, a bot that gave up stays so.
        match escape.as_mut().filter(|state| state.pocket == pocket) {
            Some(state) => {
                if state.trying.take().is_some() {
                    let landing = state
                        .exits
                        .get(state.at)
                        .map(|(exit, _)| grid.position(exit.to));
                    if route
                        .as_ref()
                        .zip(landing)
                        .is_some_and(|((_, planned), landing)| planned.distance_xz(landing) < 0.1)
                    {
                        *route = None;
                    }
                }
                if !state.exits.is_empty() || state.gave_up {
                    board.set_trapped(place, Some(state.trapped()));
                }
            }
            None => {
                *escape = None;
                board.set_trapped(place, None);
            }
        }
        return Out { goal: None, events };
    }
    let state = match escape {
        Some(state) if state.pocket == pocket => state,
        _ => {
            board.set_trapped(place, None);
            escape.insert(Escape {
                pocket,
                since: time,
                exits: exits(grid, board, side, pocket, node, reach),
                at: 0,
                trying: None,
                gave_up: false,
                shut: (grid.in_shut_pocket(node) && grid.pocket_exits(node).is_empty() && board.worked(side, pocket).is_empty())
                    .then_some(pocket),
                last: time,
                held: 0,
                #[cfg(test)]
                hurt: (false, false),
            })
        }
    };
    #[cfg(test)]
    if !may_jump {
        state.hurt = (state.trying.is_some() || state.hurt.0, true);
    }
    if !may_jump {
        let still = time.saturating_sub(state.last);
        state.held += still;
        if let Some(began) = state.trying.as_mut() {
            *began += still;
        }
    }
    state.last = time;
    // The try under way: its route walked on, or ended in the pocket.
    if let Some(began) = state.trying {
        let landing = state
            .exits
            .get(state.at)
            .map(|(exit, _)| grid.position(exit.to));
        let walking = route
            .as_ref()
            .zip(landing)
            .is_some_and(|((_, planned), landing)| planned.distance_xz(landing) < 0.1);
        if walking && time < began + TRY_MS {
            board.set_trapped(place, Some(state.trapped()));
            return Out {
                goal: landing,
                events,
            };
        }
        state.trying = None;
        if walking {
            *route = None;
        }
        if let Some((exit, left)) = state.exits.get_mut(state.at) {
            events.push(Event::Failed(*exit));
            #[cfg(test)]
            if state.hurt.0 {
                counts::hurt(5);
            }
            *left = left.saturating_sub(1);
            if *left == 0 {
                state.at += 1;
            }
        }
    }
    if !state.gave_up {
        // The next try: a route to its take-off inside the pocket.
        let mut next = None;
        while time < state.since + state.held + GIVE_UP_MS
            && let Some(&(exit, left)) = state.exits.get(state.at)
        {
            let inside = |n: NodeId| grid.pocket_of(n) == Some(pocket);
            match path::plan_where_reaching(grid, node, exit.from, inside, reach) {
                Some(walk) => {
                    next = Some((exit, left, walk));
                    break;
                }
                None => state.at += 1,
            }
        }
        match next {
            Some((exit, left, walk)) => {
                let landing = grid.position(exit.to);
                *route = Some((walk.then_jump(landing, exit.to, grid.body().max_jump), landing));
                state.trying = Some(time);
                #[cfg(test)]
                {
                    state.hurt.0 = false;
                }
                let tries = match exit.jump {
                    ExitJump::Sprint => SPRINT_TRIES,
                    _ => STANDING_TRIES,
                };
                events.push(Event::Try(exit, tries - left + 1));
                if !state.exits.is_empty() || state.gave_up {
                    board.set_trapped(place, Some(state.trapped()));
                }
                return Out {
                    goal: Some(landing),
                    events,
                };
            }
            None => {
                // Debounce 0-exit pocket give-up so brief drop-brushes off a lip do not
                // fire false pocket alarms on tick 1.
                const ZERO_EXIT_DEBOUNCE_MS: u32 = 1_500;
                if state.exits.is_empty() && time < state.since.saturating_add(ZERO_EXIT_DEBOUNCE_MS) {
                    return Out { goal: None, events };
                }
                state.gave_up = true;
                events.push(Event::GaveUp);
                #[cfg(test)]
                if state.hurt.1 {
                    counts::hurt(6);
                }
            }
        }
    }
    board.set_trapped(place, Some(state.trapped()));
    Out { goal: None, events }
}

impl Out {
    fn counted(self) -> Self {
        #[cfg(test)]
        self.events.iter().for_each(counts::count);
        self
    }
}

/// The trace line of an escape's event.
pub(super) fn trace(time: u32, place: Place, grid: &WalkGrid, event: &Event) -> serde_json::Value {
    let exit_line = |exit: &PocketExit| {
        let (from, to) = (grid.position(exit.from), grid.position(exit.to));
        serde_json::json!({
            "from": [from.x, from.y, from.z], "to": [to.x, to.y, to.z],
            "rise": exit.rise, "across": exit.across, "jump": format!("{:?}", exit.jump),
        })
    };
    match event {
        Event::Try(exit, attempt) => serde_json::json!({
            "t": time, "bot": place, "escape": exit_line(exit), "try": attempt,
        }),
        Event::Worked(exit) => serde_json::json!({
            "t": time, "bot": place, "escaped": "worked", "exit": exit_line(exit),
        }),
        Event::Failed(exit) => serde_json::json!({
            "t": time, "bot": place, "escaped": "failed", "exit": exit_line(exit),
        }),
        Event::GaveUp => serde_json::json!({ "t": time, "bot": place, "escaped": "gave up" }),
    }
}

/// The escapes' events so far, for the bench's count: tries, worked,
/// failed, gave up, slots handed on by bots given up (`mod.rs`), and tries
/// failed and give-ups of bots that were hurt (no jump) in them.
#[cfg(test)]
pub(super) mod counts {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTS: [AtomicU64; 7] = [const { AtomicU64::new(0) }; 7];

    /// The escape off, for the pocket sweep's before (`tests.rs`).
    pub(crate) static OFF: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

    pub(crate) fn count(event: &super::Event) {
        let k = match event {
            super::Event::Try(..) => 0,
            super::Event::Worked(_) => 1,
            super::Event::Failed(_) => 2,
            super::Event::GaveUp => 3,
        };
        COUNTS[k].fetch_add(1, Ordering::Relaxed);
    }

    /// A bot given up in a pocket left a slotted play.
    pub(crate) fn handed() {
        COUNTS[4].fetch_add(1, Ordering::Relaxed);
    }

    /// A try failed (5) or a give-up (6) of a bot hurt in it.
    pub(super) fn hurt(k: usize) {
        COUNTS[k].fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn counts() -> [u64; 7] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exit(to: NodeId, jump: ExitJump, rise: f32, across: f32) -> PocketExit {
        PocketExit {
            from: 0,
            to,
            rise,
            across,
            jump,
            reach: ExitReach::Takes,
        }
    }

    /// [A347] An exit a body cannot take (walled, `ExitReach::Walled`) is tried after every other, sprint ones included, one try
    /// each, the shortest first; with none else it is still tried (Chemical Plant day 2's ground-floor pocket: the body got out
    /// by its walled 0.33 m exit).
    #[test]
    fn a_walled_exit_is_tried_last_once() {
        let walled = |to, rise, across| PocketExit { reach: ExitReach::Walled, ..exit(to, ExitJump::Standing, rise, across) };
        let tried: Vec<(NodeId, u8)> = order(
            &[walled(5, 0.63, 1.0), walled(6, 0.33, 0.75), exit(1, ExitJump::Sprint, 1.1, 0.5), exit(3, ExitJump::Standing, 0.8, 0.9)],
            Vec::new(),
        )
        .iter()
        .map(|(e, n)| (e.to, *n))
        .collect();
        assert_eq!(tried, vec![(3, STANDING_TRIES), (1, SPRINT_TRIES), (6, WALLED_TRIES), (5, WALLED_TRIES)]);
        let only: Vec<NodeId> = order(&[walled(5, 0.33, 1.0)], Vec::new()).iter().map(|(e, _)| e.to).collect();
        assert_eq!(only, vec![5]);
    }

    /// A climb onto steep ground a step up is tried (level_06 day 4's
    /// pocket at (63.85, 83.9), whose only exit it is, was given up with no
    /// try), after the standing jumps and before the sprint rims, with the
    /// standing jumps' tries; one the team got out by too.
    #[test]
    fn a_steep_exit_is_tried_after_the_standing_ones() {
        let only = order(&[exit(1, ExitJump::Steep, 0.26, 0.25)], Vec::new());
        assert_eq!(
            only,
            vec![(exit(1, ExitJump::Steep, 0.26, 0.25), STANDING_TRIES)]
        );
        let all = [
            exit(1, ExitJump::Sprint, 1.1, 0.5),
            exit(2, ExitJump::Steep, 0.3, 0.25),
            exit(3, ExitJump::Standing, 0.8, 0.9),
            exit(4, ExitJump::Steep, 0.26, 0.25),
        ];
        let tried: Vec<(NodeId, u8)> = order(&all, Vec::new())
            .iter()
            .map(|(e, n)| (e.to, *n))
            .collect();
        assert_eq!(
            tried,
            vec![
                (3, STANDING_TRIES),
                (4, STANDING_TRIES),
                (2, STANDING_TRIES),
                (1, SPRINT_TRIES)
            ]
        );
        let worked = order(&[], vec![exit(2, ExitJump::Steep, 0.3, 0.25)]);
        assert_eq!(worked[0].1, STANDING_TRIES);
    }
}
