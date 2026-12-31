//! What the server's bots play, and where ([`BOT_PLAYS`], asked by [`plays`]), and the settings of
//! "Player vs Bots" that more than one server reads (the lobby, the match server, the rewards). The
//! mode itself is the lobby's (`lobby_server::v026g::pvb`, which documents every setting).
//!
//! - `SRP_PVB` (default on): whether the mode is offered at all;
//! - `SRP_PVB_MAX_MATCHES` (default 5, 1 to 20): the most matches against
//!   the server's bots at once; the match server keeps that many bots'
//!   maps in memory at most when the mode is on;
//! - `SRP_PVB_MIN_ACTIONS` (default 8, 0 to 1000; 0 disables): minimum
//!   `kills + assists + 2 * batteries` required in PvB for finish silver,
//!   floor top-up, and loot drops over the whole of play (a late joiner
//!   needs its share of play's, rounded up);

use std::collections::HashMap;
use std::sync::LazyLock;

use survarium::v026g::loadouts::BotEquipment;
use survarium::v026g::lobby::rooms::rules;
use survarium::v026g::maps::{self, GameMode, MapId, MapMode, MatchMap, Sides};
use survarium::v026g::twist::{self, Pick, Played, Twist, Version};

use super::match_kind::{BotsFrom, Entry};
use crate::matchmaking_policy::BotFill;

/// Each project belongs to exactly one group. Every member points directly
/// at the first project, including the first itself. No chains or cycles.
static PROJECTS: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| {
    let mut projects = HashMap::new();
    for row in include_str!("bot-projects.tsv").lines() {
        if row.is_empty() || row.starts_with('#') {
            continue;
        }
        let source = row.split_once('\t').map_or(row, |(first, _)| first);
        for project in row.split('\t') {
            assert!(!project.is_empty(), "empty bot project in {row}");
            let previous = projects.insert(project, source);
            assert!(previous.is_none(), "repeated bot project {project}");
        }
    }
    projects
});

/// Resolve only bot assets. The game, room, ballot and match history all
/// retain the selected map. Unlisted projects used in local runs stand alone.
pub fn bot_project(map: &MapMode) -> &'static str {
    PROJECTS.get(map.project).copied().unwrap_or(map.project)
}

/// The server's bots of a match: how many players they fill it to, and what one of them wears. The lobby says it of a match it
/// makes; a match that has it has bots now or may get some while it is played, one that has none gets none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MatchBots {
    pub fill: BotFill,
    /// Its tier is the one the bots' skill starts at, also in a match that starts with no bot.
    pub equipment: BotEquipment,
}

/// A match the server's bots play, and where players can make it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BotPlay {
    pub what: What,
    from: &'static [BotsFrom],
}

/// What a match plays, as the bots' table names it: each match one way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    /// A mode of two teams, as [`Self::team`] makes it.
    Team(GameMode),
    /// A version of the free-for-all.
    Lone(Version),
}

impl What {
    /// A mode of two teams. Panics on one where each player is alone, which is a [`Self::Lone`]: in a constant, as every
    /// row is, that stops the build.
    pub const fn team(mode: GameMode) -> Self {
        assert!(matches!(mode.sides(), Sides::Teams), "each player alone: `What::Lone` names its version");
        Self::Team(mode)
    }

    pub fn of(played: &Played) -> Self {
        played.version().map_or(Self::Team(played.mode()), Self::Lone)
    }

    /// The mode of the map it is played on.
    pub const fn mode(self) -> GameMode {
        match self {
            Self::Team(mode) => mode,
            Self::Lone(version) => version.mode(),
        }
    }
}

/// Everywhere a match with the server's bots is made.
pub const EVERYWHERE: &[BotsFrom] =
    &[BotsFrom::Play, BotsFrom::Room(Entry::Pin), BotsFrom::Room(Entry::Open), BotsFrom::Standing];

/// What the server's bots play, and where: the one list. A row taken out is gone from the Player vs Bots menu, the
/// rooms' bot cards, the match server and the offline server alike. The maps are those of the row's mode whose bot
/// project is in `bot-projects.tsv`. The match server also checks its objective rules (`bots::objective`), and
/// `bots::tests::pvb_modes` that every mode here is played there. A new row goes last: a menu too full for every map
/// leaves out those of the last rows first ([`added`]).
pub const BOT_PLAYS: &[BotPlay] = &[
    BotPlay { what: What::team(GameMode::Batteries), from: EVERYWHERE },
    BotPlay { what: What::team(GameMode::TimedBatteries), from: EVERYWHERE },
    BotPlay { what: What::team(GameMode::TeamDeathmatch), from: EVERYWHERE },
    BotPlay { what: What::team(GameMode::Blackout), from: EVERYWHERE },
    BotPlay { what: What::team(GameMode::FactionWars), from: EVERYWHERE },
    BotPlay { what: What::team(GameMode::Research), from: EVERYWHERE },
    BotPlay { what: What::Lone(Version::Plain), from: EVERYWHERE },
    BotPlay { what: What::Lone(Version::Twist(Twist::Racket)), from: EVERYWHERE },
    BotPlay { what: What::Lone(Version::Twist(Twist::Cowboy)), from: EVERYWHERE },
    BotPlay { what: What::Lone(Version::Twist(Twist::Roulette)), from: EVERYWHERE },
    BotPlay { what: What::Lone(Version::Twist(Twist::Pistols)), from: EVERYWHERE },
    BotPlay { what: What::Lone(Version::CatchTheBattery), from: EVERYWHERE },
    BotPlay { what: What::Lone(Version::ArmsRace), from: EVERYWHERE },
    BotPlay { what: What::team(GameMode::ArtefactHunt), from: EVERYWHERE },
];

/// Holds a team row written without [`What::team`] to it too. A free-for-all as a team row would be offered nowhere, and
/// nothing would say so: [`What::of`] never names a match that way.
const _: () = {
    let mut at = 0;
    while at < BOT_PLAYS.len() {
        if let What::Team(mode) = BOT_PLAYS[at].what {
            What::team(mode);
        }
        at += 1;
    }
};

/// Where `mode` stands among the modes the bots play, by the order they were added ([`BOT_PLAYS`]); one the table has
/// not is newer than all.
pub fn added(mode: GameMode) -> usize {
    BOT_PLAYS.iter().position(|play| play.what.mode() == mode).unwrap_or(BOT_PLAYS.len())
}

/// A room of any equipment level ([`twist::choices`]).
const ANY_LEVEL: u8 = 0;

/// The table and what it is read with: the server's ([`OFFER`]), or a test's.
struct Offer<'a> {
    plays: &'a [BotPlay],
    projects: &'a HashMap<&'static str, &'static str>,
    /// Whether the game data has Free for All's sizes (`pvb/ffa_sizes`). Without them no version of the free-for-all
    /// is offered: bots would have no size to fill its match to.
    lone_sizes: bool,
}

static OFFER: LazyLock<Offer<'static>> =
    LazyLock::new(|| Offer { plays: BOT_PLAYS, projects: &PROJECTS, lone_sizes: rules().pvb.ffa.is_some() });

impl Offer<'_> {
    fn offers(&self, what: What, from: BotsFrom) -> bool {
        let sized = match what {
            What::Team(_) => true,
            What::Lone(_) => self.lone_sizes,
        };
        sized && self.plays.iter().any(|play| play.what == what && play.from.contains(&from))
    }

    /// Whether the bots have a project for `map`. A listed port can have a different level id. Its exact source must
    /// be playable in the same place and mode.
    fn has_project(&self, map: &MapMode) -> bool {
        self.projects.get(map.project).is_some_and(|&source| {
            maps::playable_in(map.mode).any(|other| other.project == source && other.place() == map.place())
        })
    }

    fn plays(&self, played: &Played, from: BotsFrom) -> bool {
        self.offers(What::of(played), from) && self.has_project(played.map())
    }

    fn card_plays(&self, map: MatchMap, version: Version, from: BotsFrom) -> bool {
        self.offers(What::Lone(version), from)
            && self.has_project(map.map())
            && twist::version_map(map, version).is_some_and(|played_on| self.has_project(played_on.map()))
    }

    fn versions(&self, map: MatchMap, max_level: u8, from: BotsFrom) -> impl Iterator<Item = Pick> {
        twist::choices(map, max_level)
            .map(|(pick, _)| pick)
            .filter(move |pick| self.card_plays(map, pick.version(), from))
    }

    /// Whether [`maps`] has `map`: a free-for-all's by what its card may draw on it, any other by its own mode.
    fn has_map(&self, map: MatchMap, from: BotsFrom) -> bool {
        let as_it_is = Played::plain(map);
        match What::of(&as_it_is) {
            What::Lone(Version::Plain) => self.versions(map, ANY_LEVEL, from).next().is_some(),
            What::Team(_) | What::Lone(Version::Twist(_) | Version::CatchTheBattery | Version::ArmsRace) => {
                self.plays(&as_it_is, from)
            }
        }
    }

    /// The maps with bots from any of `places`.
    fn maps(&self, places: &[BotsFrom]) -> Vec<MapId> {
        let mut choices: Vec<_> = maps::playable()
            .filter(|map| {
                MatchMap::of(map.id).is_some_and(|map| places.iter().any(|&from| self.has_map(map, from)))
            })
            .collect();
        // School v0.21 rain has ids 1 and 2. Keep the existing menu first for
        // older clients and group each new port's weathers in room menu order.
        choices.sort_by_key(|map| {
            (map.build == maps::Build::V021).then_some((map.level, maps::weather::list_place(map.weather)))
        });
        choices.into_iter().map(|map| map.id).collect()
    }
}

/// Whether the server's bots play `played` in a match made at `from`: the one question of whoever makes or takes
/// such a match, each with its own `from`.
pub fn plays(played: &Played, from: BotsFrom) -> bool {
    OFFER.plays(played, from)
}

/// Whether the table has `what` at `from`, whatever the map: for a text about the mode. A card is asked by
/// [`card_plays`], a match made by [`plays`].
pub fn offers(what: What, from: BotsFrom) -> bool {
    OFFER.offers(what, from)
}

/// Whether a card on free-for-all `map` may play `version` with bots from `from`: the table has it there, and the bots
/// have the project of `map`, whose id the lists carry ([`maps`]), and of the map the version is played on
/// ([`twist::version_map`]), so that the match it makes is one of [`plays`].
pub fn card_plays(map: MatchMap, version: Version, from: BotsFrom) -> bool {
    OFFER.card_plays(map, version, from)
}

/// The free-for-all's versions offered with bots at `from` on `map`, in a room of `max_level` (0: any): what a card of
/// players could draw there ([`twist::choices`]), cut to what bots play ([`card_plays`]). None on another mode's map.
pub fn versions(map: MatchMap, max_level: u8, from: BotsFrom) -> impl Iterator<Item = Pick> {
    OFFER.versions(map, max_level, from)
}

/// The maps offered with bots at `from`: every map a match there is played on, and every free-for-all map a card
/// there may draw a version on (Catch the Battery's and Arms Race's cards are drawn on it and play their own).
pub fn maps(from: BotsFrom) -> &'static [MapId] {
    static PLAY: LazyLock<Vec<MapId>> = LazyLock::new(|| OFFER.maps(&[BotsFrom::Play]));
    static PIN_ROOM: LazyLock<Vec<MapId>> = LazyLock::new(|| OFFER.maps(&[BotsFrom::Room(Entry::Pin)]));
    static OPEN_ROOM: LazyLock<Vec<MapId>> = LazyLock::new(|| OFFER.maps(&[BotsFrom::Room(Entry::Open)]));
    static STANDING: LazyLock<Vec<MapId>> = LazyLock::new(|| OFFER.maps(&[BotsFrom::Standing]));
    match from {
        BotsFrom::Play => &PLAY,
        BotsFrom::Room(Entry::Pin) => &PIN_ROOM,
        BotsFrom::Room(Entry::Open) => &OPEN_ROOM,
        BotsFrom::Standing => &STANDING,
    }
}

/// The maps of [`maps`] of every `from` together: whose bot files are kept, and the boards of matches played. Whether a
/// match may be made is [`plays`]' to say.
pub static MAPS: LazyLock<Vec<MapId>> = LazyLock::new(|| OFFER.maps(EVERYWHERE));

/// [`MAPS`], retaining each weather and mode's actual dictionary entry.
pub fn offered_maps() -> impl Iterator<Item = &'static MapMode> {
    MAPS.iter().filter_map(|&id| maps::map_mode(id))
}

/// All source projects needed by the server and offline updater, once each.
pub fn bot_projects() -> Vec<&'static str> {
    let mut sources: Vec<_> = offered_maps().map(bot_project).collect();
    sources.sort_unstable();
    sources.dedup();
    sources
}

/// [`bot_projects`] and those of the retired maps the bots played ([`MapMode::retired`]): the projects whose files stay
/// in the list the offline updater reads, which deletes from a player's folder what it no longer lists. No match is
/// played on a retired one.
pub fn kept_projects() -> Vec<&'static str> {
    let retired = maps::all().iter().filter(|map| map.retired && PROJECTS.contains_key(map.project));
    let mut sources = bot_projects();
    sources.extend(retired.map(bot_project));
    sources.sort_unstable();
    sources.dedup();
    sources
}

/// `SRP_PVB_MAX_MATCHES` when unset.
pub const DEFAULT_MAX_MATCHES: usize = 5;
/// `SRP_PVB_MIN_ACTIONS` when unset: minimum `kills + assists + 2 * batteries`
/// required in PvB for finish silver, floor top-up, and drops.
pub const DEFAULT_MIN_ACTIONS: u32 = 8;
/// Highest `SRP_PVB_MIN_ACTIONS` accepted.
pub const MOST_MIN_ACTIONS: u32 = 1000;
/// The most `SRP_PVB_MAX_MATCHES` may be.
pub const MOST_MATCHES: usize = 20;

/// `SRP_PVB` when unset or empty: on, so that a deployment that loses the
/// variable keeps the mode the release was benched with.
pub const DEFAULT_ENABLED: bool = true;

/// `SRP_PVB`: `on`/`off` (and 1/0, true/false, yes/no); unset or empty is
/// [`DEFAULT_ENABLED`]; anything else is an error in the log and off.
pub fn enabled_from(value: Option<&str>) -> bool {
    match value
        .map(|value| value.trim().to_ascii_lowercase())
        .as_deref()
    {
        None | Some("") => DEFAULT_ENABLED,
        Some("on" | "1" | "true" | "yes") => true,
        Some("off" | "0" | "false" | "no") => false,
        Some(other) => {
            log::error!("SRP_PVB is `{other}`; it must be on or off. Using off");
            false
        }
    }
}
/// `SRP_PVB_MAX_MATCHES`: 1 to [`MOST_MATCHES`].
pub fn max_matches_from(value: Option<&str>) -> usize {
    let Some(value) = value.map(str::trim).filter(|value| !value.is_empty()) else {
        return DEFAULT_MAX_MATCHES;
    };
    match value.parse::<usize>() {
        Ok(count) if (1..=MOST_MATCHES).contains(&count) => count,
        _ => {
            log::error!(
                "SRP_PVB_MAX_MATCHES is `{value}`; it must be 1 to {MOST_MATCHES}. Using \
                 {DEFAULT_MAX_MATCHES}"
            );
            DEFAULT_MAX_MATCHES
        }
    }
}

/// `SRP_PVB_MIN_ACTIONS`: 0 to [`MOST_MIN_ACTIONS`] (0 disables).
pub fn min_actions_from(value: Option<&str>) -> u32 {
    let Some(value) = value.map(str::trim).filter(|value| !value.is_empty()) else {
        return DEFAULT_MIN_ACTIONS;
    };
    match value.parse::<u32>() {
        Ok(actions) if actions <= MOST_MIN_ACTIONS => actions,
        _ => {
            log::error!(
                "SRP_PVB_MIN_ACTIONS is `{value}`; it must be 0 to {MOST_MIN_ACTIONS}. \
                 Using {DEFAULT_MIN_ACTIONS}"
            );
            DEFAULT_MIN_ACTIONS
        }
    }
}

fn var(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

/// [`enabled_from`] of the environment (on when unset: [`DEFAULT_ENABLED`]).
pub fn enabled() -> bool {
    enabled_from(var("SRP_PVB").as_deref())
}

/// [`max_matches_from`] of the environment.
pub fn max_matches() -> usize {
    max_matches_from(var("SRP_PVB_MAX_MATCHES").as_deref())
}

/// [`min_actions_from`] of the environment, read once.
pub fn min_actions() -> u32 {
    static VALUE: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *VALUE.get_or_init(|| min_actions_from(var("SRP_PVB_MIN_ACTIONS").as_deref()))
}

/// How many bots' maps the match server may keep in memory at once: what
/// `SRP_MAPDATA_AT_ONCE` asks for, and with the mode on at least one for
/// each match against bots that may run (`SRP_PVB_MAX_MATCHES`).
pub fn maps_at_once(at_once: usize, enabled: bool, max_matches: usize) -> usize {
    if enabled {
        at_once.max(max_matches)
    } else {
        at_once
    }
}

#[cfg(test)]
mod tests {
    use std::ops::RangeInclusive;

    use survarium::v026g::cowboy::Variation;
    use survarium::v026g::twist::{Armed, OpenPlay};

    use super::*;

    const RACKET: Version = Version::Twist(Twist::Racket);

    /// The maps of two teams offered with bots before the table was (2026-12-22), as that code listed them: the test
    /// data's.
    const BEFORE: &[RangeInclusive<u16>] = &[61..=106, 109..=110, 117..=140, 219..=242, 724..=747];
    /// The same on revision 103's game data: then School's, Chemical Plant's and Rudnya's v0.21 ports, by weather.
    const BEFORE_ON_103: &[RangeInclusive<u16>] = &[
        61..=106, 109..=110, 117..=140, 145..=149, 181..=203, 206..=207, 219..=242, 245..=246, 272..=287, 290..=298,
        515..=517, 707..=708, 724..=748, 751..=753, 765..=767, 9..=9, 174..=174, 176..=176, 755..=755, 3..=4,
        719..=719, 756..=756, 1..=2, 720..=720, 757..=757, 266..=267, 721..=721, 762..=762, 270..=271, 722..=722,
        763..=763, 268..=269, 723..=723, 764..=764,
    ];

    /// The original levels' Artifact Hunt by day: all its maps with bots.
    const HUNT: [u16; 8] = [300, 303, 306, 309, 312, 315, 318, 321];

    /// Every place offers the maps of two teams `before` lists, in its order, and beside them [`HUNT`]'s that the game data
    /// has and, with Free for All's sizes in it, each map where every player is alone whose project the bots have.
    fn offered_as(before: &[RangeInclusive<u16>]) {
        let before: Vec<u16> = before.iter().cloned().flatten().collect();
        let hunt: Vec<u16> = HUNT.into_iter().filter(|&id| maps::map_mode(MapId::new(id)).is_some()).collect();
        let of = |maps: &[MapId], kept: &dyn Fn(GameMode) -> bool| -> Vec<u16> {
            let has = |id: &&MapId| maps::map_mode(**id).is_some_and(|map| kept(map.mode));
            maps.iter().filter(has).map(|id| id.get()).collect()
        };
        let mut alone: Vec<u16> = maps::playable()
            .filter(|map| OFFER.lone_sizes && map.mode.sides() == Sides::Own && PROJECTS.contains_key(map.project))
            .map(|map| map.id.get())
            .collect();
        alone.sort_unstable();
        assert_eq!(!alone.is_empty(), OFFER.lone_sizes);
        let other_teams = |mode: GameMode| mode.sides() == Sides::Teams && mode != GameMode::ArtefactHunt;
        for (maps, place) in EVERYWHERE.iter().map(|&from| (maps(from), format!("{from:?}"))).chain([(&MAPS[..], "all".into())]) {
            assert_eq!(of(maps, &other_teams), before, "{place}");
            assert_eq!(of(maps, &|mode| mode == GameMode::ArtefactHunt), hunt, "{place}");
            let mut lone = of(maps, &|mode| mode.sides() == Sides::Own);
            lone.sort_unstable();
            assert_eq!(lone, alone, "{place}");
        }
    }

    #[test]
    fn every_room_kind_offers_every_map_the_bots_have() {
        offered_as(BEFORE);
    }

    /// `SRP_GAME_DATA=<revision 103's server-game-data.db> cargo test -p session --lib -- --ignored --exact
    /// v026g::pvb::tests::every_room_kind_offers_every_map_the_bots_have_on_revision_103`.
    #[test]
    #[ignore = "needs SRP_GAME_DATA: revision 103's server game data; run alone"]
    fn every_room_kind_offers_every_map_the_bots_have_on_revision_103() {
        let path = std::env::var_os(survarium::v026g::game_data::GAME_DATA_ENV).expect("SRP_GAME_DATA");
        survarium::v026g::game_data::init_from(std::path::Path::new(&path)).expect("its data, alone");
        offered_as(BEFORE_ON_103);
        a_match_is_played_where_its_map_is_offered();
    }

    /// The question of a match and the list of maps agree on every map there is, and an offered free-for-all map is
    /// played with bots in every version a card of players could draw on it: with the server's projects, and with
    /// Rudnya's Batteries alone.
    #[test]
    fn a_match_is_played_where_its_map_is_offered() {
        let rudnya = PROJECTS.iter().filter(|(_, source)| **source == "level_01/day_2");
        let rudnya: HashMap<_, _> = rudnya.map(|(&project, &source)| (project, source)).collect();
        let cut = Offer { plays: BOT_PLAYS, projects: &rudnya, lone_sizes: true };
        assert!(!cut.maps(EVERYWHERE).is_empty() && cut.maps(EVERYWHERE).len() < MAPS.len());
        for offer in [&*OFFER, &cut] {
            for &from in EVERYWHERE {
                let offered = offer.maps(&[from]);
                for map in maps::all().iter().filter_map(|map| MatchMap::of(map.id)) {
                    let id = map.map().id;
                    let here = offered.contains(&id);
                    assert_eq!(offer.plays(&Played::plain(map), from), here, "{id} {from:?}");
                    let versions: Vec<Pick> = offer.versions(map, ANY_LEVEL, from).collect();
                    let drawn = twist::choices(map, ANY_LEVEL).map(|(pick, _)| pick).filter(|_| here);
                    assert_eq!(versions, drawn.collect::<Vec<_>>(), "{id} {from:?}");
                    if let Some(saloon) = Played::twisted(map, Armed::Cowboy(Variation::Colt)) {
                        assert_eq!(offer.plays(&saloon, from), here, "{id} {from:?}");
                    }
                }
            }
        }
    }

    /// Each row has a match of its own, so taking it out takes the match out, and is offered somewhere. Every version of
    /// the free-for-all is offered everywhere, as decided on 2026-12-21.
    #[test]
    fn the_table_names_each_match_once() {
        for (n, play) in BOT_PLAYS.iter().enumerate() {
            assert!(BOT_PLAYS[..n].iter().all(|other| other.what != play.what), "{:?} twice", play.what);
            assert!(!play.from.is_empty(), "{:?} is offered nowhere", play.what);
            assert_eq!(matches!(play.what, What::Team(_)), play.what.mode().sides() == Sides::Teams, "{:?}", play.what);
        }
        let has_row = |mode: &GameMode| BOT_PLAYS.iter().any(|play| play.what.mode() == *mode);
        let modes: Vec<GameMode> = GameMode::ALL.into_iter().filter(has_row).collect();
        use GameMode::{
            ArtefactHunt, Batteries, Blackout, FactionWars, FreeForAll, Research, TeamDeathmatch, TimedBatteries,
        };
        let teams = [Batteries, TimedBatteries, TeamDeathmatch, Research, Blackout, FactionWars, ArtefactHunt];
        let (team_modes, lone_modes): (Vec<GameMode>, Vec<GameMode>) =
            modes.into_iter().partition(|mode| mode.sides() == Sides::Teams);
        assert_eq!(team_modes, teams);
        assert_eq!(lone_modes, [FreeForAll, GameMode::CatchTheBattery, GameMode::ArmsRace]);
        for pick in twist::versions_in_order() {
            for &from in EVERYWHERE {
                assert!(offers(What::Lone(pick.version()), from), "{pick:?} {from:?}");
            }
        }
        // Artifact Hunt too, on a map of the players' data: the test data has none of it.
        for &from in EVERYWHERE {
            assert!(offers(What::team(ArtefactHunt), from), "{from:?}");
        }
        assert_eq!(PROJECTS.iter().filter(|(project, _)| project.ends_with("_ah")).count(), HUNT.len());
        assert!(PROJECTS.iter().all(|(project, source)| !project.ends_with("_ah") || project == source));
    }

    /// Game data made before Free for All's sizes: its bots have nothing to fill the match to.
    #[test]
    fn no_free_for_all_is_offered_without_its_sizes() {
        let old = Offer { plays: BOT_PLAYS, projects: &PROJECTS, lone_sizes: false };
        for play in BOT_PLAYS {
            for &from in play.from {
                let team = matches!(play.what, What::Team(_));
                assert_eq!(old.offers(play.what, from), team, "{:?} {from:?}", play.what);
            }
        }
        let alone = |id: &MapId| maps::map_mode(*id).is_some_and(|map| map.mode.sides() == Sides::Own);
        assert!(!old.maps(EVERYWHERE).iter().any(alone));
        assert!(OFFER.maps(EVERYWHERE).iter().any(alone));
    }

    /// A row of [`BOT_PLAYS`] of such a mode stops the build, however it is written.
    #[test]
    fn a_mode_of_each_player_alone_is_no_team_row() {
        for mode in GameMode::ALL {
            let made = std::panic::catch_unwind(|| What::team(mode)).is_ok();
            assert_eq!(made, mode.sides() == Sides::Teams, "{mode:?}");
        }
    }

    /// The free-for-all maps of the test data, each its own bot project, whatever the real list shares.
    fn lone_projects() -> HashMap<&'static str, &'static str> {
        maps::playable_in(GameMode::FreeForAll).map(|map| (map.project, map.project)).collect()
    }

    fn free_for_all(open: OpenPlay) -> MatchMap {
        let map = maps::playable_in(GameMode::FreeForAll).find(|map| map.open_play == open).expect("such a map");
        MatchMap::of(map.id).expect("it is playable")
    }

    /// A made-up table with one version at one place: it is offered there alone, by every question, and no other
    /// version is.
    #[test]
    fn a_row_offers_its_version_at_its_own_places_alone() {
        let projects = lone_projects();
        let ffa = free_for_all(OpenPlay::Any);
        let racket = Played::twisted(ffa, Armed::Racket(survarium::v026g::racket::Gun::Ak12)).unwrap();
        let all: Vec<MapId> = maps::playable_in(GameMode::FreeForAll).map(|map| map.id).collect();
        for place in EVERYWHERE {
            let plays = [BotPlay { what: What::Lone(RACKET), from: std::slice::from_ref(place) }];
            let offer = Offer { plays: &plays, projects: &projects, lone_sizes: true };
            for from in EVERYWHERE {
                let here = from == place;
                assert_eq!(offer.offers(What::Lone(RACKET), *from), here, "{place:?} {from:?}");
                assert_eq!(offer.plays(&racket, *from), here, "{place:?} {from:?}");
                assert!(!offer.plays(&Played::plain(ffa), *from), "the plain one has no row");
                let versions: Vec<Pick> = offer.versions(ffa, 15, *from).collect();
                assert_eq!(versions, if here { vec![Pick::Racket] } else { Vec::new() }, "{place:?} {from:?}");
                assert_eq!(offer.maps(&[*from]), if here { all.clone() } else { Vec::new() }, "{place:?} {from:?}");
            }
            assert_eq!(offer.maps(EVERYWHERE), all);
            // Without the bots' project of its map it is offered nowhere.
            let no_projects = HashMap::new();
            let offer = Offer { plays: &plays, projects: &no_projects, lone_sizes: true };
            assert!(!offer.plays(&racket, *place) && offer.maps(&[*place]).is_empty());
        }
    }

    /// A version is offered on the maps and at the levels a card of players could draw it: a map played with a twist
    /// only is no map of the plain version's, a room below every band has no Pistols. A map is offered if some room
    /// could draw the version on it.
    #[test]
    fn a_version_is_offered_where_a_card_could_draw_it() {
        let projects = lone_projects();
        let from = BotsFrom::Play;
        let of = |version| [BotPlay { what: What::Lone(version), from: EVERYWHERE }];
        let (any, twisted) = (free_for_all(OpenPlay::Any), free_for_all(OpenPlay::Twisted));

        let plain = of(Version::Plain);
        let offer = Offer { plays: &plain, projects: &projects, lone_sizes: true };
        assert_eq!(offer.versions(any, 15, from).collect::<Vec<_>>(), [Pick::Plain]);
        assert_eq!(offer.versions(twisted, 15, from).count(), 0);
        let maps = offer.maps(&[from]);
        assert!(maps.contains(&any.map().id) && !maps.contains(&twisted.map().id));

        let pistols = of(Version::Twist(Twist::Pistols));
        let offer = Offer { plays: &pistols, projects: &projects, lone_sizes: true };
        assert_eq!(offer.versions(any, 15, from).collect::<Vec<_>>(), [Pick::Pistols]);
        assert_eq!(offer.versions(any, 4, from).count(), 0);
        assert!(offer.maps(&[from]).contains(&any.map().id));

        // Both Saloons are one version.
        let saloon = of(Version::Twist(Twist::Cowboy));
        let offer = Offer { plays: &saloon, projects: &projects, lone_sizes: true };
        let both = [Pick::Cowboy(Variation::WinchesterAndColt), Pick::Cowboy(Variation::Colt)];
        assert_eq!(offer.versions(any, 15, from).collect::<Vec<_>>(), both);
    }

    #[test]
    fn the_settings_read_as_documented() {
        assert!(enabled_from(None) && enabled_from(Some("")) && enabled_from(Some("  ")));
        assert!(!enabled_from(Some("off")) && !enabled_from(Some("0")) && !enabled_from(Some(" No ")));
        assert!(enabled_from(Some(" ON ")));
        assert!(!enabled_from(Some("maybe")));
        assert_eq!(max_matches_from(None), 5);
        assert_eq!(max_matches_from(Some("3")), 3);
        assert_eq!(max_matches_from(Some("0")), 5);
        assert_eq!(max_matches_from(Some("21")), 5);
        assert_eq!(min_actions_from(None), DEFAULT_MIN_ACTIONS);
        assert_eq!(min_actions_from(Some("0")), 0);
        assert_eq!(min_actions_from(Some("5")), 5);
        assert_eq!(min_actions_from(Some("bad")), DEFAULT_MIN_ACTIONS);
        // The maps follow the cap only with the mode on.
        assert_eq!(maps_at_once(1, true, 5), 5);
        assert_eq!(maps_at_once(1, false, 5), 1);
        assert_eq!(maps_at_once(8, true, 5), 8);
    }
}
