//! The modes the bots play ([`Mode`]), what each has whatever its map ([`TeamMode::shape`]), and the rules of a match by its map's numbers
//! ([`ModeRules`]), read once at the match's start. What the bots ask of them is [`ObjectiveMap`]'s.

use std::fmt;

use srp_validate::arms_race_rule;
use survarium::v026g::maps::{GameMode, MapMode, RuleMode};

use super::super::side::MatchShape;
#[cfg(test)]
use super::super::side::Side;
use super::{Home, ObjectiveMap};

/// The modes the bots play, by the match's shape.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    /// Two teams.
    Teams(TeamMode),
    /// Parties that a story sets against each other. Nothing is scored, nothing is brought home, and who comes in is the story's to say.
    Mission,
    /// Every player alone.
    Lone(LoneMode),
}

/// The inner mode's name alone: the notes that print a mode are hashed into the decision digest.
impl fmt::Debug for Mode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Teams(mode) => fmt::Debug::fmt(mode, f),
            Self::Mission => f.write_str("Mission"),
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
    pub(in super::super) const ALL: [Self; 3] = [Self::FreeForAll, Self::CatchTheBattery, Self::ArmsRace];
}

/// A mode id the bots do not play (Freeze Tag, or none known).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) struct Unsupported(pub(super) u8);

impl fmt::Display for Unsupported {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the bots do not play mode {}", self.0)
    }
}

impl std::error::Error for Unsupported {}

impl Mode {
    /// Every mode the bots play, for the loops of tests and tallies.
    #[cfg(test)]
    pub(in super::super) const ALL: [Self; 9] = [
        Self::Teams(TeamMode::Batteries),
        Self::Teams(TeamMode::TimedBatteries),
        Self::Teams(TeamMode::TeamDeathmatch),
        Self::Teams(TeamMode::Research),
        Self::Teams(TeamMode::ArtefactHunt),
        Self::Mission,
        Self::Lone(LoneMode::FreeForAll),
        Self::Lone(LoneMode::CatchTheBattery),
        Self::Lone(LoneMode::ArmsRace),
    ];

    /// A mode in which a player of `side`'s kind has a battery in his hands.
    #[cfg(test)]
    pub(in super::super) fn with_batteries(side: Side) -> Self {
        match side {
            Side::Team(_) => Self::Teams(TeamMode::Batteries),
            Side::Party(_) => panic!("{side} has no battery in any mode"),
            Side::Lone(_) => Self::Lone(LoneMode::ArmsRace),
        }
    }

    /// The mode of a map's `mode.mode` id.
    #[cfg(test)]
    pub(super) fn parse(id: u8) -> Result<Self, Unsupported> {
        RuleMode::of_config(id).ok_or(Unsupported(id)).and_then(Self::of_rules)
    }

    /// The mode of a match's typed rules (`RuleMode`): Freeze Tag is none the bots play.
    pub(in super::super) fn of_rules(rules: RuleMode) -> Result<Self, Unsupported> {
        match rules {
            RuleMode::Batteries => Ok(Self::Teams(TeamMode::Batteries)),
            RuleMode::TimedBatteries => Ok(Self::Teams(TeamMode::TimedBatteries)),
            RuleMode::TeamDeathmatch => Ok(Self::Teams(TeamMode::TeamDeathmatch)),
            RuleMode::Research => Ok(Self::Teams(TeamMode::Research)),
            RuleMode::ArtefactHunt => Ok(Self::Teams(TeamMode::ArtefactHunt)),
            RuleMode::FreeForAll => Ok(Self::Lone(LoneMode::FreeForAll)),
            RuleMode::CatchTheBattery => Ok(Self::Lone(LoneMode::CatchTheBattery)),
            RuleMode::ArmsRace => Ok(Self::Lone(LoneMode::ArmsRace)),
            RuleMode::Mission => Ok(Self::Mission),
            RuleMode::FreezeTag => Err(Unsupported(rules.number())),
        }
    }

    /// Both Blackout and Faction Wars use the Batteries objective.
    pub(super) fn of_game(game: GameMode) -> Result<Self, ModeError> {
        Self::of_rules(game.rules()).map_err(|_| ModeError::NotPlayed(game))
    }

    /// The match rules of the mode.
    pub(in super::super) fn rules(self) -> RuleMode {
        match self {
            Self::Teams(TeamMode::Batteries) => RuleMode::Batteries,
            Self::Teams(TeamMode::TimedBatteries) => RuleMode::TimedBatteries,
            Self::Teams(TeamMode::TeamDeathmatch) => RuleMode::TeamDeathmatch,
            Self::Teams(TeamMode::Research) => RuleMode::Research,
            Self::Teams(TeamMode::ArtefactHunt) => RuleMode::ArtefactHunt,
            Self::Mission => RuleMode::Mission,
            Self::Lone(LoneMode::FreeForAll) => RuleMode::FreeForAll,
            Self::Lone(LoneMode::CatchTheBattery) => RuleMode::CatchTheBattery,
            Self::Lone(LoneMode::ArmsRace) => RuleMode::ArmsRace,
        }
    }

    /// The mode whose human routes the bots walk (`routes.rs`): its own. Artifact Hunt has none in the table: its bots walk Team
    /// Deathmatch's of the level, whose two teams start from the same bases. Nor has a mission, whose people fight for no thing either.
    pub(in super::super) fn routes_of(self) -> RuleMode {
        match self {
            Self::Teams(TeamMode::ArtefactHunt) | Self::Mission => RuleMode::TeamDeathmatch,
            Self::Teams(TeamMode::Batteries | TeamMode::TimedBatteries | TeamMode::TeamDeathmatch | TeamMode::Research)
            | Self::Lone(LoneMode::FreeForAll | LoneMode::CatchTheBattery | LoneMode::ArmsRace) => self.rules(),
        }
    }

    /// The id of the map's `mode.mode` (the routes table's key).
    #[cfg(any(test, feature = "client-test"))]
    pub(in super::super) fn id(self) -> u8 {
        self.rules().number()
    }

    /// The questions about this mode's objective.
    pub(in super::super) fn objective(self) -> ObjectiveMap {
        ObjectiveMap { mode: self }
    }

    /// Into what sides its places are split.
    pub(crate) fn shape(self) -> MatchShape {
        match self {
            Self::Teams(_) => MatchShape::Teams,
            Self::Mission => MatchShape::Parties,
            Self::Lone(_) => MatchShape::Alone,
        }
    }
}

impl TeamMode {
    /// Every mode of two teams, for the loops of tests.
    #[cfg(test)]
    pub(in super::super) const ALL: [Self; 5] =
        [Self::Batteries, Self::TimedBatteries, Self::TeamDeathmatch, Self::Research, Self::ArtefactHunt];

    /// This mode's own of `each`.
    pub(in super::super) fn by_mode<T>(self, each: ByMode<T>) -> T {
        match self {
            Self::TeamDeathmatch => each.tdm,
            Self::Batteries => each.batteries,
            Self::TimedBatteries => each.timed,
            Self::Research => each.research,
            Self::ArtefactHunt => each.hunt,
        }
    }

    /// What the mode has, whatever its map.
    pub(super) const fn shape(self) -> TeamShape {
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
pub(in super::super) struct ByMode<T> {
    pub(in super::super) tdm: T,
    pub(in super::super) batteries: T,
    pub(in super::super) timed: T,
    pub(in super::super) research: T,
    pub(in super::super) hunt: T,
}

/// How a team scores.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) enum ScoreKind {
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
pub(super) enum RespawnKind {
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
pub(super) enum SpawnKind {
    /// All at the start (batteries).
    AtStart,
    /// One at a time on a clock (timed batteries).
    Clock,
}

/// What a team mode has, whatever its map: the static part of its [`ModeRules`]. The [`ObjectiveMap`] questions are reads of
/// it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct TeamShape {
    pub(super) score: ScoreKind,
    pub(super) respawn: RespawnKind,
    /// The items carried home, and when they spawn; `None`: the mode has none (Team Deathmatch). Batteries: Artifact Hunt's one artefact is
    /// none of them, as it has no number, no spawner of its own and no container.
    pub(super) items: Option<SpawnKind>,
    /// What a side brings the mode's item home to; `None`: nothing is brought home.
    pub(super) home: Option<Home>,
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
    pub(super) fn of(mode: LoneMode, map: &MapMode) -> Option<Self> {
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
    /// A mission: no number of its map's counts in it.
    Mission,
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
            Mode::Mission => Ok(Self::Mission),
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
            Self::Mission => Mode::Mission,
            Self::Lone { mode, .. } => Mode::Lone(mode),
        }
    }

    /// The items carried home; none where the mode has none.
    pub(crate) fn items(self) -> Option<Spawns> {
        match self {
            Self::Teams { items, .. } => items,
            Self::Mission | Self::Lone { .. } => None,
        }
    }

    /// The time from a death to the respawn, ms (`mode.parameters.respawn_time`); none in a mission, whose dead come in again when its story
    /// says so.
    pub(crate) fn respawn_ms(self) -> Option<u32> {
        match self {
            Self::Teams { respawn, .. } => Some(respawn.ms()),
            Self::Mission => None,
            Self::Lone { respawn_ms, .. } => Some(respawn_ms),
        }
    }

    /// The rounds that win the match; none where it is not scored by rounds.
    pub(in super::super) fn rounds_to_win(self) -> Option<u8> {
        match self {
            Self::Teams { score: Score::Rounds { to_win }, .. } => Some(to_win),
            Self::Teams { score: Score::Items { .. } | Score::Tickets { .. } | Score::Points { .. }, .. }
            | Self::Mission
            | Self::Lone { .. } => None,
        }
    }

    /// A team mode's static part.
    #[cfg(test)]
    pub(super) fn shape(self) -> Option<TeamShape> {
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
            Mode::Mission => Self::Mission,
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
