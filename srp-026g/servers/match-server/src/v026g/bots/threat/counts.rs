//! What the threat answer did, counted for the bench's lines (nothing decides by a count), and a job's offers with their names
//! for the notes.

#[cfg(test)]
use mapdata::Vec3;

use super::super::side::Side;
#[cfg(test)]
use super::super::side::two_teams;
use super::super::view::Place;
#[cfg(test)]
use super::exposure::EXPOSED_M;
use super::exposure::Exposure;
use super::jobs::{JobEnd, JobEvent, PassedWhy, Role};

#[cfg(test)]
thread_local! {
    static CHECKED: std::cell::Cell<[u64; 2]> = const { std::cell::Cell::new([0; 2]) };
}

/// A route was looked at for exposure; the bench counts them and those
/// exposed ([`EXPOSED_M`]).
#[cfg(test)]
pub(crate) fn checked(seen: &Exposure) {
    CHECKED.with(|c| {
        let mut n = c.get();
        n[0] += 1;
        n[1] += u64::from(seen.metres > EXPOSED_M);
        c.set(n);
    });
}

#[cfg(not(test))]
pub(crate) fn checked(_: &Exposure) {}

/// The routes counted by [`checked`] so far and those exposed.
#[cfg(test)]
pub(crate) fn checks() -> [u64; 2] {
    CHECKED.with(|c| c.get())
}

/// How a route search with the covered regions kept out ended: a way round
/// (or none needed), none (the plain search follows), or one much longer than
/// the way through (which is taken).
#[derive(Clone, Copy, Debug)]
pub(crate) enum Searched {
    Round,
    NoWay,
    TooLong,
    /// The floors it may take ran out first.
    Budget,
}

#[cfg(test)]
thread_local! {
    static SEARCHES: std::cell::Cell<[u64; 4]> = const { std::cell::Cell::new([0; 4]) };
}

/// A route search was made with the covered regions kept out as a
/// preference (the bench's count).
#[cfg(test)]
pub(crate) fn searched(how: Searched) {
    SEARCHES.with(|c| {
        let mut n = c.get();
        n[how as usize] += 1;
        c.set(n);
    });
}

#[cfg(not(test))]
pub(crate) fn searched(_: Searched) {}

#[cfg(test)]
thread_local! {
    /// By place: the last detour's time and the metres the match's detours added to their routes.
    static ROUNDED: std::cell::RefCell<std::collections::HashMap<usize, (u32, f32)>> = std::cell::RefCell::new(std::collections::HashMap::new());
}

/// The bot at `place` took a route round the covered regions at `time`, `added_m` longer than the way it replaced (the
/// bench's count of what follows).
#[cfg(test)]
pub(crate) fn rounded(place: usize, time: u32, added_m: f32) {
    ROUNDED.with(|m| {
        let mut m = m.borrow_mut();
        let e = m.entry(place).or_insert((time, 0.0));
        *e = (time, e.1 + added_m.max(0.0));
    });
}

#[cfg(not(test))]
pub(crate) fn rounded(_: usize, _: u32, _: f32) {}

/// Whether the bot at `place` took such a route within `ms` before `time`
/// (one stamped later than `time` is another match's).
#[cfg(test)]
pub(crate) fn rounded_within(place: usize, time: u32, ms: u32) -> bool {
    ROUNDED.with(|m| m.borrow().get(&place).is_some_and(|&(t, _)| t <= time && time - t <= ms))
}

/// When the bot at `place` last took such a route, and the metres the match's detours added (the bench's count of detours
/// by team: a new stamp is a new one).
#[cfg(test)]
pub(crate) fn rounded_at(place: usize) -> Option<(u32, f32)> {
    ROUNDED.with(|m| m.borrow().get(&place).copied())
}

/// A new match: the detours of the last are forgotten. The map is the
/// thread's and the bench runs match after match on one thread, so a time
/// of an earlier match read as "within" until the new clock passed it
/// (`an-anticamper.md` §3b bench note: 665,224 detour bot-s of 2,008
/// detours).
#[cfg(test)]
pub(crate) fn new_match() {
    ROUNDED.with(|m| m.borrow_mut().clear());
}

#[cfg(test)]
thread_local! {
    static SPENT: std::cell::Cell<[u64; 3]> = const { std::cell::Cell::new([0; 3]) };
}

/// A search round the lanes expanded `floors`; the exposed route it was
/// asked for had `plain_m` in the lanes, the route kept `kept_m` (the
/// bench's count: floors a search, and the metres the detours took off).
#[cfg(test)]
pub(crate) fn spent(floors: usize, plain_m: f32, kept_m: f32) {
    SPENT.with(|c| {
        let mut n = c.get();
        n[0] += floors as u64;
        n[1] += (plain_m * 10.0).round() as u64;
        n[2] += (kept_m * 10.0).round() as u64;
        c.set(n);
    });
}

#[cfg(not(test))]
pub(crate) fn spent(_: usize, _: f32, _: f32) {}

/// The counts of [`spent`] so far: floors, and the exposed decimetres of
/// the routes asked for and of the routes kept.
#[cfg(test)]
pub(crate) fn spents() -> [u64; 3] {
    SPENT.with(|c| c.get())
}

/// A decision of the threat answer, counted for the bench's owner tally
/// (`tests/tallies/owner/threat_answer.rs`): each switch's firings and
/// refusals.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(test), expect(dead_code, reason = "only the tests and the bench make it"))]
pub(crate) enum Count {
    /// A3: the way ahead looked at against new cover; found exposed (a
    /// replan), or clear.
    ReplanAsked,
    ReplanClear,
    /// A4: a held spot's lanes cast again (any reason).
    Recast,
    /// K2: a role given, let go (not free / no play taken), a job ended
    /// (unheld / its time / no bot / a holder down).
    JobGiven,
    JobPassedNotFree,
    JobPassedNoPlay,
    JobEndedUnheld,
    JobEndedTime,
    JobEndedNobody,
    JobEndedDown,
    /// K2: a held spot (a hold) given no job at a tick because no free bot
    /// could take a role of it (spot-ticks): its slot went to the next spot.
    JobNotOpened,
    /// [fix-team 1 `threat.job_role_needs_spot`] A free role no free mate in reach was given because none of them has a
    /// spot for it (the role play's own test, [`JobTeam::spot`]): role-ticks.
    JobRoleNoSpot,
    /// [fix-team 1] A held spot given no job because no free mate in reach had a spot for any role: its failure reported
    /// ([`JobEvent::NoSpot`]) and the spot rested [`JOB_REST_MS`], not a role given to fail and be given again.
    JobNoSpot,
    /// A3's replans judged (the bench): the next route a new way (its
    /// length ahead or exposure off the old by over [`JUDGE_SAME_M`]) or
    /// the same; of the new ways, less exposed, and out of the lanes (at
    /// most [`EXPOSED_M`] exposed); no new route within [`JUDGE_MS`].
    ReplanNew,
    ReplanSame,
    ReplanLess,
    ReplanOut,
    ReplanNoRoute,
    /// K3: a trade not taken into a proven held line.
    TradeRefused,
    /// [A396] A trade too far to reach the killer in its time: not taken (the killer not known), or taken from a spot
    /// that sees his known place.
    TradeTooFar,
    TradeFromCover,
    /// K3: a teammate not joined for standing in a held line; a join spot
    /// out of sight found, none found; a wait spot found.
    PairUpMateRefused,
    PairUpJoinHidden,
    PairUpJoinNone,
    PairUpWaitHidden,
    /// K3: Crossfire spots left out for lying in a held line (at its picks).
    CrossfireSpotRefused,
    /// K2: a Crossfire choke (an offer, a pick, a step) whose point is a held
    /// spot's centre while its target is not that spot: the by-point lookup
    /// took it for a job's pin (`job_line_by_id` off), the id does not.
    CrossfireChokeOnSpot,
    /// design-p1c §6 (`threat.pair_target`): a hold given no job at a tick because a hold covering common ground with it
    /// ranks above it (spot-ticks).
    PairLeftOut,
    /// [smoke: shot through] A mate killed through the team's smoke (counted for its killer); a smoke plan against an
    /// enemy who kills through smoke refused.
    ThroughSmokeKill,
    ThroughSmokeRefused,
}

/// The [`Count`]s, in order, and their names in the tally.
#[cfg(test)]
pub(crate) const COUNTS: [(Count, &str); 30] = [
    (Count::ReplanAsked, "replan_asked"),
    (Count::ReplanClear, "replan_clear"),
    (Count::Recast, "recast"),
    (Count::JobGiven, "job_given"),
    (Count::JobPassedNotFree, "job_passed_not_free"),
    (Count::JobPassedNoPlay, "job_passed_no_play"),
    (Count::JobEndedUnheld, "job_ended_unheld"),
    (Count::JobEndedTime, "job_ended_time"),
    (Count::JobEndedNobody, "job_ended_nobody"),
    (Count::JobEndedDown, "job_ended_down"),
    (Count::JobNotOpened, "job_not_opened"),
    (Count::JobRoleNoSpot, "job_role_no_spot"),
    (Count::JobNoSpot, "job_no_spot"),
    (Count::ReplanNew, "replan_new"),
    (Count::ReplanSame, "replan_same"),
    (Count::ReplanLess, "replan_less"),
    (Count::ReplanOut, "replan_out"),
    (Count::ReplanNoRoute, "replan_no_route"),
    (Count::TradeRefused, "trade_refused"),
    (Count::TradeTooFar, "trade_too_far"),
    (Count::TradeFromCover, "trade_from_cover"),
    (Count::PairUpMateRefused, "pair_up_mate_refused"),
    (Count::PairUpJoinHidden, "pair_up_join_hidden"),
    (Count::PairUpJoinNone, "pair_up_join_none"),
    (Count::PairUpWaitHidden, "pair_up_wait_hidden"),
    (Count::CrossfireSpotRefused, "crossfire_spot_refused"),
    (Count::CrossfireChokeOnSpot, "crossfire_choke_on_spot"),
    (Count::PairLeftOut, "pair_left_out"),
    (Count::ThroughSmokeKill, "through_smoke_kill"),
    (Count::ThroughSmokeRefused, "through_smoke_refused"),
];

#[cfg(test)]
thread_local! {
    static COUNTED: std::cell::Cell<[u64; COUNTS.len()]> = const { std::cell::Cell::new([0; COUNTS.len()]) };
    static JOB_COUNTED: std::cell::Cell<[[u64; JOB_TALLIES.len()]; 2]> = const { std::cell::Cell::new([[0; JOB_TALLIES.len()]; 2]) };
    static JOB_LIVES: std::cell::RefCell<Vec<(Side, u32)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// A team job's outcome (K2), counted by team for the bench's tally: how it
/// ended, who killed a holder that went down (his spot's shooter, another
/// enemy, not known), and roles given on a spot whose shooter the team had
/// not sensed for [`SEEN_MS`] (the fairness count: 0 is not required, the
/// spot is what the kill feed and the team's own eyes gave).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum JobTally {
    EndShooterDied,
    EndUnseen,
    EndFaded,
    EndCleared,
    EndDown,
    EndTime,
    EndNobody,
    DownByShooter,
    DownByOther,
    DownUnknown,
    GivenUnsensed,
    /// [threat.concede] Ended: its spot's area was conceded (`concede.rs`).
    #[cfg_attr(not(test), expect(dead_code, reason = "only the tests and the bench make it"))]
    EndConceded,
    /// [threat.breach] Ended: a Breach took its spot over.
    EndBreached,
    /// [fix-team 1] Not opened: no free mate in reach had a spot for a role of it ([`JobEvent::NoSpot`]).
    NoSpot,
}

/// The [`JobTally`]s, in order, and their names in the tally.
#[cfg(test)]
pub(crate) const JOB_TALLIES: [(JobTally, &str); 14] = [
    (JobTally::EndShooterDied, "ended_shooter_died"),
    (JobTally::EndUnseen, "ended_unseen"),
    (JobTally::EndFaded, "ended_faded"),
    (JobTally::EndCleared, "ended_cleared"),
    (JobTally::EndDown, "ended_holder_down"),
    (JobTally::EndTime, "ended_time"),
    (JobTally::EndNobody, "ended_nobody"),
    (JobTally::DownByShooter, "down_by_shooter"),
    (JobTally::DownByOther, "down_by_other"),
    (JobTally::DownUnknown, "down_by_unknown"),
    (JobTally::GivenUnsensed, "given_unsensed"),
    (JobTally::EndConceded, "ended_conceded"),
    (JobTally::EndBreached, "ended_breached"),
    (JobTally::NoSpot, "not_opened_no_spot"),
];

impl JobTally {
    /// A job end's tally.
    pub(crate) fn of_end(end: JobEnd) -> Self {
        match end {
            JobEnd::ShooterDied => JobTally::EndShooterDied,
            JobEnd::Unseen => JobTally::EndUnseen,
            JobEnd::Faded => JobTally::EndFaded,
            JobEnd::Cleared => JobTally::EndCleared,
            JobEnd::HolderDown { .. } => JobTally::EndDown,
            JobEnd::Time => JobTally::EndTime,
            JobEnd::Nobody => JobTally::EndNobody,
            JobEnd::Breached => JobTally::EndBreached,
        }
    }
}

/// Team `team`'s job outcome `t` (the bench's count; nothing live).
#[cfg(test)]
pub(crate) fn job_tally(side: Side, t: JobTally) {
    JOB_COUNTED.with(|cell| {
        let mut all = cell.get();
        all[two_teams::index(side)][t as usize] += 1;
        cell.set(all);
    });
}

#[cfg(not(test))]
pub(crate) fn job_tally(_: Side, _: JobTally) {}

/// A job of `side`'s lived `ms` (the bench's count; nothing live).
#[cfg(test)]
pub(crate) fn job_life(side: Side, ms: u32) {
    JOB_LIVES.with(|lives| lives.borrow_mut().push((side, ms)));
}

#[cfg(not(test))]
pub(crate) fn job_life(_: Side, _: u32) {}

/// The [`JobTally`]s so far, by team and [`JOB_TALLIES`] order.
#[cfg(test)]
pub(crate) fn job_tallied() -> [[u64; JOB_TALLIES.len()]; 2] {
    JOB_COUNTED.with(|cell| cell.get())
}

/// The jobs' lives so far (side, ms), from the `from`th on.
#[cfg(test)]
pub(crate) fn job_lives(from: usize) -> Vec<(Side, u32)> {
    JOB_LIVES.with(|lives| lives.borrow().get(from..).map(<[_]>::to_vec).unwrap_or_default())
}

/// `c` happened `n` times (the bench's count; nothing live).
#[cfg(test)]
pub(crate) fn count_n(c: Count, n: u64) {
    COUNTED.with(|cell| {
        let mut all = cell.get();
        all[c as usize] += n;
        cell.set(all);
    });
}

#[cfg(not(test))]
pub(crate) fn count_n(_: Count, _: u64) {}

/// `c` happened once.
pub(crate) fn count(c: Count) {
    count_n(c, 1);
}

/// The [`Count`]s so far, by [`COUNTS`] order.
#[cfg(test)]
pub(crate) fn counted() -> [u64; COUNTS.len()] {
    COUNTED.with(|cell| cell.get())
}

/// How a job role's play was offered to its bot at a poll (the bench's count; live, the log's line `nav_log::Kind::Role`): the class of a role
/// let go unplayed (`PassedWhy::NoPlay`), design-p1c §1's opening of a Breach.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Offer {
    /// The held spot has no spot for the role (no flank spot round it; no pin spot fine for the bot).
    NoSpot,
    /// The play on the spot is set aside for the bot (it failed lately).
    SetAside,
    /// The bot runs dry (a fight play is not offered).
    Dry,
    /// Under the play's health gate.
    LowHealth,
    /// Offered.
    Offered,
}

impl Offer {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Offer::NoSpot => "no_spot",
            Offer::SetAside => "set_aside",
            Offer::Dry => "dry",
            Offer::LowHealth => "low_health",
            Offer::Offered => "offered",
        }
    }
}

/// [A391] A bot's last offer of each job role since the role was given (live; decision-neutral): the class of a role it
/// lets go, for the team's log line ([`Self::class`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct LastOffers([Option<Offer>; 3]);

impl LastOffers {
    fn at(role: Role) -> usize {
        match role {
            Role::Flanker => 0,
            Role::Pinner => 1,
            Role::Crosser => 2,
        }
    }

    /// The last offer of `role` since it was given; `None`: not asked yet.
    pub(crate) fn last(&self, role: Role) -> Option<Offer> {
        self.0[Self::at(role)]
    }

    /// A poll offered `role`'s play as `offer`.
    pub(crate) fn note(&mut self, role: Role, offer: Offer) {
        self.0[Self::at(role)] = Some(offer);
    }

    /// `role` was given: its offers start again.
    pub(crate) fn reset(&mut self, role: Role) {
        self.0[Self::at(role)] = None;
    }

    /// The class of `role` let go unplayed, by its last offer (taken): never polled, offered and outscored by the play the
    /// bot runs (`running`), or the offer's own class (no spot, set aside, dry, low health), as the bench names it.
    pub(crate) fn class(&mut self, role: Role, running: Option<&str>) -> String {
        match self.0[Self::at(role)].take() {
            None => "not_polled".to_string(),
            Some(Offer::Offered) => format!("outscored_by_{}", running.unwrap_or("none")),
            Some(offer) => offer.name().to_string(),
        }
    }
}

/// The role's name, for the bench's counts and the log's lines.
pub(crate) fn role_name(role: Role) -> &'static str {
    match role {
        Role::Flanker => "flanker",
        Role::Pinner => "pinner",
        Role::Crosser => "crosser",
    }
}

#[cfg(test)]
thread_local! {
    /// The last offer to each role's bot since the role was given: (place, role) -> offer.
    static OFFERS: std::cell::RefCell<std::collections::HashMap<(Place, bool), Offer>> = std::cell::RefCell::new(std::collections::HashMap::new());
    /// Why the last no-spot offer had none: (place, role) -> why.
    static NO_SPOT_WHY: std::cell::RefCell<std::collections::HashMap<(Place, bool), &'static str>> = std::cell::RefCell::new(std::collections::HashMap::new());
    /// By class name: the polls of each offer (`polls_<role>_<offer>`) and the roles let go unplayed by their last
    /// offer (`noplay_<role>_<class>`).
    static OFFER_COUNTS: std::cell::RefCell<std::collections::BTreeMap<String, u64>> = const { std::cell::RefCell::new(std::collections::BTreeMap::new()) };
}

#[cfg(test)]
fn offer_count(key: String) {
    OFFER_COUNTS.with(|m| *m.borrow_mut().entry(key).or_default() += 1);
}

/// A poll of `place`'s play for its job `role`, and how it was offered.
#[cfg(test)]
pub(crate) fn offered(place: Place, role: Role, offer: Offer) {
    offer_count(format!("polls_{}_{}", role_name(role), offer.name()));
    OFFERS.with(|m| m.borrow_mut().insert((place, role == Role::Flanker), offer));
}

/// Why the last no-spot offer to `place`'s `role` had no spot (`why`: the test that left the most spots out, or
/// "none_sampled"), counted by poll (`nospot_<role>_<why>`) and kept for the role's class if it is let go.
#[cfg(test)]
pub(crate) fn no_spot_why(place: Place, role: Role, why: &'static str) {
    offer_count(format!("nospot_{}_{why}", role_name(role)));
    NO_SPOT_WHY.with(|m| m.borrow_mut().insert((place, role == Role::Flanker), why));
}

#[cfg(test)]
#[cfg(not(test))]
pub(crate) fn no_spot_why(_: Place, _: Role, _: &'static str) {}

/// Where a no-spot held spot's point lies (the bench's class, by poll, `nospot_<role>_centre_<where>`): on a floor
/// (within 0.6 m: a place he could stand), over the nearest floor within 30 m by 0.6-3 m or more (a mean between
/// storeys, a sill, a roof edge), under one, or with no floor near.
#[cfg(test)]
pub(crate) fn no_spot_centre(role: Role, grid: &mapdata::WalkGrid, at: Vec3) -> &'static str {
    let place = if grid.locate(at, 0.6).is_some() {
        "on_floor"
    } else {
        match grid.locate(at, 30.0).map(|n| at.y - grid.position(n).y) {
            None => "no_floor_near",
            Some(dy) if dy >= 3.0 => "over_floor_3m_plus",
            Some(dy) if dy > 0.0 => "over_floor_under_3m",
            Some(_) => "under_floor",
        }
    };
    offer_count(format!("nospot_{}_centre_{place}", role_name(role)));
    place
}

/// The tally of the first test each spot failed, as [`no_spot_why`] names it: the test that left the most out.
#[cfg(test)]
pub(crate) fn most_failed(fails: &[&'static str]) -> &'static str {
    let mut by: Vec<(&'static str, usize)> = Vec::new();
    for &f in fails {
        match by.iter_mut().find(|(n, _)| *n == f) {
            Some((_, c)) => *c += 1,
            None => by.push((f, 1)),
        }
    }
    by.into_iter().max_by_key(|&(_, c)| c).map_or("none_sampled", |(n, _)| n)
}

#[cfg(not(test))]
pub(crate) fn offered(_: Place, _: Role, _: Offer) {}

/// `place` was given `role`: its offers start again.
#[cfg(test)]
pub(crate) fn offers_reset(place: Place, role: Role) {
    OFFERS.with(|m| m.borrow_mut().remove(&(place, role == Role::Flanker)));
    NO_SPOT_WHY.with(|m| m.borrow_mut().remove(&(place, role == Role::Flanker)));
}

#[cfg(not(test))]
pub(crate) fn offers_reset(_: Place, _: Role) {}

/// `place` let `role` go without taking its play: counted by the role's last offer since it was given (none: its
/// play was never polled), and when it was offered, by the play the bot runs instead (`running`, "none").
#[cfg(test)]
pub(crate) fn passed_unplayed(place: Place, role: Role, running: Option<&str>) {
    let last = OFFERS.with(|m| m.borrow_mut().remove(&(place, role == Role::Flanker)));
    let why = NO_SPOT_WHY.with(|m| m.borrow_mut().remove(&(place, role == Role::Flanker)));
    let class = match last {
        None => "not_polled".to_string(),
        Some(Offer::Offered) => format!("outscored_by_{}", running.unwrap_or("none")),
        Some(Offer::NoSpot) => format!("no_spot_{}", why.unwrap_or("unknown")),
        Some(offer) => offer.name().to_string(),
    };
    offer_count(format!("noplay_{}_{class}", role_name(role)));
}

#[cfg(not(test))]
pub(crate) fn passed_unplayed(_: Place, _: Role, _: Option<&str>) {}

/// The offer counts so far, by name.
#[cfg(test)]
pub(crate) fn offer_counts() -> std::collections::BTreeMap<String, u64> {
    OFFER_COUNTS.with(|m| m.borrow().clone())
}

/// An A3 replan asked for (the bench's judgment of it): the way ahead it
/// replaced, exposed and left (m), that route's birth, and when.
#[cfg(test)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct Asked {
    pub(crate) exposed_m: f32,
    pub(crate) left_m: f32,
    pub(crate) born: u32,
    pub(crate) time: u32,
}

/// A replan's next route within this, ms, or none came (a search can go on
/// over polls).
#[cfg(test)]
pub(crate) const JUDGE_MS: u32 = 5_000;
/// A next route this near the old in length ahead and exposure is the same way, m.
#[cfg(test)]
const JUDGE_SAME_M: f32 = 1.0;

/// An A3 replan's next route, `exposed_m` exposed and `left_m` long ahead,
/// against the way ahead it replaced.
#[cfg(test)]
pub(crate) fn judged(asked: Asked, exposed_m: f32, left_m: f32) {
    let same = (left_m - asked.left_m).abs() <= JUDGE_SAME_M && (exposed_m - asked.exposed_m).abs() <= JUDGE_SAME_M;
    if same {
        count(Count::ReplanSame);
        return;
    }
    count(Count::ReplanNew);
    if exposed_m < asked.exposed_m {
        count(Count::ReplanLess);
    }
    if exposed_m <= EXPOSED_M {
        count(Count::ReplanOut);
    }
}

/// A job event's count.
pub(crate) fn count_job(event: JobEvent) {
    count(match event {
        JobEvent::Given { .. } => Count::JobGiven,
        JobEvent::Passed { why: PassedWhy::NotFree(_), .. } => Count::JobPassedNotFree,
        JobEvent::Passed { why: PassedWhy::NoPlay, .. } => Count::JobPassedNoPlay,
        JobEvent::Ended { end: JobEnd::Time, .. } => Count::JobEndedTime,
        JobEvent::Ended { end: JobEnd::Nobody, .. } => Count::JobEndedNobody,
        JobEvent::Ended { end: JobEnd::HolderDown { .. }, .. } => Count::JobEndedDown,
        JobEvent::Ended { .. } => Count::JobEndedUnheld,
        JobEvent::NoSpot { .. } => Count::JobNoSpot,
    });
}

/// The searches counted by [`searched`] so far, by [`Searched`] in order.
#[cfg(test)]
pub(crate) fn searches() -> [u64; 4] {
    SEARCHES.with(|c| c.get())
}

/// [measure] The objective plays' ways weighed by the remembered snipers' lanes (`threat.sniper_memory`), by team: the
/// candidates weighed (a sniper spot held), those scored down (some of their way in his lanes), and the metres in them,
/// summed. Test builds only.
pub(crate) mod sniper_way_tally {
    use super::super::super::side::Side;
    #[cfg(test)]
    use super::super::super::side::two_teams;

    #[cfg(test)]
    thread_local! {
        static WAYS: std::cell::Cell<[[u64; 3]; 2]> = const { std::cell::Cell::new([[0; 3]; 2]) };
    }

    #[cfg(test)]
    pub(crate) fn weighed(side: Side, exposed_m: f32) {
        WAYS.with(|w| {
            let mut all = w.get();
            let t = &mut all[two_teams::index(side)];
            t[0] += 1;
            t[1] += u64::from(exposed_m > 0.0);
            t[2] += exposed_m.round() as u64;
            w.set(all);
        });
    }

    #[cfg(not(test))]
    pub(crate) fn weighed(_: Side, _: f32) {}

    /// [weighed, scored down, metres] by team, since the thread began.
    #[cfg(test)]
    pub(crate) fn counted() -> [[u64; 3]; 2] {
        WAYS.with(std::cell::Cell::get)
    }
}

/// [measure, #25b] The detours round the covered regions against the ways they replaced, by team: does a detour pass the
/// enemies the bot knows of (its own senses and its team's calls within [`detour_path_tally::KNOWN_MS`], `Track::own`;
/// any weapon) more than the plain way did. Test builds only; nothing decides by it.
#[cfg(test)]
pub(crate) mod detour_path_tally {
    use crate::v026g::bots::path::{Route, RouteHeight};
    use crate::v026g::bots::side::{Side, two_teams};
    use mapdata::Vec3;

    /// A known enemy this near a point of the way counts the way's metre as passing him, m.
    const NEAR_M: f32 = 25.0;
    /// A known place this fresh counts, ms.
    pub(crate) const KNOWN_MS: u32 = 10_000;
    /// The way is sampled every this many metres.
    const STEP_M: f32 = 2.0;

    thread_local! {
        /// By team: [detours, plain metres, detour metres, plain metres near a known enemy, detour metres near one].
        static PATHS: std::cell::Cell<[[f64; 5]; 2]> = const { std::cell::Cell::new([[0.0; 5]; 2]) };
    }

    /// The metres of `route` between `s0` and `s1` within [`NEAR_M`] of one of `known`.
    pub(crate) fn near_m(route: &Route, heights: RouteHeight, s0: f32, s1: f32, known: &[Vec3]) -> f32 {
        if known.is_empty() || s1 <= s0 {
            return 0.0;
        }
        let steps = ((s1 - s0) / STEP_M).ceil().max(1.0) as usize;
        let step = (s1 - s0) / steps as f32;
        (0..steps)
            .filter(|&k| {
                let p = route.at(s0 + (k as f32 + 0.5) * step, heights);
                known.iter().any(|e| e.distance_xz(p) <= NEAR_M)
            })
            .count() as f32
            * step
    }

    /// A detour taken by a bot of `side`: the plain way's and the detour's metres, and of each the metres near a known enemy.
    pub(crate) fn record(side: Side, plain_m: f32, detour_m: f32, plain_near_m: f32, detour_near_m: f32) {
        PATHS.with(|cell| {
            let mut all = cell.get();
            let t = &mut all[two_teams::index(side)];
            t[0] += 1.0;
            t[1] += f64::from(plain_m);
            t[2] += f64::from(detour_m);
            t[3] += f64::from(plain_near_m);
            t[4] += f64::from(detour_near_m);
            cell.set(all);
        });
    }

    /// The counts by team since the thread began.
    pub(crate) fn counted() -> [[f64; 5]; 2] {
        PATHS.with(std::cell::Cell::get)
    }
}

/// [threat.clear_by_look] The teammates within reach of a spot asked whether it is empty who faced away (test builds count;
/// the bench's threat line prints it).
#[cfg(test)]
pub(crate) mod look_tally {
    thread_local! {
        static AWAY: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    }

    pub(crate) fn looked(away: usize) {
        AWAY.with(|c| c.set(c.get() + away as u64));
    }

    pub(crate) fn away() -> u64 {
        AWAY.with(std::cell::Cell::get)
    }
}
