//! What a match is won by, asked as questions (`MODES-READY.md` rules 1-8).
//!
//! Cross-cutting bot code (the commander, the reflexes, the plays that are
//! not a mode's own) asks what the objective is, never which mode it is nor
//! whether a body `carrying` something:
//!
//! - **What** it is: [`ObjectiveMap::has_items`] (items carried home), [`ObjectiveMap::score`] (items, tickets or points),
//!   [`ObjectiveMap::may_respawn`]. Each asks one thing: a mode added later answers each apart.
//! - **Where** it is: [`ObjectiveMap::home_spots`].
//! - **Who** does the scoring act now, as the question each caller asks of a body of ours: [`ObjectiveMap::carries`],
//!   [`ObjectiveMap::keeps_way`], [`ObjectiveMap::shaky_slot`], [`ObjectiveMap::busy_with_objective`],
//!   [`ObjectiveMap::escorted`]
//!   (each the battery carrier today; its hands are its own business and stay `carrying`),
//!   [`TeamObjectiveView::enemy_actors`] (an enemy: only what the team's
//!   knowledge holds, seen or told, never the tracker's truth).
//! - **When** and how hard: [`ObjectiveMap::clock`], [`ObjectiveMap::score_gap`],
//!   [`ObjectiveMap::tickets`], [`ObjectiveMap::enemy_spent`].
//! - A **number per mode** ([`ObjectiveMap::by_mode`]): a [`ByMode`] holds one for each, so a mode added later breaks
//!   every such number at compile time instead of falling to a default.
//!
//! The mode comes from the match's map by [`ModeRules::of`], once, at the
//! boundary: a mode the bots do not play (the free-for-alls, Freeze Tag, Artifact Hunt) is an error there, not
//! batteries. What a mode has (its [`Shape`]) is fixed per mode; its numbers are the map's (`MapMode`), never a literal
//! here. Which modes the server's bots are offered in is another thing: `session::v026g::pvb::bots_play` and the maps
//! `pvb::MAPS` (`bots::tests::pvb_modes` checks that every mode offered there is played here).

use std::fmt;

use mapdata::{MapData, Vec3};
use survarium::v026g::maps::{GameMode, MapMode, RuleMode, Sides};

#[cfg(test)]
use super::know::TeamKnowledge;
#[cfg(test)]
use super::view::Place;
use super::side::Side;
use super::view::{MatchView, PlaceView};

/// The modes the bots play, by the match's shape.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    /// Two teams.
    Teams(TeamMode),
}

/// The inner mode's name alone: the notes that print a mode are hashed into the decision digest.
impl fmt::Debug for Mode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Teams(mode) => fmt::Debug::fmt(mode, f),
        }
    }
}

/// The modes of two teams the bots play.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TeamMode {
    Batteries,
    TimedBatteries,
    TeamDeathmatch,
    /// Three units to capture; a side's points come from the units it owns (`docs/notes/research_mode.md`).
    Research,
}

/// A mode id the bots do not play (the free-for-alls, Freeze Tag, Artifact Hunt, or none known).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Unsupported(u8);

impl fmt::Display for Unsupported {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the bots do not play mode {}", self.0)
    }
}

impl std::error::Error for Unsupported {}

impl Mode {
    /// Every mode the bots play, for the loops of tests and tallies.
    #[cfg(test)]
    pub(super) const ALL: [Mode; 4] = [Mode::Teams(TeamMode::Batteries), Mode::Teams(TeamMode::TimedBatteries), Mode::Teams(TeamMode::TeamDeathmatch), Mode::Teams(TeamMode::Research)];

    /// The mode of a map's `mode.mode` id.
    #[cfg(test)]
    fn parse(id: u8) -> Result<Self, Unsupported> {
        RuleMode::of_config(id).ok_or(Unsupported(id)).and_then(Self::of_rules)
    }

    /// The mode of a match's typed rules (`RuleMode`): Free for All (every place its own side; the bots know two teams
    /// only), Freeze Tag and Artifact Hunt are none the bots play.
    pub(super) fn of_rules(rules: RuleMode) -> Result<Self, Unsupported> {
        match rules {
            RuleMode::Batteries => Ok(Self::Teams(TeamMode::Batteries)),
            RuleMode::TimedBatteries => Ok(Self::Teams(TeamMode::TimedBatteries)),
            RuleMode::TeamDeathmatch => Ok(Self::Teams(TeamMode::TeamDeathmatch)),
            RuleMode::Research => Ok(Self::Teams(TeamMode::Research)),
            RuleMode::FreeForAll
            | RuleMode::FreezeTag
            | RuleMode::ArtefactHunt
            | RuleMode::CatchTheBattery
            | RuleMode::ArmsRace => {
                Err(Unsupported(rules.number()))
            }
        }
    }

    /// Both Blackout and Faction Wars use the Batteries objective.
    fn of_game(game: GameMode) -> Result<Self, ModeError> {
        Self::of_rules(game.rules()).map_err(|_| ModeError::NotPlayed(game))
    }

    /// The match rules of the mode.
    pub(super) fn rules(self) -> RuleMode {
        match self {
            Self::Teams(TeamMode::Batteries) => RuleMode::Batteries,
            Self::Teams(TeamMode::TimedBatteries) => RuleMode::TimedBatteries,
            Self::Teams(TeamMode::TeamDeathmatch) => RuleMode::TeamDeathmatch,
            Self::Teams(TeamMode::Research) => RuleMode::Research,
        }
    }

    /// The id of the map's `mode.mode` (the routes table's key).
    #[cfg(any(test, feature = "client-test"))]
    pub(super) fn id(self) -> u8 {
        self.rules().number()
    }

    /// This mode's own of `each`.
    fn by_mode<T>(self, each: ByMode<T>) -> T {
        match self {
            Self::Teams(TeamMode::TeamDeathmatch) => each.tdm,
            Self::Teams(TeamMode::Batteries) => each.batteries,
            Self::Teams(TeamMode::TimedBatteries) => each.timed,
            Self::Teams(TeamMode::Research) => each.research,
        }
    }

    /// The questions about this mode's objective.
    pub(super) fn objective(self) -> ObjectiveMap {
        ObjectiveMap { mode: self, shape: Shape::of(self) }
    }

    /// Whether its places play in two teams or each alone: what the score display shows (`view::Standing::start`).
    pub(super) fn sides(self) -> Sides {
        Shape::of(self).sides
    }
}

/// One of each mode: a play's weight (Cut, HoldExit, Crossfire, Flank), its hold's times at its spot (Cut, HoldExit,
/// Crossfire).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ByMode<T> {
    pub(super) tdm: T,
    pub(super) batteries: T,
    pub(super) timed: T,
    pub(super) research: T,
}

/// How a side scores.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ScoreKind {
    /// Items brought home (the battery modes).
    Items,
    /// Tickets, one spent a death (Team Deathmatch).
    Tickets,
    /// Points a second by the units a side owns, first to the goal (Research).
    Points,
}

/// When a dead body comes back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RespawnKind {
    /// Always, after the respawn time.
    Always,
    /// While its side has tickets (Team Deathmatch); then the match is the bodies still standing.
    WhileTickets,
}

/// When the mode's items come into the world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SpawnKind {
    /// All at the start (batteries).
    AtStart,
    /// One at a time on a clock (timed batteries).
    Clock,
}

/// What a mode has, whatever its map: the static part of [`ModeRules`], one per [`Mode`]. The [`ObjectiveMap`]
/// questions are reads of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shape {
    sides: Sides,
    score: ScoreKind,
    respawn: RespawnKind,
    /// The items carried home, and when they spawn; `None`: the mode has none (Team Deathmatch).
    items: Option<SpawnKind>,
}

impl Shape {
    const fn of(mode: Mode) -> Self {
        match mode {
            Mode::Teams(TeamMode::Batteries) => Self {
                sides: Sides::Teams,
                score: ScoreKind::Items,
                respawn: RespawnKind::Always,
                items: Some(SpawnKind::AtStart),
            },
            Mode::Teams(TeamMode::TimedBatteries) => Self {
                sides: Sides::Teams,
                score: ScoreKind::Items,
                respawn: RespawnKind::Always,
                items: Some(SpawnKind::Clock),
            },
            Mode::Teams(TeamMode::TeamDeathmatch) => Self {
                sides: Sides::Teams,
                score: ScoreKind::Tickets,
                respawn: RespawnKind::WhileTickets,
                items: None,
            },
            Mode::Teams(TeamMode::Research) => Self { sides: Sides::Teams, score: ScoreKind::Points, respawn: RespawnKind::Always, items: None },
        }
    }
}

/// How a side scores, with the map's numbers ([`ScoreKind`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Score {
    /// `victory_items_count` items home win.
    Items { to_win: u32 },
    /// Each side starts with `tickets_count` tickets.
    Tickets { full: u32 },
    /// The rule's goal and rates (`MapMode::research`, as `research_rule::Params::parse` reads the config): `goal` in
    /// millionths of a point; `rates[n - 1]` the millionths of a point a side earns each `research_rule::RATE_MS` ms
    /// while it owns `n` units.
    Points { goal: u32, rates: [u32; research_rule::MAX_OWNED] },
}

/// When a dead body comes back, with the map's numbers ([`RespawnKind`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Respawn {
    /// `respawn_time` after the death.
    Always { ms: u32 },
    /// `respawn_time` after the death, while the side has tickets.
    WhileTickets { ms: u32 },
}

impl Respawn {
    /// The time from a death to the respawn, ms (`mode.parameters.respawn_time`).
    pub(crate) fn ms(self) -> u32 {
        match self {
            Self::Always { ms } | Self::WhileTickets { ms } => ms,
        }
    }
}

/// When the mode's items come into the world, with the map's numbers ([`SpawnKind`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Spawns {
    /// All at the start.
    AtStart,
    /// One every `every_ms`, give or take `give_ms` (`vi_spawn_time`, `vi_spawn_variation`), at `stations` charging
    /// stations in play (`spawn_points_count`).
    Clock { every_ms: u32, give_ms: u32, stations: u32 },
}

/// One HUD element whose inputs the bots read (one section each in `bots/HUD-LEDGER.md`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(test), expect(dead_code, reason = "only the tests and the bench make it"))]
enum HudLine {
    ScoreBar,
    Clock,
    NextBattery,
    KillFeed,
    TeammateMarkers,
    Minimap,
    BatteryMarks,
    TheftNotice,
    HitMarkers,
    TabScreen,
    ResearchUnits,
}

impl HudLine {
    #[cfg(test)]
    const ALL: [Self; 11] = [
        Self::ScoreBar,
        Self::Clock,
        Self::NextBattery,
        Self::KillFeed,
        Self::TeammateMarkers,
        Self::Minimap,
        Self::BatteryMarks,
        Self::TheftNotice,
        Self::HitMarkers,
        Self::TabScreen,
        Self::ResearchUnits,
    ];
}

/// HUD inputs available to bots. Both variants keep full Batteries awareness
/// even where the player's HUD hides an element.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Hud {
    hidden: &'static [HudLine],
}

impl Hud {
    /// Every line shown.
    const FULL: Self = Self { hidden: &[] };

    /// Whether the HUD shows `line`.
    #[cfg(test)]
    fn shows(self, line: HudLine) -> bool {
        !self.hidden.contains(&line)
    }
}

/// A match's mode as the bots read it: its [`Shape`] with the numbers of the match's map, read once at match start by
/// [`ModeRules::of`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ModeRules {
    pub(crate) mode: Mode,
    /// The original game mode, including variants mapped to Batteries.
    game: GameMode,
    sides: Sides,
    score: Score,
    pub(crate) respawn: Respawn,
    /// The items carried home; `None` without.
    pub(crate) items: Option<Spawns>,
    /// What its HUD shows ([`Hud`]).
    hud: Hud,
}

/// Why a match's map gives the bots no rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ModeError {
    /// The bots do not play the mode (the free-for-alls, Freeze Tag, Artifact Hunt).
    NotPlayed(GameMode),
    /// The mode's rule takes its numbers from the map's config, and the map has none (`MapMode::research` none: only a
    /// map made by hand, as the game data's are read with them).
    NoRule(GameMode),
}

impl fmt::Display for ModeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotPlayed(mode) => write!(f, "the bots do not play {mode:?}"),
            Self::NoRule(mode) => write!(f, "the map gives no rule numbers for {mode:?}"),
        }
    }
}

impl std::error::Error for ModeError {}

impl ModeRules {
    /// The rules of a match on `map`, of every mode the bots play. Which maps the server's bots are put on is
    /// `session::v026g::pvb::MAPS` (`registry.rs` refuses them on any other map, and on a map this refuses).
    pub(crate) fn of(map: &MapMode) -> Result<Self, ModeError> {
        let game = map.mode;
        let mode = Mode::of_game(game)?;
        let shape = Shape::of(mode);
        let score = match shape.score {
            ScoreKind::Items => Score::Items { to_win: map.victory_items_count },
            ScoreKind::Tickets => Score::Tickets { full: map.tickets_count },
            ScoreKind::Points => match map.research {
                Some(rule) => Score::Points { goal: rule.target, rates: rule.points_rate },
                None => return Err(ModeError::NoRule(game)),
            },
        };
        let ms = map.respawn_time.saturating_mul(1000);
        let respawn = match shape.respawn {
            RespawnKind::Always => Respawn::Always { ms },
            RespawnKind::WhileTickets => Respawn::WhileTickets { ms },
        };
        let items = match shape.items {
            None => None,
            Some(SpawnKind::AtStart) => Some(Spawns::AtStart),
            Some(SpawnKind::Clock) => Some(Spawns::Clock {
                every_ms: map.vi_spawn_time.saturating_mul(1000),
                give_ms: map.vi_spawn_variation.saturating_mul(1000),
                stations: map.spawn_points_count,
            }),
        };
        Ok(Self { mode, game, sides: shape.sides, score, respawn, items, hud: Hud::FULL })
    }

    /// Its static part.
    #[cfg(test)]
    fn shape(&self) -> Shape {
        Shape {
            sides: self.sides,
            score: match self.score {
                Score::Items { .. } => ScoreKind::Items,
                Score::Tickets { .. } => ScoreKind::Tickets,
                Score::Points { .. } => ScoreKind::Points,
            },
            respawn: match self.respawn {
                Respawn::Always { .. } => RespawnKind::Always,
                Respawn::WhileTickets { .. } => RespawnKind::WhileTickets,
            },
            items: self.items.map(|spawns| match spawns {
                Spawns::AtStart => SpawnKind::AtStart,
                Spawns::Clock { .. } => SpawnKind::Clock,
            }),
        }
    }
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
    shape: Shape,
}

impl ObjectiveMap {
    /// This mode's own of `each` ([`Mode::by_mode`]).
    pub(super) fn by_mode<T>(self, each: ByMode<T>) -> T {
        self.mode.by_mode(each)
    }

    /// Whether the mode has items the bodies carry to a home (a team's container): the battery modes. Not whether
    /// it scores by tickets ([`Self::score`]) nor whether the dead come back ([`Self::may_respawn`]).
    pub(super) fn has_items(self) -> bool {
        self.shape.items.is_some()
    }

    /// How a side scores: items home, tickets, or points from the units it owns.
    pub(super) fn score(self) -> ScoreKind {
        self.shape.score
    }

    /// Whether `side`'s dead come back now: always, or while its side has tickets.
    pub(super) fn may_respawn(self, view: &MatchView, side: Side) -> bool {
        match self.shape.respawn {
            RespawnKind::Always => true,
            RespawnKind::WhileTickets => view.standing.may_respawn(side),
        }
    }

    /// Where the objective lies on the map: the battery spawners and the
    /// home containers; none where there is no home. (Research's capture
    /// zones go here with that update.)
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

    /// Whether a body of ours does the mode's scoring act with its body now (rule 2): the carrier in the battery modes,
    /// nobody in Team Deathmatch. Private: the callers ask what it means for them, each its own question below, so a mode
    /// whose scoring act is another answers each apart (a capture is the play's state, not the body's place: a bot
    /// crossing a unit is no carrier, and none of these is true for it; a mode whose act is a play's answers
    /// `busy_with_objective` from that play too). What its hands cannot do (fire, sprint, use an item) is `carrying` on
    /// the body.
    fn carrier(self, body: &PlaceView) -> bool {
        self.has_items() && body.carrying.is_some()
    }

    /// Whether the body holds the mode's item: no play that fetches, waits for, guards or takes one is offered to it
    /// (Ambush, Escort, GuardLead, Intercept, LateDenial, Raid, Collect's takes), and it keeps no enemy busy for a mate's
    /// take (a take's coverers: its hands cannot shoot).
    pub(super) fn carries(self, body: &PlaceView) -> bool {
        self.carrier(body)
    }

    /// Whether the body keeps its way whatever happens to it: hit from a known bearing it seeks no cover and reloads where
    /// it stands, it does not rush or push, does not break sight of a weapon that outranges it, and is never calm to stop
    /// for a trap.
    pub(super) fn keeps_way(self, body: &PlaceView) -> bool {
        self.carrier(body)
    }

    /// Whether the body's slot is shaky: the slot rule gives it no hold against a teammate's claim (`team.rs`).
    pub(super) fn shaky_slot(self, body: &PlaceView) -> bool {
        self.carrier(body)
    }

    /// What keeps the body busy with the objective, if anything: busy for the threat jobs, and not pre-empted by a push or a
    /// strike. Its item (the battery carrier), or its running play holding it at the objective (`play`, the play's own
    /// answer: a Research capturer on its unit's stand). The one question the jobs and both pre-emptions ask.
    pub(super) fn busy_with_objective(self, body: &PlaceView, play: Option<&impl AtObjective>) -> Option<ObjectiveBusy> {
        if self.carrier(body) {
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

    /// The living players of `side` that carry the mode's item now.
    #[cfg(test)]
    fn own_actors(self, view: &MatchView, side: Side) -> impl Iterator<Item = &PlaceView> {
        view.team(side).filter(move |body| self.carries(body))
    }

    /// Whether the objective's refills come on a clock, so a spot seen
    /// empty is worth another look after a time (timed batteries).
    pub(super) fn refills_on_a_clock(self) -> bool {
        self.shape.items == Some(SpawnKind::Clock)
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
        view.standing.points(side).filter(|_| self.shape.score == ScoreKind::Tickets).map(|points| points.ours)
    }

    /// Our points minus theirs, for `side` (tickets and Research's points count a tenth); none for a lone side, which has no
    /// one enemy to be behind.
    #[cfg(test)]
    pub(super) fn score_gap(self, view: &MatchView, side: Side) -> Option<f32> {
        self.score_gap_full_at(view, side, None)
    }

    /// [`Self::score_gap`] with Team Deathmatch's tickets read so that `full_tickets` of them are
    /// [`super::signals::BEHIND_FULL`] points (fix-team 4 `tdm.gap_full_tickets`); `None`: a tenth each, so "fully behind"
    /// took 30 tickets, which a Team Deathmatch match seldom reaches (the 16 local matches at 9694ea576 ended 3, 4, 3 and 13
    /// tickets apart, the loser's gap read 0.4-1.8 of the 3). Research's whole points count a tenth: 30 behind, of a
    /// 100-point race, is fully behind.
    pub(super) fn score_gap_full_at(self, view: &MatchView, side: Side, full_tickets: Option<f32>) -> Option<f32> {
        let gap = view.standing.points(side)?.gap();
        Some(match (self.shape.score, full_tickets) {
            (ScoreKind::Tickets, Some(full)) => gap * super::signals::BEHIND_FULL / full,
            (ScoreKind::Tickets, None) => gap / 10.0,
            (ScoreKind::Items, _) => gap,
            (ScoreKind::Points, _) => gap / 10.0,
        })
    }

    /// Whether the enemies of `side` cannot take part any more: no tickets
    /// to respawn by, so the match is the bodies still standing.
    pub(super) fn enemy_spent(self, view: &MatchView, side: Side) -> bool {
        match side {
            Side::Team(team) => {
                self.shape.respawn == RespawnKind::WhileTickets && !view.standing.may_respawn(Side::Team(team.other()))
            }
            // Its enemies are many, and each respawns by the lone rule.
            Side::Lone(_) => false,
        }
    }

    /// One team's view of the objective ([`TeamObjectiveView`]).
    #[cfg(test)]
    fn for_team<'a>(self, view: &'a MatchView, know: &'a TeamKnowledge, side: Side) -> TeamObjectiveView<'a> {
        TeamObjectiveView { map: self, view, know, side }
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
/// team's knowledge (rule 6): nothing here reads an enemy's `carrying` off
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
        self.map.own_actors(self.view, self.side)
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
mod tests {
    use super::*;
    use crate::v026g::bots::know::Theft;
    use crate::v026g::bots::plays::tests::Scenario;

    #[test]
    fn the_modes_the_bots_play_parse() {
        for rules in [RuleMode::Batteries, RuleMode::TimedBatteries, RuleMode::TeamDeathmatch, RuleMode::Research] {
            assert_eq!(Mode::parse(rules.number()).map(Mode::id), Ok(rules.number()));
            assert_eq!(Mode::of_rules(rules).map(Mode::rules), Ok(rules));
        }
        assert_eq!(Mode::parse(0), Err(Unsupported(0)));
        assert_eq!(Mode::parse(6), Err(Unsupported(6)));
        // `ALL` is every mode the parse gives.
        let parsed: Vec<Mode> = (0..=u8::MAX).filter_map(|id| Mode::parse(id).ok()).collect();
        assert_eq!(parsed, Mode::ALL);
    }

    /// The bot mode of a match of every mode a map can be (`game/driven.rs`, and the registry's refusal of the
    /// server's bots in a mode without one). Blackout and Faction Wars play as batteries.
    #[test]
    fn every_mode_gets_its_bot_mode_or_none() {
        use GameMode as G;
        let table = [
            (G::Batteries, Some(Mode::Teams(TeamMode::Batteries))),
            (G::TimedBatteries, Some(Mode::Teams(TeamMode::TimedBatteries))),
            (G::TeamDeathmatch, Some(Mode::Teams(TeamMode::TeamDeathmatch))),
            (G::Research, Some(Mode::Teams(TeamMode::Research))),
            (G::FreeForAll, None),
            (G::FreezeTag, None),
            (G::Blackout, Some(Mode::Teams(TeamMode::Batteries))),
            (G::FactionWars, Some(Mode::Teams(TeamMode::Batteries))),
            (G::ArtefactHunt, None),
            (G::CatchTheBattery, None),
            (G::ArmsRace, None),
        ];
        assert_eq!(table.map(|(game, _)| game), GameMode::ALL);
        for (game, mode) in table {
            assert_eq!(Mode::of_rules(game.rules()).ok(), mode, "{game:?}");
            assert_eq!(Mode::of_game(game).ok(), mode, "{game:?}");
        }
    }

    /// Every playable map of a mode the bots play gives its rules with its own numbers; every other mode is refused
    /// by name. Every offered Player vs Bots map gives its rules, in the three modes the test data has them of (it has no
    /// Research pack, so it offers no Research map: a Research map's rules:
    /// [`a_research_map_gives_its_rules_numbers`]; every offered map on a release's data: the lobby's
    /// `every_offered_map_is_on_the_game_data`).
    #[test]
    fn every_playable_map_gives_its_rules_or_a_named_refusal() {
        use survarium::v026g::maps;
        let (mut seen, mut blackout, mut wars) = (std::collections::BTreeSet::new(), 0, 0);
        for map in maps::playable() {
            let id = map.id;
            match ModeRules::of(map) {
                Ok(rules) => {
                    assert_eq!(rules.game, map.mode, "{id:?}");
                    assert_eq!(rules.mode.rules(), map.mode.rules(), "{id:?}");
                    assert_eq!(rules.shape(), Shape::of(rules.mode), "{id:?}");
                    assert_eq!(rules.respawn.ms(), map.respawn_time * 1000, "{id:?}");
                    match rules.score {
                        Score::Items { to_win } => assert_eq!(to_win, map.victory_items_count, "{id:?}"),
                        Score::Tickets { full } => assert_eq!(full, map.tickets_count, "{id:?}"),
                        Score::Points { goal, rates } => {
                            let rule = map.research.expect("a Research map has its rule's numbers");
                            assert_eq!((goal, rates), (rule.target, rule.points_rate), "{id:?}");
                        }
                    }
                    if let Some(Spawns::Clock { every_ms, stations, .. }) = rules.items {
                        assert_eq!((every_ms, stations), (map.vi_spawn_time * 1000, map.spawn_points_count), "{id:?}");
                    }
                    if map.mode == GameMode::Blackout {
                        blackout += 1;
                    }
                    if map.mode == GameMode::FactionWars {
                        assert_eq!(rules.mode, Mode::Teams(TeamMode::Batteries));
                        wars += 1;
                    }
                    seen.insert(rules.mode.id());
                }
                Err(ModeError::NotPlayed(mode)) => {
                    assert_eq!(mode, map.mode, "{id:?}");
                    assert!(Mode::of_rules(mode.rules()).is_err(), "{id:?}");
                }
                Err(error @ ModeError::NoRule(_)) => panic!("{id:?}: {error}"),
            }
        }
        // The data has maps of the three offered modes, and Blackout maps (as batteries).
        assert_eq!(seen.into_iter().collect::<Vec<_>>(), [2, 3, 4]);
        assert!(blackout > 0);
        assert_eq!(wars, blackout);
        let mut offered = std::collections::BTreeSet::new();
        for &id in session::v026g::pvb::MAPS.iter() {
            let map = maps::map_mode(id).expect("an offered map is in the data");
            let rules = ModeRules::of(map).unwrap_or_else(|error| panic!("{id:?}: {error}"));
            offered.insert(rules.mode.id());
        }
        assert_eq!(offered.into_iter().collect::<Vec<_>>(), [2, 3, 4]);
    }

    /// The `has_homes` split changes no answer: at every one of its 24 old sites, for every mode the bots played then
    /// and both respawn states, the new question gives what the old expression gave (`has_homes` was "not Team
    /// Deathmatch"). Research's answers: [`research_scores_by_points_with_no_items`].
    #[test]
    fn each_split_question_answers_what_has_homes_did() {
        for mode in [Mode::Teams(TeamMode::Batteries), Mode::Teams(TeamMode::TimedBatteries), Mode::Teams(TeamMode::TeamDeathmatch)] {
            let objective = mode.objective();
            let has_homes = mode != Mode::Teams(TeamMode::TeamDeathmatch);
            let mut s = Scenario::field(mode);
            for team in [0u8, 1] {
                for can in [[true, true], [true, false], [false, true], [false, false]] {
                    s.view.standing.set_can_respawn(can);
                    let can_respawn = can[usize::from(team & 1)];
                    let case = format!("{mode:?} team {team} can_respawn {can:?}");
                    // The plays' and the think's battery gates, home_spots, is_actor, enemy_actors and the push
                    // opening (commander 1291): `has_homes()`.
                    assert_eq!(objective.has_items(), has_homes, "{case}");
                    // The breach's points (commander 64): `has_homes()`.
                    assert_eq!(objective.score() == ScoreKind::Items, has_homes, "{case}");
                    // The Team Deathmatch holds (plays/mod.rs 1352, 1943) and the stale strike point (trade.rs):
                    // `!has_homes()`.
                    assert_eq!(objective.score() == ScoreKind::Tickets, !has_homes, "{case}");
                    // The retreat's and the reflex's `has_homes() || can_respawn[team]`.
                    assert_eq!(objective.may_respawn(&s.view, Side::of_byte(team)), has_homes || can_respawn, "{case}");
                    // The strike's `!has_homes() && can_respawn[team]` (commander 1331).
                    assert_eq!(
                        objective.score() == ScoreKind::Tickets && objective.may_respawn(&s.view, Side::of_byte(team)),
                        !has_homes && can_respawn,
                        "{case}"
                    );
                }
            }
        }
    }

    /// [F1] The questions `is_actor` was split into each answer what it did, for every mode and body: the battery modes'
    /// carrier, nobody in Team Deathmatch. `is_actor` was `has_items() && carrying.is_some()`; the call sites, by question:
    /// `carries` (Ambush, Escort's own, GuardLead, Intercept, LateDenial, Raid, Collect's takes, a take's coverers),
    /// `keeps_way` (the reflex's cover, legs and match-up, the trap reaction's calm), `shaky_slot` (the commander's
    /// slots), `busy_with_objective` (the threat jobs, the push's and the strike's pre-emption), `escorted` (whom Escort
    /// covers).
    #[test]
    fn each_body_question_answers_what_is_actor_did() {
        for mode in Mode::ALL {
            let objective = mode.objective();
            let has_items = objective.has_items();
            for carrying in [None, Some(0), Some(3)] {
                let mut s = Scenario::field(mode);
                s.bot(0, 0, Vec3::new(20.0, 0.0, 30.0)).carrying = carrying;
                let body = &s.view.places[0];
                let was_actor = has_items && carrying.is_some();
                let case = format!("{mode:?} carrying {carrying:?}");
                assert_eq!(objective.carries(body), was_actor, "{case}");
                assert_eq!(objective.keeps_way(body), was_actor, "{case}");
                assert_eq!(objective.shaky_slot(body), was_actor, "{case}");
                assert_eq!(objective.busy_with_objective(body, None::<&crate::v026g::bots::plays::Running>).is_some(), was_actor, "{case}");
                assert_eq!(objective.escorted(body), was_actor, "{case}");
            }
        }
    }

    /// `bots/HUD-LEDGER.md` has one section per [`HudLine`], in its order, and no other; no mode hides a line yet.
    #[test]
    fn the_hud_ledger_names_every_line() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/v026g/bots");
        let doc = std::fs::read_to_string(root.join("HUD-LEDGER.md")).unwrap();
        let sections: Vec<&str> = doc
            .lines()
            .filter_map(|line| line.strip_prefix("## `")?.strip_suffix('`'))
            .collect();
        let lines: Vec<String> = HudLine::ALL.iter().map(|line| format!("{line:?}")).collect();
        assert_eq!(sections, lines);
        for map in survarium::v026g::maps::playable() {
            if let Ok(rules) = ModeRules::of(map) {
                assert!(HudLine::ALL.into_iter().all(|line| rules.hud.shows(line)), "{:?}", map.id);
            }
        }
    }

    /// Every play that has numbers by mode reads each mode's own: the weights apart, the hold times Team Deathmatch's own
    /// (and Research's), the batteries' in both battery modes.
    #[test]
    fn every_play_table_has_every_modes_keys() {
        use crate::v026g::bots::plays::{PlayKind, crossfire, cut, flank, hold_exit, numbers};
        let having = |start: &str| -> Vec<PlayKind> {
            PlayKind::ALL.into_iter().filter(|&kind| numbers(kind).iter().any(|number| number.name().starts_with(start))).collect()
        };
        let weights = [flank::WEIGHT, crossfire::WEIGHT, hold_exit::WEIGHT, cut::WEIGHT];
        let holds = [crossfire::HOLD_S, hold_exit::HOLD_S, cut::HOLD_S];
        assert_eq!(having("weight_"), weights.map(|weight| weight.tdm.kind()));
        assert_eq!(having("hold_tdm_"), holds.map(|hold| hold.tdm.0.kind()));
        assert_eq!(having("hold_batteries_"), having("hold_tdm_"));
        for mode in Mode::ALL {
            let (weight, hold) = match mode {
                Mode::Teams(TeamMode::TeamDeathmatch) => ("weight_tdm", ("hold_tdm_min_s", "hold_tdm_max_s")),
                Mode::Teams(TeamMode::Batteries) => ("weight_batteries", ("hold_batteries_min_s", "hold_batteries_max_s")),
                Mode::Teams(TeamMode::TimedBatteries) => ("weight_timed", ("hold_batteries_min_s", "hold_batteries_max_s")),
                Mode::Teams(TeamMode::Research) => ("weight_research", ("hold_tdm_min_s", "hold_tdm_max_s")),
            };
            for each in weights {
                assert_eq!((mode.by_mode(each).name(), mode.by_mode(each).kind()), (weight, each.tdm.kind()));
            }
            for each in holds {
                let (min, max) = mode.by_mode(each);
                assert_eq!(((min.name(), max.name()), min.kind(), max.kind()), (hold, each.tdm.0.kind(), each.tdm.0.kind()));
            }
        }
    }

    /// The objective's questions read the mode's [`Shape`]; their answers are what the old match on the modes gave,
    /// for every mode it had and every question.
    #[test]
    fn the_shape_answers_as_the_match_on_the_modes_did() {
        let full = crate::v026g::bots::signals::BEHIND_FULL;
        for mode in [Mode::Teams(TeamMode::Batteries), Mode::Teams(TeamMode::TimedBatteries), Mode::Teams(TeamMode::TeamDeathmatch)] {
            let (tdm, timed) = (mode == Mode::Teams(TeamMode::TeamDeathmatch), mode == Mode::Teams(TeamMode::TimedBatteries));
            let objective = mode.objective();
            assert_eq!(objective.has_items(), !tdm, "{mode:?}");
            assert_eq!(objective.score() == ScoreKind::Tickets, tdm, "{mode:?}");
            assert_eq!(objective.refills_on_a_clock(), timed, "{mode:?}");
            let mut s = Scenario::field(mode);
            s.view.standing.set_points([30, 10]);
            s.view.battery_clock = Some(clock_at_12s());
            assert_eq!(objective.tickets(&s.view, Side::SECOND), tdm.then_some(10), "{mode:?}");
            assert_eq!(objective.score_gap(&s.view, Side::FIRST), Some(if tdm { 2.0 } else { 20.0 }), "{mode:?}");
            let at_five = objective.score_gap_full_at(&s.view, Side::SECOND, Some(5.0));
            assert_eq!(at_five, Some(if tdm { -20.0 * full / 5.0 } else { -20.0 }), "{mode:?}");
            let clock = if timed { ObjectiveClock::Next { at_ms: 12_000, give_ms: 1_000 } } else { ObjectiveClock::Never };
            assert_eq!(objective.clock(&s.view), clock, "{mode:?}");
            for can in [true, false] {
                s.view.standing.set_can_respawn([can, can]);
                assert_eq!(objective.enemy_spent(&s.view, Side::FIRST), tdm && !can, "{mode:?}");
                // The old `has_homes() || can_respawn[team]` of the retreat and the reflex.
                assert_eq!(objective.may_respawn(&s.view, Side::FIRST), !tdm || can, "{mode:?}");
            }
        }
    }

    /// Research by its [`Shape`]: no items (so no homes, no carrier, no clock), points from the units owned, a tenth of
    /// the gap each, and the dead always come back.
    #[test]
    fn research_scores_by_points_with_no_items() {
        let objective = Mode::Teams(TeamMode::Research).objective();
        assert!(!objective.has_items());
        assert_eq!(objective.score(), ScoreKind::Points);
        assert!(!objective.refills_on_a_clock());
        let mut s = Scenario::field(Mode::Teams(TeamMode::Research));
        assert!(objective.home_spots(&s.tactics.world.map).is_empty());
        s.view.standing.set_points([30, 70]);
        s.view.battery_clock = Some(clock_at_12s());
        assert_eq!(objective.tickets(&s.view, Side::FIRST), None);
        assert_eq!(objective.score_gap(&s.view, Side::FIRST), Some(-4.0));
        assert_eq!(objective.score_gap_full_at(&s.view, Side::SECOND, Some(5.0)), Some(4.0));
        assert_eq!(objective.clock(&s.view), ObjectiveClock::Never);
        for can in [[true, true], [false, false]] {
            s.view.standing.set_can_respawn(can);
            assert!(objective.may_respawn(&s.view, Side::FIRST));
            assert!(!objective.enemy_spent(&s.view, Side::FIRST));
        }
    }

    /// A Research map (as the Research pack adds one: `survarium`'s fixture) gives the rules of its config: the rule's
    /// goal and rates, the respawn time, no items. A map without the rule's numbers is refused by name.
    #[test]
    fn a_research_map_gives_its_rules_numbers() {
        use survarium::v026g::maps::fixtures;
        let added = fixtures::AddedMap::level_12_research();
        let table = fixtures::table_of(&fixtures::with_map(&added)).unwrap();
        let map = table.iter().find(|map| map.id == added.id).unwrap();
        let rules = ModeRules::of(map).unwrap();
        assert_eq!((rules.mode, rules.game), (Mode::Teams(TeamMode::Research), GameMode::Research));
        let micro = research_rule::MICRO;
        assert_eq!(rules.score, Score::Points { goal: 100 * micro, rates: [375, 750, 1750] });
        assert_eq!(rules.respawn, Respawn::Always { ms: map.respawn_time * 1000 });
        assert_eq!(rules.items, None);
        assert_eq!(rules.shape(), Shape::of(Mode::Teams(TeamMode::Research)));
        let bare = MapMode { research: None, ..*map };
        assert_eq!(ModeRules::of(&bare), Err(ModeError::NoRule(GameMode::Research)));
    }

    #[test]
    fn only_the_battery_modes_have_homes_and_actors() {
        for mode in Mode::ALL {
            let mut s = Scenario::field(mode);
            s.bot(0, 0, Vec3::new(20.0, 0.0, 30.0)).carrying = Some(0);
            s.bot(1, 0, Vec3::new(22.0, 0.0, 30.0));
            let hauls = matches!(mode, Mode::Teams(TeamMode::Batteries) | Mode::Teams(TeamMode::TimedBatteries));
            let objective = mode.objective();
            assert_eq!(objective.has_items(), hauls, "{mode:?}");
            assert_eq!(objective.carries(&s.view.places[0]), hauls, "{mode:?}");
            assert!(!objective.carries(&s.view.places[1]), "{mode:?}");
            assert_eq!(objective.own_actors(&s.view, Side::FIRST).count(), usize::from(hauls), "{mode:?}");
            assert_eq!(objective.for_team(&s.view, &s.team, Side::FIRST).own_actors().count(), usize::from(hauls), "{mode:?}");
        }
    }

    /// An enemy hauler the server carries but this team never saw nor was told of is not an actor
    /// in its view; once a bot saw it, it is (`Seen`), and it stops being one when the knowledge drops it.
    #[test]
    fn an_enemy_hauler_the_team_never_saw_is_not_an_actor() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        s.bot(0, 0, Vec3::new(20.0, 0.0, 30.0));
        s.human(1, 1, Vec3::new(60.0, 0.0, 30.0)).carrying = Some(3);
        let objective = Mode::Teams(TeamMode::Batteries).objective();
        // The enemy's `carrying` is in the view, as the tracker infers it; the team's view of the
        // objective does not read it.
        assert_eq!(s.view.places[1].carrying, Some(3));
        assert_eq!(objective.for_team(&s.view, &s.team, Side::FIRST).enemy_actors().count(), 0);
        // The other team's own hauler is its own actor, and not ours.
        assert_eq!(objective.for_team(&s.view, &s.team, Side::SECOND).own_actors().count(), 1);
        assert_eq!(objective.for_team(&s.view, &s.team, Side::FIRST).own_actors().count(), 0);

        s.team.saw_carrying(1, 3, Vec3::new(60.0, 0.0, 30.0), 290_000);
        let actors: Vec<_> = objective.for_team(&s.view, &s.team, Side::FIRST).enemy_actors().collect();
        assert_eq!(actors, [Known::Seen { what: Actor::Hauler { place: 1, battery: 3 }, at: 290_000 }]);

        // Told by the HUD's theft, a thief of ours is known too.
        s.team.stolen.thefts.push(Theft { battery: 5, at: Vec3::ZERO, time: 295_000, thief: Some(2) });
        let actors: Vec<_> = objective.for_team(&s.view, &s.team, Side::FIRST).enemy_actors().collect();
        assert_eq!(actors.len(), 2);
        assert_eq!(actors[1], Known::Told { what: Actor::Hauler { place: 2, battery: 5 }, at: 295_000 });

        // The knowledge forgets: so does the view.
        s.team.forget_old(295_000 + 61_000);
        assert_eq!(objective.for_team(&s.view, &s.team, Side::FIRST).enemy_actors().count(), 0);
    }

    #[test]
    fn team_deathmatch_has_no_enemy_actors() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.team.saw_carrying(1, 3, Vec3::ZERO, 290_000);
        assert_eq!(Mode::Teams(TeamMode::TeamDeathmatch).objective().for_team(&s.view, &s.team, Side::FIRST).enemy_actors().count(), 0);
    }

    /// A rule started at 2 s with a 10 s period, no battery come: the first is due at 12 s, give or take 1 s.
    fn clock_at_12s() -> super::super::view::BatteryClock {
        super::super::view::BatteryClock { start: 2_000, every_ms: 10_000, give_ms: 1_000, placed: 0, total: 10 }
    }

    #[test]
    fn the_clock_is_the_timed_modes_alone() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        s.view.battery_clock = Some(clock_at_12s());
        for (mode, want) in [
            (Mode::Teams(TeamMode::Batteries), ObjectiveClock::Never),
            (Mode::Teams(TeamMode::TeamDeathmatch), ObjectiveClock::Never),
            (Mode::Teams(TeamMode::TimedBatteries), ObjectiveClock::Next { at_ms: 12_000, give_ms: 1_000 }),
        ] {
            assert_eq!(mode.objective().clock(&s.view), want, "{mode:?}");
        }
        // The marks go by the batteries come, not by when the last came; none after the last.
        s.view.battery_clock = Some(super::super::view::BatteryClock { placed: 3, ..clock_at_12s() });
        assert_eq!(Mode::Teams(TeamMode::TimedBatteries).objective().clock(&s.view), ObjectiveClock::Next { at_ms: 42_000, give_ms: 1_000 });
        s.view.battery_clock = Some(super::super::view::BatteryClock { placed: 10, ..clock_at_12s() });
        assert_eq!(Mode::Teams(TeamMode::TimedBatteries).objective().clock(&s.view), ObjectiveClock::Never);
        s.view.battery_clock = None;
        assert_eq!(Mode::Teams(TeamMode::TimedBatteries).objective().clock(&s.view), ObjectiveClock::Awaited);
    }

    #[test]
    fn tickets_count_a_tenth_in_the_gap() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.view.standing.set_points([30, 10]);
        assert_eq!(Mode::Teams(TeamMode::TeamDeathmatch).objective().score_gap(&s.view, Side::FIRST), Some(2.0));
        assert_eq!(Mode::Teams(TeamMode::TeamDeathmatch).objective().score_gap(&s.view, Side::SECOND), Some(-2.0));
        assert_eq!(Mode::Teams(TeamMode::Batteries).objective().score_gap(&s.view, Side::FIRST), Some(20.0));
        assert_eq!(Mode::Teams(TeamMode::TeamDeathmatch).objective().tickets(&s.view, Side::SECOND), Some(10));
        assert_eq!(Mode::Teams(TeamMode::Batteries).objective().tickets(&s.view, Side::SECOND), None);
    }

    /// [fix-team 4] With `tdm.gap_full_tickets` the tickets read so that that many are fully behind; batteries as before.
    #[test]
    fn tickets_read_full_at_the_tdm_full_tickets() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.view.standing.set_points([30, 35]);
        let full = crate::v026g::bots::signals::BEHIND_FULL;
        assert_eq!(Mode::Teams(TeamMode::TeamDeathmatch).objective().score_gap_full_at(&s.view, Side::FIRST, Some(5.0)), Some(-full));
        assert_eq!(Mode::Teams(TeamMode::TeamDeathmatch).objective().score_gap_full_at(&s.view, Side::SECOND, Some(5.0)), Some(full));
        assert_eq!(Mode::Teams(TeamMode::TeamDeathmatch).objective().score_gap_full_at(&s.view, Side::FIRST, None), Some(-0.5));
        assert_eq!(Mode::Teams(TeamMode::Batteries).objective().score_gap_full_at(&s.view, Side::FIRST, Some(5.0)), Some(-5.0));
    }

    /// A lone side's answers, written out for every mode (no mode makes a lone match yet): no tickets and no gap (no one enemy),
    /// its dead always come back, and its enemies are never spent.
    #[test]
    fn a_lone_side_has_no_gap_and_always_respawns() {
        for mode in Mode::ALL {
            let mut s = Scenario::field(mode);
            s.view.standing = super::super::view::Standing::Lone;
            let (objective, side) = (mode.objective(), Side::Lone(3));
            assert_eq!(objective.tickets(&s.view, side), None, "{mode:?}");
            assert_eq!(objective.score_gap(&s.view, side), None, "{mode:?}");
            assert_eq!(objective.score_gap_full_at(&s.view, side, Some(5.0)), None, "{mode:?}");
            assert!(objective.may_respawn(&s.view, side), "{mode:?}");
            assert!(!objective.enemy_spent(&s.view, side), "{mode:?}");
        }
    }
}
