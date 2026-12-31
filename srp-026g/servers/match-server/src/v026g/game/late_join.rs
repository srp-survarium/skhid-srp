//! Admission for the explicitly selected, experimental growing-roster dialect.
//! Preparation changes no simulation membership. Existing peers keep their
//! clocks, histories and normal input relay while this state machine waits.

use super::*;
use crate::v026g::game::places::{BotPlace, PlaceState};
use crate::v026g::registry::{Open, Place};
use session::matchmaking_policy::{self as policy, BotRefill, Closed};
use srp_validate::Team;
use survarium::v026g::match_msgs::late_join::{Prepare, Prepared, Proposal, Status};
use survarium::v026g::match_msgs::{MAX_PLAYERS, id};

mod refill;
mod retire;
use retire::Replacements;
pub(super) use refill::BotAsks;
pub(super) use retire::RetireOrder;

const RETRY: Duration = Duration::from_secs(1);
const PREPARE_TIMEOUT: Duration = Duration::from_secs(60);
/// Longest a new bot's place is on its way, from its append until its bot is made: the match takes nobody meanwhile. Past
/// it the place is dropped, and where a game had still not installed it the match asks for no more bots. Games in play
/// install a place within seconds and no player waits at its other end, so it is far shorter than a player's
/// [`PREPARE_TIMEOUT`].
const BOT_INSTALL_TIMEOUT: Duration = Duration::from_secs(20);
/// A newcomer whose reports have disagreed with the majority for this long
/// (by their ticks) and this many times, none agreeing, is wrong from its
/// world on: its world is asked for, and it is started once more.
const JOINER_WRONG_MS: u32 = 1_000;
const JOINER_WRONG_REPORTS: u32 = 3;
/// How long its world is waited for before that second start.
const JOINER_UPLOAD_WAIT: Duration = Duration::from_secs(2);
/// A newcomer's report the others have not reported its tick for within
/// this (match ms) is let go: no majority will come.
const JOINER_MAJORITY_WAIT_MS: u32 = 3_000;
/// The second start is not made while a roster change of another place is
/// due within this (match ms): the newcomer would get it from its replay
/// right at its tick.
const JOINER_ROSTER_CLEAR_MS: u32 = 500;
/// The admission's time is longer by this for the second start, once.
const JOINER_EXTRA_TIME: Duration = Duration::from_secs(30);
/// A newcomer whose game has not connected for this long (never since its
/// reservation, or not again after it left) is let go, and the rest of its
/// group is admitted without it.
const JOINER_ABSENT: Duration = Duration::from_secs(20);
/// A game in the match that has not installed a newcomer's place this long
/// after it was asked to, and after the newcomer's own game loaded and
/// began to wait, is let go (it comes again with the whole roster), not the
/// newcomer: live, 2026-10-19, one game kept a newcomer waiting until it
/// timed out, and then the match took nobody. Only an outlier, or a game
/// that kept a newcomer out before ([`InstallWait`], `drop_slow_games`).
/// Games a few seconds apart are usual
/// (`games_that_install_a_place_seconds_apart_…`).
const INSTALL_GRACE: Duration = Duration::from_secs(15);
/// A game still loading (from its connection on) is waited for this long at
/// most, by a match taking joiners and by a joiner whose place its roster
/// lacks. Measured live (2026-10-19, 294 loads, connection to "has loaded"):
/// 4.2 s in the middle, 8.4 s at the 90th percentile, 15.2 s at the 99th,
/// 16.3 s at most. Past it, it is left behind (`Peer::left_behind`): loaded
/// later without a place taken meanwhile, it is let go to come again. Only
/// a game that loads its place again ([`LoadWait`]).
const LOADING_GRACE: Duration = Duration::from_secs(30);

/// By place: whether a game of it still loading past [`LOADING_GRACE`] is
/// left behind. The owner's players have slow disks (game starts of
/// minutes): a slow machine is waited for on the match's first load, and
/// is let go for loading behind once at most.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LoadWait {
    /// Its first load of the match (an initial place, from the start):
    /// waited for.
    First,
    /// It loaded before (its game came again): left behind past the grace.
    Again,
    /// Let go once for loading behind (`loaded_behind`): waited for from
    /// then on.
    Always,
}

/// By place: whether a newcomer waits for its game to install the
/// newcomer's place ([`INSTALL_GRACE`], `drop_slow_games`). A place that
/// cannot be installed fails on every game, a game that cannot install
/// fails for every place: one failure in a match of one or two games, or
/// with half of its games or more as slow, does not tell them apart; the
/// same game failing a second newcomer does. Whether a game does it on
/// purpose or is broken makes no difference to the newcomer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum InstallWait {
    /// It kept no newcomer past the grace: waited for that long, and let go
    /// past it only as an outlier.
    Grace,
    /// It kept the newcomer of `place` past the grace and was not let go for
    /// it (no other game had the place, or half of the games or more were as
    /// slow: the place may be the trouble). Another newcomer gets the grace.
    Kept { place: usize },
    /// It was let go as an outlier, or kept a second newcomer past the
    /// grace: it is the common factor. No newcomer waits for it: lacking a
    /// waiting newcomer's place that another game has, it is let go (it
    /// comes again with the whole roster). The match's world is in its
    /// games alone, so with no other game to give a joiner one the match
    /// takes none (`no_world_to_give`).
    Never,
}

/// A waiting newcomer's place a game lacks, as `drop_slow_games` sees it.
struct Lacks {
    place: usize,
    /// [`INSTALL_GRACE`] is over since both its proposal and the
    /// newcomer's wait began.
    overdue: bool,
    /// Another game has the place: without this one, the newcomer still has
    /// a world to take.
    elsewhere: bool,
    /// The games overdue for a place another has are fewer than half of the
    /// match's.
    few_slow: bool,
}

impl InstallWait {
    /// Its wait once it lacks a waiting newcomer's place, and whether it is
    /// let go for it.
    fn next(self, lacks: &Lacks) -> (Self, bool) {
        let wait = match (self, lacks.overdue) {
            (Self::Grace, true) => Self::Kept { place: lacks.place },
            (Self::Kept { place }, true) if place != lacks.place => Self::Never,
            (wait, _) => wait,
        };
        let let_go =
            lacks.elsewhere && (wait == Self::Never || (lacks.overdue && lacks.few_slow));
        (if let_go { Self::Never } else { wait }, let_go)
    }
}

pub(super) struct LoadingProfile {
    proposal: Proposal,
    sent: Instant,
    /// When it was first sent ([`INSTALL_GRACE`]).
    since: Instant,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AdmissionPhase {
    Preparing,
    CatchingUp { snapshot_after: u32 },
    Entered { snapshot_after: u32 },
    Failed,
    Rejected,
}

pub(super) struct Admission {
    since: Instant,
    phase: AdmissionPhase,
    catchup_hashes: VecDeque<(u32, u32)>,
    /// Its reports are judged up to this tick (`check_joiner_worlds`).
    judged_until: u32,
    /// Its reports that differed from the majority, in a row since the
    /// last that agreed: the first one's tick, how many, and the last one
    /// (tick, its CRC, the majority's).
    wrong_from: Option<u32>,
    wrong_reports: u32,
    wrong_last: Option<(u32, u32, u32)>,
    /// When its world was asked for over that, and whether it came.
    upload_asked: Option<Instant>,
    upload_received: bool,
    /// Starts past its first one (one at most).
    extra_syncs: u32,
    /// Added to its time ([`PREPARE_TIMEOUT`]) for that start.
    extra_time: Duration,
    /// Since when its game has not been connected (from the reservation
    /// until it connects; again while it is gone).
    absent_since: Option<Instant>,
    /// It failed by itself (its game never came, left, or did not catch up
    /// in time), not because a game could not install its place: the rest
    /// of its group goes on without it (`poll_roster`), and its place is
    /// still installed by every game, as one whose player left.
    failed_alone: bool,
    /// Caught up, it waits: without the rest of its group the sides would
    /// be too far apart (said once).
    waits_for_balance: bool,
    /// Since when its own game has loaded and waits for the others to
    /// install its place ([`INSTALL_GRACE`] runs from here at the earliest).
    waiting_since: Option<Instant>,
}

impl Admission {
    fn new(now: Instant) -> Self {
        Self {
            since: now,
            phase: AdmissionPhase::Preparing,
            catchup_hashes: VecDeque::new(),
            judged_until: 0,
            wrong_from: None,
            wrong_reports: 0,
            wrong_last: None,
            upload_asked: None,
            upload_received: false,
            extra_syncs: 0,
            extra_time: Duration::ZERO,
            absent_since: Some(now),
            failed_alone: false,
            waits_for_balance: false,
            waiting_since: None,
        }
    }

    /// Its place is not installed any more: a game could not install it,
    /// and the places after it can then never be (a roster only grows at
    /// its end). A place whose player failed alone is installed on.
    fn install_stopped(&self) -> bool {
        self.failed() && !self.failed_alone
    }

    /// Its reports from here on start a new count.
    fn forget_wrong(&mut self) {
        self.wrong_from = None;
        self.wrong_reports = 0;
        self.wrong_last = None;
    }
}

impl Admission {
    pub(super) fn entered(&self) -> bool {
        matches!(self.phase, AdmissionPhase::Entered { .. })
    }

    pub(super) fn enter(&mut self) {
        let (AdmissionPhase::CatchingUp { snapshot_after }
        | AdmissionPhase::Entered { snapshot_after }) = self.phase
        else {
            unreachable!("entry requires successful preparation and catch-up");
        };
        self.phase = AdmissionPhase::Entered { snapshot_after };
        self.catchup_hashes.clear();
    }

    fn failed(&self) -> bool {
        matches!(
            self.phase,
            AdmissionPhase::Failed | AdmissionPhase::Rejected
        )
    }
}

/// Who a place added to the match being played is for, by its index; a place of the start has none.
pub(super) enum LatePlace {
    /// A late player: their way in.
    Player(Admission),
    /// A new bot of the server's: where its place stands is its [`BotPlace`]'s to say.
    Bot(Install),
}

/// What the games said of installing a new bot's place. It stands beside the place's [`BotPlace`] and not in it: a game's
/// word can come after the place is dropped, and it is one on the roster (no place after it can be installed), not on the
/// bot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Install {
    Asked,
    /// A game answered that it cannot: as for a player's, no place after it can be installed.
    Stopped,
}

impl LatePlace {
    /// Of `place`, added to the match at `now`: whose it is, by the registry's word, once.
    fn added(place: &Place, now: Instant) -> Self {
        if place.driven { Self::Bot(Install::Asked) } else { Self::Player(Admission::new(now)) }
    }

    /// A late player's way in; a bot's place has none.
    pub(super) fn newcomer(&self) -> Option<&Admission> {
        match self {
            Self::Player(admission) => Some(admission),
            Self::Bot(_) => None,
        }
    }

    pub(super) fn newcomer_mut(&mut self) -> Option<&mut Admission> {
        match self {
            Self::Player(admission) => Some(admission),
            Self::Bot(_) => None,
        }
    }

    /// [`Admission::install_stopped`], or the same of a bot's place.
    pub(super) fn install_stopped(&self) -> bool {
        match self {
            Self::Player(admission) => admission.install_stopped(),
            Self::Bot(install) => *install == Install::Stopped,
        }
    }
}

impl Game {
    /// The late player's way in at the place `index`; none for a place of the start or of a bot.
    pub(super) fn newcomer(&self, index: usize) -> Option<&Admission> {
        self.admissions.get(index)?.as_ref()?.newcomer()
    }

    fn newcomer_mut(&mut self, index: usize) -> Option<&mut Admission> {
        self.admissions.get_mut(index)?.as_mut()?.newcomer_mut()
    }

    /// The late players' ways in.
    fn newcomers(&self) -> impl Iterator<Item = &Admission> {
        self.admissions.iter().flatten().filter_map(LatePlace::newcomer)
    }

    pub(crate) fn growing_roster(&self) -> bool {
        self.formed.growing_roster
    }

    pub(crate) fn roster_size(&self) -> usize {
        self.players()
    }

    pub(super) fn snapshot_players(&self) -> usize {
        if self.growing_roster() {
            MAX_PLAYERS
        } else {
            self.players()
        }
    }

    /// A disconnected player keeps one place until the registry releases
    /// it. Only a match whose bots make room asks the registry, while someone is on the way in.
    pub(crate) fn refresh_held_places(&mut self, registry: &crate::v026g::registry::MatchRegistry) {
        // With the bots' refill on, a place is not told by its seat (`Game::place_state`).
        if self.settings.timing.bot_refill == BotRefill::Off
            && self.replaces_bots()
            && self.newcomers().any(|a| !a.entered() && !a.failed())
        {
            self.held_places = registry.held_places(self.id);
        }
    }

    /// Whether bots of it leave for newcomers ([`crate::v026g::registry::MatchSetup::bots`]): it has bots that are driven.
    pub(super) fn replaces_bots(&self) -> bool {
        self.formed.bots.is_some() && self.places.with_driver().next().is_some()
    }

    /// Registry updates only append immutable descriptors. Take the new Arc
    /// before routing a new connection and before each game-loop iteration.
    pub(crate) fn sync_roster(&mut self, formed: Arc<Formed>, now: Instant) {
        if !self.growing_roster() || formed.places.len() <= self.players() {
            return;
        }
        assert_eq!(formed.match_id, self.id);
        assert_eq!(&formed.places[..self.players()], &self.formed.places);
        for place in self.players()..formed.places.len() {
            self.peers.push(None);
            self.best_streaks.push(0);
            self.kit_changes.push(0);
            self.round_lives.push_place();
            self.load_waits.push(LoadWait::First);
            self.install_waits.push(InstallWait::Grace);
            let late = LatePlace::added(&formed.places[place], now);
            if matches!(late, LatePlace::Bot(_)) {
                log::info!("Match {:#x}: every game installs place {place}, for a new bot", self.id);
            }
            self.push_late_place(&formed, place, &late, self.clock(now));
            self.admissions.push(Some(late));
        }
        self.bot_asks.roster_grew();
        let before = self.players();
        super::log_unread_kits(&formed, before);
        self.formed = formed;
        let note = serde_json::json!({ "note": "places", "places": self.places_note(before) });
        self.record_note(note, now);
    }

    #[cfg(test)]
    pub(crate) fn admitting(&self) -> bool {
        self.growing_roster() && self.closed_to_joiners().is_none()
    }

    /// Why the match takes no late joiner now, the first reason that
    /// holds; `None`: it takes one (its time limit aside,
    /// [`Self::admission`]). Meaningful for a growing roster only.
    pub(crate) fn closed_to_joiners(&self) -> Option<Closed> {
        if self.mode_end_at.is_some() || self.ending.is_some() || self.finished_at.is_some() {
            return Some(Closed::Ending);
        }
        if self.players() >= MAX_PLAYERS {
            return Some(Closed::Full);
        }
        // For the rest of the match, unlike the reasons below.
        if self.race_late() {
            return Some(Closed::RaceLate);
        }
        // One place on its way in at a time, a player's reservation or a new
        // bot's place; one that holds nobody up (`holds_nobody_up`) is
        // settled, and closes nothing.
        if self.newcomers().any(|a| !a.entered() && !a.failed()) || self.places.any_bot_installing() {
            return Some(Closed::Joining);
        }
        // A place no game could install closes the match to joiners: none
        // after it can be. No more players go in, as when it is full.
        if self
            .admissions
            .iter()
            .flatten()
            .any(LatePlace::install_stopped)
        {
            return Some(Closed::Full);
        }
        // Every game a joiner could take its world from had its last world
        // refused (`refused_worlds`), until a game's upload passes again, or
        // would not install its place (`InstallWait::Never`): it would wait
        // for one in vain.
        if self.no_world_to_give() {
            return Some(Closed::NoWorld);
        }
        // From the countdown on (the owner's of 2026-10-18: the first
        // seconds of a room's match take joiners too), not while it waits
        // for its players.
        if !matches!(
            self.rule.state,
            rules::state::COUNTDOWN | rules::state::IN_PROCESS
        ) || self.live() == 0
        {
            return Some(Closed::Loading);
        }
        let mut peers = self
            .peers
            .iter()
            .flatten()
            .filter(|p| p.stage != Stage::Gone && !p.left_behind);
        if peers.clone().any(|p| !p.resources_loaded) {
            return Some(Closed::Loading);
        }
        // Loaded, a game still installing a place: its joiner is on its way.
        // A settled place with nobody to wait for is not one: a game that has
        // not installed it yet holds no joiner back (the next one waits for
        // that game, `drop_slow_games`).
        if peers
            .any(|p| (p.installed_roster..self.players()).any(|place| !self.holds_nobody_up(place)))
        {
            return Some(Closed::Joining);
        }
        None
    }

    /// Whether it is a match with bots where every player is alone, and its
    /// leader is too near the goal for a newcomer ([`policy::OWN_JOIN_UNTIL`]).
    /// Humans alone take joiners to the end's margin, as ever.
    fn race_late(&self) -> bool {
        self.formed.kind.vs_bots() && self.race().is_some_and(|race| policy::race_late(race.top, race.goal))
    }

    /// The late place at `index` is settled with nobody to come: its
    /// newcomer failed by itself, or it was a new bot's and is dropped. It is
    /// installed on as one whose player left.
    fn holds_nobody_up(&self, index: usize) -> bool {
        match &self.admissions[index] {
            Some(LatePlace::Player(admission)) => admission.failed() && admission.failed_alone,
            Some(LatePlace::Bot(_)) => matches!(self.places.bot(index), Some(BotPlace::Dropped)),
            None => false,
        }
    }

    /// Whether the place at `index` waits for `peer` to enter: a game in
    /// the match without the place yet. A game that has it from its static
    /// info waits for nobody, loaded or not (live, 2026-10-19: a game that
    /// connected again and never loaded kept a newcomer out); one left
    /// behind is not waited for.
    fn waits_for(peer: &Peer, index: usize) -> bool {
        peer.stage != Stage::Gone && !peer.left_behind && peer.installed_roster <= index
    }

    /// The game at `index` has loaded. Left behind without a place taken
    /// since its static info, it is let go: it would start from a world
    /// with a player it has not installed. It comes again with the whole
    /// roster. `true`: it was let go.
    ///
    /// Not installed after its load instead: a world from a game that has
    /// the place carries that place's kit objects (`installing`), and no
    /// client has yet installed a place between its load and its first
    /// world. Letting it go is the path every client takes today.
    pub(super) fn loaded_behind(&mut self, index: usize, now: Instant) -> bool {
        let Some(peer) = self.peers[index].as_mut() else {
            return false;
        };
        let wait = &mut self.load_waits[index];
        if *wait == LoadWait::First {
            *wait = LoadWait::Again;
        }
        let behind = std::mem::replace(&mut peer.left_behind, false);
        let missing = peer.installed_roster < self.formed.places.len()
            && !self.admissions[peer.installed_roster]
                .as_ref()
                .is_some_and(LatePlace::install_stopped);
        if !behind || !missing {
            return false;
        }
        log::warn!(
            "Match {:#x}: player {index} loaded without the places taken since it connected; it \
             is let go, to come again with the whole roster; its next load is waited for",
            self.id
        );
        peer.transport.disconnect(now);
        self.load_waits[index] = LoadWait::Always;
        self.leave(index, now);
        true
    }

    /// Until when a late joiner is taken: the time limit less
    /// `LOAD_MARGIN` (30 s, the owner's of 2026-10-19), while the match
    /// [admits](Self::admitting) players.
    #[cfg(test)]
    pub(crate) fn admission_deadline(&self, now: Instant) -> Option<Instant> {
        self.admission(now).ok().map(|open| open.until)
    }

    /// [`Self::admission_deadline`] with the bots the match asks for, or why
    /// it takes nobody: what the lobby reads.
    pub(crate) fn admission(&self, now: Instant) -> Result<Open, Closed> {
        let until = self.open_until(now)?;
        Ok(Open { until, wants: self.bots_to_ask_for(self.clock(now), now) })
    }

    /// Until when the match takes somebody, or why it takes nobody.
    fn open_until(&self, now: Instant) -> Result<Instant, Closed> {
        if let Some(closed) = self.closed_to_joiners() {
            return Err(closed);
        }
        let open_for = self.time_to_come_in(now)?;
        now.checked_add(open_for).ok_or(Closed::LastSeconds)
    }

    /// How long one still comes into the match, joiner or bot: what is left of its time before
    /// its last [`policy::LOAD_MARGIN`], or why there is none.
    fn time_to_come_in(&self, now: Instant) -> Result<Duration, Closed> {
        let Some(limit) = self.artefact_hunt_limit().or_else(|| self.rule.time_limit_at()) else {
            return Err(Closed::Loading);
        };
        let remaining = Duration::from_millis(u64::from(limit.saturating_sub(self.clock(now))));
        remaining
            .checked_sub(policy::LOAD_MARGIN)
            .filter(|open_for| !open_for.is_zero())
            .ok_or(Closed::LastSeconds)
    }

    /// Artifact Hunt's end of play as its rule's clock shows it in the last
    /// trusted world: the match time, in sudden death its own, and once over
    /// that world's time (`artefact_hunt.md`, "srp"). `None` before play and
    /// in the other modes: the time rule's limit stands.
    fn artefact_hunt_limit(&self) -> Option<u32> {
        let params = self.formed.played.map().artefact_hunt?;
        let state = self.state.as_ref()?;
        let rule = state.rules.as_ref()?.artefact_hunt.as_ref()?.rule(params)?;
        artefact_hunt_play_ends(params, &rule, state.time)
    }

    /// Failed newcomers can queue elsewhere. Their descriptors remain
    /// reserved here so partially installed slots are never repurposed.
    pub(crate) fn take_rejected_joins(&mut self) -> Vec<(usize, u32)> {
        let mut rejected = Vec::new();
        for (index, admission) in self.admissions.iter_mut().enumerate() {
            if let Some(LatePlace::Player(admission)) = admission
                && admission.phase == AdmissionPhase::Failed
            {
                admission.phase = AdmissionPhase::Rejected;
                rejected.push((index, self.formed.places[index].account_id));
            }
        }
        rejected
    }

    /// Whether a game of the match has a place still to install. Until it
    /// has, its world and the world of a game that has the place differ by
    /// what the place's kits put into the saved world before its player is
    /// let in (a byte for each grenade and trap, patch revision 7; the
    /// games of 5 and 6 differed too), and neither is wrong. A place no
    /// game is asked to install any more (`Admission::install_stopped`) is
    /// not waited for.
    pub(super) fn installing(&self) -> bool {
        self.growing_roster()
            && self.peers.iter().flatten().any(|peer| {
                peer.stage != Stage::Gone
                    && peer.resources_loaded
                    && peer.installed_roster < self.players()
                    && !self.admissions[peer.installed_roster]
                        .as_ref()
                        .is_some_and(LatePlace::install_stopped)
            })
    }

    pub(super) fn join_ready(&self, index: usize) -> bool {
        let Some(LatePlace::Player(admission)) = &self.admissions[index] else {
            return true;
        };
        admission.entered()
            || (matches!(admission.phase, AdmissionPhase::CatchingUp { .. })
                && !self
                    .peers
                    .iter()
                    .flatten()
                    .any(|p| Self::waits_for(p, index)))
    }

    pub(super) fn after_preparation(&self, index: usize, time: u32) -> bool {
        self.newcomer(index).is_none_or(|a| {
            matches!(a.phase,
                AdmissionPhase::CatchingUp { snapshot_after }
                | AdmissionPhase::Entered { snapshot_after } if time >= snapshot_after)
        })
    }

    /// A place taken into the match being played whose player is still
    /// to enter, and has not failed to.
    pub(super) fn coming(&self, index: usize) -> bool {
        self.newcomer(index).is_some_and(|admission| !admission.entered() && !admission.failed())
    }

    /// The newcomer of the place at `index`, if it has not entered nor
    /// failed, fails by itself (`Game::remove`): its place is installed on
    /// as one whose player left, and the lobby hears of it
    /// (`take_rejected_joins`).
    pub(super) fn fail_admission(&mut self, index: usize) {
        if let Some(admission) = self.newcomer_mut(index)
            && !admission.entered()
            && !admission.failed()
        {
            admission.phase = AdmissionPhase::Failed;
            admission.failed_alone = true;
        }
    }

    pub(super) fn waiting_entry(&self, index: usize) -> bool {
        self.newcomer(index).is_some_and(|a| !a.entered())
    }

    /// A snapshot's transport ACK alone does not prove application/catch-up.
    /// Keep this newcomer's reports separate from the existing world's votes
    /// until it demonstrates a recent matching simulation state.
    pub(super) fn catchup_hash(&mut self, index: usize, time: u32, crc: u32) {
        let Some(admission) = self.newcomer_mut(index) else {
            return;
        };
        if !matches!(admission.phase, AdmissionPhase::CatchingUp { .. }) {
            return;
        }
        admission.catchup_hashes.push_back((time, crc));
        while admission.catchup_hashes.len() > 32 {
            admission.catchup_hashes.pop_front();
        }
    }

    pub(super) fn reset_catchup(&mut self, index: usize, new_connection: bool) {
        if let Some(admission) = self.newcomer_mut(index)
            && !admission.entered()
            && !admission.failed()
        {
            admission.catchup_hashes.clear();
            admission.forget_wrong();
            if new_connection {
                admission.phase = AdmissionPhase::Preparing;
                // Its new game waits from its own load ([`INSTALL_GRACE`]).
                admission.waiting_since = None;
            }
        }
    }

    pub(super) fn accept_prepared(&mut self, index: usize, message_id: u8, payload: &[u8]) -> bool {
        if !self.growing_roster() || message_id != id::LEAVE {
            return false;
        }
        let Ok(ack) = Prepared::decode(payload) else {
            return false;
        };
        let Some(peer) = self.peers[index].as_mut() else {
            return true;
        };
        if peer.stage == Stage::Gone
            || !peer.resources_loaded
            || !peer
                .preparing
                .as_ref()
                .is_some_and(|p| p.proposal == ack.proposal)
        {
            return true;
        }
        if self.admissions[usize::from(ack.proposal.place)]
            .as_ref()
            .is_some_and(LatePlace::install_stopped)
        {
            return true;
        }
        match ack.status {
            Status::Installed => {
                log::debug!(
                    "Match {:#x}: player {index} installed place {} (proposal {})",
                    self.id,
                    ack.proposal.place,
                    ack.proposal.serial
                );
                peer.installed_roster = usize::from(ack.proposal.place) + 1;
                peer.preparing = None;
            }
            Status::Busy => {} // retry the same immutable proposal
            Status::Failed => {
                log::warn!(
                    "Match {:#x}: player {index} failed to prepare place {}",
                    self.id,
                    ack.proposal.place
                );
                // Its install stops, whether its newcomer failed alone
                // before or not: the same end as when this came first. One
                // already failed (and maybe rejected to the lobby) keeps
                // its phase: it is not rejected twice.
                self.stop_install(usize::from(ack.proposal.place));
            }
        }
        true
    }

    /// A game cannot install the late place at `index`. A new bot's place
    /// that every game was still to install is dropped with it.
    fn stop_install(&mut self, index: usize) {
        match &mut self.admissions[index] {
            Some(LatePlace::Player(admission)) => {
                if !admission.failed() {
                    admission.phase = AdmissionPhase::Failed;
                }
                admission.failed_alone = false;
            }
            Some(LatePlace::Bot(install)) => {
                *install = Install::Stopped;
                if matches!(self.places.bot(index), Some(BotPlace::Installing { .. }))
                    && self.places.cancel(index).is_ok()
                {
                    log::info!(
                        "Match {:#x}: bot {index}'s new place is dropped: a game could not install it",
                        self.id
                    );
                }
            }
            None => {}
        }
    }

    pub(super) fn poll_roster(&mut self, now: Instant) {
        if !self.growing_roster()
            || self.mode_end_at.is_some()
            || self.ending.is_some()
            || self.finished_at.is_some()
        {
            return;
        }
        let count = self.players();
        self.drop_slow_games(count, now);
        for peer in self.peers.iter_mut().flatten() {
            if peer.stage == Stage::Gone || !peer.resources_loaded || peer.installed_roster >= count
            {
                continue;
            }
            let place = peer.installed_roster;
            if self.admissions[place]
                .as_ref()
                .is_some_and(LatePlace::install_stopped)
            {
                continue;
            }
            if let Some(pending) = &peer.preparing {
                if now.saturating_duration_since(pending.sent) < RETRY {
                    continue;
                }
            } else {
                // A new connection receives a new serial, so a delayed ready
                // packet from its previous incarnation cannot pass the gate.
                let Some(serial) = self.next_proposal.checked_add(1) else {
                    continue;
                };
                self.next_proposal = serial;
                peer.preparing = Some(LoadingProfile {
                    proposal: Proposal {
                        match_id: super::super::registry::static_id(self.id),
                        serial,
                        place: place as u8,
                    },
                    sent: now,
                    since: now,
                });
            }
            let pending = peer.preparing.as_mut().unwrap();
            let prepare = Prepare {
                proposal: pending.proposal,
                profile: self.formed.profiles[place].clone(),
            };
            let bytes = prepare
                .encode(Dictionary::shared())
                .expect("registry validated profile");
            if peer.transport.send(id::STATIC_INFO, &bytes).is_ok() {
                pending.sent = now;
            }
        }
        let clock = self.clock(now);
        // The group's latest deadline: a member started once more has
        // more time (`check_joiner_worlds`), and the members that caught
        // up wait for it that long, not their own (one pending group at a
        // time).
        let group_deadline = self
            .newcomers()
            .filter(|a| !a.entered() && !a.failed())
            .map(|a| a.since + PREPARE_TIMEOUT + a.extra_time)
            .max();
        let mut caught_up = Vec::new();
        let mut overdue = Vec::new();
        for index in self.formed.initial_players..count {
            let ready = self.peers[index]
                .as_ref()
                .is_some_and(|p| p.resources_loaded && p.stage != Stage::Gone)
                && !self
                    .peers
                    .iter()
                    .flatten()
                    .any(|p| Self::waits_for(p, index));
            let connected = self.peers[index]
                .as_ref()
                .is_some_and(|p| p.stage != Stage::Gone);
            let caught_up_now = self.caught_up(index, ready, clock);
            let Some(LatePlace::Player(admission)) = &mut self.admissions[index] else {
                continue;
            };
            if admission.entered() {
                continue;
            }
            if connected {
                admission.absent_since = None;
            } else {
                admission.absent_since.get_or_insert(now);
            }
            if !admission.failed()
                && admission
                    .absent_since
                    .is_some_and(|since| now.saturating_duration_since(since) >= JOINER_ABSENT)
            {
                log::warn!(
                    "Match {:#x}: new place {index}'s game has not been connected for {} s; it is \
                     let go, and the rest of its group goes on without it",
                    self.id,
                    JOINER_ABSENT.as_secs()
                );
                admission.phase = AdmissionPhase::Failed;
                admission.failed_alone = true;
            }
            let own_deadline = admission.since + PREPARE_TIMEOUT + admission.extra_time;
            let waits_for_group = caught_up_now || admission.waits_for_balance;
            let deadline = if waits_for_group {
                group_deadline.map_or(own_deadline, |group| group.max(own_deadline))
            } else {
                own_deadline
            };
            if !admission.failed() && now >= deadline && waits_for_group {
                // Its entry check comes first (`enter_group`).
                overdue.push(index);
            } else if !admission.failed() && now >= deadline {
                log::warn!(
                    "Match {:#x}: new place {index} timed out during preparation or catch-up; the \
                     rest of its group goes on without it",
                    self.id
                );
                admission.phase = AdmissionPhase::Failed;
                admission.failed_alone = true;
            }
            if admission.failed() {
                if let Some(peer) = self.peers[index].as_mut()
                    && peer.stage != Stage::Gone
                {
                    peer.transport.disconnect(now);
                    self.leave(index, now);
                }
                continue;
            }
            if ready && admission.phase == AdmissionPhase::Preparing {
                // Require a world captured after the barrier. Old cached
                // snapshots and the newcomer's initial upload cannot qualify.
                admission.phase = AdmissionPhase::CatchingUp {
                    snapshot_after: grid_up(clock),
                };
                log::info!(
                    "Match {:#x}: new place {index} prepared; requesting a world from {} ms or later",
                    self.id,
                    grid_up(clock)
                );
                self.request_upload(index, now, Duration::ZERO);
            }
            if self.caught_up(index, ready, clock) {
                caught_up.push(index);
            }
        }
        self.check_joiner_worlds(&caught_up, now);
        self.enter_group(caught_up, clock, now);
        self.refill_bots(clock, now);
        // A member that caught up, or waits for the balance, and is past
        // its deadline had its entry check above first: when its group
        // shrank (its last slow member failed, by a timeout here or by its
        // game's own word), it may enter now rather than be let go.
        for index in overdue {
            let Some(LatePlace::Player(admission)) = &mut self.admissions[index] else {
                continue;
            };
            if admission.entered() || admission.failed() {
                continue;
            }
            log::warn!(
                "Match {:#x}: new place {index} timed out during preparation or catch-up; the \
                 rest of its group goes on without it",
                self.id
            );
            admission.phase = AdmissionPhase::Failed;
            admission.failed_alone = true;
            if let Some(peer) = self.peers[index].as_mut()
                && peer.stage != Stage::Gone
            {
                peer.transport.disconnect(now);
                self.leave(index, now);
            }
        }
        self.note_ask(now);
    }

    /// A newcomer's place waits for no game longer than it must. A game
    /// still loading (from its connection) past [`LOADING_GRACE`] is left
    /// behind. A game of the match that has not installed a place whose
    /// newcomer's game has loaded and waits, [`INSTALL_GRACE`] after both
    /// its proposal and that wait began, is let go (it comes again with the
    /// whole roster) as an outlier: another game of the match has installed
    /// that place, and the slow ones are fewer than half of the match's
    /// games. When none has it, or half or more are slow, the place may be
    /// the trouble: nobody is let go for it, and the newcomer runs out by
    /// its own time. A game that keeps a second newcomer past the grace, or
    /// was let go as an outlier, is waited for no more ([`InstallWait`]). A
    /// place whose game is away waits for nobody ([`JOINER_ABSENT`]).
    fn drop_slow_games(&mut self, count: usize, now: Instant) {
        let first = self.formed.initial_players;
        let coming: Vec<usize> = (first..count).filter(|&place| self.coming(place)).collect();
        let loading = self
            .peers
            .iter()
            .flatten()
            .any(|p| p.stage != Stage::Gone && !p.resources_loaded && !p.left_behind);
        if coming.is_empty() && !loading {
            return;
        }
        for (index, peer) in self.peers.iter_mut().enumerate() {
            let Some(peer) = peer.as_mut() else {
                continue;
            };
            // Loading this long, it holds no joiner back: neither a place
            // taken nor one waiting (live, 2026-10-19: a game that signed in
            // again every minute and never loaded closed the match to
            // joiners for most of each minute). Not on the place's first
            // load, nor once it was let go for it ([`LoadWait`]).
            if peer.stage != Stage::Gone
                && !peer.resources_loaded
                && !peer.left_behind
                && self.load_waits[index] == LoadWait::Again
                && peer
                    .loading_since
                    .is_some_and(|since| now.saturating_duration_since(since) >= LOADING_GRACE)
            {
                peer.left_behind = true;
                log::warn!(
                    "Match {:#x}: player {index} is still loading after {} s; joiners do not \
                     wait for it",
                    self.id,
                    LOADING_GRACE.as_secs()
                );
            }
        }
        // The newcomers whose own game has loaded wait from now on.
        let mut waiting = Vec::new();
        for &place in &coming {
            let loaded = self.peers[place]
                .as_ref()
                .is_some_and(|p| p.stage != Stage::Gone && p.resources_loaded);
            if let Some(LatePlace::Player(admission)) = &mut self.admissions[place]
                && loaded
            {
                waiting.push((place, *admission.waiting_since.get_or_insert(now)));
            }
        }
        if waiting.is_empty() {
            return;
        }
        // The match's own games: in it and loaded, newcomers left out.
        let games: Vec<usize> = (0..self.peers.len())
            .filter(|&index| {
                !self.coming(index)
                    && self.peers[index]
                        .as_ref()
                        .is_some_and(|p| p.stage != Stage::Gone && p.resources_loaded)
            })
            .collect();
        let mut lacking = Vec::new();
        for &index in &games {
            let peer = self.peers[index].as_ref().unwrap();
            // The first waiting place it does not have yet (an earlier one
            // it is stuck on, a newcomer's that failed alone, holds it too).
            let Some(&(place, since)) = waiting
                .iter()
                .find(|(place, _)| peer.installed_roster <= *place)
            else {
                continue;
            };
            let Some(asked) = peer.preparing.as_ref().map(|p| p.since) else {
                continue;
            };
            let elsewhere = games.iter().any(|&other| {
                other != index
                    && self.peers[other]
                        .as_ref()
                        .is_some_and(|p| p.installed_roster > place)
            });
            let overdue = now.saturating_duration_since(asked.max(since)) >= INSTALL_GRACE;
            lacking.push((index, place, overdue, elsewhere));
        }
        let slow = lacking
            .iter()
            .filter(|&&(_, _, overdue, elsewhere)| overdue && elsewhere)
            .count();
        let few_slow = slow * 2 < games.len();
        for (index, place, overdue, elsewhere) in lacking {
            let lacks = Lacks {
                place,
                overdue,
                elsewhere,
                few_slow,
            };
            let wait = self.install_waits[index];
            let (next, let_go) = wait.next(&lacks);
            self.install_waits[index] = next;
            let (id, grace) = (self.id, INSTALL_GRACE.as_secs());
            if let_go {
                log::warn!(
                    "Match {id:#x}: player {index} has not installed new place {place}{}; it is \
                     let go, to come again with the whole roster, and newcomers wait for it no \
                     more",
                    match wait {
                        InstallWait::Grace => format!(" in {grace} s"),
                        InstallWait::Kept { place: first } => {
                            format!(" in {grace} s, nor new place {first} before")
                        }
                        InstallWait::Never => {
                            ", which another game has; it kept newcomers out before".to_owned()
                        }
                    }
                );
                if let Some(peer) = self.peers[index].as_mut() {
                    peer.transport.disconnect(now);
                }
                self.leave(index, now);
                continue;
            }
            match (wait, next) {
                (InstallWait::Grace, InstallWait::Kept { .. }) => log::warn!(
                    "Match {id:#x}: player {index} has not installed new place {place} in {grace} \
                     s; not let go for it, as {}: the place may be the trouble",
                    if elsewhere {
                        format!("{slow} of the match's {} games are as late", games.len())
                    } else {
                        "no other game has it".to_owned()
                    }
                ),
                (InstallWait::Kept { place: first }, InstallWait::Never) => log::warn!(
                    "Match {id:#x}: player {index} has not installed new place {place} in {grace} \
                     s, nor new place {first} before; newcomers wait for it no more, and while no \
                     other game can give a joiner a world the match takes none"
                ),
                _ => {}
            }
        }
    }

    /// The members of the pending group that caught up enter together, if
    /// the whole group (less those left out) did.
    fn enter_group(&mut self, caught_up: Vec<usize>, clock: u32, now: Instant) {
        // One reservation group is pending at a time. Its members enter
        // together, on one tick, even when their resources and snapshots
        // finish apart: the lobby placed them together, and a squad is one
        // group. A place no game could install fails them all: the places
        // after it can never be installed. A member that failed alone (its
        // game never came, left, or did not catch up) is left out, and the
        // rest enter without it if the sides are then no further apart
        // than one player, or than before (`entry_keeps_balance`).
        if self
            .admissions
            .iter()
            .flatten()
            .any(LatePlace::install_stopped)
        {
            for admission in self.admissions.iter_mut().flatten().filter_map(LatePlace::newcomer_mut) {
                if !admission.entered() && !admission.failed() {
                    admission.phase = AdmissionPhase::Failed;
                }
            }
            return;
        }
        let waiting: Vec<Instant> = self
            .newcomers()
            .filter(|a| !a.entered() && !a.failed())
            .map(|a| a.since)
            .collect();
        // A member of this group left out: it was reserved with them.
        let short = self
            .newcomers()
            .any(|a| a.failed_alone && !a.entered() && waiting.contains(&a.since));
        if !waiting.is_empty() && caught_up.len() == waiting.len() {
            if short && let Err(sides) = self.entry_keeps_balance(&caught_up) {
                if self.waits_to_enter(caught_up[0]) {
                    log::info!(
                        "Match {:#x}: new places {caught_up:?} caught up, but without the rest of \
                         their group the sides would be {} v {}; they wait",
                        self.id,
                        sides[0],
                        sides[1]
                    );
                }
                return;
            }
            let leaving = match self.replacements(&caught_up, clock) {
                Replacements::Enter { leaving } => leaving,
                Replacements::EnterBeside { leaving, over } => {
                    log::info!(
                        "Match {:#x}: {caught_up:?} enter {over} over the match's fill: every other \
                         bot leads or holds the objective, and stays",
                        self.id
                    );
                    leaving
                }
                Replacements::Wait { waited_for } => {
                    if self.waits_to_enter(caught_up[0]) {
                        log::info!("Match {:#x}: {caught_up:?} waiting for a safe bot departure", self.id);
                    }
                    self.hurry_entries(&waited_for, clock, now);
                    return;
                }
            };
            let mut at = grid_up(clock + ROSTER_LEAD_MS);
            for &index in &caught_up {
                // Its tick: after a stand-in's entry, when one shares it
                // (`Game::after_stand_ins`).
                at = self.roster_change(None, index, true, at, now);
                log::info!(
                    "Match {:#x}: new place {index} caught up; entry scheduled for {at} ms",
                    self.id
                );
            }
            for bot in leaving {
                let left = self.roster_change(None, bot, false, at + TICK_MS, now);
                log::info!("Match {:#x}: bot {bot} leaves at {left} ms for {caught_up:?}", self.id);
            }
        }
    }

    /// Marks that the newcomer at `index`, who caught up, waits to enter;
    /// `true`: for the first time, to be said.
    fn waits_to_enter(&mut self, index: usize) -> bool {
        let admission = self.newcomer_mut(index).expect("only newcomers catch up");
        !std::mem::replace(&mut admission.waits_for_balance, true)
    }

    /// Whether the newcomer at `index` (`ready`: every game installed its
    /// place) plays the others' world: live, with a recent report of a tick
    /// after its preparation that the majority agrees with.
    fn caught_up(&self, index: usize, ready: bool, clock: u32) -> bool {
        ready
            && self.peers[index]
                .as_ref()
                .is_some_and(|p| p.stage == Stage::Live)
            && self.newcomer(index).is_some_and(|admission| {
                admission.catchup_hashes.iter().any(|&(time, crc)| {
                    time <= clock
                        && clock - time <= FRESH_SNAPSHOT_MS
                        && self.after_preparation(index, time)
                        && self.majority(time) == Some(crc)
                })
            })
    }

    /// Whether `entering` may enter without the members of their group that
    /// were left out: the sides, counted by the players in the match, are
    /// then at most one player apart, or no further apart than now. The
    /// lobby placed the whole group to even the sides; a part of it may
    /// not (two placed one on each side, one of them gone). The sides it
    /// would make when not.
    fn entry_keeps_balance(&self, entering: &[usize]) -> Result<(), [i64; 2]> {
        // A mode of each for himself has no sides to keep even: each place is its own.
        if self.game_mode().sides() == Sides::Own {
            return Ok(());
        }
        let team = |index: usize| Team::of(self.formed.places[index].team);
        let mut sides = [0usize; 2];
        for index in 0..self.players() {
            // A bot on its way into the match is one of its side's already (`refill`).
            let in_match = self.places.bot(index).is_some_and(|bot| PlaceState::Bot(bot).is_expected())
                || !self.waiting_entry(index)
                && self.peers[index]
                    .as_ref()
                    .is_some_and(|peer| peer.stage != Stage::Gone);
            if in_match && let Some(team) = team(index) {
                sides[team.index()] += 1;
            }
        }
        let before = sides[0].abs_diff(sides[1]);
        for team in entering.iter().filter_map(|&index| team(index)) {
            sides[team.index()] += 1;
        }
        let after = sides[0].abs_diff(sides[1]);
        if after <= 1 || after <= before {
            Ok(())
        } else {
            Err(sides.map(|side| side as i64))
        }
    }

    /// Newcomers whose world is wrong from their first report on: one in
    /// three of the late joins of 2026-10-14 was, and waited out its
    /// [`PREPARE_TIMEOUT`] without ever being let in. Its reports from
    /// after its preparation are judged against the majority of the
    /// others; once they have disagreed for [`JOINER_WRONG_MS`] (at least
    /// [`JOINER_WRONG_REPORTS`], none agreeing), its world is asked for and
    /// saved to look at (`joiner_uploaded`), and it is started once more,
    /// as `reload` starts one: a second 0xE5/0xE8 to a game catching up is
    /// safe and runs live. Once only, and with [`JOINER_EXTRA_TIME`] more
    /// to catch up in. `caught_up` are the newcomers about to enter.
    fn check_joiner_worlds(&mut self, caught_up: &[usize], now: Instant) {
        let clock = self.clock(now);
        let settle = self
            .settings
            .timing
            .hash_settle_ms
            .max(JOINER_MAJORITY_WAIT_MS);
        for index in self.formed.initial_players..self.players() {
            if caught_up.contains(&index) {
                continue;
            }
            let Some(admission) = self.newcomer(index) else {
                continue;
            };
            if !matches!(admission.phase, AdmissionPhase::CatchingUp { .. }) {
                continue;
            }
            // Its reports in tick order, each against the majority once
            // that is known, or let go once none will come.
            let mut reports: Vec<(u32, u32)> = admission
                .catchup_hashes
                .iter()
                .filter(|(time, _)| *time > admission.judged_until)
                .copied()
                .collect();
            reports.sort_unstable();
            let mut verdicts = Vec::new();
            for (time, crc) in reports {
                if !self.after_preparation(index, time) {
                    verdicts.push((time, None));
                    continue;
                }
                match self.majority(time) {
                    Some(majority) => verdicts.push((time, Some((crc, majority)))),
                    None if time + settle < clock => verdicts.push((time, None)),
                    None => break,
                }
            }
            let live = self.peers[index]
                .as_ref()
                .is_some_and(|peer| peer.stage == Stage::Live);
            let roster_due = self.events.iter().any(|(at, who, _)| {
                *who != index && *at > clock && *at <= clock + JOINER_ROSTER_CLEAR_MS
            });
            let id = self.id;
            let Some(admission) = self.newcomer_mut(index) else {
                continue;
            };
            for (time, verdict) in verdicts {
                admission.judged_until = time;
                match verdict {
                    Some((crc, majority)) if crc == majority => admission.forget_wrong(),
                    Some((crc, majority)) => {
                        admission.wrong_from.get_or_insert(time);
                        admission.wrong_reports += 1;
                        admission.wrong_last = Some((time, crc, majority));
                    }
                    None => {}
                }
            }
            let wrong = admission.wrong_reports >= JOINER_WRONG_REPORTS
                && admission
                    .wrong_last
                    .zip(admission.wrong_from)
                    .is_some_and(|((last, ..), first)| last - first >= JOINER_WRONG_MS);
            if !live || !wrong || admission.extra_syncs > 0 {
                continue;
            }
            let Some(asked) = admission.upload_asked else {
                admission.upload_asked = Some(now);
                if let Some((time, crc, majority)) = admission.wrong_last {
                    log::warn!(
                        "Match {id:#x}: new place {index}'s reports disagree with the majority \
                         from {} ms on, {} of them (at {time} ms {crc:08x}, the majority \
                         {majority:08x}); its world is asked for, and it is started once more",
                        admission.wrong_from.unwrap_or(time),
                        admission.wrong_reports
                    );
                }
                self.ask_joiner_world(index, clock, now);
                continue;
            };
            let waited = now.saturating_duration_since(asked);
            if !(admission.upload_received || waited >= JOINER_UPLOAD_WAIT) || roster_due {
                continue;
            }
            // Its reports from here on are of the world it is started
            // from, which is one from now on, as its first was one from its
            // preparation on.
            admission.extra_syncs += 1;
            admission.extra_time = JOINER_EXTRA_TIME;
            admission.forget_wrong();
            if let AdmissionPhase::CatchingUp { snapshot_after } = &mut admission.phase {
                *snapshot_after = (*snapshot_after).max(grid_up(clock));
            }
            log::info!(
                "Match {id:#x}: new place {index} is started once more, from a world from {} ms on \
                 ({}; {} s more to catch up)",
                grid_up(clock),
                if admission.upload_received {
                    "its own world was saved".to_owned()
                } else {
                    format!("its world did not come in {} ms", waited.as_millis())
                },
                JOINER_EXTRA_TIME.as_secs()
            );
            self.start_sync(index, false, now);
        }
    }

    /// The world of the newcomer at `index`, for its tick of now, and the
    /// world of one of the others for about the same tick: both asked for
    /// at once (each uploads its event-horizon world of the moment it
    /// handles the request, client_patch.md section 3.4; the two ticks are
    /// the same one when the two clocks and links are alike, and a tick
    /// apart at most otherwise). The other's goes through the usual check
    /// and is saved by it.
    fn ask_joiner_world(&mut self, index: usize, clock: u32, now: Instant) {
        // Not one asked within the second (a patched client skips that).
        let source = self.sources(index).into_iter().find(|source| {
            self.peers[*source].as_ref().is_some_and(|peer| {
                peer.ask_at.is_none()
                    && peer.asked.is_none_or(|asked| {
                        now.saturating_duration_since(asked.at) >= RESYNC_REQUEST_GAP
                    })
            })
        });
        for asked in std::iter::once(index).chain(source) {
            if let Some(peer) = self.peers[asked].as_mut() {
                peer.ask_at = Some((clock, Wanted::Vote(Round::at(now))));
            }
        }
        self.send_requests(now);
    }

    /// The world the newcomer at `index` was asked for over its wrong
    /// reports (`check_joiner_worlds`) came: saved to look at, with what
    /// it and the majority say of its tick. It is no vote and no world to
    /// start anyone from.
    pub(super) fn joiner_uploaded(&mut self, index: usize, snapshot: &Snapshot) {
        let crc = snapshot::crc(&snapshot.body);
        let majority = self.majority(snapshot.time);
        log::warn!(
            "Match {:#x}: new place {index} gave its world at {} ms ({} bytes, CRC {crc:08x}; the \
             majority's for that tick {}); saved as \"joiner\"",
            self.id,
            snapshot.time,
            snapshot.body.len(),
            majority.map_or("unknown".to_owned(), |majority| format!("{majority:08x}"))
        );
        if let Some(admission) = self.newcomer_mut(index) {
            admission.upload_received = true;
        }
        self.dump(snapshot, index, "joiner");
    }
}

/// When Artifact Hunt's play ends as its rule's clock says at `time`: the
/// match time, in sudden death its own; once over, `time`; before play,
/// nothing of its own.
fn artefact_hunt_play_ends(
    params: &artefact_hunt_rule::Params,
    rule: &artefact_hunt_rule::Rule,
    time: u32,
) -> Option<u32> {
    match rule.stage() {
        artefact_hunt_rule::Stage::Idle => None,
        artefact_hunt_rule::Stage::Over(_) => Some(time),
        artefact_hunt_rule::Stage::Play(_) => {
            let now = artefact_hunt_rule::Time::from_ms(time);
            Some(time.saturating_add(rule.hud(params, now).clock_ms))
        }
    }
}

#[cfg(test)]
mod artefact_hunt_tests {
    use super::artefact_hunt_play_ends;
    use artefact_hunt_rule::{BaseDef, Event, Params, RawParams, RawShape, Rule, Spawner, Time};

    pub(super) fn params() -> Params {
        let raw = RawParams {
            match_time: 900,
            time_needed_to_continue_match: 90,
            draw_additional_time: 180,
            time_before_new_round: 3,
            round_countdown_time: 5,
            score: 5,
            respawn_time: 15,
            vi_spawn_time: 60,
            vi_spawn_variation: 10,
            vi_not_picked_ttl: 120,
            vi_dropped_ttl: 60,
            drop_lift: 0.13,
            usable_radius: 0.3,
        };
        let shape = |x: f32| RawShape {
            kind: 1,
            position: [x, 0.5, 0.0],
            axes: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            half: [0.5; 3],
        };
        let (zero, one) = ([shape(-30.0)], [shape(30.0)]);
        let bases = [
            BaseDef { team: 0, position: [-30.0, 0.0, 0.0], shapes: &zero },
            BaseDef { team: 1, position: [30.0, 0.0, 0.0], shapes: &one },
        ];
        Params::parse(&raw, &[Spawner { position: [0.0; 3] }], &bases).unwrap()
    }

    #[test]
    fn a_late_joiner_is_taken_by_the_rules_clock() {
        let params = params();
        let idle = Rule::new(1);
        assert_eq!(artefact_hunt_play_ends(&params, &idle, 5_000), None);
        let start = 21_000;
        let tick = |rule: Rule, now: u32| rule.step(&params, Event::Tick { now: Time::from_ms(now) }).0;
        let begun = |rule: Rule| rule.step(&params, Event::Start { now: Time::from_ms(start) }).0;
        // In regular time: the match time from the start.
        let rule = begun(idle);
        assert_eq!(artefact_hunt_play_ends(&params, &rule, start + 60_000), Some(start + 900_000));
        // A player a team at 0 to 0 when the time runs out: sudden death, its own 180 s.
        let mut rule = idle;
        for (place, team) in [(0, artefact_hunt_rule::Team::Zero), (1, artefact_hunt_rule::Team::One)] {
            let place = artefact_hunt_rule::Place::new(place).unwrap();
            rule = rule.step(&params, Event::Entered { place, team, now: Time::from_ms(start - 50) }).0;
        }
        let mut rule = begun(rule);
        let mut now = start;
        while !rule.sudden_on() {
            now += 50;
            assert!(now < start + 1_000_000);
            rule = tick(rule, now);
        }
        let ends = artefact_hunt_play_ends(&params, &rule, now).unwrap();
        assert!(ends > start + 900_000 + 170_000, "{ends}");
        // Nobody in the match at the time's end: team 1 is given its point and it is
        // over, at that world's time.
        let mut rule = begun(idle);
        let mut now = start;
        while rule.result().is_none() {
            now += 50;
            assert!(now < start + 1_000_000);
            rule = tick(rule, now);
        }
        assert_eq!(artefact_hunt_play_ends(&params, &rule, now), Some(now));
    }
}

#[cfg(test)]
mod race_tests {
    use super::*;
    use crate::v026g::race::fixtures::*;
    use crate::v026g::tests::Bench;
    use survarium::v026g::maps::GameMode;

    /// Two thirds of each mode's goal: 20 of 30 kills, 120 of 180 s held, 20
    /// of 30 ladder kills; one less leaves the match open.
    #[test]
    fn a_race_closes_at_two_thirds_of_each_modes_goal() {
        let late = |race: Race| policy::race_late(race.top, race.goal);
        assert!(!late(free_for_all(&[3, 19, 0])));
        assert!(late(free_for_all(&[3, 20, 0])));
        assert!(!late(catch_the_battery(&[5_000, 119_999], Some(1))));
        assert!(late(catch_the_battery(&[5_000, 120_000], None)));
        assert!(!late(arms_race(&[0, 19, 4])));
        assert!(late(arms_race(&[0, 20, 4])));
    }

    fn kills_from_now(bench: &mut Bench, kills: u16) {
        let at = bench.clock() / 50 * 50 + 100;
        for client in &mut bench.clients {
            client.sim.kills_from = Some((at, kills));
        }
        bench.run_long(12_000);
    }

    /// In a game: a free-for-all with bots takes joiners at 19 kills of 30
    /// and none at 20, for the race is late; one of humans alone takes them
    /// still.
    #[test]
    fn a_free_for_all_with_bots_closes_at_twenty_kills_and_one_of_humans_does_not() {
        let map = map(GameMode::FreeForAll).id;
        for with_bots in [true, false] {
            let mut bench = if with_bots {
                Bench::vs_bots(2, map, Settings::default(), &[])
            } else {
                Bench::growing(2, map, Settings::default())
            };
            bench.join_all();
            bench.run_long(90_000);
            kills_from_now(&mut bench, 19);
            assert_eq!(bench.game().closed_to_joiners(), None);
            kills_from_now(&mut bench, 20);
            assert_eq!(bench.game().closed_to_joiners(), with_bots.then_some(Closed::RaceLate));
            assert_eq!(bench.registry.closed(bench.match_id, bench.now()), with_bots.then_some(Closed::RaceLate));
            bench.assert_no_faults();
        }
    }
}
