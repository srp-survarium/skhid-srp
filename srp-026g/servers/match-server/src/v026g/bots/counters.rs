//! The per-match counters of the match-end report (`Bots::drift_report`): [`Counts`], one row a counter in [`counters!`].
//!
//! A count is made deep in the walk, the motor or the searches, where no match is at hand. It finds its match by the thread: a
//! match is fed, polled and closed by one thread, and while that happens its [`Scope`] is open there ([`MatchCounts::enter`],
//! in `Game::receive`, `Game::poll` and `Game::close`; the bench, once over a match and its report). A count made with no scope
//! open (a map's build on a loader's thread, a unit test) goes to [`OUTSIDE`], which no report prints. Work that a match gives to
//! another thread must enter the scope there too.
//!
//! To count something new, add its row to the list and count with [`here`] (`bots/ARCHITECTURE.md`, "Add a match-end
//! counter"). Counters decide nothing: they are read by the log only.

use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, PoisonError};

use mapdata::controller::sweep_memo;

use super::{
    Bots, body, carrier_strike, drive, jump_arc, key_sources, motor, nav_drift, nav_log, path, plays, precise, sprint_gates,
};

/// One count of a match.
#[derive(Debug)]
pub(super) struct Count(AtomicU64);

impl Count {
    pub(super) fn add(&self, n: u64) {
        self.0.fetch_add(n, Relaxed);
    }

    /// For a count that is the most seen, not a sum.
    pub(super) fn raise_to(&self, n: u64) {
        self.0.fetch_max(n, Relaxed);
    }

    /// The count, and zero again.
    pub(super) fn take(&self) -> u64 {
        self.0.swap(0, Relaxed)
    }

    #[cfg(test)]
    pub(super) fn get(&self) -> u64 {
        self.0.load(Relaxed)
    }
}

/// What a row of [`counters!`] holds: a [`Count`], an array of them, a module's [`parts!`], or `()` for a line whose counts are
/// each bot's.
pub(super) trait Tally {
    #[allow(clippy::declare_interior_mutable_const)] // Each use makes a new block or starts a static.
    const ZERO: Self;

    fn reset(&self);
}

impl Tally for () {
    const ZERO: Self = ();

    fn reset(&self) {}
}

impl Tally for Count {
    const ZERO: Self = Self(AtomicU64::new(0));

    fn reset(&self) {
        self.0.store(0, Relaxed);
    }
}

impl<T: Tally, const N: usize> Tally for [T; N] {
    const ZERO: Self = [T::ZERO; N];

    fn reset(&self) {
        self.iter().for_each(Tally::reset);
    }
}

/// Each count of `counts`, and zero again.
pub(super) fn take_all<const N: usize>(counts: &[Count; N]) -> [u64; N] {
    counts.each_ref().map(Count::take)
}

/// A counter of several named parts: `Parts`, in the module that counts them.
macro_rules! parts {
    ($( $(#[doc = $doc:literal])* $(#[cfg($cfg:meta)])? $part:ident : $ty:ty ),* $(,)?) => {
        pub(crate) struct Parts {
            $( $(#[doc = $doc])* $(#[cfg($cfg)])? pub(crate) $part: $ty, )*
        }

        impl $crate::v026g::bots::counters::Tally for Parts {
            const ZERO: Self = Self { $( $(#[cfg($cfg)])? $part: $crate::v026g::bots::counters::Tally::ZERO, )* };

            fn reset(&self) {
                $( $(#[cfg($cfg)])? $crate::v026g::bots::counters::Tally::reset(&self.$part); )*
            }
        }
    };
}
pub(super) use parts;

/// The match's counts and the report's lines of them, one row a counter: `name: what it holds`, then how the report prints it:
///   - `= "title" ["label", ..]`: the line `title in this match: label 12, label 3`, a label a count, in their order;
///   - `=> reader`: the function of this file that pushes its lines;
///   - neither: another row's reader prints it.
///
/// The rows are in the order of their names, and the report prints in that order.
macro_rules! counters {
    ($( $(#[doc = $doc:literal])* $name:ident : $ty:ty $(= $title:literal [$($label:literal),+])? $(=> $reader:ident)? ),* $(,)?) => {
        /// Every counter of one match.
        pub(super) struct Counts {
            $( $(#[doc = $doc])* pub(super) $name: $ty, )*
        }

        impl Tally for Counts {
            const ZERO: Self = Self { $( $name: Tally::ZERO, )* };

            fn reset(&self) {
                $( Tally::reset(&self.$name); )*
            }
        }

        /// The report's readers, in the order of its lines.
        pub(super) const REGISTRY: &[Counter] = &[$(
            $( (stringify!($name), |_, lines| plain(lines, $title, [$($label),+], |counts| &counts.$name)), )?
            $( (stringify!($name), $reader), )?
        )*];

        /// The rows' names, as they stand in the list.
        #[cfg(test)]
        pub(super) const ROWS: &[&str] = &[$( stringify!($name) ),*];
    };
}

/// A counter's name, and the reader that pushes its lines of the report. Most readers take the counts, which starts them again.
type Counter = (&'static str, fn(&Bots, &mut Vec<String>));

counters! {
    /// [patch 143] The bots' keep-off from enemy carriers' strikes.
    carrier_keep: () => carrier_keep,
    /// [A388 (e) gap 18] The worlds whose speed level a carrier's computed level gave.
    carrier_levels: Count => carrier_levels,
    /// [core ways] The energy cores' ways in.
    core_ways: () => core_ways,
    /// [F42] The steps reckoned with both legs broken.
    creep_steps: body::creep_steps::Parts => creep_steps,
    /// [S5] The reckoning's error at ground worlds, along and across the world's own move.
    cross_track: nav_drift::cross_track::Parts => cross_track,
    /// The same error, split by what the body did and by the world's age.
    cross_track_split: () => cross_track_split,
    /// [crossing prewarm] The routed crossings' entry searches.
    crossing_entries: () => crossing_entries,
    /// [entry slices] Of them, cut by a bound or run over more than one poll.
    crossing_slices: () => crossing_slices,
    /// [entry steps] The entry searches on another armour's kept steps.
    crossing_steps: plays::memo::entry_steps_counts::Parts => crossing_steps,
    /// The bots' drift (`nav_drift::report`).
    drift: () => drift,
    /// [fine any] The plays' fine-spot checks that stopped at their first spot.
    fine_any: plays::goals::fine_any::Parts => fine_any,
    /// [A388 step 3] The reckoning's jump presses by what flew them, by `body::flown_jumps::Kind`.
    flown_jumps: [Count; 5] => flown_jumps,
    /// [A388] The kept controllers' steps and time.
    kept_clock: body::kept_clock::Parts => kept_steps,
    /// [A388 step 2] The kept steps that left the ground, by what they did: on the kept steps' line.
    kept_edges: [Count; 3],
    /// [keys] The walk keys' and the crouch key's changes by the stage that made them.
    key_sources: key_sources::Parts => key_source_lines,
    /// The worlds with statistics, by whether they say who killed whom (`view::KillFeed`).
    kill_tables: [Count; 2] = "worlds that say who killed whom" ["yes", "no"],
    /// [landing walk] The walk after flown landings: the landings and two sums in mm/s, the reckoning's then the press forecast's.
    landing_walk: [Count; 6] => landing_walk,
    /// [A388 (e) gap 16] The reckoning's steps crouched by both legs broken with the crouch key up.
    legs_crouched: Count => legs_crouched,
    /// What body the lip guard's forecasts started from.
    lip_client: [Count; 2] = "lip guard forecasts" ["from the client's reckoned body", "from the view (no client body)"],
    /// [lip fixpoint] The lip guard's stop forecasts ended at their body's fixpoint, and the steps skipped.
    lip_fixpoint: [Count; 2] => lip_fixpoint,
    /// [A388 step 2b] The lip guard's forecasts: asked anew, and the same ask's answer used again.
    lip_forecasts: () => lip_forecasts,
    /// [M2] The replacement key sets the lip guard did not play again within one ask.
    lip_repeats: Count => lip_repeats,
    /// [lip client rest] The client bodies put at rest at the margin points.
    margin_rests: body::margin_walk_offs::Parts => margin_rests,
    /// [A388 step 2b] The lip guard's forecasts the margin point's walker-ground test alone called off, the margin points it could
    /// not test (no client walker on the grid), and the walk-offs the client's body at rest refused.
    margin_walk_offs: [Count; 3] => margin_walk_offs,
    /// [enemy pair reset] The reckoning's steps checked against the enemies' bodies (pairs) and the bodies the world's rule put back.
    pair_resets: [Count; 2] = "reckoning enemy pairs" ["checked", "put back"],
    /// [S5] The motor's precise mode on thin tops, by `precise::counts::Slot`.
    precise: [Count; 9] => precise_counts,
    /// [press forecast] Its ground chains and its flights: on the kept steps' line.
    press_casts: [Count; 2],
    /// [patch 205] The worlds' empty-clip reload reads: the third counts those with no pick, the second is part of the first.
    reload_picks: [Count; 3] = "empty-clip reload reads" ["by the world's pick", "of them unlike the magazine's", "no pick yet"],
    /// [A386] The flown riser presses held back as off their flown window, by `motor::CapPressOff`.
    riser_window: [Count; 4] = "flown riser presses held off their window" ["height", "line", "heading", "lead"],
    /// [F42] The steady creep's ticks, and of them those that let the move go.
    steady_creeps: [Count; 2] => steady_creeps,
    /// The strikes with a carried battery the bots pressed the key for.
    strikes: () => strikes,
    /// [bot CPU] The sweeps asked of the thread's memo in this match, remembered, and its generations turned ([`note_sweeps`]).
    sweep_memo: [Count; 3] => sweep_memo_line,
    /// [take-off rest] The rests brought onto a jump link's take-off before their ask, by `motor::takeoff_rests::Slot`.
    takeoff_rests: [Count; 9] => takeoff_rests,
    /// [pull unknown] The legs carried into routes made from others, and those a splice replaced.
    unverified_carried: path::unverified::Parts => unverified_carried,
    /// [pull unknown] The legs routes kept straight with no walk test, and what their tests said.
    unverified_legs: [Count; 5] = "unverified pulled legs" ["kept", "walked", "failed ahead", "failed with the body on them", "passed untested"],
    /// [pull unknown] The failing ones laid again in place from their floors, and those that could not be.
    unverified_relaid: [Count; 3] = "failing unverified legs laid again in place" ["ahead", "under the body", "none (cut or ended)"],
    /// The carrier forecasts' asks for a way round a shut floor, those that a kept answer served, and of these the ones whose answer
    /// was not the last kept for the question (`carrier_home::Rounds`).
    ways_round: [Count; 3] = "carriers' ways round a shut floor" ["asked", "answered by a kept one", "of them not by the last one kept"],
    /// [register #24] The worlds that showed the aim refused, and those that changed a reckoned body.
    world_aim_refusals: [Count; 2] => world_aim_refusals,
    /// [Gap 10] The reckoned jumps the worlds' selectors refused, and the worlds in a jump the reckoning had none of.
    world_jumps: jump_arc::world_jumps::Parts => world_jumps,
    /// [Gap 5] The hands' sprint refusals the worlds showed.
    world_refusals: sprint_gates::world_refusals::Parts => world_refusals,
    /// [A388 (e) gap 5] Every body's reloads from the worlds.
    world_reloads: sprint_gates::world_reloads::Parts => world_reloads,
    /// [bot CPU] The sweeps' casts not run under a kept contact at fraction 0: `mapdata`'s own totals, the server's.
    zero_tie_skips: () => zero_tie_skips,
}

/// Where a count goes while no match's scope is open on its thread.
static OUTSIDE: Counts = Counts::ZERO;

/// The blocks no match holds. There are never more blocks than the most matches with bots held at once.
static POOL: Mutex<Vec<&'static Counts>> = Mutex::new(Vec::new());

thread_local! {
    /// The counts of the match this thread runs now.
    static HERE: Cell<Option<&'static Counts>> = const { Cell::new(None) };
    /// The thread's sweep memo at the last [`note_sweeps`].
    static SWEEPS: Cell<sweep_memo::Counts> = const { Cell::new(sweep_memo::Counts { asked: 0, remembered: 0, turned: 0, most: 0 }) };
}

/// `f` with the counts of the match this thread runs now.
pub(super) fn here<R>(f: impl FnOnce(&Counts) -> R) -> R {
    f(HERE.get().unwrap_or(&OUTSIDE))
}

/// A block on loan from [`POOL`], at zero when taken.
struct Lease(&'static Counts);

impl Lease {
    fn take() -> Self {
        let pooled = POOL.lock().unwrap_or_else(PoisonError::into_inner).pop();
        let counts = pooled.unwrap_or_else(|| Box::leak(Box::new(Counts::ZERO)));
        counts.reset();
        Self(counts)
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        POOL.lock().unwrap_or_else(PoisonError::into_inner).push(self.0);
    }
}

/// One match's counts. A clone is the same counts; the last one gives their block back.
#[derive(Clone)]
pub(crate) struct MatchCounts(Arc<Lease>);

impl MatchCounts {
    pub(super) fn new() -> Self {
        Self(Arc::new(Lease::take()))
    }

    /// What this thread counts is this match's until the scope is dropped, at a panic too; then the scope before it goes on.
    #[must_use = "the scope ends when it is dropped"]
    pub(crate) fn enter(&self) -> Scope<'_> {
        note_sweeps();
        Scope { before: HERE.replace(Some(self.0.0)), _counts: self }
    }
}

/// The time a thread counts for one match ([`MatchCounts::enter`]). It borrows the match's counts, so their block is not given to
/// another match while it is open.
pub(crate) struct Scope<'a> {
    before: Option<&'static Counts>,
    _counts: &'a MatchCounts,
}

impl Drop for Scope<'_> {
    fn drop(&mut self) {
        note_sweeps();
        HERE.set(self.before);
    }
}

/// Gives what the thread's sweep memo did since the last call to the match running now. The memo is the thread's and lies in a
/// crate that knows no matches, so a scope calls this as it opens and as it closes, and the memo's reader before it reads.
fn note_sweeps() {
    let now = sweep_memo::counts();
    let last = SWEEPS.replace(now);
    // A total under the last one was set to zero since (`take_counts`).
    let since = |now: u64, last: u64| now.checked_sub(last).unwrap_or(now);
    here(|c| {
        let [asked, remembered, turned] = &c.sweep_memo;
        asked.add(since(now.asked, last.asked));
        remembered.add(since(now.remembered, last.remembered));
        turned.add(since(now.turned, last.turned));
    });
}

/// The line of a plain counter: `title in this match: label 12, label 3`.
fn plain<const N: usize>(lines: &mut Vec<String>, title: &str, labels: [&str; N], counts: fn(&Counts) -> &[Count; N]) {
    let taken = here(|c| take_all(counts(c)));
    let parts: Vec<String> = labels.iter().zip(taken).map(|(label, n)| format!("{label} {n}")).collect();
    lines.push(format!("{}{title} in this match: {}", nav_log::PREFIX, parts.join(", ")));
}

/// The bots' drift (`nav_drift::report`).
fn drift(bots: &Bots, lines: &mut Vec<String>) {
    let tallies: Vec<(usize, &nav_drift::Tally)> = bots.bots.iter().flatten().map(|bot| (bot.place, &bot.measured.drift)).collect();
    lines.extend(nav_drift::report(&tallies));
}

/// [S5] The reckoning's error at ground worlds, along and across the world's own move.
fn cross_track(_: &Bots, lines: &mut Vec<String>) {
    let (along, across) = nav_drift::cross_track::take();
    lines.push(format!("{}{}", nav_log::PREFIX, nav_drift::cross_track::line(&along, &across)));
}

/// The motor's precise mode on thin tops (`precise::counts`).
fn precise_counts(_: &Bots, lines: &mut Vec<String>) {
    lines.push(format!("{}{}", nav_log::PREFIX, precise::counts::line()));
}

/// [patch 143] The bots' keep-off from enemy carriers' strikes (`carrier_strike.rs`).
fn carrier_keep(bots: &Bots, lines: &mut Vec<String>) {
    let mut keep = carrier_strike::KeepCounts::default();
    for bot in bots.bots.iter().flatten() {
        keep.add(&bot.measured.carrier_keep);
    }
    lines.push(format!("{}{}", nav_log::PREFIX, keep.line()));
}

/// The strikes the bots pressed the key for (`drive/strike.rs`): Arms Race's line alone, no other mode has one to press.
fn strikes(bots: &Bots, lines: &mut Vec<String>) {
    let pressed: u32 = bots.bots.iter().flatten().map(|bot| bot.measured.swings.count).sum();
    if pressed > 0 {
        lines.push(format!("{}battery strikes pressed this match: {pressed}", nav_log::PREFIX));
    }
}

/// The same error as `cross track`, split by what the body did and by the world's age.
fn cross_track_split(_: &Bots, lines: &mut Vec<String>) {
    let split = nav_drift::cross_track::take_split();
    lines.extend(nav_drift::cross_track::split_lines(&split).into_iter().map(|line| format!("{}{line}", nav_log::PREFIX)));
}

/// [A388 step 2b] The lip guard's forecasts this match: asked anew, and the same ask's answer used again.
fn lip_forecasts(bots: &Bots, lines: &mut Vec<String>) {
    let (asked, reused) = bots.bots.iter().flatten().fold((0u64, 0u64), |(a, r), bot| (a + u64::from(bot.lips.lip_memo.asked), r + u64::from(bot.lips.lip_memo.reused)));
    lines.push(format!("{}lip guard forecasts this match: asked {asked}, the same ask's answer used again {reused}", nav_log::PREFIX));
}

/// [M2] The replacement key sets the lip guard did not play again within one ask.
fn lip_repeats(_: &Bots, lines: &mut Vec<String>) {
    lines.push(format!(
        "{}lip guard key sets not played again within an ask in this match: {}",
        nav_log::PREFIX,
        drive::lip_repeats::take()
    ));
}

/// [core ways] The energy cores' ways in: made at load, asks in play and what answered them, the ways dropped as the live
/// fields of their box changed, the searches in play, sliced and begun again, and the polls their askers waited.
fn core_ways(bots: &Bots, lines: &mut Vec<String>) {
    let ways = bots.memo.zone_way_counts();
    lines.push(format!(
        "{}core ways in this match: made at load {} in {:.1} ms; asked in play {}, kept answers {}, dropped as the live fields in their box changed {}, searched in play {}, over more than one poll {} in {} runs, begun again as the fields changed {}, polls the askers waited {} (the longest {})",
        nav_log::PREFIX,
        ways.prewarmed,
        ways.prewarm_ms,
        ways.asks,
        ways.kept_answers,
        ways.dropped,
        ways.searches,
        ways.sliced,
        ways.runs,
        ways.restarts,
        ways.waited_polls,
        ways.longest_wait
    ));
}

/// [crossing prewarm] The routed crossings' entry searches asked in play, and of them searched then (not made at load).
fn crossing_entries(bots: &Bots, lines: &mut Vec<String>) {
    let (entry_asks, entry_searches) = bots.memo.entry_counts();
    lines.push(format!(
        "{}crossing entries this match: asked in play {entry_asks}, searched then {entry_searches} (the rest made at map load)",
        nav_log::PREFIX
    ));
}

/// [entry slices] The asks another armour's way answered (searches the bound cut), the searches run over more than one poll
/// and their runs, those dropped as the zones changed under them, and the polls their askers waited for an answer.
fn crossing_slices(bots: &Bots, lines: &mut Vec<String>) {
    let slices = bots.memo.slice_counts();
    lines.push(format!(
        "{}crossing entry slices this match: searches cut by the bound {}, searches over more than one poll {} in {} runs, dropped as the zones changed {}, polls the askers waited {} (the longest {})",
        nav_log::PREFIX,
        slices.bound,
        slices.sliced,
        slices.runs,
        slices.restarts,
        slices.waited_polls,
        slices.longest_wait
    ));
}

/// [entry steps] The entry searches (at load and in play) walked on another armour's kept steps, and the steps made anew.
fn crossing_steps(_: &Bots, lines: &mut Vec<String>) {
    let (steps_reused, steps_made) = plays::memo::entry_steps_counts::take();
    lines.push(format!(
        "{}crossing entry searches in this match: on kept steps {steps_reused}, steps made {steps_made}",
        nav_log::PREFIX
    ));
}

/// [bot CPU] The lip guard forecasts' sweeps remembered (`body::stays_up`; cleared when the thread's last match with bots ends).
fn sweep_memo_line(_: &Bots, lines: &mut Vec<String>) {
    note_sweeps();
    let [asked, remembered, turned] = here(|c| take_all(&c.sweep_memo));
    let most = sweep_memo::counts().most;
    lines.push(format!(
        "{}sweep memo in this match: asked {asked}, remembered {remembered}, generations turned {turned}, most entries on this thread {most} ({:.1} MB at {} bytes an entry)",
        nav_log::PREFIX,
        most as f64 * sweep_memo::entry_bytes() as f64 * 8.0 / 7.0 / 1e6,
        sweep_memo::entry_bytes()
    ));
}

/// [bot CPU] The sweeps' casts not run under a kept contact at fraction 0 their contact could not replace.
fn zero_tie_skips(_: &Bots, lines: &mut Vec<String>) {
    let (tri_skips, prim_skips) = mapdata::controller::take_zero_tie_skips();
    lines.push(format!(
        "{}sweep casts skipped under a kept contact at fraction 0 since the last match end (every sweep on this server, grid builds too): triangles {tri_skips}, primitives {prim_skips}",
        nav_log::PREFIX
    ));
}

/// [fine any] The plays' fine-spot checks that stopped at their first spot.
fn fine_any(_: &Bots, lines: &mut Vec<String>) {
    let [cut, hold, peek] = plays::goals::fine_any::take();
    lines.push(format!(
        "{}fine-spot checks stopped at their first spot in this match: Cut {} ({} found one), HoldExit {} ({}), Crossfire peek spots {} ({})",
        nav_log::PREFIX,
        cut.0,
        cut.1,
        hold.0,
        hold.1,
        peek.0,
        peek.1
    ));
}

/// [lip fixpoint] The lip guard's stop forecasts ended at their body's fixpoint, and the steps skipped.
fn lip_fixpoint(_: &Bots, lines: &mut Vec<String>) {
    let (fixpoints, skipped) = body::lip_fixpoint::take();
    lines.push(format!(
        "{}lip guard forecasts ended at their fixpoint in this match: {fixpoints}, {skipped} steps skipped",
        nav_log::PREFIX
    ));
}

/// [A388 (e) gap 16] The reckoning's steps the client's legs crouched (both broken, the key up).
fn legs_crouched(_: &Bots, lines: &mut Vec<String>) {
    lines.push(format!(
        "{}kept controller steps crouched by both legs broken with the crouch key up in this match: {}",
        nav_log::PREFIX,
        body::kept_clock::take_legs_crouched()
    ));
}

/// [A388 (e) gap 18] The worlds a carrier's computed level gave the body's speed level, and the battery's term read.
fn carrier_levels(_: &Bots, lines: &mut Vec<String>) {
    lines.push(format!(
        "{}carrier levels applied in this match: {} worlds; the battery's term {}",
        nav_log::PREFIX,
        body::carrier_levels::take(),
        survarium::v026g::bot_skills::carried_battery_term().map_or_else(|| "not in the data".to_string(), |term| format!("{term:+.3}"))
    ));
}

/// [A388 step 2b] The lip guard's forecasts the margin point's walker-ground test alone called off, and the margin points it
/// could not test (no client walker on the grid).
fn margin_walk_offs(_: &Bots, lines: &mut Vec<String>) {
    let (walk_offs, no_walker, refused) = body::margin_walk_offs::take();
    lines.push(format!(
        "{}lip guard forecasts called off by the margin point's walker-ground test alone in this match: {walk_offs}; margin points not tested for a grid with no client walker: {no_walker}; walk-offs the client's body at rest refused: {refused}",
        nav_log::PREFIX
    ));
}

/// The client rests made at the margin points, their time, and the answers kept.
fn margin_rests(_: &Bots, lines: &mut Vec<String>) {
    let (rests, rest_us, rest_max_us) = body::margin_walk_offs::take_rests();
    let rest_hits = body::margin_walk_offs::take_rest_hits();
    let rest_held = body::margin_walk_offs::take_rest_held();
    lines.push(format!(
        "{}lip guard client rests at margin points in this match: {rests} made, {rest_us:.0} µs in all ({:.1} µs each, the longest {rest_max_us:.1} µs); {rest_hits} answered from the cache; {rest_held} ended early, held still off the ground",
        nav_log::PREFIX,
        rest_us / rests.max(1) as f64
    ));
}

/// [Gap 10] The reckoned jumps the worlds' selectors refused, and the worlds in a jump the reckoning had none of.
fn world_jumps(_: &Bots, lines: &mut Vec<String>) {
    let (dropped, unseen, started, clips, changed) = jump_arc::world_jumps::take();
    lines.push(format!(
        "{}world jumps in this match: {dropped} reckoned jumps dropped (the selector out of the jump a tick after the press), {unseen} worlds before a jump's landing with none reckoned ({started} started from the press), {clips} reckoned jumps on the world's clip ({changed} differing from the keys')",
        nav_log::PREFIX
    ));
}

/// [Gap 5] The hands' sprint refusals the worlds showed, held to the next world.
fn world_refusals(_: &Bots, lines: &mut Vec<String>) {
    let ([busy, melee, aim], changed) = sprint_gates::world_refusals::take();
    lines.push(format!(
        "{}world sprint refusals in this match: gun busy {busy}, melee {melee}, aim not down {aim}; {changed} changed a reckoned body's gates",
        nav_log::PREFIX
    ));
}

/// [register #24] The worlds that showed the aim refused (AIM held, the gun not aimed), held to the next world.
fn world_aim_refusals(_: &Bots, lines: &mut Vec<String>) {
    let (refused, changed) = sprint_gates::world_aim_refusals::take();
    lines.push(format!(
        "{}world aim refusals in this match: {refused} worlds with AIM held and the gun not aimed; {changed} changed a reckoned body's aimed class",
        nav_log::PREFIX
    ));
}

/// [pull unknown] The legs carried into routes made from others, and those a splice replaced (`path::unverified::take_carried`).
fn unverified_carried(_: &Bots, lines: &mut Vec<String>) {
    let [gates, splice, jump_stand, cut] = path::unverified::take_carried();
    lines.push(format!(
        "{}unverified legs carried into routes made from others in this match: through door gates {gates}, through splices (threat detours, relays) {splice}, through a jump or a stand {jump_stand}; cut with a spliced stretch {cut}",
        nav_log::PREFIX
    ));
}

/// [keys] The walk keys' and the crouch key's changes by the stage that made them (`key_sources`).
fn key_source_lines(_: &Bots, lines: &mut Vec<String>) {
    lines.extend(key_sources::lines().into_iter().map(|line| format!("{}{line}", nav_log::PREFIX)));
}

/// The steady creep's ticks.
fn steady_creeps(_: &Bots, lines: &mut Vec<String>) {
    let (steady, unparks) = drive::steady_creeps::take();
    lines.push(format!(
        "{}steady creep ticks in this match: {steady}, of them {unparks} letting the move go to leave on site",
        nav_log::PREFIX
    ));
}

/// [F42] The reckoned steps of bodies with both legs broken by their crouch selector state: two lines of one read
/// (`body::creep_steps::take`).
fn creep_steps(_: &Bots, lines: &mut Vec<String>) {
    let (on_site, run, unknown, worlds, stagger, said) = body::creep_steps::take();
    lines.push(format!(
        "{}both-legs-broken steps reckoned in this match: {on_site} on site, {run} crouch run, {unknown} state not known; {worlds} worlds said the state; {stagger} stagger events seen (any body)",
        nav_log::PREFIX
    ));
    // [F42] How often an event the reckoning does not see flipped the state between two worlds.
    let body::creep_steps::Said { agreed, missed_run, missed_on_site, not_reckoned } = said;
    lines.push(format!(
        "{}both-legs-broken worlds against the reckoned state at their tick in this match: {agreed} the same, {missed_run} run where it reckoned on site, {missed_on_site} on site where it reckoned the run (unseen events), {not_reckoned} with no reckoned state there",
        nav_log::PREFIX
    ));
}

/// [A388 (e) gap 5] Every body's reloads from the worlds: the reckoned sights and sprint refused to the clip's end.
fn world_reloads(_: &Bots, lines: &mut Vec<String>) {
    let (read, changed, not_read, tube) = sprint_gates::world_reloads::take();
    lines.push(format!(
        "{}world reloads in this match: {read} with the clip's end read, {changed} of them changed a reckoned body's gates, {not_read} with no end read, {tube} worlds in a tube's loop (held to the next world)",
        nav_log::PREFIX
    ));
}

/// [A388] The kept controllers' CPU: their steps and the time a step took.
///
/// A line in every build, and the bench's second, which prints the first's read again: so the two are one reader.
fn kept_steps(_: &Bots, lines: &mut Vec<String>) {
    let reckoning = body::kept_clock::take(body::kept_clock::Of::Reckoning);
    let forecast = body::kept_clock::take(body::kept_clock::Of::Forecast);
    // [press forecast] Its ground chains and flights (`body::press_forecast`), last on the line so the parts before keep their place.
    let press = body::kept_clock::take(body::kept_clock::Of::Press);
    let (steps, ns) = (reckoning.steps, reckoning.ns);
    let (forecast_steps, forecast_ns) = (forecast.steps, forecast.ns);
    let (press_steps, press_ns) = (press.steps, press.ns);
    let (chains, flights) = motor::press_casts::take_match();
    let (left, ground, held) = body::kept_edges::take();
    lines.push(format!(
        "{}kept controller steps in this match: the reckoning's {steps}, {} ns a step, {:.1} ms in all; the lip guard forecast's {forecast_steps}, {} ns a step, {:.1} ms in all; the reckoning's off the ground {}: left the floor {left}, the walker's ground under the feet {ground}, no floor under them {held}; the press forecast's {press_steps}, {} ns a step, {:.1} ms in all, in {chains} chains and {flights} flights; controllers made anew (no kept one at the feet): the reckoning's {}, the lip guard forecast's {}, the press forecast's {}",
        nav_log::PREFIX,
        ns.checked_div(steps).unwrap_or(0),
        ns as f64 / 1e6,
        forecast_ns.checked_div(forecast_steps).unwrap_or(0),
        forecast_ns as f64 / 1e6,
        left + ground + held,
        press_ns.checked_div(press_steps).unwrap_or(0),
        press_ns as f64 / 1e6,
        reckoning.anew,
        forecast.anew,
        press.anew,
    ));
    // [CPU] In the bench: the same steps on the thread's CPU (`cpu_time`: without the time the thread waited for a core, which
    // the wall time above counts on a loaded machine).
    #[cfg(test)]
    lines.push(format!(
        "{}kept controller steps on the thread's CPU in this match: the reckoning's {:.1} ms, {} ns a step; the lip guard forecast's {:.1} ms, {} ns a step; the press forecast's {:.1} ms, {} ns a step",
        nav_log::PREFIX,
        reckoning.cpu_ns as f64 / 1e6,
        reckoning.cpu_ns.checked_div(reckoning.steps).unwrap_or(0),
        forecast.cpu_ns as f64 / 1e6,
        forecast.cpu_ns.checked_div(forecast.steps).unwrap_or(0),
        press.cpu_ns as f64 / 1e6,
        press.cpu_ns.checked_div(press.steps).unwrap_or(0),
    ));
}

/// [take-off rest] The rests brought onto a jump link's take-off before their ask, and the presses from there.
fn takeoff_rests(_: &Bots, lines: &mut Vec<String>) {
    lines.push(format!("{}{}", nav_log::PREFIX, motor::takeoff_rests::take_match_line()));
}

/// [A388 step 3] The reckoning's jump presses by what flew them, and how the client's flights ended.
fn flown_jumps(_: &Bots, lines: &mut Vec<String>) {
    let [short, sprint, not_forward, landed, falling] = body::flown_jumps::take();
    lines.push(format!(
        "{}reckoned jumps in this match: flown by the client's jump {} (short {short}, sprint {sprint}), on the clip with a side or back key {not_forward}; flights ended on the ground {landed}, falling on {falling}",
        nav_log::PREFIX,
        short + sprint
    ));
}

/// [landing walk] The walk after the client's flights' landings: resumed from the jump's own travel, against the blend speed
/// the keys held through the flight had reached.
fn landing_walk(_: &Bots, lines: &mut Vec<String>) {
    let [(rn, rb, rt), (pn, pb, pt)] = body::flown_jumps::take_landing_walk();
    lines.push(format!(
        "{}walk after flown landings in this match: the reckoning's {rn} (from the jump's travel {rt:.2} m/s, not the blend's {rb:.2} m/s, means), the press forecast's {pn} ({pt:.2} m/s, not {pb:.2} m/s)",
        nav_log::PREFIX,
    ));
}

#[cfg(test)]
mod tests {
    use std::sync::Barrier;

    use super::super::{Trace, Tuning, guns};
    use super::*;
    use crate::v026g::bots::side::Side;

    fn bots(match_id: u32) -> Bots {
        Bots::new(match_id, survarium::v026g::maps::RuleMode::Batteries, 0, &[Side::FIRST, Side::SECOND], &[true, false], &[None, None], Arc::new(Tuning::default()), Trace::none(0))
    }

    /// `n` of a plain counter, of one with a reader of its own, and of one kept in parts.
    fn count(n: u64) {
        for _ in 0..n {
            guns::reload_picks::count(None);
            drive::steady_creeps::count(false);
            body::creep_steps::world();
        }
    }

    /// The report has `n` of each of [`count`]'s.
    fn reports(bots: &Bots, n: u64) {
        says(&bots.drift_report(), n);
    }

    fn says(lines: &[String], n: u64) {
        for said in [
            format!("{}empty-clip reload reads in this match: by the world's pick 0, of them unlike the magazine's 0, no pick yet {n}", nav_log::PREFIX),
            format!("{}steady creep ticks in this match: {n}, of them 0 letting the move go to leave on site", nav_log::PREFIX),
        ] {
            assert!(lines.contains(&said), "no line {said:?} in {lines:#?}");
        }
        let worlds = format!("; {n} worlds said the state; ");
        assert!(lines.iter().any(|line| line.contains(&worlds)), "no {worlds:?} in {lines:#?}");
    }

    fn outside() -> bool {
        here(|c| std::ptr::eq(c, &OUTSIDE))
    }

    #[test]
    fn two_matches_in_turn_on_one_thread_count_apart_and_ones_end_leaves_the_others_counts() {
        let (first, second) = (bots(0xC0_0001), bots(0xC0_0002));
        let (firsts, seconds) = (first.counts(), second.counts());
        for _ in 0..3 {
            {
                let _counting = firsts.enter();
                count(2);
            }
            {
                let _counting = seconds.enter();
                count(5);
            }
        }
        // The first one's end: its own numbers alone.
        reports(&first, 6);
        drop((first, firsts));
        // The second goes on over it and still has its numbers from before.
        {
            let _counting = seconds.enter();
            count(5);
        }
        reports(&second, 20);
        assert!(outside(), "no scope is left open");
    }

    #[test]
    fn two_matches_on_two_threads_count_apart_and_ones_end_leaves_the_others_counts() {
        let step = Barrier::new(2);
        // Each thread gives its report back, to be read when both are done: a failure on one would leave the other waiting.
        let (first, second) = std::thread::scope(|threads| {
            let first = threads.spawn(|| {
                let bots = bots(0xC0_0003);
                let counts = bots.counts();
                let _counting = counts.enter();
                step.wait();
                count(300);
                step.wait();
                // It ends while the other one plays on.
                let lines = bots.drift_report();
                step.wait();
                lines
            });
            let second = threads.spawn(|| {
                let bots = bots(0xC0_0004);
                let counts = bots.counts();
                let _counting = counts.enter();
                step.wait();
                count(700);
                step.wait();
                step.wait();
                count(1);
                bots.drift_report()
            });
            (first.join().unwrap(), second.join().unwrap())
        });
        says(&first, 300);
        says(&second, 701);
    }

    #[test]
    fn a_panic_in_a_match_leaves_its_thread_to_the_match_before_it() {
        let (outer, panics) = (bots(0xC0_0005), bots(0xC0_0006));
        let (outers, inner) = (outer.counts(), panics.counts());
        let panic = || {
            let _counting = inner.enter();
            count(4);
            std::panic::resume_unwind(Box::new("a match's panic"));
        };
        // As a worker has it: no match around the one that panics.
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(panic)).is_err());
        assert!(outside(), "the match that panicked still counts here");
        // And inside another one's scope.
        {
            let _counting = outers.enter();
            assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(panic)).is_err());
            count(1);
        }
        assert!(outside());
        reports(&outer, 1);
        reports(&panics, 8);
    }

    #[test]
    fn a_block_is_given_back_once_by_its_last_clone_and_starts_the_next_match_at_zero() {
        let counts = MatchCounts::new();
        let block: *const Counts = counts.0.0;
        let clone = counts.clone();
        drop(counts);
        {
            let _counting = clone.enter();
            count(9);
            here(|c| c.margin_rests.max_ns.raise_to(9));
        }
        assert!(!POOL.lock().unwrap().iter().any(|pooled| std::ptr::eq(*pooled, block)), "a clone still holds it");
        drop(clone);
        // Whichever blocks the next matches get, that one among them unless another test took it first.
        let next: Vec<MatchCounts> = (0..64).map(|_| MatchCounts::new()).collect();
        for taken in &next {
            let c = taken.0.0;
            assert_eq!(c.reload_picks.each_ref().map(Count::get), [0; 3]);
            assert_eq!(c.steady_creeps.each_ref().map(Count::get), [0; 2]);
            assert_eq!((c.creep_steps.worlds.get(), c.margin_rests.max_ns.get()), (0, 0));
        }
        let given = |block: *const Counts| next.iter().filter(|taken| std::ptr::eq(taken.0.0, block)).count();
        assert!(next.iter().all(|taken| given(taken.0.0) == 1), "two matches hold one block");
    }
}
