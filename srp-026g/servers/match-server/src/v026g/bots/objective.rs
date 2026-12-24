//! What a match is won by, asked as questions (`MODES-READY.md` rules 1-8).
//!
//! Cross-cutting bot code (the commander, the reflexes, the plays that are
//! not a mode's own) asks what the objective is, never which mode it is nor
//! what a body has in its hands:
//!
//! - **What** it is: [`ObjectiveMap::has_items`] (items carried home), [`ObjectiveMap::score`] (items, tickets, points or rounds),
//!   [`ObjectiveMap::may_respawn`], [`ObjectiveMap::enemy_back_at`]. Each asks one thing: a mode added later answers each apart.
//! - **How far** each place of a lone mode has come to its goal: [`ObjectiveMap::progress`], and whom its rule makes worth
//!   more than a kill: [`ObjectiveMap::quarry`].
//! - **Where** it is: [`ObjectiveMap::home_spots`], and what a side brings it home to: [`ObjectiveMap::home`]. Whether the prize is to
//!   be held and not brought anywhere: [`ObjectiveMap::prize_is_held`]. Whether an enemy who brings it home is an alarm:
//!   [`ObjectiveMap::carrier_alarm`].
//! - **Who** does the scoring act now, as the question each caller asks of a body of ours: [`ObjectiveMap::carries`],
//!   [`ObjectiveMap::keeps_way`], [`ObjectiveMap::shaky_slot`], [`ObjectiveMap::busy_with_objective`],
//!   [`ObjectiveMap::escorted`]
//!   (each the carrier of the mode's item: a battery, or Artifact Hunt's artefact; its hands and legs are its own business,
//!   `body::Carried`'s),
//!   [`ObjectiveMap::free_for_a_job`] and [`ObjectiveMap::walk_is_objective`] (Arms Race's last rung too),
//!   [`ObjectiveMap::wins_by_strike`] (of any body the bot sees: Arms Race's last rung),
//!   [`TeamObjectiveView::enemy_actors`] (an enemy: only what the team's
//!   knowledge holds, seen or told, never the tracker's truth).
//! - **When** and how hard: [`ObjectiveMap::clock`], [`ObjectiveMap::score_gap`],
//!   [`ObjectiveMap::tickets`], [`ObjectiveMap::last_stand`]; how many of a side go about a mode's one item:
//!   [`ObjectiveMap::jobs`]; and whether a side may strike at men ([`ObjectiveMap::strike_now`]).
//! - A **number per team mode** ([`ObjectiveMap::by_mode`]): a [`ByMode`] holds one for each, so a mode added later breaks
//!   every such number at compile time instead of falling to a default.
//!
//! The modes themselves, and the numbers a map gives them, are in `objective/rules.rs`. A mode
//! says its shape: two teams ([`TeamMode`], with its [`rules::TeamShape`]), a mission's parties ([`Mode::Mission`]) or every player alone
//! ([`LoneMode`], won by its [`LoneGoal`]). The kit twists are no modes here: each is a free-for-all with other kits. Every question
//! answers for a mission and for a lone mode in arms of their own.
//!
//! The mode comes from the match's map by [`ModeRules::of`], once, at the
//! boundary: a mode the bots do not play (Freeze Tag) is an error there, not
//! batteries. What a mode has is fixed per mode; its numbers are the map's (`MapMode`), never a literal
//! here. Which modes the server's bots are offered in is another thing: `session::v026g::pvb::BOT_PLAYS` and the maps
//! `pvb::MAPS` (`bots::tests::pvb_modes` checks that every mode offered there is played here).

mod rules;

use mapdata::{MapData, Vec3};
use survarium::v026g::maps::Sides;

use super::body::Carried;
#[cfg(test)]
use super::know::TeamKnowledge;
use super::side::{Scope, Side};
use super::tuning::{Jobs, JobsTable, TdmStrikeTuning};
use super::view::{LoneShown, MatchView, Place, PlaceView, Standing};
use rules::{RespawnKind, SpawnKind};

pub(super) use rules::{ByMode, ScoreKind};
pub(crate) use rules::{LoneGoal, LoneMode, Mode, ModeRules, Score, Spawns, TeamMode};

/// The kind of place a side brings the mode's item to ([`ObjectiveMap::home`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Home {
    /// Its container.
    Container,
    /// Its base (Artifact Hunt).
    Base,
}

/// What the HUD shows of the objective's clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ObjectiveClock {
    /// No battery is to come on a clock: a mode whose objective runs on none, or timed batteries once every battery the
    /// mode has came (`BatteryClock::next_mark` none).
    Never,
    /// It does (timed batteries), and the rule has not started.
    Awaited,
    /// The next battery comes within `give_ms` of this match time (the rule's mark), ms.
    Next { at_ms: u32, give_ms: u32 },
}

/// The mode's objective, world-true and fair to everyone: where it is and
/// what the HUD shows of it. It holds no knowledge of any team: an enemy's
/// part in it is asked of a [`TeamObjectiveView`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ObjectiveMap {
    mode: Mode,
}

impl ObjectiveMap {
    /// This team mode's own of `each`; a mission's are Team Deathmatch's, whose teams fight for no thing either; none in a lone mode, whose
    /// bots run no play that has such a number.
    pub(super) fn by_mode<T>(self, each: ByMode<T>) -> Option<T> {
        match self.mode {
            Mode::Teams(mode) => Some(mode.by_mode(each)),
            Mode::Mission => Some(TeamMode::TeamDeathmatch.by_mode(each)),
            Mode::Lone(_) => None,
        }
    }

    /// Whether the mode has items the bodies carry to a team's container: the battery modes. Not whether something is brought
    /// home at all ([`Self::home`]: Artifact Hunt's one artefact is), whether it scores by tickets ([`Self::score`]) nor whether the dead
    /// come back ([`Self::may_respawn`]). No lone mode has any: Catch the Artifact's artefact is held, never brought to a home.
    pub(super) fn has_items(self) -> bool {
        match self.mode {
            Mode::Teams(mode) => mode.shape().items.is_some(),
            Mode::Mission | Mode::Lone(_) => false,
        }
    }

    /// How a team scores: items home, tickets, points from the units it owns, or rounds. None in a mission, where nothing is scored, and in
    /// a lone mode: no team scores, and a player's own way to the goal is his [`Self::progress`].
    pub(super) fn score(self) -> Option<ScoreKind> {
        match self.mode {
            Mode::Teams(mode) => Some(mode.shape().score),
            Mode::Mission | Mode::Lone(_) => None,
        }
    }

    /// Whether `side`'s dead come back: always, while its side has tickets, or in waves but for sudden death, from the countdown to it on (who
    /// falls after a round is decided stands with everyone when the next begins). In a mission nobody counts on it: a man who falls there is
    /// gone, and only the story brings one in. Every lone rule respawns always.
    pub(super) fn may_respawn(self, view: &MatchView, side: Side) -> bool {
        match self.mode {
            Mode::Teams(mode) => match mode.shape().respawn {
                RespawnKind::Always => true,
                RespawnKind::WhileTickets => view.standing.may_respawn(side),
                RespawnKind::Waves => !view.sudden_death(),
            },
            Mode::Mission => false,
            Mode::Lone(LoneMode::FreeForAll | LoneMode::CatchTheBattery | LoneMode::ArmsRace) => true,
        }
    }

    /// Whether a bot of `side` may take a post at `at`: in Artifact Hunt none within [`BASE_KEEP_M`] of the enemies' base. Bots that wait there
    /// while the carrier is far off would shut every round, and people do not: an enemy is at the carrier's base in 9 % of moments. The base
    /// itself mostly lies in ground closed to them already (`Tactics::spawn_ok`); this is for the open ground round it. Intercept goes there by
    /// a rule of its own, to be ahead of a carrier who is near it.
    pub(super) fn may_wait_at(self, view: &MatchView, side: Side, at: Vec3) -> bool {
        match self.home() {
            Some(Home::Base) => {
                let theirs = side.team().and_then(|ours| view.put_by(ours.other()));
                theirs.is_none_or(|put| put.base().distance_xz(at) >= BASE_KEEP_M)
            }
            Some(Home::Container) | None => true,
        }
    }

    /// Whether a mode's teams strike at men at all ([`super::tdm_strike`]); [`Self::strike_now`] says when.
    pub(super) fn has_strikes(self) -> bool {
        self.score() == Some(ScoreKind::Tickets)
    }

    /// Whether `side` may strike at men now ([`super::tdm_strike`]): in Team Deathmatch alone, and only while its dead come back. The side
    /// that trails begins one, for it has the other's hold to break.
    pub(super) fn strike_now(self, view: &MatchView, side: Side, time_left_s: f32, rule: &TdmStrikeTuning) -> StrikeNow {
        if !self.may_respawn(view, side) {
            return StrikeNow::No;
        }
        match self.score() {
            Some(ScoreKind::Tickets) => match view.standing.points(side) {
                Some(points) if rule.trails(points.gap(), time_left_s) => StrikeNow::MayBegin,
                Some(_) => StrikeNow::GoesOn,
                None => StrikeNow::No,
            },
            Some(ScoreKind::Rounds | ScoreKind::Items | ScoreKind::Points) | None => StrikeNow::No,
        }
    }

    /// What a side brings the mode's item home to: the plays that go with a carrier or against one are offered where there is a
    /// home (`plays::Ctx::home_of` finds each side's). None where nothing is brought home.
    pub(super) fn home(self) -> Option<Home> {
        match self.mode {
            Mode::Teams(mode) => mode.shape().home,
            Mode::Mission | Mode::Lone(LoneMode::FreeForAll | LoneMode::CatchTheBattery | LoneMode::ArmsRace) => None,
        }
    }

    /// Whether an enemy who brings the mode's item home is an alarm; `stolen`: he took it from our home lately. In the battery modes such a
    /// theft alone is one, and any other carry is one bot's business. In Artifact Hunt every carry is: his delivery ends the round.
    pub(super) fn carrier_alarm(self, stolen: bool) -> bool {
        match self.home() {
            Some(Home::Container) => stolen,
            Some(Home::Base) => true,
            None => false,
        }
    }

    /// When an enemy who died at `died` is back, as a player can know it, match ms; none while `enemy`, his side, may not respawn
    /// (the score shows it, or the round's clock). `plain_ms`: the mode's plain delay (`MapMode::respawn_time`), no radio. In waves it is the
    /// wave the clock beside the match time counted to when he died. None in a mission: nobody can know what the story does.
    pub(super) fn enemy_back_at(self, view: &MatchView, enemy: Side, died: u32, plain_ms: u32) -> Option<u32> {
        let after_the_delay = || view.standing.may_respawn(enemy).then(|| died.saturating_add(plain_ms));
        match self.mode {
            Mode::Teams(mode) => match mode.shape().respawn {
                RespawnKind::Always | RespawnKind::WhileTickets => after_the_delay(),
                RespawnKind::Waves => view.round_clock()?.back_at(died),
            },
            Mode::Mission => None,
            Mode::Lone(LoneMode::FreeForAll | LoneMode::CatchTheBattery | LoneMode::ArmsRace) => after_the_delay(),
        }
    }

    /// The battery modes' places on the map: where the batteries appear, and the containers they are brought to. None in any other mode.
    pub(super) fn home_spots(self, map: &MapData) -> Vec<Vec3> {
        if self.has_items() {
            map.battery_spawners
                .iter()
                .map(|s| s.position)
                .chain(map.containers.iter().map(|c| c.position))
                .collect()
        } else {
            Vec::new()
        }
    }

    /// Whether a body of ours does the mode's scoring act with its body now (rule 2): the carrier in the battery modes, the artefact's in
    /// Artifact Hunt, nobody in Team Deathmatch. Private: the callers ask what it means for them, each its own question below, so a mode
    /// whose scoring act is another answers each apart (a capture is the play's state, not the body's place: a bot
    /// crossing a unit is no carrier, and none of these is true for it; a mode whose act is a play's answers
    /// `busy_with_objective` from that play too). What its hands and legs cannot do (fire, use an item, sprint) is the
    /// body's own answer (`body::Carried`). No lone mode has one: whom its rule makes the holder of something keeps it busy
    /// ([`Self::busy_with_objective`]), and fights, hides and moves as any body.
    fn carrier(self, body: &PlaceView) -> bool {
        match (self.mode, body.carried) {
            (Mode::Teams(mode), Carried::Battery(_)) => mode.shape().items.is_some(),
            (Mode::Teams(_), Carried::Artefact) => true,
            (Mode::Teams(_), Carried::Nothing) | (Mode::Mission | Mode::Lone(_), _) => false,
        }
    }

    /// Whether the body holds the mode's item: no play that fetches, waits for, guards or takes one is offered to it
    /// (Ambush, Escort, GuardLead, Intercept, LateDenial, Raid, Collect's takes), and it keeps no enemy busy for a mate's
    /// take (a take's coverers: its hands cannot shoot).
    pub(super) fn carries(self, body: &PlaceView) -> bool {
        self.carrier(body)
    }

    /// Whether the body can be sent on a job beside the objective (hold an exit, trade a death, throw first for the others,
    /// lay a trap, fetch rounds): its hands are free for it, and it does not bring the mode's item home.
    pub(super) fn free_for_a_job(self, body: &PlaceView) -> bool {
        !body.carried.hands_full() && !self.carrier(body)
    }

    /// Whether the body's walk is the objective's own, whatever play it runs: it brings the mode's item home, or goes for the
    /// strike that wins. Its way is its play's to change: no lane is drawn for it, no claim of a mate moves its goal, and a
    /// goal with no way found is not taken from it.
    pub(super) fn walk_is_objective(self, body: &PlaceView) -> bool {
        self.carrier(body) || self.wins_by_strike(body)
    }

    /// Whether the body wins the match with one strike of the battery in its hands, and does nothing else: Arms Race's last rung.
    pub(super) fn wins_by_strike(self, body: &PlaceView) -> bool {
        match self.mode {
            Mode::Teams(_) | Mode::Mission | Mode::Lone(LoneMode::FreeForAll | LoneMode::CatchTheBattery) => false,
            Mode::Lone(LoneMode::ArmsRace) => body.carried.battery().is_some(),
        }
    }

    /// Whether the body keeps its way whatever happens to it: hit from a known bearing or healing it seeks no cover (with free hands
    /// none from the enemy it fights either, and takes no step into its gun's band) and reloads where it stands, it does not rush or
    /// push, does not break sight of a weapon that outranges it, waits for no man at a battery, is never calm to stop for a trap, and
    /// throws no smoke (`think::smoke_uses`).
    pub(super) fn keeps_way(self, body: &PlaceView) -> bool {
        self.carrier(body)
    }

    /// Whether the body's slot is shaky: the slot rule gives it no hold against a teammate's claim (`team.rs`).
    pub(super) fn shaky_slot(self, body: &PlaceView) -> bool {
        self.carrier(body)
    }

    /// What keeps the body busy with the objective, if anything: busy for the threat jobs, and not pre-empted by a push or a
    /// strike. Its item (the battery carrier), or its running play holding it at the objective (`play`, the play's own
    /// answer: a Research capturer on its unit's stand). In a lone mode the holder of Catch the Artifact's artefact, and an Arms
    /// Race body with the battery in its hands. The one question the jobs and both pre-emptions ask.
    pub(super) fn busy_with_objective(
        self,
        view: &MatchView,
        body: &PlaceView,
        play: Option<&impl AtObjective>,
    ) -> Option<ObjectiveBusy> {
        let carrying = match self.mode {
            Mode::Teams(_) | Mode::Mission => self.carrier(body),
            // Not `body.carried`: Catch the Artifact's carrier has his gun in the hands.
            Mode::Lone(_) => view.standing.holds_the_prize(body.place),
        };
        if carrying {
            Some(ObjectiveBusy::Carrying)
        } else if play.is_some_and(AtObjective::at_objective) {
            Some(ObjectiveBusy::Holding)
        } else {
            None
        }
    }

    /// Whether a teammate is one to escort: the escort's post is asked where he is.
    pub(super) fn escorted(self, body: &PlaceView) -> bool {
        self.carrier(body)
    }

    /// The living of `scope` that carry the mode's item now.
    #[cfg(test)]
    fn own_actors(self, view: &MatchView, scope: Scope) -> impl Iterator<Item = &PlaceView> {
        view.mates_of(scope).filter(move |body| self.carries(body))
    }

    /// Whether the objective's refills come on a clock, so a spot seen
    /// empty is worth another look after a time (timed batteries).
    pub(super) fn refills_on_a_clock(self) -> bool {
        match self.mode {
            Mode::Teams(mode) => mode.shape().items == Some(SpawnKind::Clock),
            Mode::Mission | Mode::Lone(_) => false,
        }
    }

    /// What a player knows of the objective's clock: the match clock, the mode's period and the messages so far
    /// ([`super::view::BatteryClock`]), never the rule's own due time.
    pub(super) fn clock(self, view: &MatchView) -> ObjectiveClock {
        match (self.refills_on_a_clock(), view.battery_clock) {
            (false, _) => ObjectiveClock::Never,
            (true, None) => ObjectiveClock::Awaited,
            (true, Some(clock)) => clock
                .next_mark()
                .map_or(ObjectiveClock::Never, |at_ms| ObjectiveClock::Next { at_ms, give_ms: clock.give_ms }),
        }
    }

    /// The team's tickets, where the match counts them (Team Deathmatch); none for a lone side.
    pub(super) fn tickets(self, view: &MatchView, side: Side) -> Option<u32> {
        view.standing.points(side).filter(|_| self.score() == Some(ScoreKind::Tickets)).map(|points| points.ours)
    }

    /// Our points minus theirs, for `side` (tickets and Research's points count a tenth); none for a lone side, which has no
    /// one enemy to be behind.
    #[cfg(test)]
    pub(super) fn score_gap(self, view: &MatchView, side: Side) -> Option<f32> {
        self.score_gap_full_at(view, side, GapFull::default())
    }

    /// Our points minus theirs, for `side`, read so that [`super::signals::BEHIND_FULL`] of them are fully behind: a battery is one, a
    /// tenth of Research's whole points is one (30 behind, of a 100-point race, is fully behind), and tickets and rounds are as many as
    /// `full` says. None for a lone side, and for rounds where `full` says nothing of them.
    pub(super) fn score_gap_full_at(self, view: &MatchView, side: Side, full: GapFull) -> Option<f32> {
        let gap = view.standing.points(side)?.gap();
        Some(match self.score()? {
            ScoreKind::Tickets => full.tickets.map_or(gap / 10.0, |tickets| gap * super::signals::BEHIND_FULL / tickets),
            ScoreKind::Items => gap,
            ScoreKind::Points => gap / 10.0,
            ScoreKind::Rounds => gap * super::signals::BEHIND_FULL / full.rounds?,
        })
    }

    /// Whether the enemies of `side` who fall now stay down for good (in Team Deathmatch: their tickets are out; in Artifact Hunt: sudden
    /// death from the countdown to it on, and then for both sides), so what is left is the bodies still standing.
    /// So it is for a party in any mode: no score shows it who comes back, so it counts on nobody.
    pub(super) fn last_stand(self, view: &MatchView, side: Side) -> bool {
        match (self.mode, side) {
            (Mode::Teams(mode), Side::Team(team)) => match mode.shape().respawn {
                RespawnKind::Always => false,
                RespawnKind::WhileTickets => !view.standing.may_respawn(Side::Team(team.other())),
                RespawnKind::Waves => view.sudden_death(),
            },
            (_, Side::Party(_)) => true,
            // Its enemies are many, and each respawns by the lone rule.
            (Mode::Lone(_), Side::Lone(_)) => false,
            (Mode::Teams(_), Side::Lone(_)) | (Mode::Mission, Side::Team(_) | Side::Lone(_)) | (Mode::Lone(_), Side::Team(_)) => {
                view.standing.other_shape(side)
            }
        }
    }

    /// How many bots of `scope` may do each job about the mode's one item now, by how many of them live (people do as they like, and are
    /// not counted); the others fight. None in a mode whose jobs are divided by item, in its plays (the battery modes), or by a plan
    /// (Research), and in one without an item to bring home.
    pub(super) fn jobs(self, view: &MatchView, scope: Scope, table: &JobsTable) -> Option<Jobs> {
        (self.home()? == Home::Base).then(|| table.of(view.mates_of(scope).filter(|body| body.bot).count()))
    }

    /// What the difficulty dial goes by ([`super::signals::Skill`]): the bots' kills of humans against the humans' of bots; in a mode
    /// won by the time a thing is held, that time. In a mission it moves the men whose skill the mission leaves to it (`from=dial`).
    pub(super) fn dial_reads(self) -> Option<DialReads> {
        match self.mode {
            Mode::Teams(_) | Mode::Mission | Mode::Lone(LoneMode::FreeForAll | LoneMode::ArmsRace) => {
                Some(DialReads::Duels(self.mode.rules().sides()))
            }
            Mode::Lone(LoneMode::CatchTheBattery) => Some(DialReads::HeldTime),
        }
    }

    /// Whether the match is won by holding the prize: its carrier keeps away from everyone. Not where it is won by bringing the prize
    /// somewhere (Artifact Hunt) or by what is done with it (Arms Race's strike), nor in a mode without one.
    pub(super) fn prize_is_held(self) -> bool {
        match self.mode {
            Mode::Teams(
                TeamMode::Batteries | TeamMode::TimedBatteries | TeamMode::TeamDeathmatch | TeamMode::Research | TeamMode::ArtefactHunt,
            )
            | Mode::Mission
            | Mode::Lone(LoneMode::FreeForAll | LoneMode::ArmsRace) => false,
            Mode::Lone(LoneMode::CatchTheBattery) => true,
        }
    }

    /// How far `place` has come to a lone mode's goal, as the Tab list shows everyone of everyone: its kills, its held time,
    /// its ladder kills. None in a team mode, whose score is a team's, and for a place the match has not.
    pub(crate) fn progress(self, view: &MatchView, place: Place) -> Option<Progress> {
        let Standing::Lone(shown) = &view.standing else {
            return None;
        };
        match shown {
            LoneShown::Kills { to_win } => Some(Progress { done: view.place(place)?.kills, goal: *to_win }),
            LoneShown::Catch { to_win_ms, held_ms, .. } => Some(Progress { done: *held_ms.get(place)?, goal: *to_win_ms }),
            // The battery's one kill is the last.
            LoneShown::Race { to_battery, ladder_kills } => {
                Some(Progress { done: u32::from(*ladder_kills.get(place)?), goal: u32::from(*to_battery) + 1 })
            }
        }
    }

    /// How near `place` is to winning, where the mode's rule makes him worth more than a kill to everyone else: Catch the
    /// Artifact's carrier, and an Arms Race body with the battery in his hands (one strike from the win; several may be). None for
    /// anyone else, in the plain free-for-all, and in a team mode, whose thief and carrier are their plays' own.
    pub(crate) fn quarry(self, view: &MatchView, place: Place) -> Option<Progress> {
        view.standing.holds_the_prize(place).then(|| self.progress(view, place)).flatten()
    }

    /// One team's view of the objective ([`TeamObjectiveView`]).
    #[cfg(test)]
    fn for_team<'a>(self, view: &'a MatchView, know: &'a TeamKnowledge, side: Side) -> TeamObjectiveView<'a> {
        TeamObjectiveView { map: self, view, know, side }
    }
}

/// How far behind is fully behind ([`super::signals::BEHIND_FULL`]), in the modes whose tuning says it ([`ObjectiveMap::score_gap_full_at`],
/// `Tuning::gap_full`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct GapFull {
    /// This many tickets (`tdm.gap_full_tickets`). `None`: a tenth each, so "fully behind" took 30, which a Team Deathmatch match seldom
    /// reaches (the 16 local matches at 9694ea576 ended 3, 4, 3 and 13 tickets apart, the loser's gap read 0.4-1.8 of the 3).
    pub(super) tickets: Option<f32>,
    /// This many rounds (`hunt.gap_full_share` of those that win); none in a match that is not scored by rounds.
    pub(super) rounds: Option<f32>,
}

/// What the difficulty dial goes by ([`ObjectiveMap::dial_reads`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DialReads {
    /// The bots' K/D against humans, in a match of this shape.
    Duels(Sides),
    /// The best bot's held time over the best human's.
    HeldTime,
}

/// How far a place has come to a lone mode's goal ([`ObjectiveMap::progress`]), in the rule's own count: kills, ms held, or
/// ladder kills.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Progress {
    pub(crate) done: u32,
    /// What wins; over 0.
    pub(crate) goal: u32,
}

impl Progress {
    /// Its share of the goal: 0 at the start, 1 at the win.
    pub(crate) fn share(self) -> f32 {
        self.done as f32 / self.goal as f32
    }

    /// How much of what a quarry is worth beyond a kill ([`ObjectiveMap::quarry`]) one this far is worth: half of it from the start (he
    /// must be stopped, and every player goes for him), all of it as he is about to win. The aim's and Prowl's one rule.
    pub(crate) fn quarry_share(self) -> f32 {
        (1.0 + self.share()) / 2.0
    }
}

/// A body doing the scoring act.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Actor {
    /// Carrying battery `battery` (the battery modes).
    Hauler { place: Place, battery: usize },
}

/// Where a fact about an enemy actor came from.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Known<T> {
    /// A bot of the team saw it, at match time `at`.
    Seen { what: T, at: u32 },
    /// The HUD or a callout told it, at match time `at`.
    Told { what: T, at: u32 },
}

#[cfg(test)]
impl<T> Known<T> {
    #[expect(dead_code, reason = "the seam a mode's decisions ask by; none does yet")]
    fn what(&self) -> &T {
        match self {
            Self::Seen { what, .. } | Self::Told { what, .. } => what,
        }
    }
}

/// One team's view of the objective: [`ObjectiveMap`] with that team's
/// bodies from the match view and what that team knows. The only way a
/// decision asks about actors, so an enemy actor can only come from the
/// team's knowledge (rule 6): nothing here reads an enemy's `carried` off
/// the view.
#[cfg(test)]
struct TeamObjectiveView<'a> {
    map: ObjectiveMap,
    view: &'a MatchView,
    know: &'a TeamKnowledge,
    side: Side,
}

#[cfg(test)]
impl TeamObjectiveView<'_> {
    #[expect(dead_code, reason = "the seam a mode's decisions ask by; none does yet")]
    fn map(&self) -> ObjectiveMap {
        self.map
    }

    /// The team's own bodies doing the scoring act: its own are known.
    #[cfg(test)]
    fn own_actors(&self) -> impl Iterator<Item = &PlaceView> {
        self.map.own_actors(self.view, Scope::whole(self.side))
    }

    /// The enemy actors the team knows of: haulers a bot saw carrying, and
    /// thieves the HUD told. They last as long as the knowledge does
    /// (`TeamKnowledge::forget_old`); a hauler never seen nor told is not
    /// here, whatever the server's truth.
    #[cfg(test)]
    fn enemy_actors(&self) -> impl Iterator<Item = Known<Actor>> + '_ {
        let homes = self.map.has_items();
        let seen = self.know.carriers.carriers_seen.iter().map(|s| Known::Seen {
            what: Actor::Hauler { place: s.who, battery: s.battery },
            at: s.time,
        });
        let told = self.know.stolen.thefts.iter().filter_map(|t| {
            Some(Known::Told { what: Actor::Hauler { place: t.thief?, battery: t.battery }, at: t.time })
        });
        seen.chain(told).filter(move |_| homes)
    }
}

/// What waits or lies in wait keeps this far from a base of Artifact Hunt, metres across: a bot's post from the enemies'
/// ([`ObjectiveMap::may_wait_at`]), a trap from either. The base's room and the way out of it (GUESS).
pub(super) const BASE_KEEP_M: f32 = 20.0;

/// Whether a side may strike at men now ([`ObjectiveMap::strike_now`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum StrikeNow {
    /// It may not, and one under way ends.
    No,
    /// One under way goes on, and none begins.
    GoesOn,
    /// One may begin.
    MayBegin,
}

/// What keeps a body busy with the objective ([`ObjectiveMap::busy_with_objective`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ObjectiveBusy {
    /// It carries the mode's item.
    Carrying,
    /// Its running play holds it at the objective (a Research capturer on its unit's stand).
    Holding,
}

/// A running play's answer to the objective's question: whether it holds its body at the objective
/// ([`ObjectiveMap::busy_with_objective`]; `plays::Running`'s, so the question names no play).
pub(super) trait AtObjective {
    fn at_objective(&self) -> bool;
}

#[cfg(test)]
mod tests;
