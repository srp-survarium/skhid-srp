//! Threat spots (K1, `campers.md`): where a shooter has killed the team's
//! bots from, remembered by the team so that routes keep out of his line.
//!
//! Root cause (PROVEN by code, `campers.md` K1): no memory held "a shooter
//! kills from there". A track dies with the bot, the team kept only the
//! victims' spots for 30 s, and no route or spot choice read any danger, so
//! bots walked into a known shooter's line (33 % of the entries into the
//! owner's held lines were fatal).
//!
//! A death of a bot of the team whose killer the team sensed in the 5 s
//! before ([`SENSED_MS`]) adds to a spot at the killer's place; deaths
//! within [`MERGE_M`] of one add up. A spot is *held* when it has killed
//! twice, or once with its shooter sensed on it lately. What a held spot
//! *covers* is the wedge ([`LANE_DEG`]) round the bearing of each of his
//! victims, as far as he sees from his standing eye to each region's
//! middle: his lanes.
//!
//! Routes: the plain route is searched first. If more than [`EXPOSED_M`] of
//! its first [`HORIZON_M`] runs through a lane ([`exposure`], a function of
//! the route and the ground seen, shared with whoever else needs it), a
//! local detour round the lane is searched and spliced in where it is not
//! much longer ([`super::route_filter::RouteFilter::avoiding_threat`], a soft
//! closure; the search is capped, `ThreatTuning::search_floors`); otherwise
//! the plain route is kept and the bot runs through the lane
//! (`ThreatTuning::sprint`): it crosses fast and keeps its task. A route that
//! crosses no lane costs the check and no search. Only what the team's own
//! senses and the kill feed gave goes in: nothing is read from the enemy's
//! state (no cheat).
//!
//! Best practice: Valve's per-team danger from deaths with a decay (Source
//! SDK `nav_area.cpp`), Killzone's costs on links under fire (Beij,
//! Straatman, GDC Europe 2005), Dave Mark's direct-fire threat spread only
//! to what the agent sees (Game AI Pro 2 ch. 30). Where it differs: a soft
//! closure with a fallback instead of a cost, for `Tactics::start_route`
//! takes a yes/no filter (`campers.md` K1 §3); and the plain route first,
//! the avoiding one only past an exposure (Darken's cheap test first, the
//! Close Quarters AI article's flank around the exposed nodes only).

mod counts;
mod exposure;
mod jobs;
mod spots;

use super::view::Place;

#[cfg(test)]
pub(super) use counts::{
    checks, counted, detour_path_tally, job_lives, job_tallied, look_tally, new_match, no_spot_centre, offer_counts, rounded_at,
    rounded_within, searches, spents,
};
#[cfg(test)]
pub(super) use counts::{Asked, COUNTS, JOB_TALLIES, JUDGE_MS, count_n, judged, most_failed, no_spot_why};
pub(super) use counts::{
    Count, JobTally, LastOffers, Offer, Searched, checked, count, count_job, job_life, job_tally, offered, offers_reset,
    passed_unplayed, role_name, rounded, searched, sniper_way_tally, spent,
};
#[cfg(test)]
pub(super) use exposure::hits;
pub(super) use exposure::{EXPOSED_M, Exposure, FREE_M, LaneMap, STEP_M, costed_corridor, exposure, exposure_from, free_regions};
pub(super) use jobs::{
    BATTERY_LINE_ID, BatteryRefused, Busy, HeldLine, Holder, JOB_LEVELS_M, JOB_NEAR_M, JOB_REST_MS, JOB_SHARE, JOB_START_MS, Job,
    JobEnd, JobEvent, JobTeam, Mate, Opening, PassedWhy, Picture, Role, any_spot, holds, holds_merged, jobs_tick, retain_rested,
    wipe_effective_until,
};
#[cfg(test)]
pub(super) use spots::SniperLaneStats;
#[cfg(test)]
pub(super) use spots::LaneKill;
pub(super) use spots::{
    AREA_M, CAMP_KILLS_KEPT_MS, CLEAR_MS, Covered, FLUSH_POST_BLAST_MS, FLUSH_SAFETY_MS, FireEyes, HeldLane, KeptOut,
    MERGE_M, NOW_MS, REACH_PLUS_M, RELOCATE_DY_M, RegionOf, SEEN_MS, SENSED_MS, Sense, SpotRules, ThreatSpots, View, Watcher,
    seen_empty_now,
};

/// [A391] A team's Breach counts over the match (decision-neutral; the match-end line `the bots' Breaches: ...`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct BreachCounts {
    pub(super) spawn_exit_due: u32,
    /// [take.clear_first] Held lines at a loose battery made due, and Breaches on one that took over its shooter's Flank job.
    pub(super) battery_due: u32,
    pub(super) battery_takeovers: u32,
    /// Breaches refused on a battery's held line.
    pub(super) battery_refused: u32,
    /// Battery holds whose man's spot the team saw empty (`know::HoldLook::Cleared`).
    pub(super) battery_cleared: u32,
    pub(super) opened: u32,
    pub(super) went: u32,
    pub(super) throws_asked: u32,
}

/// A team's threat state, by feature ([`super::features`]).
#[derive(Default)]
pub(super) struct TeamThreat {
    /// Where a shooter killed its bots from ([`ThreatSpots`]).
    pub(super) spots: ThreatSpots,
    /// The regions his line covers now.
    pub(super) covered: Option<std::sync::Arc<Covered>>,
    /// [threat.sniper_memory] The regions of the kill spots' lines alone, while a consumer's switch keeps the sensed
    /// snipers' spots out of it.
    pub(super) covered_kills: Option<std::sync::Arc<Covered>>,
    /// The team jobs on held spots (K2).
    pub(super) jobs: Vec<Job>,
    /// Spots whose job ended, resting until then.
    pub(super) rested: Vec<(u32, u32)>,
    /// The team's deaths of the last [`DEATH_KEPT_MS`] and their killers
    /// (the kill feed's), for a job holder's end.
    pub(super) deaths: Vec<Death>,
    /// [threat.concede] The team's tries on each shooter's area (`concede.rs`).
    pub(super) spot_memory: super::concede::SpotMemory,
    /// [threat.breach] The team's Breaches (`breach.rs`), and the held spots whose Flank failed, due one.
    pub(super) breaches: Vec<super::breach::Breach>,
    pub(super) breach_due: Vec<super::breach::Due>,
    /// [take.clear_first] A battery's held line a Breach was refused on: not made due again until what it was refused for
    /// changes ([`BatteryRefused::stands`]) or `breach::DUE_MS` passes.
    pub(super) battery_refused: Vec<BatteryRefused>,
    /// [smoke: shot through] The mates an enemy killed through the team's own smoke: who, when (`facts.rs`, [`Self::sees_through`]).
    pub(super) through_smoke: Vec<(Place, u32)>,
    /// The battery lines a Breach was refused on at this commander tick, for the caller to rest.
    pub(super) battery_refused_now: Vec<u32>,
    /// [A391] The team's Breaches over the match: spawn-exit spots made due, Breaches opened, gone, and crossers asked to
    /// throw first at the go ([`BreachCounts`]).
    pub(super) breach_counts: BreachCounts,
    /// [PL2] How the commander gave, replaced and kept the team's plays over the match (`team::PlayCounts`), kept beside
    /// the Breach counts for the match-end lines.
    pub(super) play_counts: super::team::PlayCounts,
    /// [threat.breach] The enemies the team killed of the last [`DEATH_KEPT_MS`] and its killers (the kill feed's).
    pub(super) kills: Vec<super::breach::Kill>,
    /// [A342c `threat.replan_on_cue`] The cued spots its bots were told to look at their routes for.
    pub(super) cued_seen: Vec<u32>,
}

/// [smoke: shot through] Kills through the team's smoke that mark their killer as one smoke does not hide from: two, as a held
/// spot is held from its second kill (`threat.job_kills`).
pub(super) const THROUGH_SMOKE_KILLS: usize = 2;

/// [smoke: shot through] How long a kill through the team's smoke is counted, ms: two minutes, a threat spot's memory of one
/// death.
pub(super) const THROUGH_SMOKE_KEEP_MS: u32 = 120_000;

impl TeamThreat {
    /// [smoke: shot through] The enemies the team's smoke does not hide from at `now`: [`THROUGH_SMOKE_KILLS`] kills of its
    /// bots through its own smoke or more in the last [`THROUGH_SMOKE_KEEP_MS`]; sorted. Older kills are forgotten here.
    /// A player reads the same from the kill feed: who killed his mate, from where, and that his own cloud stood between.
    pub(super) fn sees_through(&mut self, now: u32) -> Vec<Place> {
        self.through_smoke.retain(|&(_, t)| now.saturating_sub(t) <= THROUGH_SMOKE_KEEP_MS);
        let mut who: Vec<Place> = self.through_smoke.iter().map(|&(p, _)| p).collect();
        who.sort_unstable();
        who.dedup();
        who.retain(|p| self.through_smoke.iter().filter(|(q, _)| q == p).count() >= THROUGH_SMOKE_KILLS);
        who
    }
}

/// A death of the team: who, by whom if the kill feed told, when.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Death {
    pub(super) victim: Place,
    pub(super) killer: Option<Place>,
    pub(super) time: u32,
}

/// The team's deaths are kept this long, ms: the commander ticks each
/// half second, so a holder's death is there at its next tick.
pub(super) const DEATH_KEPT_MS: u32 = 5_000;

/// A bot's threat state (A3): the cover its route was last planned
/// against, and the cover its way ahead was last found clear of (looked at
/// once a change; a replan the poll's budget starves is looked at again).
#[derive(Default)]
pub(super) struct BotThreat {
    pub(super) planned_with: Option<std::sync::Arc<Covered>>,
    pub(super) clear_with: Option<std::sync::Arc<Covered>>,
    /// [A342c `threat.replan_on_cue`] A new cue: its route ahead is looked at once.
    pub(super) cue_due: bool,
    /// The bench's replan waiting for its judgment ([`judged`]).
    #[cfg(test)]
    pub(super) asked: Option<Asked>,
    /// The bench's tag of its last search (`path::tag`), for its resumed part.
    #[cfg(test)]
    pub(super) search_tag: u8,
}

impl super::features::Feature for BotThreat {
    fn new_life(&mut self, _life: &super::features::Life) {
        let Self {
            planned_with,
            clear_with,
            cue_due,
            #[cfg(test)]
            asked,
            // Its last search's, for the part that goes on.
            #[cfg(test)]
            search_tag: _,
        } = self;
        *planned_with = None;
        *clear_with = None;
        *cue_due = false;
        #[cfg(test)]
        {
            *asked = None;
        }
    }
}

#[cfg(test)]
mod tests;
