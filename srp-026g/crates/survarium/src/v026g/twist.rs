//! A free-for-all's twists (`docs/notes/ffa.md`, "Twists"): a match of a free-for-all map played
//! with every kit's guns changed by the server, the map and its rules as they are. A twist is no
//! map of its own (the owner, 2026-11-14: "we will add more maps in the future": the match
//! options' map id is one byte, and a mode's own copies of the 33 free-for-all maps would take a
//! third of what is left); the rooms' vote draws one for its free-for-all cards
//! (`session::v026g::rooms`), and the lobby names it by its own mode number.
//!
//! Catch the Battery (`docs/notes/catch-the-battery.md`) is drawn by the same cards and shares (the
//! owner, 2026-12-02: "it should be ffa: catch the battery", "make sure it is the same as other FFA
//! modes"), but it changes the map and the rules, not the kits: a card that draws it plays that
//! mode's own map of the free-for-all's level and weather ([`catch_the_battery_map`]).

use binary_config_parser::tree::ConfigValue;

use super::arms_race::Tier;
use super::cowboy::Variation;
use super::faction_wars::Matchup;
use super::maps::{self, GameMode, MapMode, MatchMap};
use super::match_msgs::static_info::MatchProfile;
use super::pistols::{self, Pair};
use super::racket::Gun;
use super::roulette::{Band, Hand};

/// What a free-for-all card of a server's room plays, as its share draws it ([`draw`]): the plain
/// mode, a twist, armed for the room by [`draw`], or Catch the Battery on its map's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pick {
    Plain,
    Racket,
    Cowboy(Variation),
    Roulette,
    Pistols,
    CatchTheBattery,
    ArmsRace,
}

impl Pick {
    /// What it plays, whatever it is armed with.
    pub const fn version(self) -> Version {
        match self {
            Self::Plain => Version::Plain,
            Self::Racket => Version::Twist(Twist::Racket),
            Self::Cowboy(_) => Version::Twist(Twist::Cowboy),
            Self::Roulette => Version::Twist(Twist::Roulette),
            Self::Pistols => Version::Twist(Twist::Pistols),
            Self::CatchTheBattery => Version::CatchTheBattery,
            Self::ArmsRace => Version::ArmsRace,
        }
    }

    /// What a list of the picks a room of `max_level` (0: any) may play names it by ([`choices`]; the
    /// Player vs Bots menu). Roulette is one pick with one name whatever its band, which is drawn when
    /// it is played ([`play`]): it is listed by the highest band the room allows, `None` without one.
    pub fn lobby_mode(self, max_level: u8) -> Option<LobbyMode> {
        Some(match self {
            Self::Plain => LobbyMode::Plain(GameMode::FreeForAll),
            Self::Racket => LobbyMode::Racket,
            Self::Cowboy(variation) => LobbyMode::Cowboy(variation),
            Self::Roulette => LobbyMode::Roulette(Band::allowed(max_level).last()?),
            Self::Pistols => LobbyMode::Pistols,
            Self::CatchTheBattery => LobbyMode::Plain(GameMode::CatchTheBattery),
            Self::ArmsRace => LobbyMode::Plain(GameMode::ArmsRace),
        })
    }
}

/// What a free-for-all card plays, whatever it is armed with: what no two free-for-all cards of a
/// vote share ([`deal`]; Saloon of either variation one, Roulette of any band one).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Version {
    /// The free-for-all as it is.
    Plain,
    /// The free-for-all with a twist.
    Twist(Twist),
    /// Catch the Battery on the free-for-all's level and weather ([`Played::catch_the_battery`]).
    CatchTheBattery,
    /// Arms Race on the free-for-all's level and weather ([`Played::arms_race`]).
    ArmsRace,
}

impl Version {
    /// The mode of the map it is played on.
    pub const fn mode(self) -> GameMode {
        match self {
            Self::Plain | Self::Twist(_) => GameMode::FreeForAll,
            Self::CatchTheBattery => GameMode::CatchTheBattery,
            Self::ArmsRace => GameMode::ArmsRace,
        }
    }
}

/// What a free-for-all card on a map plays ([`MapMode::open_play`], its config's `mode.srp_twists_only`) in a room
/// whose cards are dealt versions ([`deal`]). Any other room's plays the plain mode on every map.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OpenPlay {
    /// The plain mode, a twist or Catch the Battery, by [`SHARES`] (no `srp_twists_only`, or
    /// `false`).
    Any,
    /// Anything but the plain mode, by their shares (`true`: Military Warehouses; the owner,
    /// 2026-11-22: "only ffa: racket and other variants"): a twist, or Catch the Battery where the
    /// map has its own.
    Twisted,
    /// This twist alone (its name: Station's `"racket"`). Only a twist every room can play: one
    /// whose card a room might not deal (Roulette's and Pistols' band) would leave such a card
    /// nothing.
    Only(Twist),
}

impl OpenPlay {
    /// A config's `srp_twists_only`: a bool, or the name of the one twist an open room plays.
    pub fn of_config(value: &ConfigValue) -> Result<Self, String> {
        if let Some(only) = value.as_bool() {
            return Ok(if only { Self::Twisted } else { Self::Any });
        }
        match value.as_str() {
            Some("racket") => Ok(Self::Only(Twist::Racket)),
            Some("saloon") => Ok(Self::Only(Twist::Cowboy)),
            Some("roulette") => {
                Err("`srp_twists_only` \"roulette\": a room that allows no band has no Roulette".into())
            }
            Some("pistols") => {
                Err("`srp_twists_only` \"pistols\": a room that allows no band has no Pistols".into())
            }
            Some(other) => Err(format!("`srp_twists_only` {other:?} is no twist (racket, saloon)")),
            None => Err("`srp_twists_only` is neither a bool nor a twist's name".into()),
        }
    }

    /// Whether an open room's card on the map may play `pick`.
    const fn allows(self, pick: Pick) -> bool {
        match (self, pick.version()) {
            (Self::Any, _) => true,
            (Self::Twisted, Version::Plain) => false,
            (Self::Twisted, Version::Twist(_) | Version::CatchTheBattery | Version::ArmsRace) => true,
            (Self::Only(only), Version::Twist(twist)) => only as u8 == twist as u8,
            (Self::Only(_), Version::Plain | Version::CatchTheBattery | Version::ArmsRace) => false,
        }
    }
}

/// The shares of a free-for-all card's draw ([`draw`]), in thousandths. Since 2026-12-26: Arms Race
/// 35 % (the owner: "it should be 35%") and Catch the Battery 35 % ("catch the arti also 35%"), the
/// others the 30 % left, by the shares they had to each other: plain, Racket and Roulette 7.5 %
/// each, Pistols and the two Saloons 2.5 % each. From 2026-12-03 (Arms Race, `arms-race.md`; the
/// owner's numbers): plain 15, Racket 15, Roulette 15, Catch the Battery 20, Arms Race 20, Pistols 5
/// ("we can make pistols 5%"), Saloon (Winchester) 5, Saloon 5 (the Colt alone); Instagib, when it
/// lands, takes its share from plain's. Before Arms Race (the owner, 2026-12-02, of Catch the
/// Battery: "it has more or less the same % other common ffa modes have"; the numbers mine): plain
/// 20, Racket 20, Roulette 20, Catch the Battery 20, Pistols 10, the two Saloons 5 each. Before: plain 25, Racket 30, Roulette 25, Pistols 10 and the two
/// Saloons 5 each (2026-11-27, of Pistols: "it should be 10% of FFA cards", "take 5% from
/// roulette and 5% from FFA normal"); plain 30, Racket 30, Roulette 30 (2026-11-22); plain 40,
/// Racket 40, Roulette 10 (my pick, the same day); plain 50 and Racket 40 without Roulette; the
/// Winchester 15 from 2026-11-15 ("winchester should become 5% again on FFA"), Saloon 10 at first
/// ("cowboy version should be rare with only 10% chance"). Racket's gun is its room's (`racket`,
/// `Gun::of_room`), both Roulette and Pistols draw a level their room allows
/// (`roulette::Band::draw`), Catch the Battery only on a map that has its own
/// ([`catch_the_battery_map`]), Arms Race only on a map that has its own in a room of a cap it has
/// a tier for (`arms_race::Tier::of_room`).
pub const SHARES: [(Pick, u32); 8] = [
    (Pick::Plain, 75),
    (Pick::Racket, 75),
    (Pick::Roulette, 75),
    (Pick::CatchTheBattery, 350),
    (Pick::ArmsRace, 350),
    (Pick::Pistols, 25),
    (Pick::Cowboy(Variation::WinchesterAndColt), 25),
    (Pick::Cowboy(Variation::Colt), 25),
];

/// The Catch the Battery map a free-for-all card on `map` plays when it draws it: the game data's
/// map of that mode on `map`'s level and weather (`scripts/mode-maps/make.py --catch-battery` makes
/// one of each Free for All map and weather, on its project). `None` for a map that is no
/// free-for-all's, or one without such a map: its card never draws it.
pub fn catch_the_battery_map(map: MatchMap) -> Option<MatchMap> {
    if map.mode() != GameMode::FreeForAll {
        return None;
    }
    let of = map.map();
    maps::find(of.level, of.weather, GameMode::CatchTheBattery).and_then(|battery| MatchMap::of(battery.id))
}

/// The Arms Race map a free-for-all card on `map` plays when it draws it: the game data's map of
/// that mode on `map`'s level and weather (`scripts/mode-maps/make.py --arms-race`). `None` for a map
/// that is no free-for-all's, or one without such a map: its card never draws it.
pub fn arms_race_map(map: MatchMap) -> Option<MatchMap> {
    if map.mode() != GameMode::FreeForAll {
        return None;
    }
    let of = map.map();
    maps::find(of.level, of.weather, GameMode::ArmsRace).and_then(|race| MatchMap::of(race.id))
}

/// The map a free-for-all card on `map` plays `version` on: `map`, or the version's own of its level and weather.
/// `None` where it has none, and for a map that is no free-for-all's.
pub fn version_map(map: MatchMap, version: Version) -> Option<MatchMap> {
    match version {
        Version::Plain | Version::Twist(_) => (map.mode() == GameMode::FreeForAll).then_some(map),
        Version::CatchTheBattery => catch_the_battery_map(map),
        Version::ArmsRace => arms_race_map(map),
    }
}

/// What a free-for-all card on `map` may draw in a room of `max_level` (0: any), each with its
/// share. Nothing on another mode's map.
pub fn choices(map: MatchMap, max_level: u8) -> impl Iterator<Item = (Pick, u32)> {
    let open = map.map().open_play;
    SHARES.into_iter().filter(move |&(pick, _)| {
        open.allows(pick)
            && version_map(map, pick.version()).is_some()
            && match pick {
                Pick::Roulette => Band::allowed(max_level).next().is_some(),
                Pick::Pistols => pistols::Band::allowed(max_level).next().is_some(),
                Pick::ArmsRace => Tier::of_room(max_level).is_some(),
                Pick::Plain | Pick::Racket | Pick::Cowboy(_) | Pick::CatchTheBattery => true,
            }
    })
}

/// Whether a card on `map` in a room of `max_level` has something to play of what it may (`allows`):
/// [`deal`] makes it no card otherwise. Another mode's map is played as it is.
pub fn may_play(map: MatchMap, max_level: u8, allows: &impl Fn(Version) -> bool) -> bool {
    map.mode() != GameMode::FreeForAll || choices(map, max_level).any(|(pick, _)| allows(pick.version()))
}

/// What the cards of a server's room of `max_level` play on `maps`, in their order: a
/// free-for-all's the plain mode, a twist or Catch the Battery ([`draw`]), another mode's its map
/// as it is. No two free-for-all cards of a vote play the same (the owner, 2026-12-01: "same
/// "twist" should never repeat, every single FFA should be different"): each [`Version`] once,
/// while their maps allow another. The card whose map allows the fewest draws first (Station's
/// Racket before a map that plays anything), so each has one left.
///
/// `allows(at, version)`: whether the card at `at` may play `version`. A card against the server's
/// bots may play only what they do. A free-for-all card that may play nothing is no card (`None`).
pub fn deal(
    maps: &[MatchMap],
    max_level: u8,
    allows: &impl Fn(usize, Version) -> bool,
    below: &mut impl FnMut(usize) -> usize,
) -> Vec<Option<Played>> {
    let mut cards: Vec<Option<Played>> = maps.iter().copied().map(Played::plain).map(Some).collect();
    let mut order: Vec<usize> = (0..maps.len())
        .filter(|&at| maps[at].mode() == GameMode::FreeForAll)
        .collect();
    order.sort_by_key(|&at| choices(maps[at], max_level).filter(|(pick, _)| allows(at, pick.version())).count());
    let mut taken = Vec::new();
    for at in order {
        cards[at] = draw(maps[at], max_level, &|version| allows(at, version), &taken, below);
        taken.extend(cards[at].and_then(Played::version));
    }
    cards
}

/// The cards of the lobby's own room ("FFA-only"; the owner, 2026-12-08: "so all FFA modes are
/// always there", in the wiki's order): one card a pick of [`versions_in_order`], in that order,
/// each on a map of `maps` that may play it in a room of `max_level` ([`draw`]'s rules: a map
/// played with a twist only, Roulette's and Pistols' bands, Catch the Battery's and Arms Race's
/// own maps), drawn as any card's map is: its map alike among them, then its weather. No two on
/// one map while another is left (every version of a map one, [`maps::Place`]); the pick with the
/// fewest maps takes its map first. A pick no map of `maps` plays has no card.
pub fn deal_each(maps: &[MatchMap], max_level: u8, below: &mut impl FnMut(usize) -> usize) -> Vec<Played> {
    let plays = |pick: Pick, map: MatchMap| choices(map, max_level).any(|(each, _)| each == pick);
    let places_of = |pick: Pick| {
        let mut places: Vec<maps::Place> = maps
            .iter()
            .filter(|&&map| plays(pick, map))
            .map(|map| map.map().place())
            .collect();
        places.sort_unstable();
        places.dedup();
        places
    };
    let picks = versions_in_order();
    let mut order: Vec<usize> = (0..picks.len()).collect();
    order.sort_by_key(|&at| places_of(picks[at]).len());
    let mut cards: Vec<Option<Played>> = vec![None; picks.len()];
    let mut shown: Vec<maps::Place> = Vec::new();
    for at in order {
        let pick = picks[at];
        let places = places_of(pick);
        let fresh: Vec<maps::Place> = places.iter().copied().filter(|place| !shown.contains(place)).collect();
        let from = if fresh.is_empty() { places } else { fresh };
        if from.is_empty() {
            continue;
        }
        let place = from[below(from.len()).min(from.len() - 1)];
        let weathers: Vec<MatchMap> = maps
            .iter()
            .copied()
            .filter(|&map| plays(pick, map) && map.map().place() == place)
            .collect();
        let map = weathers[below(weathers.len()).min(weathers.len() - 1)];
        shown.push(place);
        cards[at] = play(map, max_level, pick, below);
    }
    cards.into_iter().flatten().collect()
}

/// A pick's place among those of the same share (the owner's order, 2026-12-03: Arms Race, Catch
/// the Artifact, Racket, Roulette, Pistols, then the two Saloons).
const fn tie_place(pick: Pick) -> u8 {
    match pick {
        Pick::Plain => 0,
        Pick::ArmsRace => 1,
        Pick::CatchTheBattery => 2,
        Pick::Racket => 3,
        Pick::Roulette => 4,
        Pick::Pistols => 5,
        Pick::Cowboy(Variation::Colt) => 6,
        Pick::Cowboy(Variation::WinchesterAndColt) => 7,
    }
}

/// A pick's share of the cards, in thousandths ([`SHARES`]).
fn share(pick: Pick) -> u32 {
    SHARES.iter().filter(|&&(each, _)| each == pick).map(|&(_, share)| share).sum()
}

/// Every pick of [`SHARES`] once, in the wiki's order (its Modes page lists the versions so):
/// the plain one first, then by their share of the cards, the most drawn first, ties in
/// [`tie_place`]'s order (the owner, 2026-12-03: "in this descending order (though plain FFA
/// should be first)"). The lobby's own room deals its cards in it too ([`deal_each`]; the owner,
/// 2026-12-08: as the wiki's Modes page lists them).
pub fn versions_in_order() -> Vec<Pick> {
    let mut picks: Vec<Pick> = SHARES.iter().map(|&(pick, _)| pick).collect();
    picks.sort_by_key(|&pick| (pick != Pick::Plain, std::cmp::Reverse(share(pick)), tie_place(pick)));
    picks
}

/// What a free-for-all card of a server's room of `max_level` plays on `map`, drawn after it: the
/// plain mode, each twist and Catch the Battery by its [`SHARES`], armed for the room (Racket with
/// the room's gun, `racket::Gun::of_room`; Roulette with a band the room allows and a hand of it,
/// Pistols with a band of its own two the room allows and a pair of it, dealt with the same
/// rolls; Catch the Battery on its map of `map`'s level and weather,
/// [`Played::catch_the_battery`]). On a map played with a twist only ([`MapMode::open_play`]) the
/// others alone, by their shares (the plain mode's taken out, so the map comes as often as any,
/// never plain), or its one twist; Roulette and Pistols only in a room that allows one of their
/// bands ([`Band::allowed`], [`pistols::Band::allowed`]), Catch the Battery only on a map that has
/// its own ([`catch_the_battery_map`]). `below(n)` is a roll below `n`.
/// Nothing of `taken`, what the vote's other free-for-all cards play, while the map allows another
/// ([`deal`]). Only what the card itself may play (`allows`): `None`, and no roll, when that is
/// nothing.
/// Which rooms' cards draw at all: `session::v026g::rooms::Door::versions`.
pub fn draw(
    map: MatchMap,
    max_level: u8,
    allows: &impl Fn(Version) -> bool,
    taken: &[Version],
    below: &mut impl FnMut(usize) -> usize,
) -> Option<Played> {
    let allowed: Vec<(Pick, u32)> =
        choices(map, max_level).filter(|(pick, _)| allows(pick.version())).collect();
    let mut drawn: Vec<(Pick, u32)> =
        allowed.iter().copied().filter(|(pick, _)| !taken.contains(&pick.version())).collect();
    if drawn.is_empty() {
        drawn = allowed;
    }
    let total: u32 = drawn.iter().map(|(_, share)| share).sum();
    if total == 0 {
        return None;
    }
    let mut roll = below(total as usize) as u32 % total;
    let (pick, _) = drawn.into_iter().find(|&(_, share)| {
        let picked = roll < share;
        if !picked {
            roll -= share;
        }
        picked
    })?;
    play(map, max_level, pick, below)
}

/// `pick` on free-for-all `map` in a room of `max_level`, armed for the room as [`draw`] arms it;
/// `None` where the map or the room has none of it. Whether the map may play it is
/// [`choices`]' to say.
pub fn play(map: MatchMap, max_level: u8, pick: Pick, below: &mut impl FnMut(usize) -> usize) -> Option<Played> {
    match pick {
        Pick::Plain => Some(Played::plain(map)),
        Pick::Racket => Played::twisted(map, Armed::Racket(Gun::of_room(max_level))),
        Pick::Cowboy(variation) => Played::twisted(map, Armed::Cowboy(variation)),
        Pick::Roulette => Band::draw(max_level, below)
            .and_then(|band| Played::twisted(map, Armed::Roulette(Hand::deal(band, below)))),
        Pick::Pistols => pistols::Band::draw(max_level, below)
            .and_then(|band| Played::twisted(map, Armed::Pistols(Pair::deal(band, below)))),
        Pick::CatchTheBattery => Played::catch_the_battery(map),
        Pick::ArmsRace => Tier::of_room(max_level).and_then(|tier| Played::arms_race(map, tier)),
    }
}

/// The lives a twist's ammo lasts: its stack's store is a kit's rounds this many times. The game
/// takes each slot's count out of the store at every spawn, a kit change in the countdown too, and
/// a dead player keeps only what is left in it (`snapshot_rules.md` §7.3), so a kit's worth alone
/// would last one life. More than any match has: 15:00 with a 5 s respawn is 180.
pub const STORE_LIVES: u32 = 1_000;

/// What a twist does to the kits. What a match of it arms, and its mode in the lobby, is an
/// [`Armed`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Twist {
    /// Every sniper rifle and silenced gun an AK-12, or an AK-74N in a level-10 room
    /// ([`super::racket`]).
    Racket,
    /// Every kit a Winchester 1894 and a Colt Python, or a Colt Python alone
    /// ([`super::cowboy`]); "Saloon (Winchester)" and "Saloon" in the lobby.
    Cowboy,
    /// Every kit one of a hand of three, the same for every player, of a level band its room
    /// allows ([`super::roulette`]); "FFA: Roulette" in the lobby, whatever the band.
    Roulette,
    /// Every kit one of a pair of two, each a pistol, the same for every player, of a level band
    /// its room allows, the third kit not loaded ([`super::pistols`]); "FFA:
    /// Pistols" in the lobby.
    Pistols,
}

/// A twist as its match arms the kits: Cowboy's with its variation, Roulette's with its hand,
/// Pistols' with its pair, drawn with the card ([`draw`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Armed {
    /// [`Twist::Racket`] with its room's gun.
    Racket(Gun),
    /// [`Twist::Cowboy`] in one of its variations.
    Cowboy(Variation),
    /// [`Twist::Roulette`] with its hand.
    Roulette(Hand),
    /// [`Twist::Pistols`] with its pair.
    Pistols(Pair),
}

impl Armed {
    /// The twist it is of.
    pub const fn twist(self) -> Twist {
        match self {
            Self::Racket(_) => Twist::Racket,
            Self::Cowboy(_) => Twist::Cowboy,
            Self::Roulette(_) => Twist::Roulette,
            Self::Pistols(_) => Twist::Pistols,
        }
    }

    /// Whether the account's own items are in its match: Racket's and Saloon's kits are the
    /// account's with their guns swapped; Roulette's and Pistols' hold nothing of it (none of its
    /// stacks is used, its items pay no bonus: `session::v026g::autobuy`, `rewards`).
    pub const fn keeps_own_items(self) -> bool {
        match self {
            Self::Racket(_) | Self::Cowboy(_) => true,
            Self::Roulette(_) | Self::Pistols(_) => false,
        }
    }

    /// Its number in the lobby ([`LobbyMode::number`]).
    pub const fn lobby_number(self) -> u8 {
        LobbyMode::of(GameMode::FreeForAll, Some(self)).number()
    }

    /// `profile`'s kits as it arms them.
    pub fn arm(self, profile: &mut MatchProfile) {
        match self {
            Self::Racket(gun) => super::racket::arm(profile, &super::racket::Arms::shared(gun)),
            Self::Cowboy(variation) => {
                super::cowboy::arm(profile, &super::cowboy::Guns::shared(), variation)
            }
            Self::Roulette(hand) => super::roulette::arm(profile, &hand),
            Self::Pistols(pair) => super::pistols::arm(profile, &pair),
        }
    }
}

/// What the lobby calls the mode of a match: a mode's own, or a free-for-all's twist as it arms
/// (the rooms' cards, rows and banners, the matches' list, the history).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LobbyMode {
    Plain(GameMode),
    Racket,
    Cowboy(Variation),
    Roulette(Band),
    Pistols,
}

impl LobbyMode {
    /// Every one.
    pub const ALL: [Self; 19] = [
        Self::Plain(GameMode::Batteries),
        Self::Plain(GameMode::TimedBatteries),
        Self::Plain(GameMode::TeamDeathmatch),
        Self::Plain(GameMode::Research),
        Self::Plain(GameMode::FreeForAll),
        Self::Plain(GameMode::Blackout),
        Self::Plain(GameMode::FactionWars),
        Self::Plain(GameMode::FreezeTag),
        Self::Plain(GameMode::ArtefactHunt),
        Self::Plain(GameMode::CatchTheBattery),
        Self::Plain(GameMode::ArmsRace),
        Self::Plain(GameMode::Mission),
        Self::Racket,
        Self::Cowboy(Variation::Colt),
        Self::Cowboy(Variation::WinchesterAndColt),
        Self::Roulette(Band::Low),
        Self::Roulette(Band::Mid),
        Self::Roulette(Band::High),
        Self::Pistols,
    ];

    /// A match of `mode` with `twist`.
    pub const fn of(mode: GameMode, twist: Option<Armed>) -> Self {
        match twist {
            None => Self::Plain(mode),
            Some(Armed::Racket(_)) => Self::Racket,
            Some(Armed::Cowboy(variation)) => Self::Cowboy(variation),
            Some(Armed::Roulette(hand)) => Self::Roulette(hand.band()),
            Some(Armed::Pistols(_)) => Self::Pistols,
        }
    }

    /// Its number in the lobby. A twist's is after every mode's ([`GameMode::lobby_number`]: 7 is
    /// Scarcity's, 8 Free for All's); Saloon's by its variation (the owner, 2026-11-15: "make it
    /// visible in names", "so people know what they get and can vote based on this"); Roulette's by
    /// its band, after Freeze Tag's 12 and Artifact Hunt's 13; Pistols' one, whatever its band (as
    /// Roulette's name is one: the owner, 2026-11-22, "roulette shouldn't show its level"), 18: 17
    /// is the unmerged Instagib twist's (branch `feat/ffa-instagib`), kept apart so neither moves.
    /// Catch the Battery's is 19, its rules' number: its card plays its own map
    /// ([`Played::catch_the_battery`]).
    pub const fn number(self) -> u8 {
        match self {
            Self::Plain(mode) => mode.lobby_number(),
            Self::Racket => 9,
            Self::Cowboy(Variation::Colt) => 10,
            Self::Cowboy(Variation::WinchesterAndColt) => 11,
            Self::Roulette(Band::Low) => 14,
            Self::Roulette(Band::Mid) => 15,
            Self::Roulette(Band::High) => 16,
            Self::Pistols => 18,
        }
    }

    /// The one of a lobby number.
    pub fn of_number(number: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|mode| mode.number() == number)
    }

    /// The mode whose map and rules it plays: a twist's is the free-for-all.
    pub const fn mode(self) -> GameMode {
        match self {
            Self::Plain(mode) => mode,
            Self::Racket | Self::Cowboy(_) | Self::Roulette(_) | Self::Pistols => GameMode::FreeForAll,
        }
    }

    /// The free-for-all card's pick it names ([`Pick::lobby_mode`]'s other way; Roulette's bands one
    /// pick); `None` for a mode of two teams.
    pub const fn pick(self) -> Option<Pick> {
        match self {
            Self::Plain(GameMode::FreeForAll) => Some(Pick::Plain),
            Self::Plain(GameMode::CatchTheBattery) => Some(Pick::CatchTheBattery),
            Self::Plain(GameMode::ArmsRace) => Some(Pick::ArmsRace),
            Self::Plain(
                GameMode::Batteries
                | GameMode::TimedBatteries
                | GameMode::TeamDeathmatch
                | GameMode::Research
                | GameMode::Blackout
                | GameMode::FactionWars
                | GameMode::FreezeTag
                | GameMode::ArtefactHunt
                | GameMode::Mission,
            ) => None,
            Self::Racket => Some(Pick::Racket),
            Self::Cowboy(variation) => Some(Pick::Cowboy(variation)),
            Self::Roulette(_) => Some(Pick::Roulette),
            Self::Pistols => Some(Pick::Pistols),
        }
    }

    /// Whether a free-for-all card plays it ([`Version`]): the plain free-for-all, a twist, or
    /// Catch the Battery.
    pub const fn is_free_for_all_version(self) -> bool {
        matches!(self.mode(), GameMode::FreeForAll | GameMode::CatchTheBattery | GameMode::ArmsRace)
    }

    /// The key of its name in the game's texts: the one the rooms name it by
    /// (the lobby's table `Modes.tsv`; a test holds the two together).
    pub const fn name_key(self) -> &'static str {
        match self {
            Self::Plain(GameMode::Batteries) => "st_srp_mode_protective_device",
            Self::Plain(GameMode::TimedBatteries) => "st_srp_mode_chargers",
            Self::Plain(GameMode::TeamDeathmatch) => "st_srp_mode_team_deathmatch",
            Self::Plain(GameMode::Research) => "st_srp_mode_research",
            Self::Plain(GameMode::Blackout) => "st_srp_mode_blackout",
            Self::Plain(GameMode::FactionWars) => "st_srp_mode_faction_wars",
            Self::Plain(GameMode::FreeForAll) => "st_srp_mode_free_for_all",
            Self::Plain(GameMode::FreezeTag) => "st_srp_mode_freeze_tag",
            Self::Plain(GameMode::ArtefactHunt) => "st_srp_mode_artefact_hunt",
            Self::Plain(GameMode::CatchTheBattery) => "st_srp_mode_catch_the_battery",
            Self::Plain(GameMode::ArmsRace) => "st_srp_mode_arms_race",
            Self::Plain(GameMode::Mission) => "st_srp_mode_mission",
            Self::Racket => "st_srp_mode_racket",
            Self::Cowboy(Variation::Colt) => "st_srp_mode_cowboy",
            Self::Cowboy(Variation::WinchesterAndColt) => "st_srp_mode_cowboy_winchester",
            Self::Roulette(Band::Low) => "st_srp_mode_roulette_low",
            Self::Roulette(Band::Mid) => "st_srp_mode_roulette_mid",
            Self::Roulette(Band::High) => "st_srp_mode_roulette_high",
            Self::Pistols => "st_srp_mode_pistols",
        }
    }
}

/// What a match plays. A room passes the winning card unchanged to the match server.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Played {
    map: MatchMap,
    equipment: Equipment,
}

/// The equipment choice made before the roster is known.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Equipment {
    Plain,
    Twist(Armed),
    ArmsRace(Tier),
    FactionWars(Matchup),
}

impl Played {
    /// `map` as it is.
    pub fn plain(map: MatchMap) -> Self {
        Self { map, equipment: Equipment::Plain }
    }

    /// Finalize a room card once, after the maps and free-for-all variants are dealt.
    pub fn on_ballot(mut self, below: &mut impl FnMut(usize) -> usize) -> Option<Self> {
        if self.mode() == GameMode::FactionWars && self.equipment == Equipment::Plain {
            self.equipment = Equipment::FactionWars(Matchup::deal(below)?);
        }
        Some(self)
    }

    pub fn matchup(self) -> Option<Matchup> {
        match self.equipment {
            Equipment::FactionWars(matchup) => Some(matchup),
            _ => None,
        }
    }

    /// `map` with `twist`, if it is a free-for-all's.
    pub fn twisted(map: MatchMap, twist: Armed) -> Option<Self> {
        (map.mode() == GameMode::FreeForAll).then_some(Self {
            map,
            equipment: Equipment::Twist(twist),
        })
    }

    /// Catch the Battery on free-for-all `map`'s level and weather, its own map as it is
    /// ([`catch_the_battery_map`]); `None` where it has none.
    pub fn catch_the_battery(map: MatchMap) -> Option<Self> {
        catch_the_battery_map(map).map(Self::plain)
    }

    /// Arms Race on free-for-all `map`'s level and weather, its own map as it is ([`arms_race_map`]);
    /// `None` where it has none. Its kit and ladder are of `tier` (its room's cap's,
    /// `arms_race::Tier::of_room`); they are the match server's draw at the match's creation.
    pub fn arms_race(map: MatchMap, tier: Tier) -> Option<Self> {
        arms_race_map(map).map(|map| Self { map, equipment: Equipment::ArmsRace(tier) })
    }

    /// Arms Race's tier: on its own map, its room's.
    pub fn race_tier(self) -> Option<Tier> {
        match self.equipment {
            Equipment::ArmsRace(tier) => Some(tier),
            _ => None,
        }
    }

    /// What it plays as a free-for-all card's ([`Version`]); `None` on another mode's map.
    pub fn version(self) -> Option<Version> {
        match (self.armed(), self.mode()) {
            (Some(twist), _) => Some(Version::Twist(twist.twist())),
            (None, GameMode::FreeForAll) => Some(Version::Plain),
            (None, GameMode::CatchTheBattery) => Some(Version::CatchTheBattery),
            (None, GameMode::ArmsRace) => Some(Version::ArmsRace),
            (None, _) => None,
        }
    }

    /// The map a match can be played on.
    pub fn match_map(self) -> MatchMap {
        self.map
    }

    /// The map played: what the client loads.
    pub fn map(self) -> &'static MapMode {
        self.map.map()
    }

    /// The map's mode: what its rules, its pay and its results are.
    pub fn mode(self) -> GameMode {
        self.map.mode()
    }

    pub fn twist(self) -> Option<Twist> {
        self.armed().map(Armed::twist)
    }

    /// The twist as it arms the kits: Cowboy's with its variation.
    pub fn armed(self) -> Option<Armed> {
        match self.equipment {
            Equipment::Twist(twist) => Some(twist),
            _ => None,
        }
    }

    /// Its number in the lobby: the twist's, else the mode's.
    pub fn lobby_number(self) -> u8 {
        self.armed()
            .map_or_else(|| self.mode().lobby_number(), Armed::lobby_number)
    }

    /// `profile`'s kits for the match: the twist's arms, or as they are.
    pub fn arm(self, profile: &mut MatchProfile) {
        if let Some(twist) = self.armed() {
            twist.arm(profile);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::maps::{self, playable_in};
    use super::*;

    /// [`super::draw`] for a card that may play anything, as every card of players alone.
    fn draw(map: MatchMap, max_level: u8, taken: &[Version], below: &mut impl FnMut(usize) -> usize) -> Played {
        super::draw(map, max_level, &|_| true, taken, below).expect("a free-for-all map's card")
    }

    /// [`super::deal`] for cards that may play anything.
    fn deal(maps: &[MatchMap], max_level: u8, below: &mut impl FnMut(usize) -> usize) -> Vec<Played> {
        let cards = super::deal(maps, max_level, &|_, _| true, below);
        cards.into_iter().map(|card| card.expect("a card of each map")).collect()
    }

    /// The rooms name each mode by the same key (the lobby's table `Modes.tsv`): the site's names and
    /// the game's cannot part.
    #[test]
    fn the_lobby_modes_are_named_as_the_rooms_name_them() {
        let rooms = include_str!("../../../../flash/lobby_menu/tables/survarium/rooms/Modes.tsv");
        let mut named: Vec<(u8, &str)> = rooms
            .lines()
            .filter_map(|line| line.strip_prefix("MODES\t"))
            .map(|line| {
                let mut cells = line.split('\t');
                (cells.next().unwrap().parse().unwrap(), cells.next().unwrap())
            })
            .collect();
        named.sort_unstable();
        let mut own: Vec<(u8, &str)> = LobbyMode::ALL
            .iter()
            .map(|mode| (mode.number(), mode.name_key()))
            .collect();
        own.sort_unstable();
        assert_eq!(own, named);
        for mode in LobbyMode::ALL {
            assert_eq!(LobbyMode::of_number(mode.number()), Some(mode));
        }
        assert_eq!(LobbyMode::of_number(7), None);
    }

    #[test]
    fn a_twist_is_a_free_for_alls_alone() {
        for map in maps::playable() {
            let played = MatchMap::of(map.id).unwrap();
            let twisted = Played::twisted(played, Armed::Racket(Gun::Ak12));
            assert_eq!(twisted.is_some(), map.mode == GameMode::FreeForAll, "{}", map.id);
            assert_eq!(Played::plain(played).lobby_number(), map.mode.lobby_number());
        }
        let ffa = playable_in(GameMode::FreeForAll).find(|map| map.open_play == OpenPlay::Any).unwrap();
        let racket = Armed::Racket(Gun::Ak12);
        let racket = Played::twisted(MatchMap::of(ffa.id).unwrap(), racket).unwrap();
        assert_eq!((racket.lobby_number(), racket.mode()), (9, GameMode::FreeForAll));
        // Every first roll below the shares' sum, the later ones (a Roulette's band and hand) 0:
        // what each card plays, by its lobby number.
        let rolls = |map: MatchMap, max_level: u8| {
            let mut total = 0;
            draw(map, max_level, &[], &mut |below| {
                total = total.max(below);
                0
            });
            (0..total).map(move |roll| {
                let mut first = Some(roll);
                draw(map, max_level, &[], &mut |_| first.take().unwrap_or(0)).lobby_number()
            })
        };
        let plain = MatchMap::of(ffa.id).unwrap();
        let count = |map, max_level, number| rolls(map, max_level).filter(|&n| n == number).count();
        // The test data has no Catch the Battery maps: no card draws it (`catch_the_battery_map`).
        assert_eq!(catch_the_battery_map(plain), None);
        assert_eq!(arms_race_map(plain), None);
        assert_eq!([Version::CatchTheBattery, Version::ArmsRace].map(|version| version_map(plain, version)), [None; 2]);
        // 75 / 75 / 75 / 25 / 25 / 25 (plain, Racket, Roulette, Pistols, the Saloons; no Catch the Battery or
        // Arms Race map in the test data), Roulette's band
        // the room's first (`below` 0), Racket by the gun.
        assert_eq!(rolls(plain, 15).count(), 300);
        assert_eq!((count(plain, 15, 8), count(plain, 15, 9)), (75, 75));
        assert_eq!((count(plain, 15, 14), count(plain, 15, 18)), (75, 25));
        assert_eq!((count(plain, 15, 11), count(plain, 15, 10)), (25, 25));
        // A room that allows no band: no Roulette, no Pistols, the rest as before.
        assert_eq!(rolls(plain, 4).count(), 200);
        assert_eq!((count(plain, 4, 14), count(plain, 4, 18)), (0, 0));
        // Racket (the roll past the plain mode's 75) in a level-10 room: the AK-74N.
        let mut first = Some(75);
        let racket = draw(plain, 10, &[], &mut |_| first.take().unwrap_or(0)).armed();
        assert_eq!(racket, Some(Armed::Racket(Gun::Ak74n)));
        // A map played with a twist only: the twists alone, Roulette's and Pistols' too.
        let twisted = |open: OpenPlay| {
            playable_in(GameMode::FreeForAll)
                .filter(move |map| map.open_play == open)
                .map(|map| MatchMap::of(map.id).unwrap())
        };
        assert_eq!(twisted(OpenPlay::Twisted).count(), 1);
        for map in twisted(OpenPlay::Twisted) {
            assert_eq!(rolls(map, 15).count(), 225);
            assert_eq!((count(map, 15, 8), count(map, 15, 14), count(map, 15, 18)), (0, 75, 25));
        }
        // A map played with Racket alone (Station): every card Racket, in a room with Roulette's and
        // Pistols' bands and in one without; Racket's gun by the room.
        assert_eq!(twisted(OpenPlay::Only(Twist::Racket)).count(), 1);
        for map in twisted(OpenPlay::Only(Twist::Racket)) {
            for max_level in [15, 4] {
                assert_eq!(rolls(map, max_level).count(), 75);
                assert_eq!(count(map, max_level, 9), 75);
                assert_eq!(count(map, max_level, 18), 0);
            }
            assert_eq!(draw(map, 10, &[], &mut |_| 0).armed(), Some(Armed::Racket(Gun::Ak74n)));
        }
        // Each twist as it arms its own number; none a mode's (nor Scarcity's 7, not on main, nor
        // the unmerged Instagib's 17).
        assert_eq!(LobbyMode::of_number(17), None);
        for number in [9, 10, 11, 14, 15, 16, 18] {
            let mode = LobbyMode::of_number(number).unwrap();
            assert_eq!(mode.mode(), GameMode::FreeForAll, "{number}");
            assert_eq!(GameMode::of_lobby_number(number), None);
        }
    }

    /// A vote of free-for-alls alone (the lobby's own room's): no two cards play the same, whatever
    /// the rolls and wherever the maps that play a twist only are; Station's is Racket, Military
    /// Warehouses' a twist. Another mode's card is its map as it is.
    #[test]
    fn a_votes_free_for_alls_all_play_another() {
        let of = |open: OpenPlay| {
            let map = playable_in(GameMode::FreeForAll).find(|map| map.open_play == open).unwrap();
            MatchMap::of(map.id).unwrap()
        };
        let other = maps::playable().find(|map| map.mode != GameMode::FreeForAll).unwrap();
        let other = MatchMap::of(other.id).unwrap();
        let (any, twisted, racket) = (of(OpenPlay::Any), of(OpenPlay::Twisted), of(OpenPlay::Only(Twist::Racket)));
        let mut state = 0x5EED_u64;
        let mut below = |n: usize| {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((state >> 33) as usize) % n.max(1)
        };
        for maps in [[any, any, any, any], [any, any, twisted, racket], [racket, twisted, any, other]] {
            for _ in 0..2_000 {
                let cards = deal(&maps, 15, &mut below);
                assert_eq!(cards.len(), maps.len());
                let mut versions = std::collections::HashSet::new();
                for (card, &map) in cards.iter().zip(&maps) {
                    // Its map, or the Catch the Battery map of its level and weather.
                    assert!(
                        card.match_map() == map
                            || Some(card.match_map()) == catch_the_battery_map(map)
                            || Some(card.match_map()) == arms_race_map(map),
                        "{cards:?}"
                    );
                    match map.map().open_play {
                        _ if map.mode() != GameMode::FreeForAll => assert_eq!(card.version(), None),
                        OpenPlay::Any => {}
                        OpenPlay::Twisted => assert_ne!(card.version(), Some(Version::Plain), "{cards:?}"),
                        OpenPlay::Only(only) => assert_eq!(card.version(), Some(Version::Twist(only))),
                    }
                    if map.mode() == GameMode::FreeForAll {
                        assert!(versions.insert(card.version()), "{cards:?}");
                    }
                }
            }
        }
        // A room with fewer to play than cards (no band below level 5, and no Catch the Battery
        // map in the test data: plain, Racket, Saloon) plays one again, never a card fewer.
        assert_eq!(deal(&[any; 4], 4, &mut below).len(), 4);
    }

    /// A card draws only what it may play, whatever the rolls: one that may play a version its map does not offer is no
    /// card and takes no roll; a card beside it is not cut, and still plays another than it.
    #[test]
    fn a_card_draws_only_what_it_may_play() {
        let of = |open: OpenPlay| {
            let map = playable_in(GameMode::FreeForAll).find(|map| map.open_play == open).unwrap();
            MatchMap::of(map.id).unwrap()
        };
        let team = maps::playable().find(|map| map.mode != GameMode::FreeForAll).unwrap();
        let maps = [of(OpenPlay::Any), of(OpenPlay::Any), of(OpenPlay::Only(Twist::Racket)), MatchMap::of(team.id).unwrap()];
        let mut state = 0x5EED_u64;
        let mut below = |n: usize| {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((state >> 33) as usize) % n.max(1)
        };
        // The first card and the third may play the Saloon alone, the third on a map of Racket's.
        let saloon = Version::Twist(Twist::Cowboy);
        let allows = |at: usize, version: Version| !matches!(at, 0 | 2) || version == saloon;
        let has_something = [0, 1, 2, 3].map(|at| may_play(maps[at], 15, &|version| allows(at, version)));
        assert_eq!(has_something, [true, true, false, true]);
        let mut beside = std::collections::HashSet::new();
        for _ in 0..500 {
            let cards = super::deal(&maps, 15, &allows, &mut below);
            assert_eq!(cards[0].and_then(Played::version), Some(saloon));
            assert_eq!(cards[2], None);
            assert_eq!(cards[3], Some(Played::plain(maps[3])));
            beside.insert(cards[1].and_then(Played::version).expect("a card of its own"));
        }
        assert!(!beside.contains(&saloon) && beside.len() == 4, "{beside:?}");
        assert_eq!(super::draw(maps[2], 15, &|version| version == saloon, &[], &mut |_| panic!("a roll")), None);
        // Another mode's map has no version.
        assert_eq!(choices(maps[3], 15).count(), 0);
    }

    /// The wiki's order of the versions (the owner, 2026-12-08: the lobby's own room's cards "as
    /// the wiki's Modes page lists them"): plain first, then by share, ties in the owner's order.
    #[test]
    fn the_versions_come_plain_first_then_by_share() {
        assert_eq!(
            versions_in_order(),
            [
                Pick::Plain,
                Pick::ArmsRace,
                Pick::CatchTheBattery,
                Pick::Racket,
                Pick::Roulette,
                Pick::Pistols,
                Pick::Cowboy(Variation::Colt),
                Pick::Cowboy(Variation::WinchesterAndColt),
            ]
        );
        let order = versions_in_order();
        for pair in order[1..].windows(2) {
            let (a, b) = (pair[0], pair[1]);
            assert!(share(a) > share(b) || (share(a) == share(b) && tie_place(a) < tie_place(b)), "{pair:?}");
        }
        assert!(SHARES.iter().all(|&(pick, _)| order.contains(&pick)));
    }

    /// Every version is listed by a lobby mode that names it again, in a room of any level; a mode of two teams names
    /// none.
    #[test]
    fn a_listed_pick_is_found_by_its_lobby_mode() {
        for max_level in [0, 6, 10, 15] {
            let listed: Vec<LobbyMode> =
                versions_in_order().into_iter().map(|pick| pick.lobby_mode(max_level).expect("a band")).collect();
            let named: Vec<Pick> = listed.iter().filter_map(|mode| mode.pick()).collect();
            assert_eq!(named, versions_in_order(), "{max_level}");
        }
        for mode in LobbyMode::ALL {
            assert_eq!(mode.pick().is_some(), mode.is_free_for_all_version(), "{mode:?}");
        }
        // Roulette, by the highest band a room of the level deals.
        for (max_level, band) in [(5, None), (6, Some(Band::Low)), (10, Some(Band::Mid)), (15, Some(Band::High))] {
            assert_eq!(Pick::Roulette.lobby_mode(max_level), band.map(LobbyMode::Roulette), "{max_level}");
        }
    }

    /// A card's pick, as [`deal_each`] dealt it.
    fn pick_of(card: Played) -> Pick {
        match (card.armed(), card.mode()) {
            (Some(Armed::Racket(_)), _) => Pick::Racket,
            (Some(Armed::Cowboy(variation)), _) => Pick::Cowboy(variation),
            (Some(Armed::Roulette(_)), _) => Pick::Roulette,
            (Some(Armed::Pistols(_)), _) => Pick::Pistols,
            (None, GameMode::CatchTheBattery) => Pick::CatchTheBattery,
            (None, GameMode::ArmsRace) => Pick::ArmsRace,
            (None, _) => Pick::Plain,
        }
    }

    /// The lobby's own room's cards (the owner, 2026-12-08: "so all FFA modes are always there"):
    /// every version some map of the pool plays, once, in the wiki's order, the two Saloons each;
    /// each on a map that may play it (Station's Racket alone, Military Warehouses' a twist), no
    /// two on one map; whatever the rolls.
    #[test]
    fn the_lobbys_own_room_deals_every_version_in_the_wikis_order() {
        let pool: Vec<MatchMap> = playable_in(GameMode::FreeForAll).filter_map(|map| MatchMap::of(map.id)).collect();
        let playable: Vec<Pick> = versions_in_order()
            .into_iter()
            .filter(|&pick| pool.iter().any(|&map| choices(map, 15).any(|(each, _)| each == pick)))
            .collect();
        assert!(playable.len() >= 6, "{playable:?}");
        let mut state = 0x5EED_u64;
        let mut below = |n: usize| {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((state >> 33) as usize) % n.max(1)
        };
        for _ in 0..500 {
            let cards = deal_each(&pool, 15, &mut below);
            assert_eq!(cards.iter().map(|&card| pick_of(card)).collect::<Vec<_>>(), playable, "{cards:?}");
            let mut places = std::collections::HashSet::new();
            for card in &cards {
                assert!(places.insert(card.map().place()), "{cards:?}");
            }
        }
        // A pool of maps played with a twist only: no plain card; of Station alone: Racket alone.
        let of = |open: OpenPlay| -> Vec<MatchMap> {
            pool.iter().copied().filter(|map| map.map().open_play == open).collect()
        };
        let (twisted, racket) = (of(OpenPlay::Twisted), of(OpenPlay::Only(Twist::Racket)));
        assert!(!twisted.is_empty() && !racket.is_empty());
        for _ in 0..200 {
            let cards = deal_each(&twisted, 15, &mut below);
            assert!(!cards.is_empty() && cards.iter().all(|card| card.version() != Some(Version::Plain)), "{cards:?}");
            let cards = deal_each(&racket, 15, &mut below);
            assert_eq!(cards.iter().map(|&card| pick_of(card)).collect::<Vec<_>>(), [Pick::Racket]);
        }
    }

    /// Over many cards of a level-15 room on a plain free-for-all map, drawn as the rooms draw them
    /// (random rolls, every band and hand dealt), each version comes as often as its share of what
    /// the map draws: the test data has no Catch the Battery or Arms Race map, so each of the others'
    /// is its [`SHARES`] of the 30 % those two leave.
    #[test]
    fn many_cards_draw_each_version_by_its_share() {
        const CARDS: usize = 20_000;
        let ffa = playable_in(GameMode::FreeForAll).find(|map| map.open_play == OpenPlay::Any).unwrap();
        let map = MatchMap::of(ffa.id).unwrap();
        let mut state = 0x5EED_u64;
        let mut below = |n: usize| {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((state >> 33) as usize) % n.max(1)
        };
        let mut seen = std::collections::BTreeMap::<u8, usize>::new();
        let mut bands = std::collections::BTreeMap::<u8, usize>::new();
        for _ in 0..CARDS {
            let played = draw(map, 15, &[], &mut below);
            *seen.entry(played.lobby_number()).or_default() += 1;
            if let Some(Armed::Pistols(pair)) = played.armed() {
                *bands.entry(pair.band().top()).or_default() += 1;
            }
        }
        let share = |number: u8| 100.0 * *seen.get(&number).unwrap_or(&0) as f64 / CARDS as f64;
        let roulette = share(14) + share(15) + share(16);
        assert_eq!(catch_the_battery_map(map), None);
        let of_drawn = |share: f64| share * 100.0 / 30.0;
        // Each within 1.5 points of its share: over 4.5 standard errors at 20,000 cards.
        for (what, got, want) in [
            ("plain", share(8), of_drawn(7.5)),
            ("Racket", share(9), of_drawn(7.5)),
            ("Roulette", roulette, of_drawn(7.5)),
            ("Pistols", share(18), of_drawn(2.5)),
            ("Saloon (Winchester)", share(11), of_drawn(2.5)),
            ("Saloon", share(10), of_drawn(2.5)),
        ] {
            assert!((got - want).abs() < 1.5, "{what}: {got:.2} % of {CARDS} cards, its share {want} %");
        }
        // A level 3 room offers all three levels with the same probability.
        assert_eq!(bands.keys().copied().collect::<Vec<u8>>(), [6, 10, 15]);
        let pistols = *seen.get(&18).unwrap() as f64;
        for (&top, &cards) in &bands {
            assert!((cards as f64 / pistols - 1.0 / 3.0).abs() < 0.06, "band to {top}: {cards} of {pistols}");
        }
    }
}
