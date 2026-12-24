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
//!   [`ObjectiveMap::jobs`]; and whether those without a job of it may strike at men ([`ObjectiveMap::strike_now`]).
//! - A **number per team mode** ([`ObjectiveMap::by_mode`]): a [`ByMode`] holds one for each, so a mode added later breaks
//!   every such number at compile time instead of falling to a default.
//!
//! A mode says its shape: two teams ([`TeamMode`], with its [`TeamShape`]) or every player alone ([`LoneMode`], won by its
//! [`LoneGoal`]). The kit twists are no modes here: each is a free-for-all with other kits. Every question answers for a lone
//! mode in an arm of its own.
//!
//! The mode comes from the match's map by [`ModeRules::of`], once, at the
//! boundary: a mode the bots do not play (Freeze Tag) is an error there, not
//! batteries. What a mode has is fixed per mode; its numbers are the map's (`MapMode`), never a literal
//! here. Which modes the server's bots are offered in is another thing: `session::v026g::pvb::BOT_PLAYS` and the maps
//! `pvb::MAPS` (`bots::tests::pvb_modes` checks that every mode offered there is played here).

use std::fmt;

use mapdata::{MapData, Vec3};
use srp_validate::arms_race_rule;
use survarium::v026g::maps::{GameMode, MapMode, RuleMode, Sides};

use super::body::Carried;
#[cfg(test)]
use super::know::TeamKnowledge;
use super::side::Side;
use super::tuning::{Jobs, JobsTable, TdmStrikeTuning};
use super::view::{LoneShown, MatchView, Place, PlaceView, Standing};

/// The modes the bots play, by the match's shape.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    /// Two teams.
    Teams(TeamMode),
    /// Every player alone.
    Lone(LoneMode),
}

/// The inner mode's name alone: the notes that print a mode are hashed into the decision digest.
impl fmt::Debug for Mode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Teams(mode) => fmt::Debug::fmt(mode, f),
            Self::Lone(mode) => fmt::Debug::fmt(mode, f),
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
    /// Rounds, each for one artefact to bring into the own base; the dead come back in waves, and in sudden death not at all
    /// (`docs/notes/artefact_hunt.md`).
    ArtefactHunt,
}

/// The modes of every player alone the bots play.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LoneMode {
    /// The first to the map's kills wins (`docs/notes/ffa.md`); its kit twists too.
    FreeForAll,
    /// Catch the Artifact, as the players know it (the types, the crate and the maps' configs keep its first name): the first to hold
    /// the artefact so long in all wins (`docs/notes/catch-the-battery.md`).
    CatchTheBattery,
    /// Up a ladder of guns by kills, then one kill with the battery's strike (`docs/notes/arms-race.md`).
    ArmsRace,
}

#[cfg(test)]
impl LoneMode {
    /// Every mode of every player alone, for the loops of tests.
    pub(super) const ALL: [Self; 3] = [Self::FreeForAll, Self::CatchTheBattery, Self::ArmsRace];
}

/// A mode id the bots do not play (Freeze Tag, or none known).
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
    pub(super) const ALL: [Self; 8] = [
        Self::Teams(TeamMode::Batteries),
        Self::Teams(TeamMode::TimedBatteries),
        Self::Teams(TeamMode::TeamDeathmatch),
        Self::Teams(TeamMode::Research),
        Self::Teams(TeamMode::ArtefactHunt),
        Self::Lone(LoneMode::FreeForAll),
        Self::Lone(LoneMode::CatchTheBattery),
        Self::Lone(LoneMode::ArmsRace),
    ];

    /// A mode in which a player of `side`'s kind has a battery in his hands.
    #[cfg(test)]
    pub(super) fn with_batteries(side: Side) -> Self {
        match side {
            Side::Team(_) => Self::Teams(TeamMode::Batteries),
            Side::Lone(_) => Self::Lone(LoneMode::ArmsRace),
        }
    }

    /// The mode of a map's `mode.mode` id.
    #[cfg(test)]
    fn parse(id: u8) -> Result<Self, Unsupported> {
        RuleMode::of_config(id).ok_or(Unsupported(id)).and_then(Self::of_rules)
    }

    /// The mode of a match's typed rules (`RuleMode`): Freeze Tag is none the bots play.
    pub(super) fn of_rules(rules: RuleMode) -> Result<Self, Unsupported> {
        match rules {
            RuleMode::Batteries => Ok(Self::Teams(TeamMode::Batteries)),
            RuleMode::TimedBatteries => Ok(Self::Teams(TeamMode::TimedBatteries)),
            RuleMode::TeamDeathmatch => Ok(Self::Teams(TeamMode::TeamDeathmatch)),
            RuleMode::Research => Ok(Self::Teams(TeamMode::Research)),
            RuleMode::ArtefactHunt => Ok(Self::Teams(TeamMode::ArtefactHunt)),
            RuleMode::FreeForAll => Ok(Self::Lone(LoneMode::FreeForAll)),
            RuleMode::CatchTheBattery => Ok(Self::Lone(LoneMode::CatchTheBattery)),
            RuleMode::ArmsRace => Ok(Self::Lone(LoneMode::ArmsRace)),
            RuleMode::FreezeTag => Err(Unsupported(rules.number())),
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
            Self::Teams(TeamMode::ArtefactHunt) => RuleMode::ArtefactHunt,
            Self::Lone(LoneMode::FreeForAll) => RuleMode::FreeForAll,
            Self::Lone(LoneMode::CatchTheBattery) => RuleMode::CatchTheBattery,
            Self::Lone(LoneMode::ArmsRace) => RuleMode::ArmsRace,
        }
    }

    /// The mode whose human routes the bots walk (`routes.rs`): its own. Artifact Hunt has none in the table: its bots walk Team
    /// Deathmatch's of the level, whose two teams start from the same bases.
    pub(super) fn routes_of(self) -> RuleMode {
        match self {
            Self::Teams(TeamMode::ArtefactHunt) => RuleMode::TeamDeathmatch,
            Self::Teams(TeamMode::Batteries | TeamMode::TimedBatteries | TeamMode::TeamDeathmatch | TeamMode::Research)
            | Self::Lone(LoneMode::FreeForAll | LoneMode::CatchTheBattery | LoneMode::ArmsRace) => self.rules(),
        }
    }

    /// The id of the map's `mode.mode` (the routes table's key).
    #[cfg(any(test, feature = "client-test"))]
    pub(super) fn id(self) -> u8 {
        self.rules().number()
    }

    /// The questions about this mode's objective.
    pub(super) fn objective(self) -> ObjectiveMap {
        ObjectiveMap { mode: self }
    }

    /// Whether its places play in two teams or each alone.
    pub(crate) fn sides(self) -> Sides {
        match self {
            Self::Teams(_) => Sides::Teams,
            Self::Lone(_) => Sides::Own,
        }
    }
}

impl TeamMode {
    /// Every mode of two teams, for the loops of tests.
    #[cfg(test)]
    pub(super) const ALL: [Self; 5] =
        [Self::Batteries, Self::TimedBatteries, Self::TeamDeathmatch, Self::Research, Self::ArtefactHunt];

    /// This mode's own of `each`.
    pub(super) fn by_mode<T>(self, each: ByMode<T>) -> T {
        match self {
            Self::TeamDeathmatch => each.tdm,
            Self::Batteries => each.batteries,
            Self::TimedBatteries => each.timed,
            Self::Research => each.research,
            Self::ArtefactHunt => each.hunt,
        }
    }

    /// What the mode has, whatever its map.
    const fn shape(self) -> TeamShape {
        match self {
            Self::Batteries => TeamShape {
                score: ScoreKind::Items,
                respawn: RespawnKind::Always,
                items: Some(SpawnKind::AtStart),
                home: Some(Home::Container),
            },
            Self::TimedBatteries => TeamShape {
                score: ScoreKind::Items,
                respawn: RespawnKind::Always,
                items: Some(SpawnKind::Clock),
                home: Some(Home::Container),
            },
            Self::TeamDeathmatch => {
                TeamShape { score: ScoreKind::Tickets, respawn: RespawnKind::WhileTickets, items: None, home: None }
            }
            Self::Research => TeamShape { score: ScoreKind::Points, respawn: RespawnKind::Always, items: None, home: None },
            Self::ArtefactHunt => {
                TeamShape { score: ScoreKind::Rounds, respawn: RespawnKind::Waves, items: None, home: Some(Home::Base) }
            }
        }
    }
}

/// One of each team mode: a play's weight (Cut, HoldExit, Crossfire, Flank), its hold's times at its spot (Cut, HoldExit,
/// Crossfire). Those plays are a team's: no lone mode has a number here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ByMode<T> {
    pub(super) tdm: T,
    pub(super) batteries: T,
    pub(super) timed: T,
    pub(super) research: T,
    pub(super) hunt: T,
}

/// How a team scores.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ScoreKind {
    /// Items brought home (the battery modes).
    Items,
    /// Tickets, one spent a death (Team Deathmatch).
    Tickets,
    /// Points a second by the units a side owns, first to the goal (Research).
    Points,
    /// Rounds won, first to the goal (Artifact Hunt).
    Rounds,
}

/// When a dead body comes back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RespawnKind {
    /// Always, after the respawn time.
    Always,
    /// While its side has tickets (Team Deathmatch); then the match is the bodies still standing.
    WhileTickets,
    /// With every other dead body at the next wave of the clock both teams see; in sudden death and between two rounds none comes (Artifact
    /// Hunt).
    Waves,
}

/// When the mode's items come into the world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SpawnKind {
    /// All at the start (batteries).
    AtStart,
    /// One at a time on a clock (timed batteries).
    Clock,
}

/// What a team mode has, whatever its map: the static part of its [`ModeRules`]. The [`ObjectiveMap`] questions are reads of
/// it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct TeamShape {
    score: ScoreKind,
    respawn: RespawnKind,
    /// The items carried home, and when they spawn; `None`: the mode has none (Team Deathmatch). Batteries: Artifact Hunt's one artefact is
    /// none of them, as it has no number, no spawner of its own and no container.
    items: Option<SpawnKind>,
    /// What a side brings the mode's item home to; `None`: nothing is brought home.
    home: Option<Home>,
}

/// What a lone mode is won by, with the map's numbers: each player for himself, the first to it wins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LoneGoal {
    /// So many kills (`MapMode::kills_to_win`).
    Kills { to_win: u32 },
    /// The artefact held so long in all, ms (Catch the Artifact's `seconds_to_win`).
    Held { to_win_ms: u32 },
    /// `kills_a_gun` kills with each of the ladder's `guns`, then one kill with the battery's strike (Arms Race).
    Ladder { guns: u8, kills_a_gun: u8 },
}

impl LoneGoal {
    /// The goal of a match of `mode` on `map`; none where the map has no number for it.
    fn of(mode: LoneMode, map: &MapMode) -> Option<Self> {
        match mode {
            LoneMode::FreeForAll => (map.kills_to_win > 0).then_some(Self::Kills { to_win: map.kills_to_win }),
            LoneMode::CatchTheBattery => {
                map.catch_battery.map(|params| Self::Held { to_win_ms: params.limits().target().ms() })
            }
            LoneMode::ArmsRace => Some(Self::Ladder { guns: arms_race_rule::GUNS as u8, kills_a_gun: arms_race_rule::KILLS_A_GUN }),
        }
    }
}

/// How a team scores, with the map's numbers ([`ScoreKind`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Score {
    /// `victory_items_count` items home win.
    Items { to_win: u32 },
    /// Each side starts with `tickets_count` tickets.
    Tickets { full: u32 },
    /// The rule's goal and rates (`MapMode::research`, as `research_rule::Params::parse` reads the config): `goal` in
    /// millionths of a point; `rates[n - 1]` the millionths of a point a side earns each `research_rule::RATE_MS` ms
    /// while it owns `n` units.
    Points { goal: u32, rates: [u32; research_rule::MAX_OWNED] },
    /// The rounds that win (`MapMode::artefact_hunt`).
    Rounds { to_win: u8 },
}

/// When a team's dead body comes back, with the map's numbers ([`RespawnKind`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Respawn {
    /// `respawn_time` after the death.
    Always { ms: u32 },
    /// `respawn_time` after the death, while the side has tickets.
    WhileTickets { ms: u32 },
    /// At the next wave, one every `respawn_time`.
    Waves { ms: u32 },
}

impl Respawn {
    /// The time from a death to the respawn, ms (`mode.parameters.respawn_time`); in waves the most it may be.
    pub(crate) fn ms(self) -> u32 {
        match self {
            Self::Always { ms } | Self::WhileTickets { ms } | Self::Waves { ms } => ms,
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

/// A match's mode as the bots read it, by the match's shape, with the numbers of the match's map: read once at match start by
/// [`ModeRules::of`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ModeRules {
    /// Two teams.
    Teams {
        mode: TeamMode,
        score: Score,
        respawn: Respawn,
        /// The items carried home; `None` without.
        items: Option<Spawns>,
    },
    /// Every player alone, the first to the goal wins. No lone rule ends a life for good, and none has an item carried home.
    Lone {
        mode: LoneMode,
        goal: LoneGoal,
        /// The time from a death to the respawn (`mode.parameters.respawn_time`).
        respawn_ms: u32,
    },
}

/// Why a match's map gives the bots no rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ModeError {
    /// The bots do not play the mode (Freeze Tag).
    NotPlayed(GameMode),
    /// The mode's rule takes its numbers from the map's config, and the map has none (`MapMode::research`, `MapMode::artefact_hunt` or
    /// `MapMode::catch_battery` none, no `kills_to_win`: only a map made by hand, as the game data's are read with them).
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
    /// The rules of a match on `map`, of every mode the bots play. Whether they may be in a match is not said here alone:
    /// it must be one against them (`MatchKind::WithBots`), and one `session::v026g::pvb::plays` has, by what it plays
    /// and where it was made. `registry.rs` asks all three.
    pub(crate) fn of(map: &MapMode) -> Result<Self, ModeError> {
        let game = map.mode;
        let respawn_ms = map.respawn_time.saturating_mul(1000);
        match Mode::of_game(game)? {
            Mode::Teams(mode) => {
                let shape = mode.shape();
                let score = match shape.score {
                    ScoreKind::Items => Score::Items { to_win: map.victory_items_count },
                    ScoreKind::Tickets => Score::Tickets { full: map.tickets_count },
                    ScoreKind::Points => match map.research {
                        Some(rule) => Score::Points { goal: rule.target, rates: rule.points_rate },
                        None => return Err(ModeError::NoRule(game)),
                    },
                    ScoreKind::Rounds => match map.artefact_hunt {
                        Some(rule) => Score::Rounds { to_win: rule.goal() },
                        None => return Err(ModeError::NoRule(game)),
                    },
                };
                let respawn = match shape.respawn {
                    RespawnKind::Always => Respawn::Always { ms: respawn_ms },
                    RespawnKind::WhileTickets => Respawn::WhileTickets { ms: respawn_ms },
                    RespawnKind::Waves => Respawn::Waves { ms: respawn_ms },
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
                Ok(Self::Teams { mode, score, respawn, items })
            }
            Mode::Lone(mode) => {
                let goal = LoneGoal::of(mode, map).ok_or(ModeError::NoRule(game))?;
                Ok(Self::Lone { mode, goal, respawn_ms })
            }
        }
    }

    /// The mode they are the rules of.
    pub(crate) fn mode(self) -> Mode {
        match self {
            Self::Teams { mode, .. } => Mode::Teams(mode),
            Self::Lone { mode, .. } => Mode::Lone(mode),
        }
    }

    /// The items carried home; none where the mode has none.
    pub(crate) fn items(self) -> Option<Spawns> {
        match self {
            Self::Teams { items, .. } => items,
            Self::Lone { .. } => None,
        }
    }

    /// The time from a death to the respawn, ms (`mode.parameters.respawn_time`).
    pub(crate) fn respawn_ms(self) -> u32 {
        match self {
            Self::Teams { respawn, .. } => respawn.ms(),
            Self::Lone { respawn_ms, .. } => respawn_ms,
        }
    }

    /// The rounds that win the match; none where it is not scored by rounds.
    pub(super) fn rounds_to_win(self) -> Option<u8> {
        match self {
            Self::Teams { score: Score::Rounds { to_win }, .. } => Some(to_win),
            Self::Teams { score: Score::Items { .. } | Score::Tickets { .. } | Score::Points { .. }, .. } | Self::Lone { .. } => None,
        }
    }

    /// A team mode's static part.
    #[cfg(test)]
    fn shape(self) -> Option<TeamShape> {
        let Self::Teams { mode, score, respawn, items } = self else {
            return None;
        };
        Some(TeamShape {
            score: match score {
                Score::Items { .. } => ScoreKind::Items,
                Score::Tickets { .. } => ScoreKind::Tickets,
                Score::Points { .. } => ScoreKind::Points,
                Score::Rounds { .. } => ScoreKind::Rounds,
            },
            respawn: match respawn {
                Respawn::Always { .. } => RespawnKind::Always,
                Respawn::WhileTickets { .. } => RespawnKind::WhileTickets,
                Respawn::Waves { .. } => RespawnKind::Waves,
            },
            items: items.map(|spawns| match spawns {
                Spawns::AtStart => SpawnKind::AtStart,
                Spawns::Clock { .. } => SpawnKind::Clock,
            }),
            // No number of a map's: the mode's alone.
            home: mode.shape().home,
        })
    }
}

/// A test's match of a mode with no map at hand: its rules by the stock configs' numbers.
#[cfg(test)]
impl From<Mode> for ModeRules {
    fn from(mode: Mode) -> Self {
        let respawn_ms = 10_000;
        match mode {
            Mode::Teams(mode) => {
                let always = Respawn::Always { ms: respawn_ms };
                let (score, respawn, items) = match mode {
                    TeamMode::Batteries => (Score::Items { to_win: 10 }, always, Some(Spawns::AtStart)),
                    TeamMode::TimedBatteries => {
                        let spawns = Spawns::Clock { every_ms: 60_000, give_ms: 10_000, stations: 3 };
                        (Score::Items { to_win: 10 }, always, Some(spawns))
                    }
                    TeamMode::TeamDeathmatch => (Score::Tickets { full: 50 }, Respawn::WhileTickets { ms: respawn_ms }, None),
                    TeamMode::Research => {
                        (Score::Points { goal: 100 * research_rule::MICRO, rates: [375, 750, 1750] }, always, None)
                    }
                    TeamMode::ArtefactHunt => (Score::Rounds { to_win: 5 }, Respawn::Waves { ms: 20_000 }, None),
                };
                Self::Teams { mode, score, respawn, items }
            }
            Mode::Lone(mode) => {
                let goal = match mode {
                    LoneMode::FreeForAll => LoneGoal::Kills { to_win: 30 },
                    LoneMode::CatchTheBattery => LoneGoal::Held { to_win_ms: 180_000 },
                    LoneMode::ArmsRace => LoneGoal::Ladder { guns: 15, kills_a_gun: 2 },
                };
                Self::Lone { mode, goal, respawn_ms }
            }
        }
    }
}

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
    /// This team mode's own of `each`; none in a lone mode, whose bots run no play that has such a number.
    pub(super) fn by_mode<T>(self, each: ByMode<T>) -> Option<T> {
        match self.mode {
            Mode::Teams(mode) => Some(mode.by_mode(each)),
            Mode::Lone(_) => None,
        }
    }

    /// Whether the mode has items the bodies carry to a team's container: the battery modes. Not whether something is brought
    /// home at all ([`Self::home`]: Artifact Hunt's one artefact is), whether it scores by tickets ([`Self::score`]) nor whether the dead
    /// come back ([`Self::may_respawn`]). No lone mode has any: Catch the Artifact's artefact is held, never brought to a home.
    pub(super) fn has_items(self) -> bool {
        match self.mode {
            Mode::Teams(mode) => mode.shape().items.is_some(),
            Mode::Lone(_) => false,
        }
    }

    /// How a team scores: items home, tickets, points from the units it owns, or rounds. None in a lone mode: no team scores, and a
    /// player's own way to the goal is his [`Self::progress`].
    pub(super) fn score(self) -> Option<ScoreKind> {
        match self.mode {
            Mode::Teams(mode) => Some(mode.shape().score),
            Mode::Lone(_) => None,
        }
    }

    /// Whether `side`'s dead come back: always, while its side has tickets, or in waves but for sudden death, from the countdown to it on (who
    /// falls after a round is decided stands with everyone when the next begins). Every lone rule respawns always.
    pub(super) fn may_respawn(self, view: &MatchView, side: Side) -> bool {
        match self.mode {
            Mode::Teams(mode) => match mode.shape().respawn {
                RespawnKind::Always => true,
                RespawnKind::WhileTickets => view.standing.may_respawn(side),
                RespawnKind::Waves => !view.sudden_death(),
            },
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
        matches!(self.score(), Some(ScoreKind::Tickets | ScoreKind::Rounds))
    }

    /// Whether `side` may strike at men now ([`super::tdm_strike`]): only while its dead come back, and where no objective but the men is
    /// to be had. In Team Deathmatch the side that trails begins one, for it has the other's hold to break; in Artifact Hunt either side
    /// does while the artefact is awaited, and leaves it when the artefact is there.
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
            Some(ScoreKind::Rounds) if view.round_clock().is_some() && view.artefact().is_none() => StrikeNow::MayBegin,
            Some(ScoreKind::Rounds | ScoreKind::Items | ScoreKind::Points) | None => StrikeNow::No,
        }
    }

    /// What a side brings the mode's item home to: the plays that go with a carrier or against one are offered where there is a
    /// home (`plays::Ctx::home_of` finds each side's). None where nothing is brought home.
    pub(super) fn home(self) -> Option<Home> {
        match self.mode {
            Mode::Teams(mode) => mode.shape().home,
            Mode::Lone(LoneMode::FreeForAll | LoneMode::CatchTheBattery | LoneMode::ArmsRace) => None,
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
    /// wave the clock beside the match time counted to when he died.
    pub(super) fn enemy_back_at(self, view: &MatchView, enemy: Side, died: u32, plain_ms: u32) -> Option<u32> {
        let after_the_delay = || view.standing.may_respawn(enemy).then(|| died.saturating_add(plain_ms));
        match self.mode {
            Mode::Teams(mode) => match mode.shape().respawn {
                RespawnKind::Always | RespawnKind::WhileTickets => after_the_delay(),
                RespawnKind::Waves => view.round_clock()?.back_at(died),
            },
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
            (Mode::Teams(_), Carried::Nothing) | (Mode::Lone(_), _) => false,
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
            Mode::Teams(_) | Mode::Lone(LoneMode::FreeForAll | LoneMode::CatchTheBattery) => false,
            Mode::Lone(LoneMode::ArmsRace) => body.carried.battery().is_some(),
        }
    }

    /// Whether the body keeps its way whatever happens to it: hit from a known bearing or healing it seeks no cover and reloads where
    /// it stands, it does not rush or push, does not break sight of a weapon that outranges it, waits for no man at a battery,
    /// and is never calm to stop for a trap.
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
            Mode::Teams(_) => self.carrier(body),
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

    /// The living players of `side` that carry the mode's item now.
    #[cfg(test)]
    fn own_actors(self, view: &MatchView, side: Side) -> impl Iterator<Item = &PlaceView> {
        view.team(side).filter(move |body| self.carries(body))
    }

    /// Whether the objective's refills come on a clock, so a spot seen
    /// empty is worth another look after a time (timed batteries).
    pub(super) fn refills_on_a_clock(self) -> bool {
        match self.mode {
            Mode::Teams(mode) => mode.shape().items == Some(SpawnKind::Clock),
            Mode::Lone(_) => false,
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
    pub(super) fn last_stand(self, view: &MatchView, side: Side) -> bool {
        match (self.mode, side) {
            (Mode::Teams(mode), Side::Team(team)) => match mode.shape().respawn {
                RespawnKind::Always => false,
                RespawnKind::WhileTickets => !view.standing.may_respawn(Side::Team(team.other())),
                RespawnKind::Waves => view.sudden_death(),
            },
            // Its enemies are many, and each respawns by the lone rule.
            (Mode::Lone(_), Side::Lone(_)) => false,
            (Mode::Teams(_), Side::Lone(_)) | (Mode::Lone(_), Side::Team(_)) => view.standing.other_shape(side),
        }
    }

    /// How many bots of `side` may do each job about the mode's one item now, by how many of them live (people do as they like, and are
    /// not counted); the others fight. None in a mode whose jobs are divided by item, in its plays (the battery modes), or by a plan
    /// (Research), and in one without an item to bring home.
    pub(super) fn jobs(self, view: &MatchView, side: Side, table: &JobsTable) -> Option<Jobs> {
        (self.home()? == Home::Base).then(|| table.of(view.team(side).filter(|body| body.bot).count()))
    }

    /// What the difficulty dial goes by ([`super::signals::Skill`]): the bots' kills of humans against the humans' of bots; in a mode
    /// won by the time a thing is held, that time.
    pub(super) fn dial_reads(self) -> DialReads {
        match self.mode {
            Mode::Teams(_) | Mode::Lone(LoneMode::FreeForAll | LoneMode::ArmsRace) => DialReads::Duels(self.mode.sides()),
            Mode::Lone(LoneMode::CatchTheBattery) => DialReads::HeldTime,
        }
    }

    /// Whether the match is won by holding the prize: its carrier keeps away from everyone. Not where it is won by bringing the prize
    /// somewhere (Artifact Hunt) or by what is done with it (Arms Race's strike), nor in a mode without one.
    pub(super) fn prize_is_held(self) -> bool {
        match self.mode {
            Mode::Teams(
                TeamMode::Batteries | TeamMode::TimedBatteries | TeamMode::TeamDeathmatch | TeamMode::Research | TeamMode::ArtefactHunt,
            )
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
mod tests {
    use super::*;
    use crate::v026g::bots::know::Theft;
    use crate::v026g::bots::plays::tests::Scenario;
    use crate::v026g::bots::side::TEAMS;
    use crate::v026g::bots::view::{ArtefactOnMap, HuntArtefact, HuntShown, NextRound, RestartShown, RestartStep, RoundClock, RoundShown};

    /// Fully behind at 5 tickets, and nothing said of rounds.
    const TICKETS_5: GapFull = GapFull { tickets: Some(5.0), rounds: None };

    #[test]
    fn the_modes_the_bots_play_parse() {
        for rules in [
            RuleMode::Batteries,
            RuleMode::TimedBatteries,
            RuleMode::TeamDeathmatch,
            RuleMode::Research,
            RuleMode::ArtefactHunt,
            RuleMode::FreeForAll,
            RuleMode::CatchTheBattery,
            RuleMode::ArmsRace,
        ] {
            assert_eq!(Mode::parse(rules.number()).map(Mode::id), Ok(rules.number()));
            assert_eq!(Mode::of_rules(rules).map(Mode::rules), Ok(rules));
            assert_eq!(Mode::of_rules(rules).map(Mode::sides), Ok(rules.sides()), "{rules:?}");
        }
        assert_eq!(Mode::parse(0), Err(Unsupported(0)));
        assert_eq!(Mode::parse(6), Err(Unsupported(6)));
        // `ALL` is every mode the parse gives.
        let parsed: Vec<u8> = (0..=u8::MAX).filter_map(|id| Mode::parse(id).ok()).map(Mode::id).collect();
        let mut all = Mode::ALL.map(Mode::id);
        all.sort_unstable();
        assert_eq!(parsed, all);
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
            (G::FreeForAll, Some(Mode::Lone(LoneMode::FreeForAll))),
            (G::FreezeTag, None),
            (G::Blackout, Some(Mode::Teams(TeamMode::Batteries))),
            (G::FactionWars, Some(Mode::Teams(TeamMode::Batteries))),
            (G::ArtefactHunt, Some(Mode::Teams(TeamMode::ArtefactHunt))),
            (G::CatchTheBattery, Some(Mode::Lone(LoneMode::CatchTheBattery))),
            (G::ArmsRace, Some(Mode::Lone(LoneMode::ArmsRace))),
        ];
        assert_eq!(table.map(|(game, _)| game), GameMode::ALL);
        for (game, mode) in table {
            assert_eq!(Mode::of_rules(game.rules()).ok(), mode, "{game:?}");
            assert_eq!(Mode::of_game(game).ok(), mode, "{game:?}");
        }
    }

    /// Every playable map of a mode the bots play gives its rules with its own numbers; every other mode is refused
    /// by name. Every offered Player vs Bots map gives its rules, in the four modes the test data has them of (it has no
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
                    assert_eq!(rules.mode().rules(), map.mode.rules(), "{id:?}");
                    assert_eq!(rules.respawn_ms(), map.respawn_time * 1000, "{id:?}");
                    match rules {
                        ModeRules::Teams { mode, score, items, .. } => {
                            assert_eq!(rules.shape(), Some(mode.shape()), "{id:?}");
                            match score {
                                Score::Items { to_win } => assert_eq!(to_win, map.victory_items_count, "{id:?}"),
                                Score::Tickets { full } => assert_eq!(full, map.tickets_count, "{id:?}"),
                                Score::Points { goal, rates } => {
                                    let rule = map.research.expect("a Research map has its rule's numbers");
                                    assert_eq!((goal, rates), (rule.target, rule.points_rate), "{id:?}");
                                }
                                Score::Rounds { to_win } => {
                                    let rule = map.artefact_hunt.expect("an Artifact Hunt map has its rule's numbers");
                                    assert_eq!(to_win, rule.goal(), "{id:?}");
                                }
                            }
                            if let Some(Spawns::Clock { every_ms, stations, .. }) = items {
                                assert_eq!((every_ms, stations), (map.vi_spawn_time * 1000, map.spawn_points_count), "{id:?}");
                            }
                        }
                        ModeRules::Lone { mode, goal, .. } => assert_eq!(LoneGoal::of(mode, map), Some(goal), "{id:?}"),
                    }
                    if map.mode == GameMode::Blackout {
                        blackout += 1;
                    }
                    if map.mode == GameMode::FactionWars {
                        assert_eq!(rules.mode(), Mode::Teams(TeamMode::Batteries));
                        wars += 1;
                    }
                    seen.insert(rules.mode().id());
                }
                Err(ModeError::NotPlayed(mode)) => {
                    assert_eq!(mode, map.mode, "{id:?}");
                    assert!(Mode::of_rules(mode.rules()).is_err(), "{id:?}");
                }
                Err(error @ ModeError::NoRule(_)) => panic!("{id:?}: {error}"),
            }
        }
        // What the tests' data has maps of: Batteries (Blackout and Faction Wars too), Timed Batteries, Team Deathmatch
        // and the free-for-all. The bots' other modes have maps on a release's data alone.
        assert_eq!(seen.into_iter().collect::<Vec<_>>(), [2, 3, 4, 8]);
        assert!(blackout > 0);
        assert_eq!(wars, blackout);
        let mut offered = std::collections::BTreeSet::new();
        for &id in session::v026g::pvb::MAPS.iter() {
            let map = maps::map_mode(id).expect("an offered map is in the data");
            let rules = ModeRules::of(map).unwrap_or_else(|error| panic!("{id:?}: {error}"));
            offered.insert(rules.mode().id());
        }
        assert_eq!(offered.into_iter().collect::<Vec<_>>(), [2, 3, 4, 8]);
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
                    assert_eq!(objective.score() == Some(ScoreKind::Items), has_homes, "{case}");
                    // The Team Deathmatch holds (plays/mod.rs 1352, 1943) and the stale strike point (trade.rs):
                    // `!has_homes()`.
                    assert_eq!(objective.score() == Some(ScoreKind::Tickets), !has_homes, "{case}");
                    // The retreat's and the reflex's `has_homes() || can_respawn[team]`.
                    assert_eq!(objective.may_respawn(&s.view, Side::of_byte(team)), has_homes || can_respawn, "{case}");
                    // The strike's `!has_homes() && can_respawn[team]` (commander 1331).
                    assert_eq!(
                        objective.score() == Some(ScoreKind::Tickets) && objective.may_respawn(&s.view, Side::of_byte(team)),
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
        for mode in TeamMode::ALL.map(Mode::Teams) {
            let objective = mode.objective();
            let has_items = objective.has_items();
            for carrying in [None, Some(0), Some(3)] {
                let mut s = Scenario::field(mode);
                s.bot(0, 0, Vec3::new(20.0, 0.0, 30.0)).carried = carrying.into();
                let body = &s.view.places[0];
                let was_actor = has_items && carrying.is_some();
                let case = format!("{mode:?} carrying {carrying:?}");
                assert_eq!(objective.carries(body), was_actor, "{case}");
                assert_eq!(objective.keeps_way(body), was_actor, "{case}");
                assert_eq!(objective.shaky_slot(body), was_actor, "{case}");
                assert_eq!(objective.busy_with_objective(&s.view, body, None::<&crate::v026g::bots::plays::Running>).is_some(), was_actor, "{case}");
                assert_eq!(objective.escorted(body), was_actor, "{case}");
            }
        }
    }

    /// The artefact's carrier is the one who carries, though his hands are free and his gun is in them: he is escorted and sent on no job,
    /// his walk is the objective's and he keeps his way.
    #[test]
    fn an_armed_carrier_is_a_carrier() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::ArtefactHunt));
        s.bot(0, 0, Vec3::new(20.0, 0.0, 30.0)).carried = Carried::Artefact;
        let (objective, body) = (s.view.objective(), &s.view.places[0]);
        assert!(!body.carried.hands_full());
        assert!(objective.carries(body) && objective.escorted(body) && objective.keeps_way(body) && objective.shaky_slot(body));
        assert!(objective.walk_is_objective(body) && !objective.free_for_a_job(body));
        assert!(!objective.wins_by_strike(body));
        let busy = objective.busy_with_objective(&s.view, body, None::<&crate::v026g::bots::plays::Running>);
        assert_eq!(busy, Some(ObjectiveBusy::Carrying));
    }

    /// Full hands are free for no job in any mode; the walk of a body is the objective's where what it has in its hands is the
    /// mode's: a battery to bring home, or Arms Race's to strike with.
    #[test]
    fn full_hands_are_free_for_no_job_and_walk_for_the_objective_where_the_mode_has_a_battery() {
        for mode in Mode::ALL {
            let mut s = Scenario::field(mode);
            s.bot(0, 0, Vec3::new(20.0, 0.0, 30.0));
            let (objective, free) = (mode.objective(), &s.view.places[0]);
            let full = PlaceView { carried: Carried::Battery(0), ..free.clone() };
            assert!(objective.free_for_a_job(free) && !objective.free_for_a_job(&full), "{mode:?}");
            let has_one = matches!(
                mode,
                Mode::Teams(TeamMode::Batteries | TeamMode::TimedBatteries) | Mode::Lone(LoneMode::ArmsRace)
            );
            assert!(!objective.walk_is_objective(free), "{mode:?}");
            assert_eq!(objective.walk_is_objective(&full), has_one, "{mode:?}");
        }
    }

    /// Every play that has numbers by mode reads each mode's own: the weights apart, the hold times Team Deathmatch's own
    /// (and Research's and Artifact Hunt's), the batteries' in both battery modes.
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
        for mode in TeamMode::ALL {
            let (weight, hold) = match mode {
                TeamMode::TeamDeathmatch => ("weight_tdm", ("hold_tdm_min_s", "hold_tdm_max_s")),
                TeamMode::Batteries => ("weight_batteries", ("hold_batteries_min_s", "hold_batteries_max_s")),
                TeamMode::TimedBatteries => ("weight_timed", ("hold_batteries_min_s", "hold_batteries_max_s")),
                TeamMode::Research => ("weight_research", ("hold_tdm_min_s", "hold_tdm_max_s")),
                TeamMode::ArtefactHunt => ("weight_hunt", ("hold_tdm_min_s", "hold_tdm_max_s")),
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

    /// The objective's questions read the mode's [`TeamShape`]; their answers are what the old match on the modes gave,
    /// for every mode it had and every question.
    #[test]
    fn the_shape_answers_as_the_match_on_the_modes_did() {
        let full = crate::v026g::bots::signals::BEHIND_FULL;
        for mode in [Mode::Teams(TeamMode::Batteries), Mode::Teams(TeamMode::TimedBatteries), Mode::Teams(TeamMode::TeamDeathmatch)] {
            let (tdm, timed) = (mode == Mode::Teams(TeamMode::TeamDeathmatch), mode == Mode::Teams(TeamMode::TimedBatteries));
            let objective = mode.objective();
            assert_eq!(objective.has_items(), !tdm, "{mode:?}");
            assert_eq!(objective.score() == Some(ScoreKind::Tickets), tdm, "{mode:?}");
            assert_eq!(objective.refills_on_a_clock(), timed, "{mode:?}");
            let mut s = Scenario::field(mode);
            s.view.standing.set_points([30, 10]);
            s.view.battery_clock = Some(clock_at_12s());
            assert_eq!(objective.tickets(&s.view, Side::SECOND), tdm.then_some(10), "{mode:?}");
            assert_eq!(objective.score_gap(&s.view, Side::FIRST), Some(if tdm { 2.0 } else { 20.0 }), "{mode:?}");
            let at_five = objective.score_gap_full_at(&s.view, Side::SECOND, TICKETS_5);
            assert_eq!(at_five, Some(if tdm { -20.0 * full / 5.0 } else { -20.0 }), "{mode:?}");
            let clock = if timed { ObjectiveClock::Next { at_ms: 12_000, give_ms: 1_000 } } else { ObjectiveClock::Never };
            assert_eq!(objective.clock(&s.view), clock, "{mode:?}");
            for can in [true, false] {
                s.view.standing.set_can_respawn([can, can]);
                assert_eq!(objective.last_stand(&s.view, Side::FIRST), tdm && !can, "{mode:?}");
                assert_eq!(objective.enemy_back_at(&s.view, Side::SECOND, 5_000, 8_000), can.then_some(13_000), "{mode:?}");
                // The old `has_homes() || can_respawn[team]` of the retreat and the reflex.
                assert_eq!(objective.may_respawn(&s.view, Side::FIRST), !tdm || can, "{mode:?}");
            }
        }
    }

    /// In Team Deathmatch the side that trails far enough begins a strike at men, sooner in the last minutes, and a side whose dead stay
    /// dead has none. Nor has a mode whose objective is there all the time, however far a side trails.
    #[test]
    fn a_side_that_trails_in_team_deathmatch_begins_a_strike() {
        let rule = TdmStrikeTuning::default();
        let (early, late) = (rule.late_left_s, rule.late_left_s - 1.0);
        let asked = |mode: Mode, points, can_respawn, time_left_s| {
            let mut s = Scenario::field(mode);
            s.view.standing.set_points(points);
            s.view.standing.set_can_respawn([can_respawn, true]);
            mode.objective().strike_now(&s.view, Side::FIRST, time_left_s, &rule)
        };
        let deathmatch = Mode::Teams(TeamMode::TeamDeathmatch);
        for (points, time_left_s, want) in [
            ([10, 10], late, StrikeNow::GoesOn),
            ([13, 10], late, StrikeNow::GoesOn),
            ([10, 12], early, StrikeNow::GoesOn),
            ([10, 12], late, StrikeNow::MayBegin),
            ([10, 13], early, StrikeNow::MayBegin),
        ] {
            assert_eq!(asked(deathmatch, points, true, time_left_s), want, "{points:?}, {time_left_s} s left");
        }
        assert_eq!(asked(deathmatch, [0, 13], false, early), StrikeNow::No);
        for mode in [TeamMode::Batteries, TeamMode::TimedBatteries, TeamMode::Research] {
            assert_eq!(asked(Mode::Teams(mode), [10, 90], true, late), StrikeNow::No, "{mode:?}");
            assert!(!Mode::Teams(mode).objective().has_strikes(), "{mode:?}");
        }
    }

    /// Artifact Hunt: either side strikes while the artefact is awaited, ahead or behind, and neither while it is on the maps, when the dead
    /// stay dead, nor between two rounds.
    #[test]
    fn either_side_strikes_while_the_artefact_is_awaited() {
        let mode = Mode::Teams(TeamMode::ArtefactHunt);
        let mut s = Scenario::field(mode);
        s.view.standing.set_points([3, 1]);
        let regular = RoundClock::Regular { next_wave: 30_000, every_ms: 20_000 };
        let sudden_death = RoundClock::SuddenDeath { until: 90_000 };
        let carried = HuntArtefact::OnMap(ArtefactOnMap::Carried { by: 0 });
        let restart = RestartShown { step: RestartStep::Decided, until: 23_000 };
        for (round, want) in [
            (RoundShown::Play { clock: regular, of: HuntArtefact::Awaited }, StrikeNow::MayBegin),
            (RoundShown::Play { clock: regular, of: carried }, StrikeNow::No),
            (RoundShown::Play { clock: sudden_death, of: HuntArtefact::Awaited }, StrikeNow::No),
            (RoundShown::Restart(restart), StrikeNow::No),
        ] {
            s.view.hunt.as_mut().expect("the mode's picture").round = round;
            for side in [Side::FIRST, Side::SECOND] {
                let now = mode.objective().strike_now(&s.view, side, 400.0, &TdmStrikeTuning::default());
                assert_eq!(now, want, "{side}, {round:?}");
            }
        }
    }

    /// Research by its [`TeamShape`]: no items (so no homes, no carrier, no clock), points from the units owned, a tenth of
    /// the gap each, and the dead always come back.
    #[test]
    fn research_scores_by_points_with_no_items() {
        let objective = Mode::Teams(TeamMode::Research).objective();
        assert!(!objective.has_items());
        assert_eq!(objective.score(), Some(ScoreKind::Points));
        assert!(!objective.refills_on_a_clock());
        let mut s = Scenario::field(Mode::Teams(TeamMode::Research));
        assert!(objective.home_spots(&s.tactics.world.map).is_empty());
        s.view.standing.set_points([30, 70]);
        s.view.battery_clock = Some(clock_at_12s());
        assert_eq!(objective.tickets(&s.view, Side::FIRST), None);
        assert_eq!(objective.score_gap(&s.view, Side::FIRST), Some(-4.0));
        assert_eq!(objective.score_gap_full_at(&s.view, Side::SECOND, TICKETS_5), Some(4.0));
        assert_eq!(objective.clock(&s.view), ObjectiveClock::Never);
        for can in [[true, true], [false, false]] {
            s.view.standing.set_can_respawn(can);
            assert!(objective.may_respawn(&s.view, Side::FIRST));
            assert!(!objective.last_stand(&s.view, Side::FIRST));
        }
    }

    /// Artifact Hunt's answers by where the match stands: its dead come back, with the wave while a round is played on its regular clock and
    /// with everyone when the next begins; in sudden death who falls is out, on both sides alike, so that neither is held back as the last of
    /// a side that cannot come back against one that can. The countdown to sudden death, in which each side opens it, answers as sudden death.
    #[test]
    fn a_hunts_dead_come_back_but_in_sudden_death() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::ArtefactHunt));
        let objective = s.view.objective();
        assert_eq!((objective.score(), objective.has_items(), objective.refills_on_a_clock()), (Some(ScoreKind::Rounds), false, false));
        assert_eq!((objective.clock(&s.view), objective.prize_is_held()), (ObjectiveClock::Never, false));
        assert_eq!(objective.dial_reads(), DialReads::Duels(Sides::Teams));
        assert!(objective.home_spots(&s.tactics.world.map).is_empty());
        let played = |clock| RoundShown::Play { clock, of: HuntArtefact::Awaited };
        let restart = |step| RoundShown::Restart(RestartShown { step, until: 303_000 });
        let regular = played(RoundClock::Regular { next_wave: 310_000, every_ms: 20_000 });
        // (the round, the dead come back and nobody is out, an enemy's death at 295 s is back at)
        for (round, comes_back, back_at) in [
            (RoundShown::NotBegun, true, None),
            (regular, true, Some(310_000)),
            (restart(RestartStep::Decided), true, None),
            (restart(RestartStep::Fade), true, None),
            (restart(RestartStep::Countdown { next: NextRound::Regular }), true, None),
            (restart(RestartStep::Countdown { next: NextRound::SuddenDeath { left_ms: 180_000 } }), false, None),
            (played(RoundClock::SuddenDeath { until: 400_000 }), false, None),
            (RoundShown::Over, true, None),
        ] {
            s.view.hunt.as_mut().expect("the hunt's field has its picture").round = round;
            // The world's flag is "not in sudden death", whichever way: it is not asked.
            for flag in [true, false] {
                s.view.standing.set_can_respawn([flag; 2]);
                for (side, enemy) in [(Side::FIRST, Side::SECOND), (Side::SECOND, Side::FIRST)] {
                    let case = format!("{round:?}, {side:?}, the world's flag {flag}");
                    assert_eq!(objective.may_respawn(&s.view, side), comes_back, "{case}");
                    assert_eq!(objective.last_stand(&s.view, side), !comes_back, "{case}");
                    assert_eq!(objective.enemy_back_at(&s.view, enemy, 295_000, 20_000), back_at, "{case}");
                }
            }
        }
    }

    /// Three tenths of the rounds that win behind is fully behind: one round of five two thirds of it.
    #[test]
    fn a_round_behind_is_two_thirds_of_fully_behind() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::ArtefactHunt));
        s.view.standing.set_points([1, 2]);
        let objective = s.view.objective();
        let full = crate::v026g::bots::tuning::Tuning::default().gap_full(s.view.mode.into());
        let gap = |side| objective.score_gap_full_at(&s.view, side, full).expect("a gap") / crate::v026g::bots::signals::BEHIND_FULL;
        let (behind, ahead) = (gap(Side::FIRST), gap(Side::SECOND));
        assert!((behind + 2.0 / 3.0).abs() < 1e-4 && (ahead - 2.0 / 3.0).abs() < 1e-4, "{behind} {ahead}");
        assert_eq!(objective.tickets(&s.view, Side::FIRST), None);
    }

    /// The jobs about the one artefact go by the side's living bots alone, not by its people nor its dead; no other mode divides so.
    #[test]
    fn the_jobs_go_by_the_sides_living_bots() {
        let table = JobsTable::default();
        for mode in Mode::ALL {
            let mut s = Scenario::field(mode);
            for place in 0..5 {
                s.bot(place, 0, Vec3::new(20.0, 0.0, 30.0));
            }
            s.human(5, 0, Vec3::new(20.0, 0.0, 30.0));
            s.bot(6, 1, Vec3::new(60.0, 0.0, 30.0));
            s.view.places[4].alive = false;
            let hunt = mode == Mode::Teams(TeamMode::ArtefactHunt);
            let jobs = |living: usize| hunt.then(|| table.of(living));
            assert_eq!(s.view.objective().jobs(&s.view, Side::FIRST, &table), jobs(4), "{mode:?}");
            assert_eq!(s.view.objective().jobs(&s.view, Side::SECOND, &table), jobs(1), "{mode:?}");
        }
    }

    /// An Artifact Hunt map gives the rounds that win and its waves from its rule's numbers; one without them is refused by name.
    #[test]
    fn an_artifact_hunt_map_gives_its_rules_numbers() {
        let of_teams = survarium::v026g::maps::playable_in(GameMode::TeamDeathmatch).next().expect("a Team Deathmatch in the test data");
        let rule = HuntShown::rule_for_test();
        let map = MapMode { mode: GameMode::ArtefactHunt, artefact_hunt: Some(rule), respawn_time: 20, ..*of_teams };
        let (score, respawn) = (Score::Rounds { to_win: 5 }, Respawn::Waves { ms: 20_000 });
        let rules = ModeRules::Teams { mode: TeamMode::ArtefactHunt, score, respawn, items: None };
        assert_eq!(ModeRules::of(&map), Ok(rules));
        assert_eq!(rules.shape(), Some(TeamMode::ArtefactHunt.shape()));
        assert_eq!(ModeRules::of(&MapMode { artefact_hunt: None, ..map }), Err(ModeError::NoRule(GameMode::ArtefactHunt)));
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
        let score = Score::Points { goal: 100 * research_rule::MICRO, rates: [375, 750, 1750] };
        let respawn = Respawn::Always { ms: map.respawn_time * 1000 };
        assert_eq!(rules, ModeRules::Teams { mode: TeamMode::Research, score, respawn, items: None });
        assert_eq!(rules.shape(), Some(TeamMode::Research.shape()));
        let bare = MapMode { research: None, ..*map };
        assert_eq!(ModeRules::of(&bare), Err(ModeError::NoRule(GameMode::Research)));
    }

    /// A battery is brought to its side's container, the artefact to its side's base; nothing is brought home in the other modes.
    #[test]
    fn a_sides_home_is_where_its_mode_brings_the_item() {
        use super::super::view::TakeRule;
        for mode in Mode::ALL {
            let mut s = Scenario::field(mode);
            s.bot(0, 0, Vec3::new(20.0, 0.0, 30.0)).carried = Carried::Battery(0);
            s.bot(1, 0, Vec3::new(22.0, 0.0, 30.0));
            let hauls = matches!(mode, Mode::Teams(TeamMode::Batteries) | Mode::Teams(TeamMode::TimedBatteries));
            let objective = mode.objective();
            assert_eq!(objective.has_items(), hauls, "{mode:?}");
            let homes = [Side::FIRST, Side::SECOND].map(|side| s.cx(0).home_of(side));
            let brings = hauls || mode == Mode::Teams(TeamMode::ArtefactHunt);
            for (n, home) in homes.into_iter().enumerate() {
                // Beside the base's box, from where the press reaches it.
                let from_base = |at: Vec3| at.distance_xz(s.view.put_by(TEAMS[n]).expect("the hunt's map").base());
                let right = match objective.home() {
                    Some(Home::Container) => home == s.view.containers.get(n).map(|c| c.at),
                    Some(Home::Base) => home.is_some_and(|at| from_base(at) <= TakeRule::REACH_M),
                    None => home.is_none(),
                };
                assert!(right && home.is_some() == brings, "{mode:?}: {homes:?}");
            }
            let hunt = mode == Mode::Teams(TeamMode::ArtefactHunt);
            assert_eq!([false, true].map(|stolen| objective.carrier_alarm(stolen)), [hunt, brings], "{mode:?}");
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
        s.human(1, 1, Vec3::new(60.0, 0.0, 30.0)).carried = Carried::Battery(3);
        let objective = Mode::Teams(TeamMode::Batteries).objective();
        // The enemy's `carried` is in the view, as the tracker infers it; the team's view of the
        // objective does not read it.
        assert_eq!(s.view.places[1].carried, Carried::Battery(3));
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
        assert_eq!(Mode::Teams(TeamMode::TeamDeathmatch).objective().score_gap_full_at(&s.view, Side::FIRST, TICKETS_5), Some(-full));
        assert_eq!(Mode::Teams(TeamMode::TeamDeathmatch).objective().score_gap_full_at(&s.view, Side::SECOND, TICKETS_5), Some(full));
        assert_eq!(Mode::Teams(TeamMode::TeamDeathmatch).objective().score_gap_full_at(&s.view, Side::FIRST, GapFull::default()), Some(-0.5));
        assert_eq!(Mode::Teams(TeamMode::Batteries).objective().score_gap_full_at(&s.view, Side::FIRST, TICKETS_5), Some(-5.0));
    }

    /// No mode of two teams names a quarry, whoever carries; a lone rule names who is winning by its own act: the artefact's carrier,
    /// the nearer to its goal the more, and every body with Arms Race's battery, one strike from it.
    #[test]
    fn only_a_lone_rule_names_a_quarry() {
        use super::super::view::{ArtefactOnMap, TakeRule};
        let quarries = |s: &Scenario| [0, 1, 2, 3].map(|place| s.view.objective().quarry(&s.view, place).map(Progress::share));
        for mode in [Mode::Teams(TeamMode::Batteries), Mode::Teams(TeamMode::TeamDeathmatch), Mode::Lone(LoneMode::FreeForAll)] {
            let mut s = Scenario::field(mode);
            s.human(1, 1, Vec3::new(60.0, 0.0, 30.0)).carried = Carried::Battery(3);
            assert_eq!(quarries(&s), [None; 4], "{mode:?}");
        }
        let mut s = Scenario::field(Mode::Lone(LoneMode::CatchTheBattery));
        let mut catch = |artefact| {
            s.view.standing = Standing::Lone(LoneShown::catch_for_test(artefact, &[(1, 90), (2, 170)]));
            quarries(&s)
        };
        assert_eq!(catch(Some(ArtefactOnMap::Carried { by: 1 })), [None, Some(0.5), None, None]);
        assert_eq!(catch(Some(ArtefactOnMap::Lying { at: Vec3::ZERO, until: 9_000, take: TakeRule::for_test() })), [None; 4]);
        let mut s = Scenario::field(Mode::Lone(LoneMode::ArmsRace));
        s.view.standing = Standing::Lone(LoneShown::Race { to_battery: 30, ladder_kills: vec![30, 29, 30, 0] });
        let a_strike_off = Some(30.0 / 31.0);
        assert_eq!(quarries(&s), [a_strike_off, None, a_strike_off, None]);
    }

    /// A lone mode's answer to every question of the objective: nothing of a team's (items, homes, tickets, a gap, a number by
    /// team mode, an actor), its dead always come back, its enemies are never spent, and nobody is a quarry before a world.
    #[test]
    fn a_lone_mode_answers_every_question() {
        for lone in LoneMode::ALL {
            let mut s = Scenario::field(Mode::Lone(lone));
            s.bot(0, 0, Vec3::new(20.0, 0.0, 30.0));
            s.human(1, 0, Vec3::new(60.0, 0.0, 30.0));
            s.view.battery_clock = Some(clock_at_12s());
            let (objective, side) = (Mode::Lone(lone).objective(), Side::Lone(0));
            let body = &s.view.places[0];
            assert_eq!(body.side, side);
            assert!(!objective.has_items() && !objective.refills_on_a_clock(), "{lone:?}");
            assert_eq!(objective.score(), None, "{lone:?}");
            assert_eq!(objective.by_mode(ByMode { tdm: 1, batteries: 2, timed: 3, research: 4, hunt: 5 }), None, "{lone:?}");
            assert!(objective.home_spots(&s.tactics.world.map).is_empty(), "{lone:?}");
            assert!(!objective.carries(body) && !objective.keeps_way(body), "{lone:?}");
            assert!(!objective.shaky_slot(body) && !objective.escorted(body), "{lone:?}");
            assert_eq!(objective.clock(&s.view), ObjectiveClock::Never, "{lone:?}");
            assert_eq!(objective.tickets(&s.view, side), None, "{lone:?}");
            assert_eq!(objective.score_gap(&s.view, side), None, "{lone:?}");
            assert_eq!(objective.score_gap_full_at(&s.view, side, TICKETS_5), None, "{lone:?}");
            assert!(objective.may_respawn(&s.view, side), "{lone:?}");
            assert!(!objective.last_stand(&s.view, side), "{lone:?}");
            assert_eq!(objective.enemy_back_at(&s.view, Side::Lone(1), 5_000, 8_000), Some(13_000), "{lone:?}");
            assert_eq!(objective.quarry(&s.view, 0), None, "{lone:?}");
            let with_battery = PlaceView { carried: Carried::Battery(0), ..body.clone() };
            assert!(!objective.wins_by_strike(body), "{lone:?}");
            assert_eq!(objective.wins_by_strike(&with_battery), lone == LoneMode::ArmsRace, "{lone:?}");
        }
    }

    /// The prize is held in Catch the Artifact alone: in every other mode it is brought somewhere or used, or there is none.
    #[test]
    fn the_prize_is_held_in_catch_the_artifact_alone() {
        let held: Vec<Mode> = Mode::ALL.into_iter().filter(|mode| mode.objective().prize_is_held()).collect();
        assert_eq!(held, [Mode::Lone(LoneMode::CatchTheBattery)]);
    }

    /// Busy with a lone objective: Catch the Artifact's holder by the artefact's dot, an Arms Race body by its ladder kills (every
    /// gun's made: the battery is in its hands), nobody in the plain free-for-all.
    #[test]
    fn a_lone_modes_holder_is_busy_with_the_objective() {
        use crate::v026g::bots::plays::Running;
        use crate::v026g::bots::view::{ArtefactOnMap, TakeRule};
        let holders = |s: &Scenario| {
            let busy = |body: &PlaceView| s.view.objective().busy_with_objective(&s.view, body, None::<&Running>);
            [0, 1].map(|place| busy(&s.view.places[place]) == Some(ObjectiveBusy::Carrying))
        };
        let field = |lone| {
            let mut s = Scenario::field(Mode::Lone(lone));
            s.bot(0, 0, Vec3::new(20.0, 0.0, 30.0)).kills = 40;
            s.bot(1, 0, Vec3::new(30.0, 0.0, 30.0));
            s
        };
        assert_eq!(holders(&field(LoneMode::FreeForAll)), [false, false]);

        let mut s = field(LoneMode::CatchTheBattery);
        for (shown, want) in [
            (None, [false, false]),
            (Some(ArtefactOnMap::Lying { at: Vec3::ZERO, until: 60_000, take: TakeRule::for_test() }), [false, false]),
            (Some(ArtefactOnMap::Carried { by: 1 }), [false, true]),
        ] {
            let Standing::Lone(LoneShown::Catch { artefact, .. }) = &mut s.view.standing else { panic!("not its picture") };
            *artefact = shown;
            assert_eq!(holders(&s), want, "{shown:?}");
        }

        let mut s = field(LoneMode::ArmsRace);
        for (kills, want) in [(29, [false, false]), (30, [true, false])] {
            let Standing::Lone(LoneShown::Race { ladder_kills, .. }) = &mut s.view.standing else { panic!("not its picture") };
            ladder_kills[0] = kills;
            assert_eq!(holders(&s), want, "{kills} ladder kills");
        }
    }

    /// Each place's way to the goal is the Tab list's: kills, held time, ladder kills with the battery's strike the last. A place
    /// the match has not and a team mode have none.
    #[test]
    fn a_places_progress_is_the_tab_lists() {
        let progress = |s: &Scenario, place| s.view.objective().progress(&s.view, place);
        let mut s = Scenario::field(Mode::Lone(LoneMode::FreeForAll));
        s.bot(0, 0, Vec3::ZERO).kills = 12;
        assert_eq!(progress(&s, 0), Some(Progress { done: 12, goal: 30 }));
        assert_eq!(progress(&s, 0).map(Progress::share), Some(0.4));
        assert_eq!(progress(&s, 7), None);

        let mut s = Scenario::field(Mode::Lone(LoneMode::CatchTheBattery));
        s.bot(0, 0, Vec3::ZERO).kills = 12;
        assert_eq!(progress(&s, 0), Some(Progress { done: 0, goal: 180_000 }));
        let Standing::Lone(LoneShown::Catch { held_ms, .. }) = &mut s.view.standing else { panic!("not its picture") };
        held_ms[0] = 45_000;
        assert_eq!(progress(&s, 0).map(Progress::share), Some(0.25));

        let mut s = Scenario::field(Mode::Lone(LoneMode::ArmsRace));
        s.bot(0, 0, Vec3::ZERO).kills = 12;
        assert_eq!(progress(&s, 0), Some(Progress { done: 0, goal: 31 }));
        let Standing::Lone(LoneShown::Race { to_battery, ladder_kills }) = &mut s.view.standing else { panic!("not its picture") };
        assert_eq!(*to_battery, arms_race_rule::BATTERY_PROGRESS);
        ladder_kills[0] = *to_battery;
        assert_eq!(progress(&s, 0), Some(Progress { done: 30, goal: 31 }));

        for team in TeamMode::ALL {
            let mut s = Scenario::field(Mode::Teams(team));
            s.bot(0, 0, Vec3::ZERO);
            assert_eq!(progress(&s, 0), None, "{team:?}");
            assert_eq!(s.view.objective().quarry(&s.view, 0), None, "{team:?}");
        }
    }

    /// A lone mode's goal is its map's number: the free-for-alls of the test data, a map with none refused by name; the ladder is
    /// the rule's own.
    #[test]
    fn a_lone_modes_goal_is_its_maps() {
        let map = survarium::v026g::maps::playable_in(GameMode::FreeForAll).next().expect("a free-for-all in the test data");
        let respawn_ms = map.respawn_time * 1000;
        let kills = LoneGoal::Kills { to_win: map.kills_to_win };
        assert_eq!(ModeRules::of(map), Ok(ModeRules::Lone { mode: LoneMode::FreeForAll, goal: kills, respawn_ms }));
        let bare = MapMode { kills_to_win: 0, ..*map };
        assert_eq!(ModeRules::of(&bare), Err(ModeError::NoRule(GameMode::FreeForAll)));
        let catch = MapMode { mode: GameMode::CatchTheBattery, catch_battery: None, ..*map };
        assert_eq!(ModeRules::of(&catch), Err(ModeError::NoRule(GameMode::CatchTheBattery)));
        let race = MapMode { mode: GameMode::ArmsRace, ..*map };
        let ladder = LoneGoal::Ladder { guns: 15, kills_a_gun: 2 };
        assert_eq!(ModeRules::of(&race), Ok(ModeRules::Lone { mode: LoneMode::ArmsRace, goal: ladder, respawn_ms }));
    }
}
