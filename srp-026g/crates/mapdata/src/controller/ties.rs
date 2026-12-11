//! [tie-safe] Answers that do not turn on which of two tied contacts a query met first.
//!
//! A sweep keeps its closest contact, and a face query its nearest face. Of two at one measure a place rule decides where the
//! exe has one (inside a mesh, between a compound's ordered children: [`super::Contact::replaces`]); where it has none (two
//! objects, children with no order, two placed faces) the first handed over stays. The world's parts and faces are handed
//! over in the order of their content, so the pick is a matter of the content alone; but it is still a pick: the content
//! order turned round keeps the other one, and a jump, a walk or a rest played from there can end otherwise. Measured on
//! level_08 and level_04 (Batteries, every job run in both orders): 0.1 % of the grid's jobs end otherwise,
//! and two of them are a hop bots fail 15 % of the time and three floors that route a spawn's exit over a 2.9 m drop.
//!
//! The rule: an answer that turns on such a pick claims the less of the two. [`settled`] runs a play watched: its queries
//! mark the thread when two contacts that differ tie with no place rule between them ([`offer`], [`mark`]), and the casts
//! the sweeps skip under a kept contact at 0 are made where they could tie so ([`super::Bound::open_tie`]). A play that met
//! no such tie is its answer, at the cost of the watch alone. One that met one is played again in the content order turned
//! round ([`order`]); where the two answers differ the caller's `safer` makes the answer (a jump that is not made, a floor
//! that does not hold a body, a walk that does not pass).
//!
//! The answer is a function of the content and of these fixed orders: nothing of the world's trees is in it.
//!
//! What it does not reach: a tie's pick is tried two ways, not every way. Three contacts at one measure, or two ties in one
//! play, have more outcomes than the two orders play (measured against the trees' order, which is a third: 99 % of the memo
//! sites' jobs that differ there differ turned round too). [`settled`] takes the number of orders to try for a pass cheap
//! enough to try more (the held floors'; [`sort_key`]: a further order shuffles the places by their content's digests).
//! And the one-object ray of a steep hit's second look (`Solids::look_ray`) keeps, among the parts of an object that has
//! no order of its own, the first in the object's own stored order: that order is the object's content, and it is neither
//! turned nor marked. And a mesh with no rank (one with a corner that is not a finite number: its game tree is not
//! made) offers its triangles in its own tree's order in every play: two of them tied are marked, and no order turns them.

use std::cell::Cell;

use super::Contact;

/// What this thread's queries do about ties now.
#[derive(Clone, Copy)]
struct State {
    /// The order the parts and faces of a query are handed over in: 0 by content, 1 by content turned round, more: shuffled
    /// by their content's digests and that number ([`sort_key`]).
    order: u8,
    /// Whether a play is watched: the sweeps make the casts that could only tie ([`play`]).
    watching: bool,
    /// A tie that turns on the order was met since the flag was last cleared.
    seen: bool,
}

thread_local! {
    static STATE: Cell<State> = const { Cell::new(State { order: 0, watching: false, seen: false }) };
    /// This thread's counts since [`take_counts`]: for each [`Site`], the plays played again and the answers the rule made.
    static COUNTS: Cell<Counts> = const { Cell::new([[0; 3]; SITES]) };
}

/// The plays the rule settles, for its counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Site {
    /// A press's own flights in a scan (`WalkGrid::scan_press_with`: the rim, gap and narrow passes' jumps).
    Scan,
    /// A neighbour's flights of a scored press (the same scan's step 3).
    Neighbour,
    /// A press's run-up's rest (`WalkGrid::rest_on_takeoff`).
    PressRest,
    /// The fastest kit's flight of a press (`WalkGrid::fly_fast`).
    Fast,
    /// A link's window of leads (`WalkGrid::trim_lead_bits`).
    Leads,
    /// A walk link's check (`WalkGrid::walk_link`).
    Walk,
    /// A bridge's walk (`bridge_lines`).
    Bridge,
    /// A low riser's gait (`walk_gait_job`).
    Gait,
    /// An edge floor's hold (`held_floors`).
    Held,
    /// The edge floors the orders differ on, and those of them kept: no order drops the body (`held_floors`).
    HeldKept,
    /// A held floor's way down (`walk_drop`).
    HeldDrop,
    /// A floor that comes back (`rest_floors`).
    Rest,
    /// A floor the walls give back (`wall_give_back`).
    GiveBack,
    /// A drop's check (`drop_check`).
    Drop,
    /// A share-0 link's landing (`share0`).
    Share0,
    /// A pressed down-gap link's own landing (`judge_drop`).
    DropLanding,
    /// Every other pass.
    Other,
}

const SITES: usize = 17;

/// For each [`Site`] (in [`Site::ALL`]'s order): the plays played again, the answers the rule made, and the plays in all.
pub(crate) type Counts = [[u64; 3]; SITES];

impl Site {
    const ALL: [Site; SITES] = [
        Site::Scan,
        Site::Neighbour,
        Site::PressRest,
        Site::Fast,
        Site::Leads,
        Site::Walk,
        Site::Bridge,
        Site::Gait,
        Site::Held,
        Site::HeldKept,
        Site::HeldDrop,
        Site::Rest,
        Site::GiveBack,
        Site::Drop,
        Site::Share0,
        Site::DropLanding,
        Site::Other,
    ];

    /// The site's name in the log.
    pub fn name(self) -> &'static str {
        match self {
            Site::Scan => "presses' own flights",
            Site::Neighbour => "neighbours' flights",
            Site::PressRest => "press rests",
            Site::Fast => "fast flights",
            Site::Leads => "lead windows",
            Site::Walk => "walk links",
            Site::Bridge => "bridges",
            Site::Gait => "riser gaits",
            Site::Held => "held floors",
            Site::HeldKept => "tied floors kept",
            Site::HeldDrop => "held floors' drops",
            Site::Rest => "rest floors",
            Site::GiveBack => "floors given back",
            Site::Drop => "drop checks",
            Site::Share0 => "share-0 landings",
            Site::DropLanding => "drop landings",
            Site::Other => "other passes",
        }
    }
}

/// The order this thread's queries hand their parts and faces over in ([`sort_key`]).
#[inline]
pub(crate) fn order() -> u8 {
    STATE.get().order
}

/// Whether a play is watched on this thread ([`play`]).
#[cfg(test)]
pub(crate) fn watching() -> bool {
    STATE.get().watching
}

/// The thread's order ([`order`]) and whether its play is watched, read once (a sweep's: the match server's bots sweep on
/// threads that play nothing, in the content order and unwatched). A watched play's sweep makes the casts it would skip under a
/// kept contact at 0 where they could tie it with no place rule between them ([`super::Bound::open_tie`]), so the tie is seen.
#[inline]
pub(crate) fn play() -> (u8, bool) {
    let s = STATE.get();
    (s.order, s.watching)
}

/// What of this thread's state an answer kept on the thread depends on, for its key: the order and whether it was watched
/// (an answer worked out unwatched has not made the skipped casts, so its tie flag is not a watched play's).
#[inline]
pub(crate) fn kept_key() -> u8 {
    let s = STATE.get();
    s.order << 1 | u8::from(s.watching)
}

/// A place's key in the order `order`, for a part or a face at `rank` in the content order whose content's digest is
/// `digest`. The content order and that turned round are the ranks'; a further order shuffles the places by a mix of the
/// digest and the order's number, places of one digest staying in their ranks' order. Every order is one of the content: two
/// worlds that hold the same parts (among others) hand them over alike in each (a shuffle of the ranks would not be: a part
/// far away moves every rank after its own).
#[inline]
pub(crate) fn sort_key(order: u8, rank: u32, digest: impl FnOnce() -> u128) -> (u64, u32) {
    match order {
        0 => (0, rank),
        1 => (0, u32::MAX - rank),
        k => {
            // The 64-bit finaliser of MurmurHash3 over the digest's halves and the order's number.
            let d = digest();
            let mut x = ((d as u64) ^ ((d >> 64) as u64).rotate_left(29) ^ u64::from(k)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
            x ^= x >> 33;
            x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
            x ^= x >> 33;
            (x, rank)
        }
    }
}

/// A tie that turns on the order was met.
#[inline]
pub(crate) fn mark() {
    let mut s = STATE.get();
    if !s.seen {
        s.seen = true;
        STATE.set(s);
    }
}

/// A contact `c` that the keeper took (its filter passed) and that did not replace the one it keeps, `kept`: where the two
/// are at one fraction with no place rule between them and differ in what a caller reads (the point, the normal, the
/// surface, the object the tick's second look is cast against), the thread is marked.
#[inline]
pub(crate) fn offer(c: &Contact, kept: &Contact) {
    if c.t == kept.t
        && !kept.place().wins_tie(&c.place())
        && (c.point != kept.point || c.normal != kept.normal || c.on != kept.on || c.object != kept.object)
    {
        mark();
    }
}

/// `job`'s answer for a table kept on this thread, with whether it met a tie: the thread's flag keeps what it had and takes
/// that. The table keeps the flag beside the answer and gives it back on every hit ([`replay`]), under a key that holds
/// [`kept_key`].
pub(crate) fn kept<R>(job: impl FnOnce() -> R) -> (R, bool) {
    let before = STATE.get();
    STATE.set(State { seen: false, ..before });
    let out = job();
    let now = STATE.get();
    STATE.set(State { seen: before.seen || now.seen, ..now });
    (out, now.seen)
}

/// A kept answer taken again: the tie its working out met ([`kept`]).
#[inline]
pub(crate) fn replay(tied: bool) {
    if tied {
        mark();
    }
}

/// Puts the thread's state back however a scope ends.
struct Back(State);

impl Drop for Back {
    fn drop(&mut self) {
        STATE.set(self.0);
    }
}

/// `job` in the content order and unwatched, whatever the thread's play is: for a play on a world of the builder's own (the
/// flat floor a walk-up is measured on), whose answer is no matter of the map's ties and is kept under no order's key.
pub(crate) fn plain<R>(job: impl FnOnce() -> R) -> R {
    let before = STATE.get();
    let _back = Back(before);
    STATE.set(State { order: 0, watching: false, seen: false });
    job()
}

/// `run`'s answer where no pick among tied contacts changes it, else `safer` of two that differ (module documentation):
/// `run` is played watched in the content order; if it met a tie that turns on the order it is played again in each of the
/// further `orders - 1` orders until one answers otherwise. `orders` is 2 or more. The thread's own flag is left as it was:
/// this answer is settled, so a play around it does not turn on its ties.
pub(crate) fn settled<R: PartialEq>(site: Site, orders: u8, run: impl Fn() -> R, safer: impl FnOnce(R, R) -> R) -> R {
    settled_by(site, orders, run, |a, b| a == b, safer)
}

/// [`settled`] with the caller's own reading of two answers as one (`same`): for an answer that carries counts of the work
/// done beside what it claims.
pub(crate) fn settled_by<R>(site: Site, orders: u8, run: impl Fn() -> R, same: impl Fn(&R, &R) -> bool, safer: impl FnOnce(R, R) -> R) -> R {
    debug_assert!(orders >= 2);
    #[cfg(test)]
    if RAW.get() {
        return run();
    }
    let _back = Back(STATE.get());
    // The content order first; a test may ask for another ([`first_order`]): the answer must be the same.
    let watched = first_order().min(orders - 1);
    STATE.set(State { order: watched, watching: true, seen: false });
    count(site, 2);
    let first = run();
    if !STATE.get().seen {
        return first;
    }
    count(site, 0);
    for order in (0..orders).filter(|&order| order != watched) {
        STATE.set(State { order, watching: false, seen: false });
        let other = run();
        if !same(&first, &other) {
            count(site, 1);
            return safer(first, other);
        }
    }
    first
}

/// [`settled_by`]'s answer beside the content order's own (what `run` answers in the content order, whether or not it met a
/// tie): for a caller whose choice among settled answers must not come out over the content order's own choice (a press is
/// chosen among presses; the rim scan's pick, `grid::rim`). The plays, the counts and the settled answer are
/// [`settled_by`]'s; the content order's answer is the first play's where that was the content order's, else the content
/// order's own play (the first of the further ones).
pub(crate) fn settled_with_content<R: Clone>(site: Site, orders: u8, run: impl Fn() -> R, same: impl Fn(&R, &R) -> bool, safer: impl FnOnce(R, R) -> R) -> (R, R) {
    debug_assert!(orders >= 2);
    #[cfg(test)]
    if RAW.get() {
        let out = run();
        return (out.clone(), out);
    }
    let _back = Back(STATE.get());
    let watched = first_order().min(orders - 1);
    STATE.set(State { order: watched, watching: true, seen: false });
    count(site, 2);
    let first = run();
    if !STATE.get().seen {
        return (first.clone(), first);
    }
    count(site, 0);
    let mut content = (watched == 0).then(|| first.clone());
    for order in (0..orders).filter(|&order| order != watched) {
        STATE.set(State { order, watching: false, seen: false });
        let other = run();
        if order == 0 {
            content = Some(other.clone());
        }
        if !same(&first, &other) {
            count(site, 1);
            let content = content.unwrap_or_else(|| first.clone());
            return (safer(first, other), content);
        }
    }
    let content = content.unwrap_or_else(|| first.clone());
    (first, content)
}

/// Every order's answer of a play that met a tie ([`played_all`]): the first play's, and the further orders' in their order
/// (empty where the first play met no tie that turns on the order: its answer is every order's).
pub(crate) struct Plays<R> {
    pub(crate) first: R,
    pub(crate) others: Vec<R>,
}

/// `run` played watched in the content order and, where it met a tie that turns on the order, in each of the further
/// `orders - 1` orders: every answer ([`Plays`]), for a caller whose rule reads more than whether two answers differ (the
/// held floors', `grid::held_floors`: how far a body falls in an order that drops it). `decided` says whether the answers
/// differ, for the site's count. The thread's own flag is left as it was.
pub(crate) fn played_all<R>(site: Site, orders: u8, run: impl Fn() -> R, decided: impl FnOnce(&Plays<R>) -> bool) -> Plays<R> {
    debug_assert!(orders >= 2);
    #[cfg(test)]
    if RAW.get() {
        return Plays { first: run(), others: Vec::new() };
    }
    let _back = Back(STATE.get());
    let watched = first_order().min(orders - 1);
    STATE.set(State { order: watched, watching: true, seen: false });
    count(site, 2);
    let first = run();
    if !STATE.get().seen {
        return Plays { first, others: Vec::new() };
    }
    count(site, 0);
    let others = (0..orders)
        .filter(|&order| order != watched)
        .map(|order| {
            STATE.set(State { order, watching: false, seen: false });
            run()
        })
        .collect();
    let plays = Plays { first, others };
    if decided(&plays) {
        count(site, 1);
    }
    plays
}

/// One answer of a rule that reads a settled play's orders itself, for its site's counts: an answer the orders differed on
/// (the site's plays and those played again), and whether the rule made another of it than the plain rule's (decided).
pub(crate) fn note_kept(site: Site, changed: bool) {
    count(site, 2);
    count(site, 0);
    if changed {
        count(site, 1);
    }
}

fn count(site: Site, which: usize) {
    let mut counts = COUNTS.get();
    counts[site as usize][which] += 1;
    COUNTS.set(counts);
}

/// This thread's counts since the last take, cleared: for each site, (its name, the plays played again, the answers the
/// rule made).
pub(crate) fn take_counts() -> Counts {
    COUNTS.replace([[0; 3]; SITES])
}

/// This thread's counts as they stand, left as they are: a memo job's own counts are what they grow by while it runs
/// ([`grown_since`]).
pub(crate) fn standing() -> Counts {
    COUNTS.get()
}

/// What this thread's counts grew by since they stood at `before` ([`standing`]): the counts of the plays in between, which
/// the memo stores beside a job's result and adds again where the result is taken and the job is not run
/// ([`add_counts`]), so a build's counts are the same whatever it took from the memo.
pub(crate) fn grown_since(before: Counts) -> Counts {
    let mut grown = COUNTS.get();
    for (g, b) in grown.iter_mut().zip(before) {
        g[0] -= b[0];
        g[1] -= b[1];
        g[2] -= b[2];
    }
    grown
}

/// Counts of another thread added to this thread's (a worker's, at its end: `grid::controlled::parallel`).
pub(crate) fn add_counts(counts: Counts) {
    let mut mine = COUNTS.get();
    for (m, c) in mine.iter_mut().zip(counts) {
        m[0] += c[0];
        m[1] += c[1];
        m[2] += c[2];
    }
    COUNTS.set(mine);
}

/// [`take_counts`]'s rows named, the sites with a play only: (the site, its plays, those played again, the answers the rule
/// made).
pub(crate) fn named(counts: Counts) -> Vec<(&'static str, u64, u64, u64)> {
    Site::ALL.iter().zip(counts).filter(|(_, c)| c[2] > 0).map(|(s, c)| (s.name(), c[2], c[0], c[1])).collect()
}

#[cfg(test)]
pub(crate) fn with_order<R>(order: u8, job: impl FnOnce() -> R) -> R {
    let before = STATE.get();
    let _back = Back(before);
    STATE.set(State { order, watching: false, seen: false });
    job()
}

#[cfg(test)]
thread_local! {
    /// A test's raw play on this thread ([`raw`]).
    static RAW_HERE: Cell<bool> = const { Cell::new(false) };
    /// A test's first order ([`first_order`]), or [`NOTHING_SETTLED`].
    static FIRST: Cell<u8> = const { Cell::new(0) };
}

/// In place of a test's first order: its builds settle nothing ([`nothing_settled`]). No play has that many orders.
#[cfg(test)]
const NOTHING_SETTLED: u8 = u8::MAX;

/// A test's raw plays: [`settled_by`] plays once, in the thread's order. On this thread alone ([`raw`]), or on a test's
/// thread and the workers of its builds ([`nothing_settled`], which travels with the first order).
#[cfg(test)]
struct Raw;

#[cfg(test)]
impl Raw {
    fn get(&self) -> bool {
        RAW_HERE.get() || FIRST.get() == NOTHING_SETTLED
    }
}

#[cfg(test)]
static RAW: Raw = Raw;

/// The order a settled play is played in first, watched: the content order. A test sets another for its thread and the
/// workers of its builds ([`set_first_order`], `grid::controlled::parallel` hands it on): a settled answer is the same
/// whichever of its orders is played first.
#[inline]
pub(crate) fn first_order() -> u8 {
    #[cfg(test)]
    {
        FIRST.get()
    }
    #[cfg(not(test))]
    {
        0
    }
}

/// For a test: this thread's [`first_order`] from now on; the one it had.
#[cfg(test)]
pub(crate) fn set_first_order(order: u8) -> u8 {
    FIRST.replace(order)
}

/// For a test of a settled play: `job` with nothing settled, every query in the order `order` ([`with_order`]): what the
/// play answers in that order alone.
#[cfg(test)]
pub(crate) fn raw<R>(order: u8, job: impl FnOnce() -> R) -> R {
    struct Unraw;
    impl Drop for Unraw {
        fn drop(&mut self) {
            RAW_HERE.set(false);
        }
    }
    RAW_HERE.set(true);
    let _unraw = Unraw;
    with_order(order, job)
}

/// For a test that a decided play reaches what is built: `job` (a build, its workers too) with nothing settled, every
/// settled play played once, in the content order, unwatched, and that answer taken: what the content order alone builds.
#[cfg(test)]
pub(crate) fn nothing_settled<R>(job: impl FnOnce() -> R) -> R {
    struct First(u8);
    impl Drop for First {
        fn drop(&mut self) {
            FIRST.set(self.0);
        }
    }
    let _first = First(FIRST.replace(NOTHING_SETTLED));
    job()
}

/// For a test of a settled play: `job`'s answer, and how many plays of `site` it played again and how many answers the rule
/// made of them (this thread's counts, cleared before).
#[cfg(test)]
pub(crate) fn counted<R>(site: Site, job: impl FnOnce() -> R) -> (R, u64, u64) {
    let _ = take_counts();
    let out = job();
    let [again, decided, _] = take_counts()[site as usize];
    (out, again, decided)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_play_that_meets_no_tie_is_played_once() {
        let plays = Cell::new(0);
        let answer = settled(
            Site::Other,
            2,
            || {
                plays.set(plays.get() + 1);
                order()
            },
            |_, _| unreachable!("one play"),
        );
        assert_eq!((answer, plays.get()), (0, 1));
    }

    #[test]
    fn a_play_that_meets_a_tie_is_played_again_and_the_safer_answer_taken_where_they_differ() {
        let _ = take_counts();
        // The same answer in both orders: the first is kept.
        let same = settled(
            Site::Scan,
            2,
            || {
                mark();
                7
            },
            |_, _| unreachable!("the answers are equal"),
        );
        assert_eq!(same, 7);
        // Another answer turned round: the caller's safer one.
        let differs = settled(
            Site::Scan,
            2,
            || {
                mark();
                u32::from(order())
            },
            |a, b| a.min(b),
        );
        assert_eq!(differs, 0);
        // More orders: the first that differs ends it.
        let third = settled(
            Site::Held,
            8,
            || {
                mark();
                order() >= 3
            },
            |a, b| a && b,
        );
        assert!(!third);
        let counts = named(take_counts());
        assert_eq!(counts, vec![("presses' own flights", 2, 2, 1), ("held floors", 1, 1, 1)]);
    }

    /// The content order's own answer goes beside the settled one whichever order is played first, and a play that met a
    /// tie can be had in every order.
    #[test]
    fn the_content_orders_answer_and_every_orders() {
        let play = || {
            mark();
            u32::from(order()) + 5
        };
        assert_eq!(settled_with_content(Site::Other, 2, play, |a, b| a == b, |a, b| a.min(b)), (5, 5));
        assert_eq!(settled_with_content(Site::Other, 2, play, |a, b| a == b, |a, b| a.max(b)), (6, 5));
        let before = set_first_order(1);
        let turned = settled_with_content(Site::Other, 2, play, |a, b| a == b, |a, b| a.max(b));
        set_first_order(before);
        assert_eq!(turned, (6, 5), "the first play was the turned order's");
        assert_eq!(settled_with_content(Site::Other, 2, || u32::from(order()), |_, _| unreachable!("one play"), |_, _| unreachable!("one play")), (0, 0));
        let _ = take_counts();
        let all = played_all(Site::Held, 8, || {
            mark();
            order()
        }, |p| p.others.iter().any(|o| *o != p.first));
        assert_eq!((all.first, all.others), (0, vec![1, 2, 3, 4, 5, 6, 7]));
        let once = played_all(Site::Held, 8, order, |_| unreachable!("one play"));
        assert!(once.others.is_empty() && once.first == 0);
        note_kept(Site::HeldKept, true);
        note_kept(Site::HeldKept, false);
        assert_eq!(named(take_counts()), vec![("held floors", 2, 1, 1), ("tied floors kept", 2, 2, 1)]);
    }

    #[test]
    fn a_settled_answer_leaves_the_play_around_it_unmarked_and_a_kept_one_gives_its_tie_back() {
        let outer = settled(
            Site::Other,
            2,
            || {
                let inner = settled(
                    Site::Other,
                    2,
                    || {
                        mark();
                        order()
                    },
                    |a, b| a.max(b),
                );
                (inner, STATE.get().seen, watching())
            },
            |_, _| unreachable!("the outer play met no tie of its own"),
        );
        assert_eq!(outer, (1, false, true));
        let (answer, tied) = kept(|| {
            mark();
            3
        });
        assert!(tied && answer == 3);
        let (_, clean) = kept(|| 3);
        assert!(!clean);
        let replayed = settled(
            Site::Other,
            2,
            || {
                replay(tied);
                order()
            },
            |a, b| a + b,
        );
        assert_eq!(replayed, 1, "a kept answer's tie has the play played again");
    }

    #[test]
    fn the_orders_are_orders_of_the_content() {
        // Places by their digests: the rank r's digest is 7 r + 3, and the ranks 4 and 5 share one.
        let digest = |r: u32| u128::from(if r == 5 { 4 } else { r }) * 7 + 3;
        for order in 0..8u8 {
            let mut keys: Vec<(u64, u32)> = (0..1000u32).map(|r| sort_key(order, r, || digest(r))).collect();
            keys.sort_unstable();
            keys.dedup();
            assert_eq!(keys.len(), 1000, "order {order} keeps every rank apart");
        }
        let sorted = |order: u8, ranks: &[u32]| {
            let mut r = ranks.to_vec();
            r.sort_unstable_by_key(|&r| sort_key(order, r, || digest(r)));
            r
        };
        let all: Vec<u32> = (0..10).collect();
        assert_eq!(sorted(0, &all), all);
        assert_eq!(sorted(1, &all), (0..10).rev().collect::<Vec<_>>());
        let shuffled = sorted(2, &all);
        assert_ne!(shuffled, all);
        assert_ne!(shuffled, sorted(1, &all));
        assert_ne!(shuffled, sorted(3, &all));
        // Places of one digest stay in their ranks' order.
        let at = |r: u32| shuffled.iter().position(|&x| x == r).expect("a rank");
        assert_eq!(at(5), at(4) + 1);
        // A world that holds more places (every rank doubled, the same digests) hands the common ones over in the same order.
        for order in 0..8u8 {
            let mut wide: Vec<u32> = (0..10).collect();
            wide.sort_unstable_by_key(|&r| sort_key(order, 2 * r, || digest(r)));
            assert_eq!(wide, sorted(order, &all), "order {order} is the content's");
        }
    }
}
