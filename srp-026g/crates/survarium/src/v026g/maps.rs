//! The maps and game modes of 0.26g (`docs/notes/modes_maps.md`,
//! `static_info.md` §4).
//!
//! A 0.26g match names its map, weather and mode by one byte: an id of
//! `maps_dict` in the client's own `gameplay/db_static_dictionaries`, which
//! names a file under `gameplay/game_modes/`. That file holds the mode, its
//! rules and every timing, the names the client shows, and the project the
//! client loads. The server sends only the id, so its own clock and scores
//! must use the same values: the table here is derived from the players'
//! files when first used ([`all`], [`super::game_data`]), and so is what
//! the server needs of each project: how many respawn points it has and
//! whose its battery containers are (its `server_objects`).
//!
//! An id can be played ([`MapMode::is_playable`]) when the game data has
//! its config, the config is of a mode srp plays (2 to 5), the data
//! has its project and the config does not retire it ([`MapMode::retired`]).
//! No level or id is known here beforehand: a map a patch
//! adds is played as soon as the server runs on the data with it. Of
//! 0.26g's 89 ids, 72 can be played (modes 2, 3 and 4 of its maps in their
//! weathers); with London (`level_09`, patch 14 of skhid) 75; with the
//! Research pack (mode 5, `research_mode.md`) 25 more, among them 145..=149.
//! The others must never be sent:
//! - 114 and 143..=151 name a config the client does not have ("Wrong map
//!   config. Map id = %u", 0x2C9D18);
//! - 107 and 108 (level_08 at night) and the test maps 11, 45 and 115 name a
//!   project that `resources.db` does not have;
//! - 141 (`loopback_client`) and 142 (`gather_server_resources`) are mode 0.

use binary_config_parser::part;
use binary_config_parser::tree::{ConfigError, ConfigValue};
use srp_validate::world::{Anomaly, ArtefactItem, Artefacts, Group, Held, Map, State, Uses};

pub use super::dictionary::MapId;
use super::dictionary::Dictionary;
use super::game_data::{GameData, GameDataError};
use super::item_params::ItemClass;
use super::match_msgs::static_info::OptionsBeyond;
use super::shooting_range::MapStations;
use super::twist::OpenPlay;

#[cfg(any(test, feature = "fixtures"))]
pub mod fixtures;

/// Where `maps_dict`'s `cfg_mode_name` is.
pub const GAME_MODES_DIR: &str = "gameplay/game_modes/";

/// The core world's artefact registry: its ids are a byte, 0xFF none; exe patch 109 gives it room
/// for 255 where the game keeps 128 inline (the hidden Keeper pool's six kinds beside a map's own:
/// Radar's 28 and 120). A map with more is refused.
pub const WORLD_ARTEFACTS: usize = 255;

/// `mode.mode` of a config srp plays: the rules a match runs, what the
/// client and the simulation know it by. A config of another mode (0, the
/// engine's own `loopback_client` and `gather_server_resources`) has no
/// row ([`derive`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum RuleMode {
    /// Gather batteries ("Protective device"), rule class 88.
    Batteries = 2,
    /// Batteries that appear over time, with charging stations; rule 89.
    TimedBatteries = 3,
    /// Team Deathmatch with tickets; rule 90.
    TeamDeathmatch = 4,
    /// Research: three units to capture, the first team to 100 points
    /// wins; rule 480, exe patch 53 (`docs/notes/research_mode.md`).
    Research = 5,
    /// Free for all: each player his own side, the first to the kill target
    /// wins (`docs/notes/ffa.md`). No rule of its own: its configs are Team
    /// Deathmatch's without the tdm rule, on TDM's projects, whose team-2
    /// respawn points (content edit ffa-1) the free-for-all exe patch spawns
    /// each player at.
    FreeForAll = 8,
    /// Team Freeze Tag; state follows the native respawn rule.
    FreezeTag = 12,
    /// Artifact Hunt: one artefact at a time brought to one's own base, in
    /// rounds, the first team to the goal wins; rule 481
    /// (`crates/artefact-hunt-rule`, `docs/notes/artefact_hunt.md`). The
    /// match ends at the rule's end, never at the time rule's.
    ArtefactHunt = 13,
    /// Catch the Battery: a free-for-all around the battery modes' battery, the first to hold
    /// one for `seconds_to_win` in all wins (`docs/notes/catch-the-battery.md`). Free for all's
    /// sides, spawns and projects; its rule is the crate `catch_battery_rule`'s ([`super::catch_battery`]).
    CatchTheBattery = 19,
    /// Arms Race: a free-for-all up a ladder of 15 guns, then the battery's strike
    /// (`docs/notes/arms-race.md`). Free for all's sides, spawns and projects; its rule is
    /// `srp_validate::arms_race_rule`'s ([`super::arms_race`]).
    ArmsRace = 20,
    /// A mission: a few players and the server's bodies (`docs/notes/mission_maps.md`). Its rule is the
    /// crate `mission_rule`'s, none of the engine's: its configs are Team Deathmatch's without the tdm rule.
    Mission = srp_validate::mode::MISSION,
}

impl RuleMode {
    /// The modes a match can be.
    pub const ALL: [Self; 10] = [
        Self::Batteries,
        Self::TimedBatteries,
        Self::TeamDeathmatch,
        Self::Research,
        Self::FreeForAll,
        Self::FreezeTag,
        Self::ArtefactHunt,
        Self::CatchTheBattery,
        Self::ArmsRace,
        Self::Mission,
    ];

    /// The mode of a config's `mode.mode`, if srp plays it.
    pub fn of_config(mode: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|rules| rules.number() == mode)
    }

    /// Its `mode.mode`: what a message to the client says.
    pub const fn number(self) -> u8 {
        self as u8
    }

    /// Whether its maps have the teams' battery containers (2 and 3).
    pub const fn has_batteries(self) -> bool {
        matches!(self, Self::Batteries | Self::TimedBatteries)
    }

    /// Who plays against whom: the two teams, or each place for himself (a free-for-all and
    /// Catch the Battery). Sides, seating, late joins, voice, chat, bots and pay ask
    /// this, not which mode it is.
    pub const fn sides(self) -> Sides {
        match self {
            Self::FreeForAll | Self::CatchTheBattery | Self::ArmsRace => Sides::Own,
            Self::Batteries
            | Self::TimedBatteries
            | Self::TeamDeathmatch
            | Self::Research
            | Self::FreezeTag
            | Self::ArtefactHunt
            | Self::Mission => Sides::Teams,
        }
    }

    /// The rule classes a map of it plays (`mode.rules`), in the order its
    /// world saves them: timelimit (93), respawn (91), its own rule (a
    /// free-for-all has none), kd stats (94). srp reads a world's rules section in that order alone
    /// (`srp_validate::world::rules`, snapshot_rules.md section 2), so a
    /// playable map with another list stops the data ([`MapMode::of`]).
    pub const fn rule_classes(self) -> &'static [u16] {
        match self {
            Self::Batteries => &[93, 91, 88, 94],
            Self::TimedBatteries => &[93, 91, 89, 94],
            Self::TeamDeathmatch => &[93, 91, 90, 94],
            Self::Research => &[93, 91, 480, 94],
            Self::FreeForAll | Self::FreezeTag => &[93, 91, 94],
            // 482 makes the one battery that a mission's thing is (patch 617).
            Self::Mission => &[93, 91, 482, 94],
            Self::ArtefactHunt => &[93, 91, 481, 94],
            Self::CatchTheBattery => super::catch_battery::RULE_CLASSES,
            Self::ArmsRace => super::arms_race::RULE_CLASSES,
        }
    }

    /// A playable map's `rules`: its [`rule_classes`](Self::rule_classes),
    /// else an error naming them.
    pub fn check_rules(self, rules: &[u16]) -> Result<(), ConfigError> {
        if rules == self.rule_classes() {
            return Ok(());
        }
        Err(ConfigError(format!(
            "its `rules` are {rules:?}: srp reads a mode {self} world's rules as {:?} \
             (srp_validate::world::rules), and would refuse every world of it",
            self.rule_classes()
        )))
    }
}

/// Its `mode.mode`, as the logs have always written it.
impl std::fmt::Display for RuleMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.number().fmt(f)
    }
}

/// The rules a Blackout match plays: the plain battery mode (no chargers).
pub const BLACKOUT_RULES: RuleMode = RuleMode::Batteries;

/// Who plays against whom in a mode ([`RuleMode::sides`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sides {
    /// Two teams, 0 and 1, of the lobby's teams and squads.
    Teams,
    /// Each roster place a side of its own ([`free_for_all_team`]), in no squad: no team chat, the
    /// whole match's radio, one ranking, its top the winners.
    Own,
}

/// How long a spawn at a map's respawn points protects, ms, by who spawns at them ([`RuleMode::sides`]). A side has one time: the
/// longest of its points'. `None`: it has no point.
///
/// A point's time is its `invulnerability_time_ms` in the project's `server_objects.respawn_points`, else its
/// `invulnerability_time`, an int of seconds (the loader 0x2F4580 keeps it in ms, 0x2F462A; a missing key is 0). The first key is
/// skhid's: the client's hook takes it over the second (`client-patches/rust/patches/src/vostok/respawn.rs`,
/// `apply_protection_override`). A spawn at a point makes the damage model's invulnerability end the spawn time plus it, with no
/// fade (0x316E72..0x316E96; `docs/notes/v011e_spawn_protection.md`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpawnProtection {
    /// By team (0, 1). 6 s at every point of the shipped maps.
    Teams([Option<u32>; 2]),
    /// The solo points' ([`SOLO_TEAM`]), the only ones a match of own sides spawns at. 0.5 s on skhid's maps.
    Own(Option<u32>),
}

impl SpawnProtection {
    /// A map of a mode of `sides` whose project has no points, or none known.
    pub const fn none(sides: Sides) -> Self {
        match sides {
            Sides::Teams => Self::Teams([None, None]),
            Sides::Own => Self::Own(None),
        }
    }

    /// Of a project's respawn points.
    fn of_points(sides: Sides, points: &[&ConfigValue]) -> Self {
        let longest = |team: i32| {
            let its = points.iter().filter(|point| point.get("team").and_then(ConfigValue::as_i32) == Some(team));
            its.filter_map(|point| point_protection_ms(point)).max()
        };
        match sides {
            Sides::Teams => Self::Teams([longest(0), longest(1)]),
            Sides::Own => Self::Own(longest(SOLO_TEAM)),
        }
    }

    /// The longest of any side.
    pub fn longest(self) -> Option<u32> {
        match self {
            Self::Teams(by_team) => by_team.into_iter().flatten().max(),
            Self::Own(ms) => ms,
        }
    }
}

/// One respawn point's protection ([`SpawnProtection`]); `None` for a negative time.
fn point_protection_ms(point: &ConfigValue) -> Option<u32> {
    // As the client's hook reads it (`ProtectionMillis::parse`): an integer and nothing else, and not a negative one.
    let of_ms = match point.get("invulnerability_time_ms") {
        Some(ConfigValue::Integer(ms)) => u32::try_from(*ms).ok(),
        _ => None,
    };
    let seconds = point.get("invulnerability_time").and_then(ConfigValue::as_i32).unwrap_or(0);
    of_ms.or_else(|| u32::try_from(seconds).ok().map(|seconds| seconds.saturating_mul(1000)))
}

/// The mode a match is played in, as its map's config says: its rules
/// (`mode.mode`, [`RuleMode`]), or a variant of srp's of them
/// (`mode.srp_variant`, [`VARIANTS`]). A map is one mode: the lobby, the
/// match server and the results know it by the map's `maps_dict` id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GameMode {
    Batteries,
    TimedBatteries,
    TeamDeathmatch,
    Research,
    FreeForAll,
    FreezeTag,
    /// "Protective device: blackout" (`docs/notes/blackout.md`): the rules
    /// of [`BLACKOUT_RULES`], the static info's Blackout entry (exe patch
    /// 65) and its own pay.
    Blackout,
    /// Blackout with supplied faction kits and no teammate markers.
    FactionWars,
    ArtefactHunt,
    CatchTheBattery,
    /// "FFA: Arms Race" (`docs/notes/arms-race.md`).
    ArmsRace,
    /// A mission, on a map no other match is played on ([`MapMode::is_offered`]).
    Mission,
}

/// srp's variants of a config's rules, by `mode.srp_variant`, and the
/// rules each plays.
pub const VARIANTS: [(&str, GameMode); 2] = [
    ("blackout", GameMode::Blackout),
    ("faction_wars", GameMode::FactionWars),
];

impl GameMode {
    /// A config's mode: `None` for rules srp does not play; an error for a
    /// variant srp does not know or one on other rules than its own.
    pub fn of_config(rules: u8, variant: Option<&str>) -> Result<Option<Self>, String> {
        let Some(variant) = variant else {
            return Ok(RuleMode::of_config(rules).map(Self::from));
        };
        match VARIANTS.iter().find(|(name, _)| *name == variant) {
            Some(&(_, mode)) if mode.rules().number() == rules => Ok(Some(mode)),
            Some(&(_, mode)) => Err(format!(
                "`srp_variant` {variant} plays mode {}, not {rules}",
                mode.rules()
            )),
            None => Err(format!("`srp_variant` {variant} is none of srp's")),
        }
    }

    /// The rules it plays.
    pub const fn rules(self) -> RuleMode {
        match self {
            Self::Batteries => RuleMode::Batteries,
            Self::TimedBatteries => RuleMode::TimedBatteries,
            Self::TeamDeathmatch => RuleMode::TeamDeathmatch,
            Self::Research => RuleMode::Research,
            Self::FreeForAll => RuleMode::FreeForAll,
            Self::FreezeTag => RuleMode::FreezeTag,
            Self::Blackout | Self::FactionWars => BLACKOUT_RULES,
            Self::ArtefactHunt => RuleMode::ArtefactHunt,
            Self::CatchTheBattery => RuleMode::CatchTheBattery,
            Self::ArmsRace => RuleMode::ArmsRace,
            Self::Mission => RuleMode::Mission,
        }
    }

    /// Who plays against whom ([`RuleMode::sides`]).
    pub const fn sides(self) -> Sides {
        self.rules().sides()
    }

    /// Its number in the lobby (the rooms' pool, cards and rows, the room
    /// settings' modes left out, `SRP_MATCH_MODES`): its rules', except for the battery variants.
    pub const fn lobby_number(self) -> u8 {
        match self {
            Self::Blackout => 6,
            Self::FactionWars => 21,
            other => other.rules().number(),
        }
    }

    /// The mode of a lobby number.
    pub fn of_lobby_number(number: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|mode| mode.lobby_number() == number)
    }

    /// Every mode.
    pub const ALL: [Self; 12] = [
        Self::Batteries,
        Self::TimedBatteries,
        Self::TeamDeathmatch,
        Self::Research,
        Self::FreeForAll,
        Self::FreezeTag,
        Self::Blackout,
        Self::FactionWars,
        Self::ArtefactHunt,
        Self::CatchTheBattery,
        Self::ArmsRace,
        Self::Mission,
    ];

    /// The notice the hud introduces it with under the match timer, if any
    /// (`docs/notes/mode_introductions.md`): shown in each account's first
    /// three matches of the mode.
    pub const fn notice(self) -> Option<ModeNotice> {
        match self {
            Self::Blackout => Some(ModeNotice::Blackout),
            Self::FactionWars => Some(ModeNotice::FactionWars),
            Self::FreezeTag => Some(ModeNotice::FreezeTag),
            Self::CatchTheBattery => Some(ModeNotice::CatchTheArtifact),
            Self::Batteries
            | Self::TimedBatteries
            | Self::TeamDeathmatch
            | Self::Research
            | Self::FreeForAll
            | Self::ArtefactHunt
            | Self::ArmsRace
            | Self::Mission => None,
        }
    }
}

/// A mode the hud introduces with a notice (`ModeNotice.as`,
/// `docs/notes/mode_introductions.md`), each counted apart for an account:
/// its first three matches of the mode show it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ModeNotice {
    Blackout,
    FactionWars,
    FreezeTag,
    /// Catch the Artifact's (mode 19).
    CatchTheArtifact,
}

impl ModeNotice {
    /// Every one.
    pub const ALL: [Self; 4] = [Self::Blackout, Self::FactionWars, Self::FreezeTag, Self::CatchTheArtifact];

    /// Its name where it is kept (`g26_mode_introductions.mode`), as the
    /// hud names it (`ModeIntroText`).
    pub const fn key(self) -> &'static str {
        match self {
            Self::Blackout => "blackout",
            Self::FactionWars => "faction_wars",
            Self::FreezeTag => "freeze_tag",
            Self::CatchTheArtifact => "catch_artifact",
        }
    }

    /// The one of a [`Self::key`].
    pub fn of_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|mode| mode.key() == key)
    }
}

/// A config's rules with no variant.
impl From<RuleMode> for GameMode {
    fn from(rules: RuleMode) -> Self {
        match rules {
            RuleMode::Batteries => Self::Batteries,
            RuleMode::TimedBatteries => Self::TimedBatteries,
            RuleMode::TeamDeathmatch => Self::TeamDeathmatch,
            RuleMode::Research => Self::Research,
            RuleMode::FreeForAll => Self::FreeForAll,
            RuleMode::FreezeTag => Self::FreezeTag,
            RuleMode::ArtefactHunt => Self::ArtefactHunt,
            RuleMode::CatchTheBattery => Self::CatchTheBattery,
            RuleMode::ArmsRace => Self::ArmsRace,
            RuleMode::Mission => Self::Mission,
        }
    }
}

/// A map a match can be played on ([`MapMode::is_playable`]): made only
/// by [`Self::of`], so whatever holds one need not check it again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MatchMap(&'static MapMode);

impl MatchMap {
    /// A `maps_dict` id, if a match can be played on it.
    pub fn of(map_id: MapId) -> Option<Self> {
        map_mode(map_id).filter(|map| map.is_playable()).map(Self)
    }

    /// The map of a match already played, to read its recording, its replay or its result: one that can be played, or a
    /// retired one ([`MapMode::retired`]), whose files the games still have. No match is made on it: that is
    /// [`Self::of`]'s to give.
    pub fn recorded(map_id: MapId) -> Option<Self> {
        map_mode(map_id).filter(|map| map.has_project).map(Self)
    }

    /// The map played: what the client loads.
    pub fn map(self) -> &'static MapMode {
        self.0
    }

    pub fn mode(self) -> GameMode {
        self.0.mode
    }
}

/// `match_making_params.map_weather_id`.
pub mod weather {
    pub const DAY: u8 = 1;
    pub const RAIN: u8 = 2;
    pub const EVENING: u8 = 3;
    pub const NIGHT: u8 = 4;
    pub const PRERAIN: u8 = 5;

    /// Where a weather stands among a map's weathers in a list: day, evening,
    /// rain, as the stock maps' ids have them, whatever a ported map's ids are.
    pub fn list_place(weather: u8) -> u8 {
        match weather {
            DAY => 0,
            EVENING => 1,
            RAIN => 2,
            other => other,
        }
    }
}

/// One `maps_dict` id and its `gameplay/game_modes/` config, with what the
/// server reads of its project. A parameter the config lacks is 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapMode {
    /// The `maps_dict` id ([`MapId`]).
    pub id: MapId,
    /// `cfg_mode_name`, the file under `gameplay/game_modes/`.
    pub config: &'static str,
    /// `mode.name`.
    pub name: &'static str,
    /// `mode.mode` and srp's `mode.srp_variant` ([`GameMode::of_config`]).
    pub mode: GameMode,
    /// `match_making_params.map_id`: the map, whatever the weather and mode
    /// (`level_0N` is N; the test maps are 88). A number of the data's.
    pub level: u8,
    /// `match_making_params.map_weather_id` ([`weather`]).
    pub weather: u8,
    /// `match_making_params.map_name`: the project under `projects/`.
    pub project: &'static str,
    /// The build its scene comes from ([`Build::of`]).
    pub build: Build,
    /// Whether the game data has that project's `client_project`.
    pub has_project: bool,
    /// Its config says it is played no more, though the players keep its files (srp's `mode.srp_retired`; the owner,
    /// 2026-12-26, of Military Warehouses: "let's make it so military warehouses are not anywhere, it is gone, just
    /// files are left"). Nothing offers it or makes a match on it ([`Self::is_playable`]). Its row stays in `maps_dict`,
    /// so the matches played on it keep their map's name and their recordings read ([`MatchMap::recorded`]).
    pub retired: bool,
    /// `ui.loading_screen_id` and `ui.icon`.
    pub loading_screen_id: u8,
    pub icon: u8,
    /// `ui.map_name` and `ui.mode_name`: the keys of the map's and the
    /// mode's names in the game's localizations (`st_level_01_name`,
    /// `st_mode_04_name`; [`super::localization`]).
    pub map_name_key: &'static str,
    pub mode_name_key: &'static str,
    /// `rules`: the rule resource classes the client loads (Research's
    /// own is 480, over a byte).
    pub rules: &'static [u16],
    /// Seconds a match lasts.
    pub match_time: u32,
    pub wait_time: u32,
    /// Seconds of countdown before the match starts.
    pub countdown_time: u32,
    /// The share of the roster that must be in before the countdown.
    pub wait_player_percent: f32,
    /// Seconds from a death to the respawn.
    pub respawn_time: u32,
    /// Modes 2 and 3: the batteries that win.
    pub victory_items_count: u32,
    /// Mode 3: seconds between batteries, give or take the variation, and
    /// the charging stations in play.
    pub vi_spawn_time: u32,
    pub vi_spawn_variation: u32,
    pub spawn_points_count: u32,
    /// Mode 4: a team's tickets.
    pub tickets_count: u32,
    /// Mode 5: the points that win (`resources_count`, 100).
    pub resources_count: u32,
    /// A free-for-all: the kills that win (`kills_to_win`, 30).
    pub kills_to_win: u32,
    /// What an open room's card on a free-for-all plays (srp's `mode.srp_twists_only`, refused on
    /// another mode's config): the plain mode or any version, any but the plain mode (`true`, a
    /// twist or Catch the Battery; the owner,
    /// 2026-11-22, of Military Warehouses: "should not be playable on general ffa, only ffa: racket
    /// and other variants"), or one twist alone (its name, `"racket"`; the owner, 2026-11-27, of
    /// Station: "make it racket only"). An open room's card on it draws so
    /// ([`super::twist::deal`]), and one of a private room with bots; a private room of players alone plays it plain, as
    /// its every free-for-all (the owner, 2026-11-27: "fine for pub lobbies, not for private ones").
    pub open_play: OpenPlay,
    /// Artifact Hunt: its rule's parameters, as the game's rule reads them
    /// from the same config ([`artefact_hunt_params`]). Some exactly when
    /// `mode` is [`GameMode::ArtefactHunt`].
    pub artefact_hunt: Option<&'static artefact_hunt_rule::Params>,
    /// Artifact Hunt: what the artefact adds to its carrier's movement speed factor, a term beside his kit's own (-0.2), as the exe
    /// patch reads it from the same config ([`artefact_carrier_movement`]). Some exactly when `artefact_hunt` is.
    pub artefact_carrier_movement: Option<f32>,
    /// Catch the Battery: its rule's parameters, as its cook reads them from the same config
    /// ([`super::catch_battery::params_of_mode`]). Some exactly when `mode` is
    /// [`GameMode::CatchTheBattery`].
    pub catch_battery: Option<&'static super::catch_battery::Params>,
    /// Research: its rule's parameters and units, as the game's rule reads them from the same config
    /// ([`research_params`], `research_rule::Params::parse`). Some exactly when `mode` is [`GameMode::Research`].
    pub research: Option<&'static research_rule::Params>,
    /// The shooting range's stations, from the project's `server_objects.patrol_graphs`
    /// ([`super::shooting_range`]): what a range match on it plays; a project with no graph has none. Nothing else reads
    /// them.
    pub shooting_range: MapStations,
    /// How many respawn points the project has: every entry of its
    /// `server_objects.respawn_points`, whatever its team or layer, is
    /// loaded (`player_respawn_rule_cook` 0x2C6910), so this is how many
    /// pairs of bytes the respawn rule writes into a snapshot
    /// (snapshot_rules.md §2.3). PROVEN (code and data). 0 without a
    /// project.
    pub respawn_points: usize,
    /// The spawn protection those points give.
    pub spawn_protection: SpawnProtection,
    /// Of the respawn points, the team-2 points: a free-for-all's (its exe patch spawns
    /// its players there and nowhere else).
    pub solo_respawn_points: usize,
    /// Modes 2 and 3: whose the two battery containers are, by container
    /// id: `victory_items_containers[..].team` of the project by its `id`.
    /// PROVEN (data). A battery's container id in a snapshot is this id,
    /// not the team. `None` in modes 4 and 5 and without a project.
    pub container_teams: Option<[u8; 2]>,
    /// The map's objects a world saves, in the game's order
    /// ([`world_objects`]): what the server reads an uploaded world's game
    /// objects with. None without a project.
    pub world_objects: &'static Map<'static>,
}

impl MapMode {
    /// Whether a match can be played on it: on a map whose project the
    /// game data has and which is not retired. Its config is there and of a
    /// mode srp plays, or it would have no row.
    pub fn is_playable(&self) -> bool {
        self.has_project && !self.retired
    }

    /// Whether it is a shooting range's map: its project has patrol graphs ([`Self::shooting_range`], read as
    /// stations or refused). Only a range match is played on it ([`range_map`]).
    pub fn is_range(&self) -> bool {
        !matches!(self.shooting_range, MapStations::None)
    }

    /// What a match on it is beyond its mode by the map alone: a shooting range on a range's map
    /// (its weapon desk), no more on any other.
    pub fn beyond_mode(&self) -> OptionsBeyond {
        if self.is_range() { OptionsBeyond::Range } else { OptionsBeyond::Plain }
    }

    /// Whether a match of its mode can be played on it: the pools', rooms', votes' and bots' maps. A shooting range's and
    /// a mission's are none of them: the one place they are kept out of everything else.
    pub fn is_offered(&self) -> bool {
        self.is_playable() && !self.is_range() && self.mode != GameMode::Mission
    }

    /// One of the STALKER maps (`stalker-maps.md`): its project a `v010b_` port (Clear Sky's
    /// mp_bath, mp_military_1, mp_training_camp and mp_rembasa, the SoC Station and Depository),
    /// in every mode.
    pub fn is_stalker(&self) -> bool {
        self.build == Build::Stalker
    }

    /// The map it is a version of ([`Place::of`]).
    pub fn place(&self) -> Place {
        Place::of(self.project, self.level)
    }
}

/// The map a `maps_dict` id is played on, whatever its weather, mode, lighting and build (the
/// owner, 2026-11-26: "Rudnya maps of different versions all count like a single Rudnya", and so
/// every map's versions): what a room's vote shows once at the most. Read from the game data, the
/// project's folder (`match_making_params.map_name`), as artefact-hunt-maps@3 reads it: Survarium's
/// own levels are `level_MM` in every build, a port's folder is its donor build's name and the
/// level's (`v069d_level_01` and `v021d_level_01` are Rudnya, `level_01`; `v011e_level_03` and
/// `v021d_level_03` Vostok Radar Station, `level_03`; `v044a_level_09` London, `level_09`, as
/// the native-named London (v0.32) is).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Place {
    /// Survarium's level `MM` (`level_MM`), in whichever build or weather.
    Level(u8),
    /// A map that is no version of one of Survarium's levels (the STALKER maps,
    /// `v010b_cs_mp_bath`): its own `match_making_params.map_id`.
    Own(u8),
}

impl Place {
    /// The place of a config whose project is `project` (`<folder>/<variant>`) and whose
    /// `match_making_params.map_id` is `map_id`: [`Place::Level`] when the folder is `level_MM`
    /// or a build's name and `level_MM` (`v069d_level_01`), else [`Place::Own`].
    pub fn of(project: &str, map_id: u8) -> Self {
        let folder = project.split_once('/').map_or(project, |(folder, _)| folder);
        let level = match folder.split_once('_') {
            Some((prefix, rest)) if reads_as_a_build(prefix) => rest,
            _ => folder,
        };
        // an early build's weather has a folder of its own, `level_MM_evn` or `level_MM_rain`
        // (0.11e's `level_03_evn`; `v011w_level_03_evn` ported)
        let level = level.strip_suffix("_evn").or_else(|| level.strip_suffix("_rain")).unwrap_or(level);
        level
            .strip_prefix("level_")
            .filter(|number| number.len() == 2 && number.bytes().all(|b| b.is_ascii_digit()))
            .and_then(|number| number.parse().ok())
            .map_or(Self::Own(map_id), Self::Level)
    }
}

/// The build a map's scene comes from, in the order lists show them (the owner,
/// 2026-11-19: 0.26 maps, 0.11, 0.21, 0.69, the STALKER maps; 2026-11-20: the two
/// Londons, 0.32's and 0.42's rework, after the 0.21 maps).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Build {
    V026,
    V011,
    V021,
    V032,
    V042,
    V069,
    Stalker,
}

impl Build {
    /// The build a tag names: a ported project's prefix, its donor build
    /// (`v021d_level_03`), or a config's `srp_build`, the build its map's
    /// name shows (`v032`: "London (v0.32)").
    fn of_tag(tag: &str) -> Option<Self> {
        match tag {
            "v011e" => Some(Self::V011),
            "v021d" => Some(Self::V021),
            "v032" => Some(Self::V032),
            "v042" => Some(Self::V042),
            "v069d" => Some(Self::V069),
            "v010b" => Some(Self::Stalker),
            _ => None,
        }
    }

    /// A config's build: its `mode.srp_build` (`modes.tsv`'s `build`) where
    /// it has one, whatever its project is called (London's projects keep the
    /// native `level_09`; the reworked London's prefix is its donor's, a
    /// later build than the 0.42 it is listed as); else its project's prefix.
    /// A project with no build's prefix is 0.26g's; a prefix that reads as a
    /// build (`v044a_`) and is none of these needs the config's `srp_build`.
    pub fn of(srp_build: Option<&str>, project: &str) -> Result<Self, ConfigError> {
        let none_of = |what: &str, tag: &str| {
            ConfigError(format!("{what} {tag} of {project} is none of srp's builds"))
        };
        if let Some(tag) = srp_build {
            return Self::of_tag(tag).ok_or_else(|| none_of("`srp_build`", tag));
        }
        match project.split_once('_') {
            Some((prefix, _)) if reads_as_a_build(prefix) => Self::of_tag(prefix)
                .ok_or_else(|| none_of("without an `srp_build`, the prefix", prefix)),
            _ => Ok(Self::V026),
        }
    }
}

/// Whether a project's prefix is a build's name (`v021d`), not a level's own
/// (`level`).
fn reads_as_a_build(prefix: &str) -> bool {
    prefix
        .strip_prefix('v')
        .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
}

/// A number of a game mode config; a missing one is 0.
fn int<T: TryFrom<i32>>(table: Option<&ConfigValue>, key: &str) -> Result<T, ConfigError> {
    let number = match table.and_then(|table| table.get(key)) {
        None => 0,
        Some(value) => value
            .as_i32()
            .ok_or_else(|| ConfigError(format!("`{key}` is not a number")))?,
    };
    T::try_from(number).map_err(|_| ConfigError(format!("`{key}` = {number} is out of range")))
}

/// Artifact Hunt's rule parameters from its mode config (`mode`), as the
/// game's rule reads them (`artefact_hunt.md`, "Data"): `parameters`' whole
/// seconds and `score` as ints; `artefact_hunt.spawners[].position`,
/// `artefact_hunt.bases[] {team, position, shapes[] {type, position, axis_x,
/// axis_y, axis_z, half}}` and `artefact_hunt.item`'s `drop_lift` and
/// `usable_radius` in their own types (ints, float3s, floats). A key of
/// another type, or values [`artefact_hunt_rule::Params::parse`] refuses,
/// stop the data: the game would stop on the same config, or read another
/// number from it.
pub fn artefact_hunt_params(
    mode: &ConfigValue,
) -> Result<artefact_hunt_rule::Params, ConfigError> {
    use artefact_hunt_rule::{BaseDef, ParamError, Params, RawParams, RawShape, Spawner};
    let parameters = mode.req("parameters")?;
    let seconds = |key: &str| -> Result<u32, ConfigError> {
        match parameters.get(key) {
            Some(ConfigValue::Integer(value)) => u32::try_from(*value)
                .map_err(|_| ConfigError(format!("`parameters.{key}` = {value} is below 0"))),
            Some(_) => Err(ConfigError(format!("`parameters.{key}` is not an int"))),
            None => Err(ConfigError(format!("missing key `parameters.{key}`"))),
        }
    };
    let hunt = mode.req("artefact_hunt")?;
    let float3 = |table: &ConfigValue, key: &str, what: &str| match table.get(key) {
        Some(ConfigValue::Float3(value)) => Ok(*value),
        _ => Err(ConfigError(format!("{what}'s `{key}` is not a float3"))),
    };
    let item = hunt.req("item")?;
    let float = |key: &str| match item.get(key) {
        Some(ConfigValue::Float(value)) => Ok(*value),
        _ => Err(ConfigError(format!("`artefact_hunt.item.{key}` is not a float"))),
    };
    let (drop_lift, usable_radius) = (float("drop_lift")?, float("usable_radius")?);
    let raw = RawParams {
        match_time: seconds("match_time")?,
        time_needed_to_continue_match: seconds("time_needed_to_continue_match")?,
        draw_additional_time: seconds("draw_additional_time")?,
        time_before_new_round: seconds("time_before_new_round")?,
        round_countdown_time: seconds("round_countdown_time")?,
        score: seconds("score")?,
        respawn_time: seconds("respawn_time")?,
        vi_spawn_time: seconds("vi_spawn_time")?,
        vi_spawn_variation: seconds("vi_spawn_variation")?,
        vi_not_picked_ttl: seconds("vi_not_picked_ttl")?,
        vi_dropped_ttl: seconds("vi_dropped_ttl")?,
        drop_lift,
        usable_radius,
    };
    let int = |table: &ConfigValue, key: &str, what: &str| match table.get(key) {
        Some(ConfigValue::Integer(value)) => u32::try_from(*value)
            .map_err(|_| ConfigError(format!("{what}'s `{key}` is {value}"))),
        _ => Err(ConfigError(format!("{what}'s `{key}` is not an int"))),
    };
    let spawners = hunt
        .req("spawners")?
        .children()
        .into_iter()
        .map(|spawner| Ok(Spawner { position: float3(spawner, "position", "a spawner")? }))
        .collect::<Result<Vec<_>, ConfigError>>()?;
    let shapes = hunt
        .req("bases")?
        .children()
        .into_iter()
        .map(|base| {
            base.req("shapes")?
                .children()
                .into_iter()
                .map(|shape| {
                    let what = "a base's shape";
                    Ok(RawShape {
                        kind: int(shape, "type", what)?,
                        position: float3(shape, "position", what)?,
                        axes: [
                            float3(shape, "axis_x", what)?,
                            float3(shape, "axis_y", what)?,
                            float3(shape, "axis_z", what)?,
                        ],
                        half: float3(shape, "half", what)?,
                    })
                })
                .collect::<Result<Vec<_>, ConfigError>>()
        })
        .collect::<Result<Vec<_>, ConfigError>>()?;
    let bases = hunt
        .req("bases")?
        .children()
        .into_iter()
        .zip(&shapes)
        .map(|(base, shapes)| {
            Ok(BaseDef {
                team: int(base, "team", "a base")?,
                position: float3(base, "position", "a base")?,
                shapes,
            })
        })
        .collect::<Result<Vec<_>, ConfigError>>()?;
    Params::parse(&raw, &spawners, &bases).map_err(|error| {
        let key = match error {
            ParamError::MatchTime => "parameters.match_time",
            ParamError::TimeNeededToContinueMatch => "parameters.time_needed_to_continue_match",
            ParamError::DrawAdditionalTime => "parameters.draw_additional_time",
            ParamError::TimeBeforeNewRound => "parameters.time_before_new_round",
            ParamError::RoundCountdownTime => "parameters.round_countdown_time",
            ParamError::Score => "parameters.score",
            ParamError::RespawnTime => "parameters.respawn_time",
            ParamError::ViSpawnTime => "parameters.vi_spawn_time",
            ParamError::ViNotPickedTtl => "parameters.vi_not_picked_ttl",
            ParamError::ViDroppedTtl => "parameters.vi_dropped_ttl",
            ParamError::DropLift => "artefact_hunt.item.drop_lift",
            ParamError::UsableRadius => "artefact_hunt.item.usable_radius",
            ParamError::Spawners => "artefact_hunt.spawners",
            ParamError::Bases => "artefact_hunt.bases",
        };
        ConfigError(format!("Artifact Hunt's rule refuses its `{key}`"))
    })
}

/// Artifact Hunt's `artefact_hunt.item.movement_speed_modifier` from its mode config (`mode`), a finite number as the exe patch asks
/// (`artefact_hunt.md`, "The carrier").
fn artefact_carrier_movement(mode: &ConfigValue) -> Result<f32, ConfigError> {
    let term = mode.req("artefact_hunt")?.req("item")?.req("movement_speed_modifier")?.as_f32();
    term.filter(|term| term.is_finite())
        .ok_or_else(|| ConfigError("`artefact_hunt.item.movement_speed_modifier` is not a finite number".into()))
}

/// Research's rule parameters and units from its mode config (`mode`), as the game's rule reads them (exe patch 53,
/// `research_arena`'s `read_params`; `research_mode.md`, "Data"): `parameters`' `capture_time_in_s`,
/// `resource_per_s` and `capture_zones` lists, `resources_count`, `restore_multiplier`, srp's optional
/// `capture_award`, `capture_reach` and `capture_half_height`, each number an int or a float as the game reads it
/// (an int as a float), every position and axis a float3. A key of another type, or values
/// [`research_rule::Params::parse`] refuses, stop the data: the game would not play that config.
pub fn research_params(mode: &ConfigValue) -> Result<research_rule::Params, ConfigError> {
    use research_rule::{
        MAX_CAPTURE, MAX_OWNED, MAX_SHAPES, MAX_ZONES, ParamError, Params, RawList, RawParams, RawShape, RawZone,
    };
    let parameters = mode.req("parameters")?;
    let number = |table: &ConfigValue, key: &str, what: &str| match table.get(key) {
        Some(value) => value.as_f32().ok_or_else(|| ConfigError(format!("{what}'s `{key}` is not a number"))),
        None => Err(ConfigError(format!("{what} has no `{key}`"))),
    };
    let optional = |key: &str| match parameters.get(key) {
        None => Ok(None),
        Some(value) => {
            value.as_f32().map(Some).ok_or_else(|| ConfigError(format!("`parameters.{key}` is not a number")))
        }
    };
    let float3 = |table: &ConfigValue, key: &str, what: &str| match table.get(key) {
        Some(ConfigValue::Float3(value)) => Ok(*value),
        _ => Err(ConfigError(format!("{what}'s `{key}` is not a float3"))),
    };
    fn list<'a>(table: &'a ConfigValue, key: &str, what: &str) -> Result<&'a [ConfigValue], ConfigError> {
        match table.get(key) {
            Some(ConfigValue::Indexed(items)) => Ok(items),
            _ => Err(ConfigError(format!("{what}'s `{key}` is not a list"))),
        }
    }
    // A list of numbers: each entry an int or a float.
    fn numbers<const N: usize>(items: &[ConfigValue], key: &str) -> Result<RawList<f32, N>, ConfigError> {
        let mut bad = None;
        let raw = RawList::read(items.len(), 0.0, |i| {
            items[i].as_f32().unwrap_or_else(|| {
                bad = Some(i);
                0.0
            })
        });
        match bad {
            Some(i) => Err(ConfigError(format!("`parameters.{key}[{i}]` is not a number"))),
            None => Ok(raw),
        }
    }
    let what = "`parameters`";
    let zones = list(parameters, "capture_zones", what)?;
    let mut read = [RawZone::NONE; MAX_ZONES];
    for (zone, slot) in zones.iter().zip(read.iter_mut()) {
        let shapes = list(zone, "shapes", "a unit")?;
        let mut raw_shapes = [RawShape::NONE; MAX_SHAPES];
        for (shape, raw) in shapes.iter().zip(raw_shapes.iter_mut()) {
            let what = "a unit's shape";
            *raw = RawShape {
                kind: number(shape, "type", what)?,
                position: float3(shape, "position", what)?,
                axes: [float3(shape, "axis_x", what)?, float3(shape, "axis_y", what)?, float3(shape, "axis_z", what)?],
                half: float3(shape, "half", what)?,
            };
        }
        *slot = RawZone {
            cp_id: number(zone, "cp_id", "a unit")?,
            position: float3(zone, "position", "a unit")?,
            shapes: RawList::read(shapes.len(), RawShape::NONE, |i| raw_shapes[i]),
        };
    }
    let raw = RawParams {
        capture_time_in_s: numbers::<MAX_CAPTURE>(list(parameters, "capture_time_in_s", what)?, "capture_time_in_s")?,
        resource_per_s: numbers::<MAX_OWNED>(list(parameters, "resource_per_s", what)?, "resource_per_s")?,
        resources_count: number(parameters, "resources_count", what)?,
        restore_multiplier: number(parameters, "restore_multiplier", what)?,
        capture_award: optional("capture_award")?,
        capture_reach: optional("capture_reach")?,
        capture_half_height: optional("capture_half_height")?,
        capture_zones: RawList::read(zones.len(), RawZone::NONE, |i| read[i]),
    };
    Params::parse(&raw).map_err(|error| {
        ConfigError(match error {
            ParamError::Zones => format!("Research's rule refuses its `parameters.capture_zones`: 1 to {MAX_ZONES} units"),
            ParamError::Shapes { zone } => {
                format!("Research's rule refuses unit {zone}'s `shapes`: 1 to {MAX_SHAPES} shapes")
            }
            ParamError::ShapeKind { zone, shape } => {
                format!("Research's rule refuses unit {zone}'s shape {shape}: its `type` is none of 0, 1, 2")
            }
            ParamError::Values => "Research's rule cannot play its `parameters`' numbers".to_owned(),
        })
    })
}

fn leak_str(text: &str) -> &'static str {
    Box::leak(text.to_owned().into_boxed_str())
}

/// What the server reads of a project (its `client_project`, or the
/// server data's cut of it: [`resources_db::server::objects_of`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProjectObjects {
    /// [`MapMode::respawn_points`].
    pub respawn_points: usize,
    /// [`MapMode::shooting_range`].
    pub shooting_range: MapStations,
    /// [`MapMode::spawn_protection`].
    pub spawn_protection: SpawnProtection,
    /// [`MapMode::solo_respawn_points`].
    pub solo_respawn_points: usize,
    /// The battery containers' teams by container id, if the project has
    /// containers ([`MapMode::container_teams`]).
    pub container_teams: Option<[u8; 2]>,
    /// [`MapMode::world_objects`].
    pub world_objects: &'static Map<'static>,
}

impl ProjectObjects {
    /// The respawn points and the battery containers of the project
    /// `project`, a parsed `client_project`. Containers there must be two,
    /// ids 0 and 1, of teams 0 and 1, one each: the gather rules and the
    /// scores know no other.
    /// `mode`: the containers are read (and must be one of each
    /// team) only for a mode that has batteries; a Team Deathmatch or
    /// Research project copied from a batteries one may keep containers it
    /// never uses. And the spawn protection is that of the points its sides spawn at.
    pub fn from_project(
        project: &ConfigValue,
        mode: RuleMode,
        data: &GameData,
        dictionary: &Dictionary,
    ) -> Result<Self, ConfigError> {
        let objects = project.get("server_objects");
        let points = objects
            .and_then(|objects| objects.get("respawn_points"))
            .map(ConfigValue::children)
            .unwrap_or_default();
        let respawn_points = points.len();
        let solo_respawn_points = points
            .iter()
            .filter(|point| point.get("team").and_then(ConfigValue::as_i32) == Some(SOLO_TEAM))
            .count();
        let containers = objects
            .filter(|_| mode.has_batteries())
            .and_then(|objects| objects.get("victory_items_containers"))
            .map(ConfigValue::children)
            .unwrap_or_default();
        let container_teams = if containers.is_empty() {
            None
        } else {
            let mut teams: [Option<u8>; 2] = [None, None];
            for container in &containers {
                let id = container.i32_at("id")?;
                let team = container.i32_at("team")?;
                let place = usize::try_from(id)
                    .ok()
                    .filter(|&id| id < 2)
                    .ok_or_else(|| ConfigError(format!("a battery container has id {id}")))?;
                if !(0..2).contains(&team) {
                    return Err(ConfigError(format!(
                        "battery container {id} is of team {team}"
                    )));
                }
                if teams[place].replace(team as u8).is_some() {
                    return Err(ConfigError(format!("two battery containers have id {id}")));
                }
            }
            match teams {
                [Some(first), Some(second)] if first != second => Some([first, second]),
                _ => {
                    return Err(ConfigError(format!(
                        "the battery containers are not one of each team: {teams:?}"
                    )));
                }
            }
        };
        Ok(Self {
            respawn_points,
            shooting_range: MapStations::of_server_objects(objects),
            spawn_protection: SpawnProtection::of_points(mode.sides(), &points),
            solo_respawn_points,
            container_teams,
            world_objects: world_objects(project, data, dictionary)?,
        })
    }
}

/// A project of no objects a world saves.
pub static NO_WORLD_OBJECTS: Map<'static> = Map {
    damage_zones: 0,
    resupply_zones: 0,
    anomalies: &[],
};

/// The objects a world of the project saves after its places' grenades and
/// traps, in the game's order (`srp_validate::world::objects`): its
/// `client_objects`' damage zones that no anomaly's group names, its
/// resupply zones and its anomalies, each kind in the project's order
/// (`simple_game_project::insert` 0x285750). An anomaly with
/// `artefacts_enabled` has its `artefact_containers` and `artefacts[].count`
/// artefacts; its `states` are in the game's order: the order of
/// `generic_anomaly_core::resolve_links` 0x33C590, an insertion sort with
/// `state_prio` 0x33C400 ([`state_before`]; the sort the game takes for at
/// most 16 states, and a project has at most 7). An artefact saves its
/// amount as a stack's u16 (`inventory_item::deserialize` 0x2FFF10 by the
/// dictionary's `is_stack`, as every map's are), at most its item's uses
/// (`data.amount`, `srp_validate::world::Uses`), and an active one what its
/// item's core saves (`data.type`, [`ItemClass::Artefact`]): one of no stack
/// or of no artefact's class stops the data. Leaked: the rows live as long as
/// the process.
pub fn world_objects(
    project: &ConfigValue,
    data: &GameData,
    dictionary: &Dictionary,
) -> Result<&'static Map<'static>, ConfigError> {
    let objects = project
        .get(resources_db::server::CLIENT_OBJECTS)
        .map(ConfigValue::children)
        .unwrap_or_default();
    let of = |kind: &'static str| {
        objects.iter().copied().filter(move |object| {
            object.get("game_object_type").and_then(ConfigValue::as_str) == Some(kind)
        })
    };
    let flag = |table: &ConfigValue, key: &str| -> Result<bool, ConfigError> {
        match table.get(key) {
            None => Ok(false),
            Some(value) => value
                .as_bool()
                .ok_or_else(|| ConfigError(format!("`{key}` is not a bool"))),
        }
    };
    let mut driven = std::collections::BTreeSet::new();
    let mut anomalies = Vec::new();
    for anomaly in of("generic_anomaly_core") {
        let name = anomaly.get("name").and_then(ConfigValue::as_str).unwrap_or("");
        let mut states = Vec::new();
        for state in anomaly.get("states").map(ConfigValue::children).unwrap_or_default() {
            let mut groups = Vec::new();
            for group in state.get("groups").map(ConfigValue::children).unwrap_or_default() {
                let zones = group.get("zones").map(ConfigValue::children).unwrap_or_default();
                for zone in &zones {
                    let zone = zone.as_str().ok_or_else(|| {
                        ConfigError(format!("anomaly {name}: a group's zone is not a name"))
                    })?;
                    driven.insert(zone);
                }
                let zones = zones.len();
                groups.push(if flag(group, "keep_all_zones_active")? {
                    Group::KeepAll { zones }
                } else {
                    Group::Switched { zones }
                });
            }
            let order = StateOrder {
                select_priority: int(Some(state), "select_priority")?,
                energy_threshold: int(Some(state), "energy_threshold")?,
                shoot_trigger: flag(state, "shoot_trigger")?,
                zone_activity_trigger: flag(state, "zone_activity_trigger")?,
            };
            states.push((order, State { groups: Box::leak(groups.into_boxed_slice()) }));
        }
        if states.len() > MAX_SORTED_STATES {
            return Err(ConfigError(format!(
                "anomaly {name} has {} states: the game sorts more than {MAX_SORTED_STATES} \
                 otherwise, which srp does not know",
                states.len()
            )));
        }
        insertion_sort(&mut states);
        let artefacts = if flag(anomaly, "artefacts_enabled")? {
            let mut artefacts = Vec::new();
            for artefact in anomaly.get("artefacts").map(ConfigValue::children).unwrap_or_default() {
                let dict_id: u16 = int(Some(artefact), "dict_id")?;
                let item = dictionary.item(dict_id).filter(|item| item.is_stack).ok_or_else(|| {
                    ConfigError(format!(
                        "anomaly {name}: artefact {dict_id} is no stack of the dictionary"
                    ))
                })?;
                let config = super::game_data::config(data, &item.cfg_name)
                    .map_err(|cause| ConfigError(cause.0))?
                    .ok_or_else(|| {
                        ConfigError(format!("anomaly {name}: artefact {dict_id} has no config"))
                    })?;
                let ItemClass::Artefact(core) = ItemClass::from_config(&config)? else {
                    return Err(ConfigError(format!(
                        "anomaly {name}: item {dict_id} is no artefact"
                    )));
                };
                // Its uses, which bound an artefact's amount (`Uses`): the game
                // reads `data.amount` as a 32-bit int (0x3130B9). An item without
                // the key has no defined uses (the config's `operator[]` 0xF6B10
                // has no end check: the game reads past the table), so it stops
                // the data; every live artefact has it (-1).
                let data = config.get("data");
                if data.and_then(|data| data.get("amount")).is_none() {
                    return Err(ConfigError(format!(
                        "anomaly {name}: artefact {dict_id} has no `data.amount`, which the \
                         game would read past its config"
                    )));
                }
                let uses = Uses::of_amount(int(data, "amount")?);
                let count = int::<usize>(Some(artefact), "count")?;
                artefacts.extend(std::iter::repeat_n(ArtefactItem { core, uses }, count));
            }
            // The game identifies Keeper by a nonempty pool with no containers.
            // All six kinds also occur in ordinary map anomalies.
            let containers = anomaly.get("artefact_containers").map_or(0, |list| list.children().len());
            let keeper = anomaly.get("full_name").and_then(ConfigValue::as_str) == Some("srp/artefact_keeper/pool");
            if keeper && containers != 0 {
                return Err(ConfigError("the Keeper pool must have no artefact containers".into()));
            }
            if !keeper && containers == 0 && !artefacts.is_empty() {
                return Err(ConfigError(format!("anomaly {name}: a pool without containers would act as Keeper")));
            }
            Some(Artefacts {
                containers,
                artefacts: Box::leak(artefacts.into_boxed_slice()),
            })
        } else {
            None
        };
        let states: Vec<State> = states.into_iter().map(|(_, state)| state).collect();
        anomalies.push(Anomaly {
            artefacts,
            states: Box::leak(states.into_boxed_slice()),
        });
    }
    let damage_zones = of("damage_zone")
        .filter(|zone| {
            let name = zone.get("full_name").and_then(ConfigValue::as_str).unwrap_or("");
            !driven.contains(name)
        })
        .count();
    if damage_zones == 0 && anomalies.is_empty() && of("resupply_zone").next().is_none() {
        return Ok(&NO_WORLD_OBJECTS);
    }
    let map = Map {
        damage_zones,
        resupply_zones: of("resupply_zone").count(),
        anomalies: Box::leak(anomalies.into_boxed_slice()),
    };
    if map.artefacts() > WORLD_ARTEFACTS {
        return Err(ConfigError(format!("{} artefacts exceed the world's capacity of {WORLD_ARTEFACTS}", map.artefacts())));
    }
    Ok(Box::leak(Box::new(map)))
}

/// A world's game objects when nothing in them was touched, as a game
/// saves them at its start: each of `held` (the places' grenades and
/// traps, `srp_validate::world::Objects`) one 0 byte (`grenade_core::
/// serialize` 0x303DA0, `booby_trap_core::serialize` 0x3052E0), then the
/// map's: a damage zone's 5 bytes, a resupply zone with no user, an
/// anomaly with nothing pending, no energy, no state, and its containers
/// empty and its artefacts free. For tests and scripted games.
pub fn untouched_objects(held: impl IntoIterator<Item = Held>, map: &Map) -> Vec<u8> {
    let mut bytes: Vec<u8> = held.into_iter().map(|_| 0).collect();
    bytes.extend(std::iter::repeat_n(0, map.damage_zones * 5 + map.resupply_zones));
    for anomaly in map.anomalies {
        if anomaly.artefacts.is_some() {
            bytes.push(0);
        }
        bytes.extend(0f32.to_le_bytes());
        bytes.push(0xFF);
        bytes.extend([0; 5]);
        if let Some(artefacts) = anomaly.artefacts {
            for _ in 0..artefacts.containers {
                bytes.extend([0, 0xFF, 0, 0, 0, 0]);
            }
            for item in artefacts.artefacts {
                bytes.extend([0, 0, 0xFF, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
                item.core.untouched_own(&mut bytes);
            }
        }
    }
    bytes
}

/// The game sorts an anomaly's states by insertion up to this many
/// (STLport's threshold of 0x40 bytes of four-byte pointers, 0x33C6C1).
const MAX_SORTED_STATES: usize = 16;

/// What `state_prio` 0x33C400 compares of a state.
#[derive(Clone, Copy, Debug)]
struct StateOrder {
    select_priority: i32,
    energy_threshold: i32,
    shoot_trigger: bool,
    zone_activity_trigger: bool,
}

/// `state_prio(a, b)` 0x33C400: whether `a` goes before `b`. The higher
/// priority first, then the higher energy threshold; at a tie of both,
/// `a`'s shoot trigger when the two differ, else `a`'s zone activity
/// trigger (so not a strict order: kept exactly).
fn state_before(a: &StateOrder, b: &StateOrder) -> bool {
    if a.select_priority != b.select_priority {
        a.select_priority > b.select_priority
    } else if a.energy_threshold != b.energy_threshold {
        a.energy_threshold > b.energy_threshold
    } else if a.shoot_trigger != b.shoot_trigger {
        a.shoot_trigger
    } else {
        a.zone_activity_trigger
    }
}

/// STLport's `__insertion_sort` with [`state_before`]: an element before
/// the first goes to the front, any other moves down while it goes before
/// the one ahead of it (`__unguarded_linear_insert`).
fn insertion_sort<T>(states: &mut [(StateOrder, T)]) {
    for next in 1..states.len() {
        if state_before(&states[next].0, &states[0].0) {
            states[..=next].rotate_right(1);
        } else {
            let mut at = next;
            // It stops at 1 at the latest: it does not go before the first.
            while state_before(&states[at].0, &states[at - 1].0) {
                states.swap(at, at - 1);
                at -= 1;
            }
        }
    }
}

/// A config's `mode.srp_retired` ([`MapMode::retired`]): `false` without the key.
fn retired(mode: &ConfigValue) -> Result<bool, ConfigError> {
    mode.get("srp_retired").map_or(Ok(false), |value| {
        value.as_bool().ok_or_else(|| ConfigError("`srp_retired` is not a bool".into()))
    })
}

impl MapMode {
    /// The row of a `maps_dict` id's config (`gameplay/game_modes/`
    /// `cfg_mode_name`) and what the server reads of its project, if the
    /// data has the project ([`ProjectObjects::from_project`]). An id with
    /// its project, a retired one too, must have a respawn point, one of
    /// modes 2 and 3 the two teams' battery containers, and one of mode 5
    /// the points that win; a config of a mode srp does not play has none
    /// (`None`). The strings are leaked: the rows live as long as the
    /// process.
    pub fn from_config(
        id: MapId,
        cfg_mode_name: &str,
        config: &ConfigValue,
        project: Option<&ConfigValue>,
        data: &GameData,
        dictionary: &Dictionary,
    ) -> Result<Option<Self>, ConfigError> {
        let mode = config.req("mode")?;
        let p = mode.get("parameters");
        let making = mode.get("match_making_params");
        let ui = mode.get("ui");
        let text = |table: Option<&ConfigValue>, key: &str| -> Result<&'static str, ConfigError> {
            match table.and_then(|table| table.get(key)) {
                None => Ok(""),
                Some(value) => value
                    .as_str()
                    .map(leak_str)
                    .ok_or_else(|| ConfigError(format!("`{key}` is not a string"))),
            }
        };
        let rules: Vec<u16> = match mode.get("rules") {
            None => Vec::new(),
            Some(list) => list
                .children()
                .into_iter()
                .map(|rule| {
                    rule.as_i32()
                        .and_then(|rule| u16::try_from(rule).ok())
                        .ok_or_else(|| ConfigError("a `rules` entry is not a class id".into()))
                })
                .collect::<Result<_, _>>()?,
        };
        let wait_player_percent = match p.and_then(|p| p.get("wait_player_percent")) {
            None => 0.0,
            Some(value) => value
                .as_f32()
                .ok_or_else(|| ConfigError("`wait_player_percent` is not a number".into()))?,
        };
        let Some(game_mode) = played_mode(mode)? else {
            return Ok(None);
        };
        let rule_mode = game_mode.rules();
        let open_play = match mode.get("srp_twists_only") {
            None => OpenPlay::Any,
            Some(value) => OpenPlay::of_config(value).map_err(ConfigError)?,
        };
        if open_play != OpenPlay::Any && game_mode != GameMode::FreeForAll {
            return Err(ConfigError(format!(
                "`srp_twists_only` is a free-for-all's, and it is mode {rule_mode}"
            )));
        }
        let artefact_hunt = match rule_mode {
            RuleMode::ArtefactHunt => Some(&*Box::leak(Box::new(artefact_hunt_params(mode)?))),
            _ => None,
        };
        let artefact_carrier_movement = match rule_mode {
            RuleMode::ArtefactHunt => Some(artefact_carrier_movement(mode)?),
            _ => None,
        };
        let research = match rule_mode {
            RuleMode::Research => Some(&*Box::leak(Box::new(research_params(mode)?))),
            _ => None,
        };
        let catch_battery = match rule_mode {
            RuleMode::CatchTheBattery => Some(&*Box::leak(Box::new(super::catch_battery::params_of_mode(mode)?))),
            _ => None,
        };
        // A mission's match composes its part into the project: the row is of that map.
        let composed = project
            .filter(|_| game_mode == GameMode::Mission)
            .map(|project| part::compose(project, part::MISSION))
            .transpose()
            .map_err(|unfit| ConfigError(format!("the mission's part does not fit its project: {unfit:?}")))?
            .flatten();
        let project = composed.as_ref().or(project);
        let objects = project
            .map(|project| {
                ProjectObjects::from_project(project, rule_mode, data, dictionary)
            })
            .transpose()?
            .unwrap_or(ProjectObjects {
                respawn_points: 0,
                shooting_range: MapStations::None,
                spawn_protection: SpawnProtection::none(rule_mode.sides()),
                solo_respawn_points: 0,
                container_teams: None,
                world_objects: &NO_WORLD_OBJECTS,
            });
        let project_name = text(making, "map_name")?;
        let srp_build = Some(text(Some(mode), "srp_build")?).filter(|tag| !tag.is_empty());
        let row = Self {
            id,
            config: leak_str(cfg_mode_name),
            name: text(Some(mode), "name")?,
            mode: game_mode,
            level: int(making, "map_id")?,
            weather: int(making, "map_weather_id")?,
            project: match composed {
                Some(_) => leak_str(&part::named(project_name, part::MISSION)),
                None => project_name,
            },
            build: Build::of(srp_build, project_name)?,
            has_project: project.is_some(),
            retired: retired(mode)?,
            loading_screen_id: int(ui, "loading_screen_id")?,
            icon: int(ui, "icon")?,
            map_name_key: text(ui, "map_name")?,
            mode_name_key: text(ui, "mode_name")?,
            rules: if rules.is_empty() {
                &[]
            } else {
                Box::leak(rules.into_boxed_slice())
            },
            match_time: int(p, "match_time")?,
            wait_time: int(p, "wait_time")?,
            countdown_time: int(p, "countdown_time")?,
            wait_player_percent,
            respawn_time: int(p, "respawn_time")?,
            victory_items_count: int(p, "victory_items_count")?,
            vi_spawn_time: int(p, "vi_spawn_time")?,
            vi_spawn_variation: int(p, "vi_spawn_variation")?,
            spawn_points_count: int(p, "spawn_points_count")?,
            tickets_count: int(p, "tickets_count")?,
            resources_count: int(p, "resources_count")?,
            kills_to_win: int(p, "kills_to_win")?,
            open_play,
            artefact_hunt,
            artefact_carrier_movement,
            research,
            catch_battery,
            shooting_range: objects.shooting_range,
            respawn_points: objects.respawn_points,
            spawn_protection: objects.spawn_protection,
            solo_respawn_points: objects.solo_respawn_points,
            container_teams: objects
                .container_teams
                .filter(|_| rule_mode.has_batteries()),
            world_objects: objects.world_objects,
        };
        if row.has_project {
            if row.respawn_points == 0 {
                return Err(ConfigError(format!(
                    "its project {} has no respawn points",
                    row.project
                )));
            }
            if rule_mode.has_batteries() && row.container_teams.is_none() {
                return Err(ConfigError(format!(
                    "its project {} has no battery containers, and it is mode {}",
                    row.project, rule_mode
                )));
            }
            if rule_mode == RuleMode::Research && row.resources_count == 0 {
                return Err(ConfigError(
                    "it is mode 5 and has no `resources_count`".to_owned(),
                ));
            }
            if rule_mode == RuleMode::FreeForAll
                && (row.kills_to_win == 0 || row.solo_respawn_points == 0)
            {
                return Err(ConfigError(format!(
                    "it is a free-for-all with {} kills to win and {} team-2 respawn points in {}",
                    row.kills_to_win,
                    row.solo_respawn_points,
                    row.project
                )));
            }
            if matches!(rule_mode, RuleMode::CatchTheBattery | RuleMode::ArmsRace) && row.solo_respawn_points == 0 {
                return Err(ConfigError(format!(
                    "it is mode {rule_mode} (own sides) with no team-2 respawn points in {}",
                    row.project
                )));
            }
            rule_mode.check_rules(row.rules)?;
        }
        Ok(Some(row))
    }
}

/// Every `maps_dict` id whose config the players have, by id ([`derive`]).
pub fn all() -> &'static [MapMode] {
    static SHARED: std::sync::OnceLock<Vec<MapMode>> = std::sync::OnceLock::new();
    SHARED.get_or_init(|| {
        derive(super::game_data::shared(), Dictionary::shared()).expect("the game modes read")
    })
}

/// A row for each `maps_dict` id of `dictionary` whose config `data` has,
/// by id, with what the server reads of its project if `data` has it
/// ([`MapMode::from_config`]). An id whose config the game lacks, or whose
/// config is of a mode srp does not play, is left out, and so never sent
/// (114 and 143..=151 of 0.26g; 141 and 142, mode 0).
pub fn derive(data: &GameData, dictionary: &Dictionary) -> Result<Vec<MapMode>, GameDataError> {
    let mut rows = Vec::new();
    for entry in &dictionary.maps {
        let path = format!("{GAME_MODES_DIR}{}", entry.cfg_mode_name);
        let Some(config) = super::game_data::config(data, &path)? else {
            continue;
        };
        let project_name = config
            .get("mode")
            .and_then(|mode| mode.get("match_making_params"))
            .and_then(|making| making.get("map_name"))
            .and_then(ConfigValue::as_str)
            .unwrap_or("");
        let project = data
            .project(project_name)
            .map(|bytes| {
                ConfigValue::parse(bytes).map_err(|cause| {
                    GameDataError(format!(
                        "projects/{project_name}/client_project: {}",
                        cause.0
                    ))
                })
            })
            .transpose()?;
        let row = MapMode::from_config(
            entry.id,
            &entry.cfg_mode_name,
            &config,
            project.as_ref(),
            data,
            dictionary,
        )
            .map_err(|cause| GameDataError(format!("{path}: {}", cause.0)))?;
        rows.extend(row);
    }
    rows.sort_by_key(|row| row.id);
    if let Some(pair) = rows.windows(2).find(|w| w[0].id == w[1].id) {
        return Err(GameDataError(format!(
            "map id {} is in maps_dict twice",
            pair[0].id
        )));
    }
    Ok(rows)
}

/// The config of a `maps_dict` id, if the client has one.
pub fn map_mode(id: MapId) -> Option<&'static MapMode> {
    let all = all();
    all.binary_search_by_key(&id, |map| map.id)
        .ok()
        .map(|index| &all[index])
}

/// The team of the respawn points a mode of own sides ([`Sides::Own`]) spawns at: its exe patch spawns nobody at another.
pub const SOLO_TEAM: i32 = 2;

/// Who plays against whom on `project` (`level_01/day_8`), by its map's mode. A project no map of the game data plays yet
/// is told by the `mode.mode` its name ends with. An error for one neither tells (`level_01/day_ah` with no such map).
pub fn sides_of_project(project: &str) -> Result<Sides, ConfigError> {
    if let Some(map) = all().iter().find(|map| map.project == project) {
        return Ok(map.mode.sides());
    }
    let number = project.rsplit_once('_').and_then(|(_, mode)| mode.parse().ok());
    number.and_then(RuleMode::of_config).map(RuleMode::sides).ok_or_else(|| {
        ConfigError(format!("{project}: no map of the game data plays it, and its name ends with no mode srp plays"))
    })
}

/// Every id a match may use, by id ([`MapMode::is_offered`]).
pub fn playable() -> impl Iterator<Item = &'static MapMode> {
    all().iter().filter(|map| map.is_offered())
}

/// The missions' maps, by id.
pub fn missions() -> impl Iterator<Item = &'static MapMode> {
    all().iter().filter(|map| map.is_playable() && map.mode == GameMode::Mission)
}

/// The shooting range's map: the one map whose data has stations (the lowest id, should the data have
/// more), as a range match plays it. None when the game data has none. No id is written in code.
pub fn range_map() -> Option<MatchMap> {
    range_map_of(all())
}

/// [`range_map`] of a table of maps.
pub fn range_map_of(table: &'static [MapMode]) -> Option<MatchMap> {
    table
        .iter()
        .find(|map| map.is_playable() && matches!(map.shooting_range, MapStations::Read(_)))
        .map(MatchMap)
}

/// `entries` in the order the rooms' create window lists them, each told by `of` as its map's
/// `(build, level, weather)`: by build (0.26, 0.11, 0.21, 0.32, 0.42, 0.69, STALKER: the owner's of
/// 2026-11-19 and, for the Londons, of 2026-11-20), each map (level) where its first entry came,
/// its weathers day, evening, rain ([`weather::list_place`]). Stable. The lobby's room list and
/// the site's stats both order maps by it.
pub fn in_room_order<T>(mut entries: Vec<T>, of: impl Fn(&T) -> (Build, u8, u8)) -> Vec<T> {
    let levels: Vec<u8> = entries.iter().map(|entry| of(entry).1).collect();
    entries.sort_by_key(|entry| {
        let (build, level, weather) = of(entry);
        let map = levels.iter().position(|&each| each == level);
        (build, map, weather::list_place(weather))
    });
    entries
}

/// The ids a match of `mode` may use.
pub fn playable_in(mode: GameMode) -> impl Iterator<Item = &'static MapMode> {
    playable().filter(move |map| map.mode == mode)
}

/// A free-for-all's side of roster place `place`: a team of its own, 4 +
/// the place (`docs/notes/ffa.md`). The game reads team 2 as "neutral" and 3
/// as "none", and the free-for-all exe patch lets a team of 2 or more respawn
/// and resupply.
pub fn free_for_all_team(place: usize) -> u8 {
    srp_validate::own_side(place)
}

/// The id for a level, weather and mode, if it can be played.
pub fn find(level: u8, weather: u8, mode: GameMode) -> Option<&'static MapMode> {
    playable().find(|map| (map.level, map.weather, map.mode) == (level, weather, mode))
}

/// The mode a config's `mode` table is of; `None` for one srp does not play.
fn played_mode(mode: &ConfigValue) -> Result<Option<GameMode>, ConfigError> {
    let variant = match mode.get("srp_variant") {
        None => "",
        Some(value) => value
            .as_str()
            .ok_or_else(|| ConfigError("`srp_variant` is not a string".into()))?,
    };
    GameMode::of_config(int(Some(mode), "mode")?, Some(variant).filter(|variant| !variant.is_empty()))
        .map_err(ConfigError)
}

/// Each `maps_dict` id's config that the files have, by its path.
fn configs<F: super::game_data::GameFiles + ?Sized>(
    files: &F,
) -> Result<Vec<(String, ConfigValue)>, GameDataError> {
    let path = super::dictionary::PATH;
    let dictionary = Dictionary::parse(files.file(path).ok_or_else(|| GameDataError(format!("no {path}")))?)
        .map_err(|cause| GameDataError(format!("{path}: {}", cause.0)))?;
    let mut configs = Vec::new();
    for entry in &dictionary.maps {
        let path = format!("{GAME_MODES_DIR}{}", entry.cfg_mode_name);
        if let Some(config) = super::game_data::config(files, &path)? {
            configs.push((path, config));
        }
    }
    Ok(configs)
}

/// The projects a player can enter ([`MapMode::is_playable`], the shooting range's too), of the files the players'
/// game mounts: what `ao-bake --check-game` wants a bake of.
pub fn played_projects<F: super::game_data::GameFiles + ?Sized>(
    files: &F,
) -> Result<std::collections::BTreeSet<String>, GameDataError> {
    let mut projects = std::collections::BTreeSet::new();
    for (path, config) in configs(files)? {
        let refused = |cause: ConfigError| GameDataError(format!("{path}: {}", cause.0));
        let mode = config.req("mode").map_err(refused)?;
        if played_mode(mode).map_err(refused)?.is_none() || retired(mode).map_err(refused)? {
            continue;
        }
        let making = mode.get("match_making_params");
        let project = making.and_then(|making| making.get("map_name")).and_then(ConfigValue::as_str).unwrap_or("");
        if files.has_project(project) {
            projects.insert(project.to_owned());
        }
    }
    Ok(projects)
}

/// The lobby's table of the maps (`Maps.tsv`, `flash/lobby_menu/movie.json` `derived`): each level and
/// weather a `maps_dict` config gives whose project the game has, but a retired one's
/// ([`MapMode::retired`]), with the map's name (`ui.map_name`)
/// and its loading screen (`ui.loading_screen_id`, the picture the rooms draw it with). Refused when
/// a level's configs name it twice, or a level and weather's configs show two pictures.
pub fn lobby_maps<F: super::game_data::GameFiles + ?Sized>(
    files: &F,
) -> Result<(&'static str, String), GameDataError> {
    let mut names = std::collections::BTreeMap::<u8, String>::new();
    let mut pictures = std::collections::BTreeMap::<(u8, u8), u8>::new();
    for (path, config) in configs(files)? {
        let refused = |cause: ConfigError| GameDataError(format!("{path}: {}", cause.0));
        let mode = config.req("mode").map_err(refused)?;
        let (making, ui) = (mode.get("match_making_params"), mode.get("ui"));
        let project = making.and_then(|making| making.get("map_name")).and_then(ConfigValue::as_str).unwrap_or("");
        if !files.has_project(project) || retired(mode).map_err(refused)? {
            continue;
        }
        let level: u8 = int(making, "map_id").map_err(refused)?;
        let weather: u8 = int(making, "map_weather_id").map_err(refused)?;
        let picture: u8 = int(ui, "loading_screen_id").map_err(refused)?;
        let name = ui.and_then(|ui| ui.get("map_name")).and_then(ConfigValue::as_str).unwrap_or("");
        if *names.entry(level).or_insert_with(|| name.to_owned()) != name {
            return Err(GameDataError(format!("{path}: level {level} is named {name} and {}", names[&level])));
        }
        if *pictures.entry((level, weather)).or_insert(picture) != picture {
            return Err(GameDataError(format!(
                "{path}: level {level} weather {weather} shows loading screens {picture} and {}",
                pictures[&(level, weather)]
            )));
        }
    }
    let mut text = String::from("list\tlevel:int\tweather:int\tname:String\tloading:int\n");
    for ((level, weather), picture) in pictures {
        text.push_str(&format!("maps\t{level}\t{weather}\t{}\t{picture}\n", names[&level]));
    }
    Ok(("Maps.tsv", text))
}

#[cfg(test)]
mod tests {
    use super::super::dictionary::Dictionary;
    use srp_validate::world::Artefact;
    use super::*;

    fn ids(mode: GameMode) -> Vec<u16> {
        playable_in(mode).map(|map| map.id.get()).collect()
    }

    #[test]
    fn the_projects_a_player_can_enter_are_the_playable_maps() {
        let playable = all().iter().filter(|map| map.is_playable()).map(|map| {
            map.project.split_once('-').map_or(map.project, |(base, _)| base).to_owned()
        });
        assert_eq!(played_projects(super::super::game_data::shared()).unwrap(), playable.collect());
    }

    #[test]
    fn blackout_is_a_mode_of_its_own_maps() {
        // The test data's 24 battery maps, each once more as Blackout
        // (`scripts/content-edit/blackout-mode-1.json`: ids from 219).
        let blackout: Vec<&MapMode> = playable_in(GameMode::Blackout).collect();
        assert_eq!(blackout.len(), playable_in(GameMode::Batteries).count());
        let ids: Vec<u16> = blackout.iter().map(|map| map.id.get()).collect();
        assert_eq!(ids, (219..=242).collect::<Vec<u16>>());
        for map in blackout {
            let twin = find(map.level, map.weather, GameMode::Batteries).unwrap();
            let wars = find(map.level, map.weather, GameMode::FactionWars).unwrap();
            assert_eq!(wars.config, format!("faction_wars/{}", twin.config));
            assert_eq!((wars.project, wars.rules), (twin.project, twin.rules));
            assert_eq!(wars.mode.rules(), BLACKOUT_RULES);
            assert_eq!(wars.mode.lobby_number(), 21);
            assert_eq!(wars.mode_name_key, "st_srp_mode_faction_wars");
            assert_eq!(wars.container_teams, twin.container_teams);
            assert_eq!(map.config, format!("blackout/{}", twin.config));
            assert_eq!((map.project, map.rules), (twin.project, twin.rules));
            assert_eq!(map.mode.rules(), BLACKOUT_RULES);
            assert_eq!(map.mode.lobby_number(), 6);
            assert_eq!(map.mode_name_key, "st_srp_mode_blackout");
            assert_eq!(map.container_teams, twin.container_teams);
            assert_eq!(MatchMap::of(map.id).unwrap().mode(), GameMode::Blackout);
        }
        assert_eq!(MatchMap::of(MapId::new(11)), None, "a test map the client cannot load");
    }

    #[test]
    fn a_configs_mode_is_its_rules_or_a_variant_of_them() {
        assert_eq!(GameMode::of_config(4, None), Ok(Some(GameMode::TeamDeathmatch)));
        assert_eq!(GameMode::of_config(2, Some("blackout")), Ok(Some(GameMode::Blackout)));
        // Rules srp does not play: no mode.
        assert_eq!(GameMode::of_config(0, None), Ok(None));
        // A variant of other rules (played or not), or one srp does not know:
        // refused.
        assert!(GameMode::of_config(0, Some("blackout")).is_err());
        assert!(GameMode::of_config(4, Some("blackout")).is_err());
        assert!(GameMode::of_config(2, Some("dark")).is_err());
        for mode in GameMode::ALL {
            assert_eq!(GameMode::of_lobby_number(mode.lobby_number()), Some(mode));
        }
    }

    #[test]
    fn the_whitelist_is_that_of_the_notes() {
        // modes_maps.md §8.
        let mode_2: Vec<u16> = (61..=105).step_by(2).chain([109]).collect();
        let mode_3: Vec<u16> = (62..=106).step_by(2).chain([110]).collect();
        let mode_4: Vec<u16> = (117..=140).collect();
        assert_eq!(ids(GameMode::Batteries), mode_2);
        assert_eq!(ids(GameMode::TimedBatteries), mode_3);
        assert_eq!(ids(GameMode::TeamDeathmatch), mode_4);
        // And 24 each of Blackout and Faction Wars, and a free-for-all
        // for each Team Deathmatch map (`ffa_ids`).
        assert_eq!(ids(GameMode::FreeForAll), ffa_ids());
        assert_eq!(playable().count(), 72 + 3 * 24);
        for bad in [11, 45, 107, 108, 114, 115].into_iter().chain(141..=151) {
            assert!(playable().all(|map| map.id.get() != bad), "{bad}");
        }
        // 114 and 143..=151 have no config at all; 141 and 142 are of mode 0.
        for missing in [114, 141, 142].into_iter().chain(143..=151) {
            assert!(map_mode(MapId::new(missing)).is_none(), "{missing}");
        }
        // 18 ids a level: 3 weathers × 3 modes, and in each weather both battery variants
        // and a free-for-all.
        for level in 1..=8 {
            assert_eq!(playable().filter(|map| map.level == level).count(), 18);
            for mode in [GameMode::Blackout, GameMode::FactionWars, GameMode::FreeForAll] {
                let of_mode = playable_in(mode).filter(|map| map.level == level).count();
                assert_eq!(of_mode, 3, "level {level}, {mode:?}");
            }
        }
    }

    #[test]
    fn the_table_is_the_dictionarys_maps_dict() {
        let dictionary = Dictionary::shared();
        assert!(all().windows(2).all(|w| w[0].id < w[1].id));
        // Every row is a maps_dict id with that config name.
        for map in all() {
            let entry = dictionary.maps.iter().find(|entry| entry.id == map.id);
            assert_eq!(entry.unwrap().cfg_mode_name, map.config, "{}", map.id);
        }
        // The ids without a row: the ten whose config the db lacks, and
        // 141 and 142, of mode 0.
        let missing: Vec<u16> = dictionary
            .maps
            .iter()
            .map(|entry| entry.id)
            .filter(|&id| map_mode(id).is_none())
            .map(MapId::get)
            .collect();
        assert_eq!(missing, [114, 141, 142, 143, 144, 145, 146, 147, 148, 149, 150, 151]);
        // A playable id's config name spells its level, weather and mode,
        // and its project is `level_0X/<weather>_<mode>` (Blackout's: its
        // battery map's, `blackout_is_a_mode_of_its_own_maps`; a
        // free-for-all's: its own copy of its Team Deathmatch map's,
        // `the_free_for_alls_play_on_their_own_projects`).
        for map in playable()
            .filter(|map| !matches!(map.mode, GameMode::Blackout | GameMode::FactionWars | GameMode::FreeForAll))
        {
            let weather = match map.weather {
                weather::DAY => "day",
                weather::RAIN => "rain",
                weather::EVENING => "evn",
                weather::PRERAIN => "prerain",
                other => panic!("{} has weather {other}", map.id),
            };
            let config = format!("level_0{}_{weather}_{}.options", map.level, map.mode.rules());
            assert_eq!(map.config, config);
            let long = if weather == "evn" { "evening" } else { weather };
            let project = format!("level_0{}/{long}_{}", map.level, map.mode.rules());
            assert_eq!(map.project, project);
            assert!(map.project.len() <= 31);
        }
    }

    #[test]
    fn spot_checks() {
        let map = map_mode(MapId::new(61)).unwrap();
        assert_eq!((map.level, map.weather, map.mode), (1, weather::DAY, GameMode::Batteries));
        assert_eq!(map.project, "level_01/day_2");
        assert_eq!(map.rules, [93, 91, 88, 94]);
        let map = map_mode(MapId::new(109)).unwrap();
        assert_eq!((map.level, map.weather, map.mode), (8, weather::PRERAIN, GameMode::Batteries));
        assert_eq!(map.loading_screen_id, 25);
        assert_eq!(find(8, weather::PRERAIN, GameMode::TeamDeathmatch).unwrap().id, MapId::new(140));
        assert_eq!(find(1, weather::EVENING, GameMode::TimedBatteries).unwrap().id, MapId::new(64));
        assert_eq!(find(4, weather::RAIN, GameMode::TeamDeathmatch).unwrap().id, MapId::new(128));
        // Level 8 has no rain, and its night has no project.
        assert!(find(8, weather::RAIN, GameMode::Batteries).is_none());
        assert!(find(8, weather::NIGHT, GameMode::Batteries).is_none());
        assert!(!map_mode(MapId::new(107)).unwrap().has_project);
        // Loading screens, static_info.md §4.
        assert_eq!(find(5, weather::EVENING, GameMode::Batteries).unwrap().loading_screen_id, 14);
        assert_eq!(find(7, weather::DAY, GameMode::TeamDeathmatch).unwrap().loading_screen_id, 18);
    }

    /// A map whose rules srp would read its worlds otherwise than its game
    /// writes them stops the data, by name.
    #[test]
    fn a_mode_with_rules_other_than_the_world_check_reads_stops_the_data() {
        for mode in RuleMode::ALL {
            assert!(mode.check_rules(mode.rule_classes()).is_ok());
        }
        let wrong = RuleMode::TeamDeathmatch.check_rules(&[93, 91, 90, 94, 500]).unwrap_err();
        assert!(wrong.0.contains("[93, 91, 90, 94, 500]"), "{}", wrong.0);
        assert!(RuleMode::Research.check_rules(&[93, 91, 90, 94]).is_err());
    }

    #[test]
    fn every_playable_mode_has_the_same_timings() {
        for map in playable() {
            assert_eq!(map.match_time, 900, "{}", map.id);
            assert_eq!(map.wait_time, 5, "{}", map.id);
            assert_eq!(map.countdown_time, 20, "{}", map.id);
            assert_eq!(map.wait_player_percent, 0.8, "{}", map.id);
            assert_eq!(map.respawn_time, 8, "{}", map.id);
            let (rules, icon): (&[u16], u8) = match map.mode.rules() {
                RuleMode::Batteries => (&[93, 91, 88, 94], 0),
                RuleMode::TimedBatteries => (&[93, 91, 89, 94], 0),
                RuleMode::TeamDeathmatch => (&[93, 91, 90, 94], 2),
                RuleMode::FreeForAll => (&[93, 91, 94], 2),
                RuleMode::Research | RuleMode::FreezeTag => panic!("the test data has no Research or Freeze Tag"),
                RuleMode::ArtefactHunt | RuleMode::CatchTheBattery | RuleMode::ArmsRace => {
                    panic!("the test data has no Artifact Hunt, Catch the Battery or Arms Race")
                }
                RuleMode::Mission => panic!("a mission's map is offered nowhere"),
            };
            assert_eq!(map.rules, rules, "{}", map.id);
            assert_eq!(map.icon, icon, "{}", map.id);
            match map.mode {
                // A free-for-all's config is its Team Deathmatch's: the
                // tickets stay, with no rule to count them.
                GameMode::TeamDeathmatch | GameMode::FreeForAll => {
                    // 150 tickets on level_05 and level_08, else 100.
                    let tickets = if matches!(map.level, 5 | 8) { 150 } else { 100 };
                    assert_eq!(map.tickets_count, tickets, "{}", map.id);
                    assert_eq!(map.victory_items_count, 0);
                }
                _ => {
                    assert_eq!(map.victory_items_count, 10, "{}", map.id);
                    assert_eq!(map.tickets_count, 0);
                }
            }
            if map.mode == GameMode::TimedBatteries {
                assert_eq!((map.vi_spawn_time, map.vi_spawn_variation), (60, 10));
                let stations = if map.level == 8 { 2 } else { 3 };
                assert_eq!(map.spawn_points_count, stations, "{}", map.id);
            } else {
                assert_eq!((map.vi_spawn_time, map.spawn_points_count), (0, 0));
            }
        }
    }

    /// What srp had by hand before it read the projects, levels 1 to 9:
    /// the respawn points of modes 2 and 3 and of mode 4, and the battery
    /// containers' teams by id.
    const GATHER_BEFORE: [usize; 9] = [39, 30, 28, 36, 29, 30, 31, 26, 20];
    const TDM_BEFORE: [usize; 9] = [43, 31, 22, 75, 29, 30, 31, 26, 20];
    fn teams_before(level: u8) -> [u8; 2] {
        if matches!(level, 2 | 7) {
            [0, 1]
        } else {
            [1, 0]
        }
    }

    /// The free-for-all points content edit ffa-1 adds to each level's Team
    /// Deathmatch projects (`scripts/ffa-mode/checked.tsv`: 0.31a2's that
    /// stand on 0.26g's ground).
    const FFA_POINTS: [usize; 9] = [28, 25, 24, 30, 24, 25, 29, 23, 22];

    /// Every playable row of `table` of a level of 1 to 9 has what srp
    /// had by hand; `free_for_all`: its Team Deathmatch projects have the
    /// free-for-all's points too.
    fn as_before(table: &[MapMode], free_for_all: bool) {
        for map in table.iter().filter(|map| map.is_playable()) {
            let level = usize::from(map.level);
            assert!((1..=9).contains(&level), "{}", map.id);
            let added = if free_for_all { FFA_POINTS[level - 1] } else { 0 };
            let (points, teams) = match map.mode {
                // Team Deathmatch's project as it was; a free-for-all's
                // own copy of it holds the free-for-all points.
                GameMode::TeamDeathmatch => (TDM_BEFORE[level - 1], None),
                GameMode::FreeForAll => (TDM_BEFORE[level - 1] + added, None),
                _ => (GATHER_BEFORE[level - 1], Some(teams_before(map.level))),
            };
            assert_eq!(map.respawn_points, points, "{} ({})", map.id, map.project);
            assert_eq!(map.container_teams, teams, "{} ({})", map.id, map.project);
        }
    }

    /// Every version of a map is its place (the owner, 2026-11-26: "Rudnya maps of different
    /// versions all count like a single Rudnya"), read from the project's folder as the live
    /// data names them: the Rudnyas of 0.26g, 0.69d and 0.21d (levels 1, 14 and 29) are
    /// `level_01`; the Vostoks and Chemical Plants of 0.11 and 0.21 theirs; both Londons
    /// `level_09`; a STALKER map its own.
    #[test]
    fn every_version_of_a_map_is_one_place() {
        for (project, map_id, place) in [
            ("level_01/day_2", 1, Place::Level(1)),
            ("level_01/rain_8", 1, Place::Level(1)),
            ("v069d_level_01/day_4", 14, Place::Level(1)),
            ("v069d_level_01/day_ah", 14, Place::Level(1)),
            ("v021d_level_01/evn_2", 29, Place::Level(1)),
            ("level_03/day_2", 3, Place::Level(3)),
            ("v011e_level_03/day_4", 13, Place::Level(3)),
            ("v011w_level_03/day_2", 33, Place::Level(3)),
            ("v011w_level_03_evn/evening_4", 33, Place::Level(3)),
            ("v011w_level_03_rain/rain_2", 33, Place::Level(3)),
            ("v021d_level_03/rain_4", 10, Place::Level(3)),
            ("v011e_level_04/day_2", 12, Place::Level(4)),
            ("v021d_level_04/day_2", 31, Place::Level(4)),
            ("level_09/day_4", 9, Place::Level(9)),
            ("v044a_level_09/day_4", 32, Place::Level(9)),
            ("v010b_cs_mp_bath/day_4", 14, Place::Own(14)),
            ("v010b_soc_ug_station/day_8", 19, Place::Own(19)),
            ("test/tt5", 88, Place::Own(88)),
            ("level_1/day_2", 40, Place::Own(40)),
        ] {
            assert_eq!(Place::of(project, map_id), place, "{project}");
        }
        // The table's: each stock row is its level's, and a port's row as its data names it.
        assert!(all().iter().filter(|map| map.is_playable()).all(|map| map.place() == Place::Level(map.level)));
        let v069 = fixtures::AddedMap {
            id: MapId::new(204),
            config: "v069d_level_01_day_4.options",
            level: 14,
            project: "v069d_level_01/day_4",
            ..fixtures::AddedMap::level_12_tdm()
        };
        let table = fixtures::table_of(&fixtures::with_map(&v069)).unwrap();
        let row = table.iter().find(|row| row.id == v069.id).unwrap();
        assert_eq!((row.level, row.place()), (14, Place::Level(1)));
    }

    /// A map's build is its data's: its configs' `srp_build` (`modes.tsv`),
    /// as London's (`level_09`) and the reworked London's (a donor's prefix
    /// no build of srp's has) say theirs, else its project's prefix. Lists
    /// show the 0.21 maps, London (v0.32), London (v0.42), then 0.69 (the
    /// owner, 2026-11-20).
    #[test]
    fn a_maps_build_is_its_srp_build_or_its_prefix() {
        let added = |id, level, project: &'static str, srp_build| fixtures::AddedMap {
            id: MapId::new(id),
            config: leak_str(&format!("{}.options", project.replace('/', "_"))),
            level,
            project,
            srp_build,
            ..fixtures::AddedMap::level_12_tdm()
        };
        let build_of = |map: &fixtures::AddedMap| {
            fixtures::table_of(&fixtures::with_map(map))
                .map(|table| table.iter().find(|row| row.id == map.id).unwrap().build)
        };
        let v069 = added(200, 14, "v069d_level_01/day_4", None);
        let reworked = added(201, 32, "v044a_level_09/day_4", Some("v042"));
        let london = added(202, 9, "level_09/day_4", Some("v032"));
        let v021 = added(203, 10, "v021d_level_03/day_4", None);
        let mut builds =
            [&v069, &reworked, &london, &v021].map(|map| (build_of(map).unwrap(), map.level));
        builds.sort();
        assert_eq!(
            builds,
            [
                (Build::V021, 10),
                (Build::V032, 9),
                (Build::V042, 32),
                (Build::V069, 14)
            ]
        );
        // With no `srp_build`: a level's own project is 0.26g's, a build's
        // prefix that is none of srp's is refused, as an unknown `srp_build` is.
        let unmarked = build_of(&added(204, 9, "level_09/day_4", None)).unwrap();
        assert_eq!(unmarked, Build::V026);
        assert!(all().iter().all(|map| map.build == Build::V026));
        assert!(build_of(&added(205, 32, "v044a_level_09/day_4", None)).is_err());
        assert!(build_of(&added(206, 9, "level_09/day_4", Some("v031"))).is_err());
    }

    #[test]
    fn a_map_of_a_patch_is_played_from_its_data() {
        // Team Deathmatch on a level 12, a map no code names.
        let added = fixtures::AddedMap::level_12_tdm();
        let data = fixtures::with_map(&added);
        let table = fixtures::table_of(&data).unwrap();
        // The stock rows are as they were; the map is one more.
        assert_eq!(table.len(), all().len() + 1);
        let map = *table.iter().find(|map| map.id == added.id).unwrap();
        assert_eq!(
            table.iter().filter(|row| row.id != added.id).count(),
            all().len()
        );
        assert!(
            table
                .iter()
                .filter(|row| row.id != added.id)
                .eq(all().iter())
        );
        assert!(map.is_playable());
        assert_eq!(
            (map.level, map.mode, map.project),
            (12, GameMode::TeamDeathmatch, "level_12/day_4")
        );
        // Its respawn points are its project's, and it has no containers.
        assert_eq!(map.respawn_points, 17);
        assert_eq!(map.container_teams, None);
        // It is played in mode 4 only.
        let playable_in = |game_mode: GameMode| -> Vec<u16> {
            table
                .iter()
                .filter(|map| map.is_playable() && map.mode == game_mode)
                .map(|map| map.id.get())
                .collect()
        };
        assert!(playable_in(GameMode::TeamDeathmatch).contains(&added.id.get()));
        assert_eq!(playable_in(GameMode::TeamDeathmatch).len(), 25);
        for game_mode in [GameMode::Batteries, GameMode::TimedBatteries] {
            assert!(!playable_in(game_mode).contains(&added.id.get()));
            assert_eq!(playable_in(game_mode), ids(game_mode));
        }
        assert_eq!(table.iter().filter(|map| map.is_offered()).count(), 73 + 3 * 24);
    }

    /// The data's ids are 32-bit: one over a byte is a map as any other
    /// (the client loads it whole with exe patch 154); one over `u16::MAX`
    /// stops the server.
    #[test]
    fn a_map_id_over_a_byte_is_played_from_its_data() {
        let added = fixtures::AddedMap {
            id: MapId::new(300),
            ..fixtures::AddedMap::level_12_tdm()
        };
        let table = fixtures::table_of(&fixtures::with_map(&added)).unwrap();
        let map = table.iter().find(|map| map.id == added.id).unwrap();
        assert!(map.is_playable());
        assert!(map.id.over_a_byte());
        assert_eq!(map.id.low_byte(), 44);
        assert!(MapId::try_from(65_536).is_err());
    }

    /// A map whose project has patrol graphs (the 0.69d range's) has their stations; every map of the test data has none,
    /// as no stock project is a range's.
    #[test]
    fn a_shooting_range_map_has_the_stations_of_its_patrol_graphs() {
        use super::super::shooting_range::fixtures::{donor_graphs, donor_stations};
        let added = fixtures::AddedMap::level_12_tdm();
        let data = fixtures::with_map(&added);
        let mut project = ConfigValue::parse(data.project(added.project).unwrap()).unwrap();
        let ConfigValue::Named(entries) = &mut project else { panic!("a project is a table") };
        let (_, objects) = entries.iter_mut().find(|(name, _)| name == resources_db::server::SERVER_OBJECTS).unwrap();
        let ConfigValue::Named(objects) = objects else { panic!("server objects are a table") };
        objects.push(("patrol_graphs".into(), donor_graphs()));
        let path = format!("projects/{}/client_project", added.project);
        let data = data.laid_over("a range map", vec![(path, project.to_bytes().unwrap())]);
        let table = fixtures::table_of(&data).unwrap();
        let map = table.iter().find(|map| map.id == added.id).unwrap();
        assert!(matches!(map.shooting_range, MapStations::Read(stations) if *stations == donor_stations()));
        assert_eq!(map.respawn_points, added.respawn_points, "its other objects are read as before");
        assert!(table.iter().filter(|row| row.id != added.id).all(|row| row.shooting_range == MapStations::None));
        assert!(all().iter().all(|row| row.shooting_range == MapStations::None));
    }

    /// The range map is found by its stations, never by its id, and is no other match's: the stock maps are what they
    /// were.
    #[test]
    fn the_range_map_is_found_by_its_stations_and_offered_nowhere_else() {
        use super::super::shooting_range::fixtures::donor_graphs;
        let added = fixtures::AddedMap::level_12_tdm();
        let data = fixtures::with_map(&added);
        let mut project = ConfigValue::parse(data.project(added.project).unwrap()).unwrap();
        let ConfigValue::Named(entries) = &mut project else { panic!("a project is a table") };
        let (_, objects) = entries.iter_mut().find(|(name, _)| name == resources_db::server::SERVER_OBJECTS).unwrap();
        let ConfigValue::Named(objects) = objects else { panic!("server objects are a table") };
        objects.push(("patrol_graphs".into(), donor_graphs()));
        let path = format!("projects/{}/client_project", added.project);
        let data = data.laid_over("a range map", vec![(path, project.to_bytes().unwrap())]);
        let table: &'static [MapMode] = Box::leak(fixtures::table_of(&data).unwrap().into_boxed_slice());
        let range = range_map_of(table).expect("the map with stations");
        assert_eq!(range.map().id, added.id);
        assert!(range.map().is_range() && range.map().is_playable() && !range.map().is_offered());
        assert!(table.iter().filter(|map| map.id != added.id).all(|map| !map.is_range()));
        // Without it: no range map; the stock data's pools are every playable map, as before.
        assert_eq!(range_map_of(all()), None);
        assert_eq!(range_map(), None);
        assert_eq!(playable().count() + missions().count(), all().iter().filter(|map| map.is_playable()).count());
    }

    /// The missions' map can be played, by a mission of two teams without a rule of the engine's, and is offered
    /// nowhere: no pool, room, vote or list of the bots' maps asks for more than [`playable`].
    #[test]
    fn a_missions_map_is_offered_nowhere() {
        let [map] = missions().collect::<Vec<_>>()[..] else { panic!("the test data has one mission's map") };
        assert_eq!((map.mode, map.project, map.rules), (GameMode::Mission, "level_01/day_2-mission", &[93, 91, 482, 94][..]));
        assert_eq!((map.mode.sides(), map.mode.notice()), (Sides::Teams, None));
        assert_eq!(map.mode.lobby_number(), srp_validate::mode::MISSION);
        // An hour, begun by the first who enters: most of its places are the server's bodies.
        assert_eq!((map.match_time, map.wait_player_percent), (3600, 0.0));
        assert!(MatchMap::of(map.id).is_some());
        assert_eq!(playable_in(GameMode::Mission).count(), 0);
        assert!(all().iter().filter(|other| other.id != map.id).all(|other| other.is_offered() == other.is_playable()));
    }

    /// The mission plays Batteries' day with the day's part composed into it, and Batteries the day alone.
    #[test]
    fn a_missions_part_is_composed_into_its_row_and_into_no_other_modes() {
        let [mission] = missions().collect::<Vec<_>>()[..] else { panic!("the test data has one mission's map") };
        let batteries = find(1, weather::DAY, GameMode::Batteries).expect("Rudnya's Batteries");
        assert_eq!(mission.project, part::named(batteries.project, part::MISSION));
        // Team 0's points leave but the four of the players' start.
        let data = GameData::test_archive();
        let day = ConfigValue::parse(data.project(batteries.project).unwrap()).unwrap();
        let points = day.get(resources_db::server::SERVER_OBJECTS).and_then(|objects| objects.get("respawn_points"));
        let points = points.unwrap().children();
        let of_team_0 = points.iter().filter(|point| point.get("team").and_then(ConfigValue::as_i32) == Some(0));
        assert_eq!(mission.respawn_points, batteries.respawn_points - (of_team_0.count() - 4));
    }

    /// `srp_validate::mode::MISSION` is the one home of the missions' number; the files that are no Rust repeat it.
    #[test]
    fn a_missions_number_is_the_same_in_every_file() {
        let number = srp_validate::mode::MISSION;
        for (file, line) in [
            (
                include_str!("../../../../flash/lobby_menu/src/survarium/constants/GameMode.as"),
                format!("public static const MISSION:int = {number};"),
            ),
            (include_str!("../../../../flash/lobby_menu/tables/survarium/rooms/Modes.tsv"), format!("MODES\t{number}\t")),
            (
                include_str!("../../../../flash/hud/src/HUD.as"),
                format!("protected const GAME_MODE_MISSION:uint = {number};"),
            ),
            (include_str!("../../../../scripts/mission-maps/make_rudnya.py"), format!("\nMISSION_MODE = {number}\n")),
            (include_str!("../../../../client-patches/check_world_check_026g.py"), format!("\nMISSION_MODE = {number} ")),
            (include_str!("../../../../scripts/bot-routes/extract_routes.py"), format!("\nMISSION_MODE = {number} ")),
            (
                include_str!("../../../../scripts/content-edit/mission-rudnya-1.json"),
                format!(r#""path": "mode/mode", "from": 4, "to": {number}}}"#),
            ),
        ] {
            assert!(file.contains(&line), "{line:?}");
        }
    }

    #[test]
    fn a_research_map_is_played_from_its_data() {
        // Research on a level 12, as the pack adds its 25 maps: rule 480,
        // its project's respawn points, no containers.
        let added = fixtures::AddedMap::level_12_research();
        let table = fixtures::table_of(&fixtures::with_map(&added)).unwrap();
        let map = *table.iter().find(|map| map.id == added.id).unwrap();
        assert!(map.is_playable());
        assert_eq!(
            (map.level, map.mode, map.project),
            (12, GameMode::Research, "level_12/day_5")
        );
        assert_eq!(map.rules, [93, 91, 480, 94]);
        assert_eq!((map.respawn_points, map.container_teams), (14, None));
        assert_eq!((map.resources_count, map.tickets_count), (100, 0));
        assert!(!map.mode.rules().has_batteries());
        // The rule's numbers and units, as the game reads them; no other mode has them.
        let research = map.research.unwrap();
        assert_eq!((research.zone_count, research.target), (3, 100 * research_rule::MICRO));
        assert!(table.iter().filter(|row| row.id != added.id).all(|row| row.research.is_none()));
        // The stock maps are as they were.
        assert!(
            table
                .iter()
                .filter(|row| row.id != added.id)
                .eq(all().iter())
        );
        // A stray container of a project copied from a batteries one is
        // not read.
        let stray = fixtures::AddedMap {
            containers: vec![(3, 1)],
            ..added.clone()
        };
        let table = fixtures::table_of(&fixtures::with_map(&stray)).unwrap();
        let map = table.iter().find(|map| map.id == added.id).unwrap();
        assert!(map.is_playable());
        assert_eq!(map.container_teams, None);
        // Without a respawn point it stops the server, as every mode.
        let bare = fixtures::AddedMap {
            respawn_points: 0,
            ..added
        };
        let message = fixtures::table_of(&fixtures::with_map(&bare))
            .unwrap_err()
            .to_string();
        assert!(message.contains("no respawn points"), "{message}");
    }

    #[test]
    fn freeze_tag_uses_two_team_spawns_without_tickets_or_ffa_twists() {
        let added = fixtures::AddedMap {
            mode: RuleMode::FreezeTag.number(),
            ..fixtures::AddedMap::level_12_tdm()
        };
        let table = fixtures::table_of(&fixtures::with_map(&added)).unwrap();
        let map = table.iter().find(|map| map.id == added.id).unwrap();
        assert!(map.is_playable());
        assert_eq!(map.mode, GameMode::FreezeTag);
        assert_eq!(map.rules, [93, 91, 94]);
        assert_eq!(map.respawn_points, added.respawn_points);
        assert_eq!(GameMode::FreezeTag.lobby_number(), 12);
        for twist in [9, 10, 11] {
            assert_eq!(GameMode::of_lobby_number(twist), None);
        }
    }

    #[test]
    fn a_projects_sides_are_its_modes() {
        let levels = (1..=8).map(|level| format!("level_{level:02}/day_8"));
        let ports = ["v010b_cs_training_camp/day_8", "v010b_cs_mp_bath/day_8"].map(str::to_owned);
        for project in levels.chain(ports) {
            assert_eq!(sides_of_project(&project), Ok(Sides::Own), "{project}");
        }
        assert_eq!(sides_of_project("level_01/day_4"), Ok(Sides::Teams));
        // No map plays these: the first's name tells its mode, the others' tell none.
        assert_eq!(sides_of_project("level_99/day_4"), Ok(Sides::Teams));
        for untold in ["level_99/day_ah", "level_99/day_0", "level_99"] {
            assert!(sides_of_project(untold).is_err(), "{untold}");
        }
    }

    #[test]
    fn an_artefact_hunt_map_is_played_from_its_data() {
        // As the pack adds its maps: rule 481, an id over a byte, the rule's
        // parameters read from the config, nothing of the map kept in code.
        let added = fixtures::AddedMap::level_12_artefact_hunt();
        let table = fixtures::table_of(&fixtures::with_map(&added)).unwrap();
        let map = *table.iter().find(|map| map.id == added.id).unwrap();
        assert!(map.is_playable());
        assert_eq!(
            (map.level, map.mode, map.project, map.mode.lobby_number()),
            (12, GameMode::ArtefactHunt, "level_12/day_ah", 13)
        );
        assert_eq!(map.rules, [93, 91, 481, 94]);
        assert_eq!((map.respawn_points, map.container_teams), (16, None));
        let params = map.artefact_hunt.expect("its rule's parameters");
        assert_eq!((params.goal(), params.match_time().get()), (5, 900_000));
        assert_eq!(params.spawner_count(), 2);
        assert_eq!(map.artefact_carrier_movement, Some(-0.2));
        // Every other map has none.
        let others = || table.iter().filter(|row| row.id != added.id);
        assert!(others().all(|row| row.artefact_hunt.is_none() && row.artefact_carrier_movement.is_none()));
        assert_eq!(GameMode::of_config(13, None), Ok(Some(GameMode::ArtefactHunt)));
    }

    /// Arms Race's config has Catch the Artifact's rule classes (482, which the exe hands to Arms Race
    /// by the options' entry 11): the two are told apart by `mode.mode` alone. Mode 20's needs no
    /// `catch_battery` table; mode 19's still does.
    #[test]
    fn an_arms_race_map_is_played_from_its_data_and_told_from_mode_19_by_its_mode() {
        let added = fixtures::AddedMap {
            id: MapId::new(650),
            config: "arms_race/level_12_day_8.options",
            mode: RuleMode::ArmsRace.number(),
            ..fixtures::AddedMap::level_12_tdm()
        };
        let table = fixtures::table_of(&fixtures::with_map(&added)).unwrap();
        let map = *table.iter().find(|map| map.id == added.id).unwrap();
        assert!(map.is_playable());
        assert_eq!((map.mode, map.mode.lobby_number(), map.mode.sides()), (GameMode::ArmsRace, 20, Sides::Own));
        assert_eq!(map.rules, [93, 91, 482, 94]);
        assert_eq!(map.victory_items_count, super::super::arms_race::BATTERIES);
        assert!(map.solo_respawn_points > 0);
        assert!(map.catch_battery.is_none());
        // The same config as mode 19 lacks the Catch the Artifact table: it stops the data.
        let catch = fixtures::AddedMap { mode: RuleMode::CatchTheBattery.number(), ..added };
        let message = fixtures::table_of(&fixtures::with_map(&catch)).unwrap_err().to_string();
        assert!(message.contains("seconds_to_win"), "{message}");
    }

    /// A map the live list retires (`military-warehouses-retired-1.json`: the key it writes, laid on a map a patch
    /// adds) keeps its row, name and project, and is played and offered nowhere; the lobby's table leaves it out.
    #[test]
    fn a_retired_map_keeps_its_row_and_is_not_played() {
        let list = include_str!("../../../../scripts/content-edit/military-warehouses-retired-1.json");
        let list: serde_json::Value = serde_json::from_str(list).expect("the edit list reads");
        let [add] = list["add_value"].as_array().expect("its add_value").as_slice() else {
            panic!("the list adds one value")
        };
        assert_eq!((add["table"].as_str(), add["value"].as_bool()), (Some("mode"), Some(true)));
        let key = add["key"].as_str().expect("its key");

        let added = fixtures::AddedMap::level_12_tdm();
        let played = fixtures::with_map(&added);
        let path = format!("{GAME_MODES_DIR}{}", added.config);
        let with = |value: ConfigValue| {
            let mut config = ConfigValue::parse(played.file(&path).unwrap()).unwrap();
            let ConfigValue::Named(sections) = &mut config else { panic!("a named table") };
            let mode = sections.iter_mut().find(|(name, _)| name == "mode").map(|(_, mode)| mode);
            let Some(ConfigValue::Named(mode)) = mode else { panic!("its mode") };
            mode.push((key.to_owned(), value));
            played.laid_over("the test data and a retired map", vec![(path.clone(), config.to_bytes().unwrap())])
        };
        let of = |data: &GameData| {
            let table = fixtures::table_of(data).unwrap();
            *table.iter().find(|map| map.id == added.id).expect("its row")
        };
        let (before, retired) = (of(&played), of(&with(ConfigValue::Boolean(true))));
        assert!(before.is_playable() && !before.retired);
        assert!(!retired.is_playable());
        assert_eq!(retired, MapMode { retired: true, ..before });
        assert!(of(&with(ConfigValue::Boolean(false))).is_playable());
        assert!(fixtures::table_of(&with(ConfigValue::String("yes".into()))).is_err());

        let listed = |data: &GameData| lobby_maps(data).unwrap().1.lines().any(|line| line.starts_with("maps\t12\t"));
        assert!(listed(&played) && !listed(&with(ConfigValue::Boolean(true))));
    }

    #[test]
    fn an_artefact_hunt_config_the_rule_refuses_stops_the_data() {
        let mode = || ConfigValue::Named(fixtures::artefact_hunt_mode());
        assert!(artefact_hunt_params(&mode()).is_ok());
        let changed = |path: &[&str], value: Option<ConfigValue>| {
            let mut config = mode();
            let mut table = &mut config;
            for key in &path[..path.len() - 1] {
                let ConfigValue::Named(entries) = table else { panic!() };
                table = &mut entries.iter_mut().find(|(name, _)| name == key).unwrap().1;
            }
            let ConfigValue::Named(entries) = table else { panic!() };
            let last = path[path.len() - 1];
            entries.retain(|(name, _)| name != last);
            entries.extend(value.map(|value| (last.to_owned(), value)));
            artefact_hunt_params(&config).unwrap_err().0
        };
        // The game reads the seconds as ints: a float is another number.
        let float = changed(&["parameters", "respawn_time"], Some(ConfigValue::Float(15.0)));
        assert!(float.contains("`parameters.respawn_time` is not an int"), "{float}");
        let negative = changed(&["parameters", "score"], Some(ConfigValue::Integer(-1)));
        assert!(negative.contains("below 0"), "{negative}");
        let missing = changed(&["parameters", "vi_dropped_ttl"], None);
        assert!(missing.contains("parameters.vi_dropped_ttl"), "{missing}");
        // The rule's own refusals name the key.
        let goal = changed(&["parameters", "score"], Some(ConfigValue::Integer(256)));
        assert!(goal.contains("refuses its `parameters.score`"), "{goal}");
        let none = changed(&["artefact_hunt", "spawners"], Some(ConfigValue::Indexed(Vec::new())));
        assert!(none.contains("`artefact_hunt.spawners`"), "{none}");
        let one = changed(&["artefact_hunt", "bases"], Some(ConfigValue::Indexed(Vec::new())));
        assert!(one.contains("`artefact_hunt.bases`"), "{one}");
        let lift = changed(&["artefact_hunt", "item", "drop_lift"], Some(ConfigValue::Integer(0)));
        assert!(lift.contains("drop_lift` is not a float"), "{lift}");
    }

    /// The carrier's speed is no number of the rule's: one that is missing or no number stops the data, as the exe patch refuses it.
    #[test]
    fn an_artefact_hunt_config_without_its_carriers_speed_stops_the_data() {
        let mode = |movement: Option<ConfigValue>| {
            let item = movement.map(|value| ("movement_speed_modifier".to_owned(), value));
            let hunt = ConfigValue::Named(vec![("item".into(), ConfigValue::Named(item.into_iter().collect()))]);
            ConfigValue::Named(vec![("artefact_hunt".into(), hunt)])
        };
        let read = |movement| artefact_carrier_movement(&mode(movement));
        assert_eq!(read(Some(ConfigValue::Float(-0.2))).ok(), Some(-0.2));
        for wrong in [None, Some(ConfigValue::Float(f32::NAN))] {
            let error = read(wrong).unwrap_err().0;
            assert!(error.contains("movement_speed_modifier"), "{error}");
        }
    }

    #[test]
    fn a_research_config_gives_the_rules_numbers_and_one_it_refuses_stops_the_data() {
        use research_rule::{MICRO, ShapeKind};
        let mode = |parameters: Vec<(String, ConfigValue)>| {
            ConfigValue::Named(vec![("parameters".into(), ConfigValue::Named(parameters))])
        };
        let params = research_params(&mode(fixtures::research_parameters())).unwrap();
        // 14.9 s x 1000 in floats is 14900 ms, as the game's glue computes it.
        assert_eq!(params.capture_ms, [20000, 18000, 15000, 14900, 14800, 14700, 14600, 14500]);
        assert_eq!((params.owned_count, params.points_rate), (3, [375, 750, 1750]));
        assert_eq!((params.target, params.award, params.reach, params.half_height), (100 * MICRO, 100, 0.38, 0.9));
        assert_eq!(params.restore_rate, params.capture_rate[0] / 2);
        let kinds: Vec<Vec<ShapeKind>> = params.zones[..params.zone_count as usize]
            .iter()
            .map(|zone| zone.shapes[..zone.shape_count as usize].iter().map(|shape| shape.kind).collect())
            .collect();
        assert_eq!(kinds, [vec![ShapeKind::Cylinder], vec![ShapeKind::Box; 2], vec![ShapeKind::Sphere]]);
        assert_eq!(params.zones.map(|zone| zone.cp_id), [0, 1, 2]);

        let changed = |key: &str, value: Option<ConfigValue>| {
            let mut parameters = fixtures::research_parameters();
            parameters.retain(|(name, _)| name != key);
            parameters.extend(value.map(|value| (key.to_owned(), value)));
            research_params(&mode(parameters))
        };
        // srp's keys are optional; an int is a number as the game reads it.
        let defaults = changed("capture_reach", None).unwrap();
        assert_eq!(defaults.reach, research_rule::DEFAULT_REACH);
        let whole = changed("restore_multiplier", Some(ConfigValue::Integer(1))).unwrap();
        assert_eq!(whole.restore_rate, whole.capture_rate[0]);
        let refused = |key: &str, value: Option<ConfigValue>| changed(key, value).unwrap_err().0;
        let missing = refused("resources_count", None);
        assert!(missing.contains("has no `resources_count`"), "{missing}");
        let text = refused("capture_reach", Some(ConfigValue::String("far".into())));
        assert!(text.contains("`parameters.capture_reach` is not a number"), "{text}");
        let entry = refused(
            "resource_per_s",
            Some(ConfigValue::Indexed(vec![ConfigValue::Float(0.1), ConfigValue::String("x".into())])),
        );
        assert!(entry.contains("`parameters.resource_per_s[1]` is not a number"), "{entry}");
        let no_units = refused("capture_zones", Some(ConfigValue::Indexed(Vec::new())));
        assert!(no_units.contains("refuses its `parameters.capture_zones`"), "{no_units}");
        let restore = refused("restore_multiplier", Some(ConfigValue::Float(1.5)));
        assert!(restore.contains("cannot play"), "{restore}");
        // A unit's shape of another type, and one with an axis as a list (the game would read it raw).
        type Table = Vec<(String, ConfigValue)>;
        let units = |change: &dyn Fn(&mut Table)| {
            let mut parameters = fixtures::research_parameters();
            let (_, ConfigValue::Indexed(units)) = parameters.iter_mut().find(|(name, _)| name == "capture_zones").unwrap()
            else {
                panic!()
            };
            let ConfigValue::Named(unit) = &mut units[1] else { panic!() };
            let (_, ConfigValue::Indexed(shapes)) = unit.iter_mut().find(|(name, _)| name == "shapes").unwrap() else {
                panic!()
            };
            let ConfigValue::Named(shape) = &mut shapes[1] else { panic!() };
            change(shape);
            research_params(&mode(parameters)).unwrap_err().0
        };
        let kind = units(&|shape| shape[0].1 = ConfigValue::Integer(3));
        assert!(kind.contains("unit 1's shape 1: its `type`"), "{kind}");
        let axis = units(&|shape| {
            shape[2].1 = ConfigValue::Indexed(vec![ConfigValue::Float(1.0); 3]);
        });
        assert!(axis.contains("`axis_x` is not a float3"), "{axis}");
    }

    /// A respawn point as a project lists it: its team, its whole seconds of protection and, on skhid's, its milliseconds.
    fn point(team: i32, seconds: Option<i32>, ms: Option<i32>) -> ConfigValue {
        let entries = [("team", Some(team)), ("invulnerability_time", seconds), ("invulnerability_time_ms", ms)];
        ConfigValue::Named(entries.into_iter().filter_map(|(key, value)| Some((key.into(), ConfigValue::Integer(value?)))).collect())
    }

    #[test]
    fn a_points_protection_is_its_milliseconds_else_its_seconds() {
        assert_eq!(point_protection_ms(&point(0, Some(6), None)), Some(6_000));
        assert_eq!(point_protection_ms(&point(2, Some(0), Some(500))), Some(500), "a free-for-all's point");
        assert_eq!(point_protection_ms(&point(2, Some(6), Some(0))), Some(0), "its zero is a time too");
        assert_eq!(point_protection_ms(&point(0, Some(6), Some(-1))), Some(6_000), "the client's hook takes no negative one");
        assert_eq!(point_protection_ms(&point(0, None, None)), Some(0), "a missing key is 0");
        assert_eq!(point_protection_ms(&point(0, Some(-1), None)), None);
        for no_integer in [ConfigValue::Float(500.0), ConfigValue::Boolean(true)] {
            let ConfigValue::Named(mut keys) = point(2, Some(6), None) else { unreachable!("a point's keys") };
            keys.push(("invulnerability_time_ms".into(), no_integer));
            assert_eq!(point_protection_ms(&ConfigValue::Named(keys)), Some(6_000), "the client's hook takes an integer alone");
        }
    }

    /// Each side's own points alone: a free-for-all's project still lists the team points it was copied with.
    #[test]
    fn a_sides_protection_is_the_longest_of_its_own_points() {
        let points = [point(0, Some(4), None), point(0, Some(6), None), point(2, Some(0), Some(500)), point(1, Some(3), None)];
        let points: Vec<&ConfigValue> = points.iter().collect();
        let teams = SpawnProtection::of_points(Sides::Teams, &points);
        assert_eq!((teams, teams.longest()), (SpawnProtection::Teams([Some(6_000), Some(3_000)]), Some(6_000)));
        let own = SpawnProtection::of_points(Sides::Own, &points);
        assert_eq!((own, own.longest()), (SpawnProtection::Own(Some(500)), Some(500)));
        for sides in [Sides::Teams, Sides::Own] {
            assert_eq!(SpawnProtection::of_points(sides, &[]), SpawnProtection::none(sides));
            assert_eq!(SpawnProtection::none(sides).longest(), None);
        }
    }

    /// The players' data (`SRP_GAME_DATA`): 6 s at every team's points on the team maps, 0.5 s at the solo points.
    #[test]
    #[ignore = "needs SRP_GAME_DATA: a release's or this tree's server game data; run alone"]
    fn the_spawn_protection_of_the_game_data_is_6_s_for_teams_and_half_a_second_alone() {
        let path = std::env::var_os(super::super::game_data::GAME_DATA_ENV).expect("SRP_GAME_DATA");
        super::super::game_data::init_from(std::path::Path::new(&path)).expect("its data, alone");
        let mut own = 0;
        for map in playable() {
            eprintln!("{:3} mode {:2} {:32} {:?}", map.id, map.mode.rules(), map.project, map.spawn_protection);
            match map.mode.sides() {
                Sides::Teams => assert_eq!(map.spawn_protection, SpawnProtection::Teams([Some(6_000); 2]), "{}", map.project),
                Sides::Own => {
                    own += 1;
                    assert_eq!(map.spawn_protection, SpawnProtection::Own(Some(500)), "{}", map.project);
                }
            }
        }
        assert!(own > 0, "no map of own sides");
    }

    /// Every Research map of the players' data (`SRP_GAME_DATA`) plays the numbers the pack gives them all.
    #[test]
    #[ignore = "needs SRP_GAME_DATA: a release's or this tree's server game data; run alone"]
    fn the_research_maps_of_the_game_data_play_the_packs_numbers() {
        let path = std::env::var_os(super::super::game_data::GAME_DATA_ENV).expect("SRP_GAME_DATA");
        super::super::game_data::init_from(std::path::Path::new(&path)).expect("its data, alone");
        let maps: Vec<&MapMode> = playable_in(GameMode::Research).collect();
        assert!(!maps.is_empty());
        for map in &maps {
            let research = map.research.unwrap_or_else(|| panic!("{}: no rule", map.id));
            assert_eq!(research.capture_ms, [20000, 18000, 15000, 14900, 14800, 14700, 14600, 14500], "{}", map.id);
            assert_eq!(research.points_rate, [375, 750, 1750], "{}", map.id);
            assert_eq!(
                (research.target, research.award, research.reach, research.half_height),
                (100 * research_rule::MICRO, 100, 0.38, 0.9),
                "{}",
                map.id
            );
            assert_eq!(research.restore_rate, research.capture_rate[0] / 2, "{}", map.id);
            assert_eq!(research.zone_count, 3, "{}", map.id);
            let shapes = research.zones.map(|zone| zone.shape_count);
            eprintln!("{:3} {:24} shapes {shapes:?}", map.id, map.project);
        }
        eprintln!("{} Research maps", maps.len());
    }

    #[test]
    fn a_map_whose_project_the_server_cannot_play_stops_it() {
        // Batteries on a map without its two containers, or with two of
        // one team; a map without a respawn point.
        let batteries = |containers: Vec<(i32, i32)>, respawn_points| fixtures::AddedMap {
            id: MapId::new(201),
            config: "level_12_day_2.options",
            project: "level_12/day_2",
            mode: RuleMode::Batteries.number(),
            containers,
            respawn_points,
            ..fixtures::AddedMap::level_12_tdm()
        };
        for (map, why) in [
            (batteries(Vec::new(), 10), "no battery containers"),
            (batteries(vec![(0, 1), (1, 1)], 10), "not one of each team"),
            (
                batteries(vec![(0, 1), (0, 0)], 10),
                "two battery containers have id 0",
            ),
            (batteries(vec![(0, 1), (2, 0)], 10), "id 2"),
            (batteries(vec![(0, 1), (1, 0)], 0), "no respawn points"),
        ] {
            let message = fixtures::table_of(&fixtures::with_map(&map))
                .unwrap_err()
                .to_string();
            assert!(message.contains("level_12_day_2.options"), "{message}");
            assert!(message.contains(why), "{message}");
        }
        // With them: played, its containers' teams by id.
        let table =
            fixtures::table_of(&fixtures::with_map(&batteries(vec![(1, 0), (0, 1)], 12))).unwrap();
        let map = table.iter().find(|map| map.id == MapId::new(201)).unwrap();
        assert!(map.is_playable());
        assert_eq!(
            (map.respawn_points, map.container_teams),
            (12, Some([1, 0]))
        );
        // Team Deathmatch reads no containers: a project copied from a
        // batteries one with a stray container (one, of an odd id) is played.
        let tdm = fixtures::AddedMap {
            containers: vec![(3, 1)],
            ..fixtures::AddedMap::level_12_tdm()
        };
        let table = fixtures::table_of(&fixtures::with_map(&tdm)).unwrap();
        let map = table.iter().find(|map| map.id == MapId::new(200)).unwrap();
        assert!(map.is_playable());
        assert_eq!(map.container_teams, None);
        // A config of a mode srp does not play has no row, whatever its
        // project.
        let other = fixtures::AddedMap {
            mode: 6,
            respawn_points: 0,
            ..fixtures::AddedMap::level_12_tdm()
        };
        let table = fixtures::table_of(&fixtures::with_map(&other)).unwrap();
        assert!(table.iter().all(|map| map.id != MapId::new(200)));
    }

    fn env_path(name: &str) -> std::path::PathBuf {
        std::path::PathBuf::from(std::env::var_os(name).unwrap_or_else(|| panic!("{name}")))
    }

    /// The server data of 0.26g's archive (`SRP_TEST_RESOURCES_DB`) with
    /// skhid's patches (`SRP_TEST_SKHID_PATCHES`, by spaces) and then
    /// `more` over it, checked as srp checks it at start.
    fn live_data(more: &[std::path::PathBuf]) -> GameData {
        use resources_db::server::{PatchFile, build, url_in};
        let db = env_path("SRP_TEST_RESOURCES_DB");
        let patches: Vec<PatchFile> = std::env::var("SRP_TEST_SKHID_PATCHES")
            .expect("SRP_TEST_SKHID_PATCHES")
            .split_whitespace()
            .map(std::path::PathBuf::from)
            .chain(more.iter().cloned())
            .map(|path| {
                let name = path.file_name().unwrap().to_str().unwrap().to_owned();
                PatchFile {
                    urls: vec![url_in("http://203.0.113.5/patches", &name)],
                    path,
                }
            })
            .collect();
        let built = build(&db, &patches, None).unwrap();
        let mut archive = resources_db::Archive::new(std::io::Cursor::new(built.bytes)).unwrap();
        let data = GameData::from_archive(&mut archive, "live".into()).unwrap();
        super::super::tables::check(&data).unwrap();
        data
    }

    /// The free-for-alls' ids (content edit ffa-1) the test data has: levels
    /// 1 to 8 in their three weathers (London's, 163, is a patch's).
    fn ffa_ids() -> Vec<u16> {
        (46..=60).chain(154..=162).collect()
    }

    /// Each of `table`'s `count` free-for-alls is playable on its own copy
    /// of its level's Team Deathmatch project (`<weather>_4` -> `<weather>_8`,
    /// content edit ffa-projects-1), which holds its team-2 points, with the
    /// owner's kill target and the most players.
    fn free_for_alls_play_on_their_own_projects(table: &[MapMode], count: usize) {
        let ffa: Vec<&MapMode> = table
            .iter()
            .filter(|map| map.mode == GameMode::FreeForAll)
            .collect();
        assert_eq!(ffa.len(), count);
        for map in ffa {
            assert_eq!(map.mode.rules().number(), 8);
            assert_eq!(map.mode.lobby_number(), 8);
            assert!(map.config.starts_with("ffa/"), "{}", map.config);
            assert!(map.is_playable(), "{}", map.config);
            // Exe patch 142 chooses among the first 128 (free_for_all.rs
            // MAX_POINTS): a map past them would leave its last points unused.
            assert!(map.solo_respawn_points <= 128, "{} {}", map.config, map.solo_respawn_points);
            // The STALKER maps' Team Deathmatch is not offered (no dictionary
            // row: stalker-tdm-hold-1) but Training Camp's, which plays a copy
            // of Free for All's project (training-camp-teams-1): nothing to
            // compare with.
            let Some(tdm) = table.iter().find(|other| {
                other.mode == GameMode::TeamDeathmatch
                    && !other.is_stalker()
                    && (other.level, other.weather) == (map.level, map.weather)
            }) else {
                continue;
            };
            assert_eq!(
                map.config,
                format!("ffa/{}8.options", tdm.config.strip_suffix("4.options").unwrap())
            );
            let copy = format!("{}_8", tdm.project.strip_suffix("_4").unwrap());
            assert_eq!(map.project, copy);
            // The copy has TDM's points and its own team-2 points; TDM's
            // project has none of them.
            assert_eq!(
                map.respawn_points - map.solo_respawn_points,
                tdm.respawn_points - tdm.solo_respawn_points
            );
            assert!(tdm.solo_respawn_points < map.solo_respawn_points, "{}", tdm.project);
            assert!(map.solo_respawn_points >= 20, "{} {}", map.config, map.solo_respawn_points);
            assert_eq!((map.kills_to_win, map.match_time), (30, tdm.match_time));
            assert_eq!(map.rules, &[93, 91, 94]);
            assert_eq!(map.mode_name_key, "st_mode_08_name");
        }
    }

    /// The test data's, made of content edit ffa-1 as the content patch
    /// makes them (`game_data::test_archive`).
    #[test]
    fn the_free_for_alls_play_on_their_own_projects() {
        free_for_alls_play_on_their_own_projects(all(), 24);
    }

    /// The live game data: 0.26g's archive (`SRP_TEST_RESOURCES_DB`) with
    /// skhid's patches (`SRP_TEST_SKHID_PATCHES`, by spaces: patch 12 and
    /// patch 14, London) over it. The maps of 0.26g, levels 1 to 8, have
    /// what srp had by hand; London is played too (ids 181 to 183) with
    /// its project's values, and named by its patch.
    #[test]
    #[ignore = "needs 0.26g's resources.db and skhid's patches"]
    fn the_live_data_gives_what_srp_had_by_hand_and_london() {
        let data = live_data(&[]);
        let table = fixtures::table_of(&data).unwrap();
        let played: Vec<&MapMode> = table.iter().filter(|map| map.is_playable()).collect();
        let stock: Vec<MapId> = playable().map(|map| map.id).collect();
        let mut expected = stock.clone();
        expected.extend([181, 182, 183].map(MapId::new));
        assert_eq!(
            played.iter().map(|map| map.id).collect::<Vec<_>>(),
            expected
        );
        for map in &played {
            eprintln!(
                "{:3} level {} weather {} mode {} {:24} respawn points {:2} containers {:?}",
                map.id,
                map.level,
                map.weather,
                map.mode.lobby_number(),
                map.project,
                map.respawn_points,
                map.container_teams
            );
        }
        // The stock maps are as in the test data, and as before.
        for map in table.iter().filter(|map| stock.contains(&map.id)) {
            assert_eq!(Some(map), map_mode(map.id), "{}", map.id);
        }
        as_before(&table, false);
        let london: Vec<&&MapMode> = played.iter().filter(|map| map.level == 9).collect();
        assert_eq!(london.len(), 3);
        for map in london {
            assert_eq!(map.respawn_points, 20, "{}", map.id);
            if map.mode != GameMode::TeamDeathmatch {
                assert_eq!(map.container_teams, Some([1, 0]), "{}", map.id);
            }
            let names = |language| {
                super::super::localization::of(&data, language)
                    .unwrap()
                    .unwrap()
                    .get(map.map_name_key)
                    .map(str::to_owned)
            };
            use super::super::localization::Language;
            assert_eq!(names(Language::English).as_deref(), Some("London"));
            assert_eq!(names(Language::Ukrainian).as_deref(), Some("Лондон"));
        }
    }

    #[test]
    fn a_maps_world_objects_are_its_lone_damage_zones_resupplies_and_anomalies() {
        // level_01/day_2: its two damage zones are its anomalies' own.
        let map = map_mode(MapId::new(61)).unwrap();
        assert_eq!(map.project, "level_01/day_2");
        let objects = map.world_objects;
        assert_eq!((objects.damage_zones, objects.resupply_zones), (0, 2));
        let artefacts: Vec<_> = objects
            .anomalies
            .iter()
            .map(|a| a.artefacts.map(|a| (a.containers, a.artefacts.len())))
            .collect();
        assert_eq!(artefacts, [Some((11, 10)), Some((5, 10))]);
        assert_eq!(objects.artefacts(), 20);
        // Each of its item's core (an active one saves its own bytes).
        let cores: Vec<_> = objects
            .anomalies
            .iter()
            .map(|a| {
                let items = a.artefacts.unwrap().artefacts;
                items.iter().map(|item| item.core).collect::<Vec<_>>()
            })
            .collect();
        assert_eq!(cores, [[Artefact::Lifebone; 10], [Artefact::Spring; 10]]);
        // level_02/evening_2: three lone zones, and the fruit anomaly's
        // seven states.
        let map = map_mode(MapId::new(69)).unwrap();
        assert_eq!(map.project, "level_02/evening_2");
        assert_eq!(map.world_objects.damage_zones, 3);
        let states: Vec<usize> = map.world_objects.anomalies.iter().map(|a| a.states.len()).collect();
        assert_eq!(states, [1, 7]);
        // Every map's objects read, and an untouched world of them reads
        // to its end.
        for map in all().iter().filter(|map| map.has_project) {
            let objects = srp_validate::world::Objects {
                held: &[Held::Grenade, Held::Trap],
                map: map.world_objects,
            };
            let bytes = untouched_objects(objects.held.iter().copied(), map.world_objects);
            let context = srp_validate::world::Context {
                time: 0,
                places: 1,
                game_mode: 2,
                batteries: 0,
                respawn_points: None,
                team_2_points: None,
                profiles: None,
                artefacts: None,
                objects: Some(&objects),
                inventory: None,
                dict_ids: None,
                artefact_hunt: None,
                catch_the_battery: None,
                kind: srp_validate::world::WorldBeyond::Plain,
                clips: None,
            };
            let section = srp_validate::world::Section { at: 0, bytes: &bytes };
            assert_eq!(srp_validate::world::objects(&section, &context), Ok(()), "{}", map.project);
        }
    }

    #[test]
    fn an_artefact_item_without_data_amount_stops_the_data() {
        let stock = super::super::game_data::shared();
        let dictionary = Dictionary::parse(stock.file(super::super::dictionary::PATH).unwrap()).unwrap();
        assert!(derive(stock, &dictionary).is_ok());
        let path = "gameplay/items/artefacts/artefact_lifebone.options";
        let mut config = ConfigValue::parse(stock.file(path).unwrap()).unwrap();
        let Some(ConfigValue::Named(data)) = (match &mut config {
            ConfigValue::Named(entries) => entries
                .iter_mut()
                .find(|(key, _)| key == "data")
                .map(|(_, data)| data),
            _ => None,
        }) else {
            panic!("the lifebone has data")
        };
        assert!(data.iter().any(|(key, _)| key == "amount"));
        data.retain(|(key, _)| key != "amount");
        let data = stock.laid_over("no amount", vec![(path.to_owned(), config.to_bytes().unwrap())]);
        let refused = derive(&data, &dictionary).unwrap_err().to_string();
        assert!(refused.contains("data.amount"), "{refused}");
    }

    #[test]
    fn an_anomalys_states_are_in_the_games_order() {
        let order = |select_priority, energy_threshold, shoot_trigger, zone_activity_trigger| StateOrder {
            select_priority,
            energy_threshold,
            shoot_trigger,
            zone_activity_trigger,
        };
        // The higher priority first, then the higher threshold (the fruit
        // anomaly's seven states are by threshold, the lowest first).
        let mut states: Vec<(StateOrder, u32)> = [0, 20, 400, 1000]
            .into_iter()
            .map(|threshold| (order(1, threshold, false, false), threshold as u32))
            .collect();
        states.push((order(2, 0, false, false), 2000));
        insertion_sort(&mut states);
        let sorted: Vec<u32> = states.iter().map(|(_, tag)| *tag).collect();
        assert_eq!(sorted, [2000, 1000, 400, 20, 0]);
        // At a tie the comparer is not a strict order: as the game, a state
        // with its zone trigger goes before every one it ties with.
        let mut states = vec![
            (order(0, 0, false, false), 1),
            (order(0, 0, false, true), 2),
            (order(0, 0, false, false), 3),
            (order(0, 0, false, true), 4),
        ];
        insertion_sort(&mut states);
        let sorted: Vec<u32> = states.iter().map(|(_, tag)| *tag).collect();
        assert_eq!(sorted, [4, 2, 1, 3]);
    }
}
