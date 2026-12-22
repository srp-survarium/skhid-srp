use super::{Check, Deserialize, Metres, Serialize, check};

/// What the owner decided the delay to be, ms (2026-10-26): a train turns the default to it.
pub(crate) const SUICIDE_AFTER_OWNER_MS: u32 = 60_000;

/// The last resort of a bot with nothing left to try: it kills itself
/// (`stuck::SelfKill`). Every number is the owner's rule of 2026-10-24..26 or a
/// GUESS where it says so.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct UnstickTuning {
    /// A bot with nothing left to try (every exit of its pocket tried, or the
    /// ladder at its last step three times at one spot) kills itself this
    /// long after the run began, ms; none: never. The default is the owner's 60 s ([`SUICIDE_AFTER_OWNER_MS`]).
    pub(crate) suicide_after_ms: Option<u32>,
    /// … only with no enemy sensed and no hit taken for this long, ms: a bot in
    /// a fight is left to the enemy, whose kill it is.
    pub(crate) suicide_quiet_ms: u32,
    /// … only when the life is this old, ms (spawn protection 6 s, then the
    /// first route), and the match is this old, ms. GUESS.
    pub(crate) suicide_life_ms: u32,
    pub(crate) suicide_match_ms: u32,
    /// [A302] The quiet rule ([`Self::suicide_quiet_ms`]) waived for a bot hopeless long enough that the noise around it, not a
    /// fight, is what keeps it alive ([`SuicideLoud`]). None: the quiet rule always holds (as before). PROVEN case: the owner's
    /// Cologne match 0x151faf3d, player 6 pinned 135 s at (38.4, 33.7, 28.2), its body within 0.49 m through 24 ladder steps;
    /// the self-kill never came, as a heard or told enemy was in its tracks every few seconds (the map's middle).
    pub(crate) suicide_loud: Option<SuicideLoud>,
    /// [shut pocket] A bot whose escape gave up in a pocket proven shut (no link and no jump out, none its team learned:
    /// `stuck::HopelessWhy::ShutPocket`) kills itself this long after, ms, an enemy sensed or not, the match young or not;
    /// none: it waits as any hopeless bot ([`Self::suicide_after_ms`]). The owner's 10 s (2026-11-24): in Vector Laboratory
    /// batteries' pit two bots stood 77 s and 90 s, the quiet rule holding them while enemies were near.
    pub(crate) shut_pocket_kill_ms: Option<u32>,
    /// … at most once a bot in this long, ms, and this many a team in a
    /// minute. Owner: one a bot in 3 minutes, two a team a minute.
    pub(crate) suicide_bot_gap_ms: u32,
    pub(crate) suicide_team_per_min: u32,
    /// … in Team Deathmatch only when the team has more tickets than this
    /// (a suicide costs one). Owner: above 5.
    pub(crate) suicide_min_tickets: u32,
    /// The world must show the body dead within this long after the bit's
    /// ticks, ms, else it is sent once more, then never again in the life
    /// (the J0 run's deaths came with the next world, 1-2 s apart).
    pub(crate) suicide_wait_ms: u32,
    /// The bit is held this many ticks (the J0 run's, `SUICIDE_TICKS`).
    pub(crate) suicide_ticks: u8,
    /// A body that held walk keys this long, ms, without getting [`PROGRESS_M`](super::super::stuck::PROGRESS_M) further along
    /// its route is not getting there (it goes round a post it cannot pass: J0 0cec7eab, the notch of the team 0 deck, 95 s):
    /// the leg it fails on is kept clear of for the spot's time and the route is planned again. None: the watch is off (the
    /// held-keys watch only sees a body that stays within half a metre).
    pub(crate) progress_ms: Option<u32>,
    /// A bot whose last world is this old, ms, stands still (no walk key, no sprint) until another world comes: its
    /// reckoning is all it has, and with no world a body that the reckoning walks on may be pinned or fallen (J0 0146be4a:
    /// 72 s of sprint into a fence panel on a reckoning frozen at one mid-fall world). None: it walks on.
    pub(crate) blind_stop_ms: Option<u32>,
    /// A carrier whose way home has been found shut by its own searches (`Bot::no_ways`, kept while they go on failing) for this long, ms, lets go of the battery (as a carrier
    /// whose escape from a pocket is given up does, `escape.rs`) and fights from where it stands; the play ends. The bench's tip (the 16 offered maps, batteries and Team
    /// Deathmatch, 16 matches each): Vostok Radar Station batteries had a Collect carrier stand at its no-way goal for 10 s or more in 7 of 16 matches, 5 of them for 30-60 s
    /// (the fallback of the Bring state walks `to(home)` for ever); every other map 0-2 cases, none over 30 s. 20 s is a GUESS between a zone that goes off soon and a
    /// carrier that will not move again. None: it stands as before.
    pub(crate) home_no_way_ms: Option<u32>,
    /// A carrier whose way home is shut by zones that switch (Vostok Radar Station's electric anomalies: 1.2 a second, on about 54 s, off about 40 s) waits for the gate
    /// instead: up to this long from when it stands, ms, to the soonest the schedule opens it (`Tactics::gate_walk`), and only then is `home_no_way_ms` its bound. The
    /// bench (Vostok Radar Station batteries, 10v10, seeds 13-20): its carriers stood 31-60 s, one on-window, and the 20 s bound dropped a battery that was deliverable
    /// before the 54 s were out. 90 s is a GUESS over one on-window and the start of the next. None: every no-way is the bound's.
    pub(crate) home_gate_max_ms: Option<u32>,
    /// A body held at the top of a drop its route goes down (the stuck ladder fires there, the route's next point a
    /// lip's height or more below) shuts the drops off where it stands to its own searches, as a jump it gave up
    /// (`stuck::Stuck::failed_drop`), and tells its team the top as a fall's spot; a search that then finds no way proves
    /// nothing for the team (`Stuck::no_way_is_proof`). None: the searches hand it the same drop again (A199, Chemical
    /// Plant's spawn ledge: 9 live bots held 1-9 minutes). On by default: the by-side bench of the 16 offered maps (192
    /// pairs) had 16.6 stuck notes a bot-hour against 19.6 (z -4.8), no self-kill either side, no cost to score or deliveries.
    pub(crate) drop_shut: Option<DropShut>,
    /// [owner-14 row 3] A jump or drop the bodies of this match failed [`DeadLinksTuning::after`] times, whichever bots (a
    /// jump the motor gave up, `stuck::Stuck::failed_jump`; a drop held at its top, [`Self::drop_shut`]), is shut to every
    /// search of every bot of the team for the rest of the match, and the map's dead-link list is written to the log
    /// (`dead_links.rs`). None: each bot remembers only its own failures, for their own time.
    pub(crate) dead_links: Option<DeadLinksTuning>,
    /// [keep off] What a body has learned the hard way is kept by its searches, four rules:
    /// - a jump its motor gave up stays shut to it (the link: any other way to the floor it lands on is open) until a world shows it
    ///   up there, as the motor's own refusal does, and not for 10 s
    ///   ([`Stuck::keep_failed_jump`](super::super::stuck::Stuck::keep_failed_jump));
    /// - one given up with no press, the forecast having found none that lands, is the link's fault: the match shuts it for every bot at
    ///   that one word (not a carrier's nor that of one with a hurt leg), where [`Self::dead_links`] waits for a second failure. The
    ///   ledge's other links and the map's list wait for it still;
    /// - at a spot it failed at, a body first looks for a way without the jumps off that spot, where the search found no way at all
    ///   and took the next jump of the same rock ([`RouteFilter::avoiding_from`](super::super::route_filter::RouteFilter::avoiding_from));
    /// - the way out of a zone keeps off the floors a zone that kills hurts on, as long as there is another
    ///   ([`Deadly::Last`](super::super::tactics::Deadly::Last)).
    ///
    /// Off. Players alone: 15 matches an arm (levels 3, 6, 17, 1,200 bot minutes) had a bot within 3 m for 8 s and more 16.4 times a 100
    /// minutes against 12.8, more falls off the route and no fewer jumps given up; the same bot gave up the same jump twice once in 105
    /// give-ups without it. The teams have their own bench.
    pub(crate) keep_off: bool,
    /// [slid step] A give-up at a spot hopeless already shuts the walk step before the body, though the body does not stand still there,
    /// when it was caught before that step three times (`stuck::Stuck::held_at_step`): on a slope it slides to and fro before a step its walk does not make, and its searches gave it the
    /// same step again. Off until its benches: 252 starts in level 6's hollow, then the teams.
    pub(crate) shut_slid_walks: bool,
}

/// [`UnstickTuning::suicide_loud`]: a hopeless bot may kill itself with enemies sensed around it, once it has been hopeless
/// [`UnstickTuning::suicide_after_ms`] plus `after_ms`, as long as no hit came to it for `hit_quiet_ms` (a bot being shot is in
/// a fight: the enemy's kill). GUESS both: half the owner's delay again; a burst and its aim.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct SuicideLoud {
    pub(crate) after_ms: u32,
    pub(crate) hit_quiet_ms: u32,
}

impl Default for SuicideLoud {
    fn default() -> Self {
        Self { after_ms: 30_000, hit_quiet_ms: 5_000 }
    }
}

/// The match's dead links ([`UnstickTuning::dead_links`]).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct DeadLinksTuning {
    /// A link is dead for the match after this many failures, of any bots. The owner's rule (2026-11-12 brief): twice.
    pub(crate) after: u8,
}

impl Default for DeadLinksTuning {
    fn default() -> Self {
        Self { after: 2 }
    }
}

/// How a drop the body was held at the top of is shut ([`UnstickTuning::drop_shut`]).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct DropShut {
    /// The drops of the floors this far across from the feet are shut, metres: a stuck spot's reach
    /// (`stuck::SPOT_M`), so the drops beside the one taken (a ledge's land side by side, a cell apart) go too.
    pub(crate) near_m: Metres,
    /// For this long, ms: a stuck spot's time (`stuck::SPOT_KEPT_MS`). GUESS: a drop the body did not fit is not
    /// taken later either, but the body may stand elsewhere on the top then.
    pub(crate) kept_ms: u32,
}

impl Default for DropShut {
    fn default() -> Self {
        Self { near_m: Metres::of(2.0), kept_ms: 45_000 }
    }
}

impl Default for UnstickTuning {
    fn default() -> Self {
        Self {
            suicide_after_ms: Some(SUICIDE_AFTER_OWNER_MS),
            suicide_quiet_ms: 15_000,
            suicide_life_ms: 20_000,
            suicide_match_ms: 120_000,
            suicide_loud: Some(SuicideLoud::default()),
            shut_pocket_kill_ms: Some(10_000),
            suicide_bot_gap_ms: 180_000,
            suicide_team_per_min: 2,
            suicide_min_tickets: 5,
            suicide_wait_ms: 4_000,
            suicide_ticks: 3,
            progress_ms: Some(6_000),
            blind_stop_ms: Some(4_500),
            home_no_way_ms: Some(20_000),
            home_gate_max_ms: Some(90_000),
            drop_shut: Some(DropShut::default()),
            dead_links: Some(DeadLinksTuning::default()),
            keep_off: false,
            shut_slid_walks: false,
        }
    }
}

impl Check for UnstickTuning {
    fn check(&self) -> Result<(), String> {
        check(
            self.suicide_wait_ms >= 2_000 && (1..=8).contains(&self.suicide_ticks),
            "unstick.suicide_wait_ms, suicide_ticks",
        )?;
        check(
            self.suicide_after_ms.is_none_or(|after| after >= self.suicide_quiet_ms),
            "unstick.suicide_after_ms",
        )?;
        check(self.suicide_loud.is_none_or(|loud| loud.hit_quiet_ms >= 1_000), "unstick.suicide_loud.hit_quiet_ms")?;
        check(self.dead_links.is_none_or(|dead| dead.after >= 1), "unstick.dead_links.after")
    }
}

#[cfg(test)]
mod tests {
    use super::super::Tuning;
    use super::*;

    /// Off is no number at all: `null` is none, a number is on (the defaults have the owner's 60 s), and a patch
    /// turns it on or off.
    #[test]
    fn the_self_kill_is_off_with_no_number_and_on_with_one() {
        let parse = |json: &str| serde_json::from_str::<Tuning>(json).unwrap().unstick.suicide_after_ms;
        assert_eq!(Tuning::default().unstick.suicide_after_ms, Some(SUICIDE_AFTER_OWNER_MS));
        assert_eq!(parse("{}"), Some(SUICIDE_AFTER_OWNER_MS));
        assert_eq!(parse(r#"{"unstick":{"suicide_after_ms":null}}"#), None);
        assert_eq!(parse(r#"{"unstick":{"suicide_after_ms":60000}}"#), Some(SUICIDE_AFTER_OWNER_MS));
        // Under the quiet time it would act in a fight: refused.
        let mut tuning = Tuning::default();
        tuning.unstick.suicide_after_ms = Some(1_000);
        assert_eq!(tuning.validate().unwrap_err(), "unstick.suicide_after_ms");
    }
}
