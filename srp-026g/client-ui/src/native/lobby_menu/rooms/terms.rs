//! The words of the rooms: the closed sets and counts their rows are made of
//! (`crates/survarium/src/v026g/lobby/rooms.rs` writes them).
use super::fields::Fields;
use std::fmt;
use std::num::NonZeroU8;
use ui_model::rooms::Key;
use ui_model::{Fault, Reply};

/// How the server counts equipment, 0 to 15. Players see its equipment level.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) struct Grade(u8);

impl Grade {
    pub fn new(grade: u8) -> Self {
        Self(grade)
    }

    pub fn equipment_level(self) -> u8 {
        match self.0 {
            0..=6 => 1,
            7..=10 => 2,
            _ => 3,
        }
    }
}

/// The highest grade a room lets in. A private room has none.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Cap {
    Any,
    UpTo(Grade),
}

impl Cap {
    pub fn lets_in(self, grade: Grade) -> bool {
        match self {
            Self::Any => true,
            Self::UpTo(most) => grade <= most,
        }
    }
}

/// An id of `maps_dict`: a level in one weather and mode.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct MapId(u16);

/// The place a map shows, in any weather and mode.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) struct LevelId(u8);

impl LevelId {
    pub fn new(level: u8) -> Self {
        Self(level)
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

/// `map_weather_id`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Weather {
    Day = 1,
    Rain = 2,
    Evening = 3,
    Night = 4,
    BeforeRain = 5,
}

impl Weather {
    const ALL: [Self; 5] = [
        Self::Day,
        Self::Rain,
        Self::Evening,
        Self::Night,
        Self::BeforeRain,
    ];

    fn of(number: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|&known| known as u8 == number)
    }
}

/// The lobby's modes, by the server's `LobbyMode` numbers. A free-for-all's
/// twists are modes here.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Mode {
    ProtectiveDevice = 2,
    Chargers = 3,
    TeamDeathmatch = 4,
    Research = 5,
    Blackout = 6,
    FreeForAll = 8,
    Racket = 9,
    Cowboy = 10,
    CowboyWinchester = 11,
    FreezeTag = 12,
    ArtefactHunt = 13,
    RouletteLow = 14,
    RouletteMid = 15,
    RouletteHigh = 16,
    Pistols = 18,
    CatchTheArtefact = 19,
    ArmsRace = 20,
    FactionWars = 21,
}

impl Mode {
    /// In the order of `Modes.tsv`, the create window's.
    pub const ALL: [Self; 18] = [
        Self::ProtectiveDevice,
        Self::Chargers,
        Self::Blackout,
        Self::FactionWars,
        Self::TeamDeathmatch,
        Self::Research,
        Self::FreezeTag,
        Self::FreeForAll,
        Self::ArtefactHunt,
        Self::CatchTheArtefact,
        Self::ArmsRace,
        Self::Racket,
        Self::Cowboy,
        Self::CowboyWinchester,
        Self::RouletteLow,
        Self::RouletteMid,
        Self::RouletteHigh,
        Self::Pistols,
    ];

    pub fn number(self) -> u8 {
        self as u8
    }

    pub(super) fn of(number: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|mode| mode.number() == number)
    }
}

/// Some of the modes.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) struct ModeSet(u32);

impl ModeSet {
    pub fn has(self, mode: Mode) -> bool {
        self.0 & (1 << mode.number()) != 0
    }

    pub fn set(&mut self, mode: Mode, within: bool) {
        let bit = 1 << mode.number();
        if within {
            self.0 |= bit;
        } else {
            self.0 &= !bit;
        }
    }
}

impl FromIterator<Mode> for ModeSet {
    fn from_iter<I: IntoIterator<Item = Mode>>(modes: I) -> Self {
        let mut set = Self::default();
        for mode in modes {
            set.set(mode, true);
        }
        set
    }
}

/// What every free-for-all of a room with bots is played as. The roulettes
/// of the three gear bands are one, by the number of the last.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Version(Mode);

impl Version {
    /// In the order of the list a player chooses from.
    pub const ALL: [Self; 8] = [
        Self(Mode::FreeForAll),
        Self(Mode::CatchTheArtefact),
        Self(Mode::ArmsRace),
        Self(Mode::Racket),
        Self(Mode::Cowboy),
        Self(Mode::CowboyWinchester),
        Self(Mode::RouletteHigh),
        Self(Mode::Pistols),
    ];

    /// The mode that names it.
    pub fn mode(self) -> Mode {
        self.0
    }

    pub(super) fn of(number: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|v| v.0.number() == number)
    }
}

/// Who may meet in Faction Wars.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Faction {
    Scavengers = 1,
    BlackMarket = 2,
    Renaissance = 3,
    Border = 4,
}

impl Faction {
    pub(super) fn of(number: u8) -> Option<Self> {
        [
            Self::Scavengers,
            Self::BlackMarket,
            Self::Renaissance,
            Self::Border,
        ]
        .into_iter()
        .find(|&known| known as u8 == number)
    }
}

/// The players of each of two teams.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct TeamSize(u8);

impl TeamSize {
    pub fn new(players: u8) -> Self {
        Self(players)
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

/// How a room was made: by Play's demand, or by a player.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    Public,
    Private(Private),
}

/// A private room has a PIN, or bots, or both. Its owner starts it, and
/// anyone's equipment is let in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Private {
    Pin,
    Bots,
    PinAndBots,
}

/// The parts of the list, by who may come in.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Part {
    Open,
    WithBots,
    WithPin,
}

impl Private {
    pub fn has_pin(self) -> bool {
        matches!(self, Self::Pin | Self::PinAndBots)
    }

    pub fn has_bots(self) -> bool {
        matches!(self, Self::Bots | Self::PinAndBots)
    }

    pub(super) fn of(pin: bool, bots: bool) -> Option<Self> {
        match (pin, bots) {
            (false, false) => None,
            (true, false) => Some(Self::Pin),
            (false, true) => Some(Self::Bots),
            (true, true) => Some(Self::PinAndBots),
        }
    }
}

impl Kind {
    pub(super) fn of(pin: bool, bots: bool) -> Self {
        Private::of(pin, bots).map_or(Self::Public, Self::Private)
    }

    pub fn has_pin(self) -> bool {
        matches!(self, Self::Private(private) if private.has_pin())
    }

    pub fn has_bots(self) -> bool {
        matches!(self, Self::Private(private) if private.has_bots())
    }

    pub fn part(self) -> Part {
        match self {
            Self::Public => Part::Open,
            Self::Private(Private::Bots) => Part::WithBots,
            Self::Private(Private::Pin | Private::PinAndBots) => Part::WithPin,
        }
    }

    /// Whether its match's results take a drop card: all but those of
    /// players alone behind a PIN.
    pub fn takes_drop_card(self) -> bool {
        self != Self::Private(Private::Pin)
    }
}

/// Seconds as of the server's word.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Phase {
    Waiting,
    /// Open until the match starts.
    Vote {
        left: u32,
    },
    Match {
        played: u32,
    },
}

/// The places of a room and of the match it leads to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Seats {
    pub a_side: TeamSize,
    /// The players in all of a match with bots where each is alone.
    pub alone: Option<NonZeroU8>,
}

impl Seats {
    /// The members the room has places for, whatever its match counts.
    pub fn capacity(self) -> u8 {
        self.a_side.0.saturating_mul(2)
    }

    pub fn places(self) -> u8 {
        self.alone.map_or(self.capacity(), NonZeroU8::get)
    }

    /// The rows of its players: `bots` stand beside the `humans`, or fill a
    /// match where each is alone.
    pub fn occupied(self, humans: u8, bots: u8) -> u8 {
        match self.alone {
            Some(places) => places.get().max(humans),
            None => humans.saturating_add(bots).min(self.capacity()),
        }
    }

    pub fn fill(self, humans: u8, bots: u8) -> Fill {
        Fill {
            humans,
            bots: match self.alone {
                Some(places) => places.get().saturating_sub(humans),
                None => bots,
            },
            places: self.places(),
        }
    }
}

/// `3 (+13) / 16`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Fill {
    humans: u8,
    bots: u8,
    places: u8,
}

impl fmt::Display for Fill {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.humans)?;
        if self.bots > 0 {
            write!(f, " (+{})", self.bots)?;
        }
        write!(f, " / {}", self.places)
    }
}

/// `1:05`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Clock(pub u32);

impl fmt::Display for Clock {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{:02}", self.0 / 60, self.0 % 60)
    }
}

/// Whether a member's kit can play the room's next match.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Fit {
    Yes,
    /// No weapon, or too little ammunition.
    Kit,
    /// Its equipment is over the room's cap.
    Gear,
}

/// Which pair of a room's members one is of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct SquadMark(NonZeroU8);

impl SquadMark {
    pub fn get(self) -> u8 {
        self.0.get()
    }

    /// 0 is none, and a room of 20 has 10 pairs.
    pub(super) fn of(number: u8) -> Reply<Option<Self>> {
        match number {
            0..=10 => Ok(NonZeroU8::new(number).map(Self)),
            _ => Err(Fault::Argument),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct AccountId(u32);

impl AccountId {
    pub fn new(id: u32) -> Self {
        Self(id)
    }

    pub fn get(self) -> u32 {
        self.0
    }
}

impl Fields<'_> {
    pub fn key(&mut self) -> Reply<Key> {
        Key::new(self.number()?).ok_or(Fault::Argument)
    }

    pub fn grade(&mut self) -> Reply<Grade> {
        self.number().map(Grade)
    }

    pub fn cap(&mut self) -> Reply<Cap> {
        Ok(match self.number()? {
            0 => Cap::Any,
            grade => Cap::UpTo(Grade(grade)),
        })
    }

    /// 0 is no map.
    pub fn map(&mut self) -> Reply<Option<MapId>> {
        Ok(match self.number()? {
            0 => None,
            id => Some(MapId(id)),
        })
    }

    pub fn a_map(&mut self) -> Reply<MapId> {
        self.map()?.ok_or(Fault::Argument)
    }

    pub fn mode(&mut self) -> Reply<Mode> {
        self.one_of(Mode::of)
    }

    pub fn weather(&mut self) -> Reply<Weather> {
        self.one_of(Weather::of)
    }

    pub fn team_size(&mut self) -> Reply<TeamSize> {
        self.number().map(TeamSize)
    }

    pub fn account(&mut self) -> Reply<AccountId> {
        self.number().map(AccountId)
    }

    /// The countdown, 1, is not sent since 2026-10-19: the vote runs until
    /// the match starts.
    pub fn phase(&mut self) -> Reply<Phase> {
        let phase = self.text()?;
        let secs = self.number()?;
        Ok(match (phase, secs) {
            ("0", 0) => Phase::Waiting,
            ("2", played) => Phase::Match { played },
            ("3", left) => Phase::Vote { left },
            _ => return Err(Fault::Argument),
        })
    }

    pub fn fit(&mut self) -> Reply<Fit> {
        Ok(match self.text()? {
            "0" => Fit::Yes,
            "1" => Fit::Kit,
            "2" => Fit::Gear,
            _ => return Err(Fault::Argument),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The table the lobby build and the server's test read.
    const MODES: &str =
        include_str!("../../../../../flash/lobby_menu/tables/survarium/rooms/Modes.tsv");

    #[test]
    fn the_modes_and_a_free_for_alls_versions_are_the_tables() {
        let rows: Vec<Vec<&str>> = MODES
            .lines()
            .filter_map(|line| line.strip_prefix("MODES\t"))
            .map(|line| line.split('\t').collect())
            .collect();
        let numbers = |rows: Vec<&Vec<&str>>| -> Vec<u8> {
            rows.iter().map(|row| row[0].parse().unwrap()).collect()
        };
        assert_eq!(
            Mode::ALL.map(Mode::number)[..],
            numbers(rows.iter().collect())
        );
        // `RoomsCreate.versions`: one row for the modes of one name.
        let own = rows
            .iter()
            .filter(|row| row[3] == "own" && !["14", "15"].contains(&row[0]));
        let versions = Version::ALL.map(|version| version.mode().number());
        assert_eq!(versions[..], numbers(own.collect()));
        assert_eq!(Mode::of(7), None);
        assert_eq!(Version::of(14), None);
        assert_eq!(Version::of(4), None);
    }

    #[test]
    fn a_room_counts_its_places_by_who_plays_whom() {
        let teams = Seats {
            a_side: TeamSize(8),
            alone: None,
        };
        assert_eq!(teams.fill(3, 13).to_string(), "3 (+13) / 16");
        assert_eq!(teams.fill(3, 0).to_string(), "3 / 16");
        assert_eq!((teams.occupied(3, 7), teams.occupied(12, 7)), (10, 16));
        let alone = Seats {
            alone: NonZeroU8::new(10),
            ..teams
        };
        assert_eq!(alone.fill(3, 0).to_string(), "3 (+7) / 10");
        assert_eq!(alone.fill(12, 0).to_string(), "12 / 10");
        assert_eq!((alone.occupied(3, 0), alone.occupied(12, 0)), (10, 12));
        assert_eq!(alone.capacity(), 16);
    }

    #[test]
    fn a_grade_shows_as_an_equipment_level() {
        let shown = [0, 6, 7, 10, 11, 15].map(|grade| Grade(grade).equipment_level());
        assert_eq!(shown, [1, 1, 2, 2, 3, 3]);
        assert!(Cap::UpTo(Grade(10)).lets_in(Grade(10)));
        assert!(!Cap::UpTo(Grade(10)).lets_in(Grade(11)));
        assert!(Cap::Any.lets_in(Grade(15)));
        assert_eq!(
            [Clock(0), Clock(65)].map(|c| c.to_string()),
            ["0:00", "1:05"]
        );
    }
}
