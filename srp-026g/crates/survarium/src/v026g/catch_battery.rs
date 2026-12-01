//! Catch the Battery (mode 19, `docs/notes/catch-the-battery.md`): a free-for-all around the
//! battery modes' battery, whoever first held one for the map's `seconds_to_win` in all wins.
//!
//! The server knows the match by one value, [`Holding`]: each roster place's held time and
//! whether the rule has its end, read from a trusted snapshot's rules section by
//! [`Holding::read_back`]. The end, the winners, the ranking and the results are built on it
//! alone. What the game saves of the rule is the exe's design, not made yet: `read_back` is the
//! one place that reads it, and reads nothing until it is.

use std::cmp::{Ordering, Reverse};
use std::num::{NonZeroU8, NonZeroU32};

use binary_config_parser::tree::{ConfigError, ConfigValue};

/// The rule's resource class (`docs/notes/catch-the-battery.md`, "The exe"): its cook is a copy of
/// the gather rule's with three slots of the patch's.
pub const RULE_CLASS: u16 = 482;

/// The rule classes a Catch the Battery config loads (`mode.rules`), in its world's order: the
/// timelimit (93), the respawn rule (91), the rule ([`RULE_CLASS`]), the kd stats (94). The one
/// place the server keeps them ([`super::maps::RuleMode::rule_classes`]); the configs' are
/// `scripts/mode-maps/make.py`'s `CTB_RULES`, and the server refuses data whose differ.
pub const RULE_CLASSES: &[u16] = &[93, 91, RULE_CLASS, 94];

/// The held seconds a score mark is: each one a place's held time crosses counts event 20 for it
/// (`snapshot::event::PUT_VICTORY_ITEM_IN_CONTAINER`), weighed 5 in mode 19.
pub const MARK_SECONDS: u32 = 10;

/// What a Catch the Battery config's `mode.parameters` give the rule, as its cook parses them (a
/// config it cannot parse stops the game, and the server's data).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Params {
    /// `victory_items_count`: the batteries the cook makes, the most a match plays (3).
    pub batteries: NonZeroU8,
    /// `seconds_to_win`: the held time that wins (120).
    pub seconds_to_win: NonZeroU32,
    /// `players_per_battery`: one battery for every this many players begun (7).
    pub players_per_battery: NonZeroU8,
    /// `return_after_s`: a battery nobody carried for this long appears again at another point (60).
    pub return_after_s: NonZeroU32,
}

impl Params {
    /// The parameters of a config's `mode` table.
    pub fn of_mode(mode: &ConfigValue) -> Result<Self, ConfigError> {
        let parameters = mode.req("parameters")?;
        let int = |key: &str| -> Result<i32, ConfigError> {
            parameters
                .req(key)?
                .as_i32()
                .ok_or_else(|| ConfigError(format!("`parameters.{key}` is not an integer")))
        };
        let positive = |key: &str| -> Result<u32, ConfigError> {
            u32::try_from(int(key)?)
                .ok()
                .filter(|&value| value > 0)
                .ok_or_else(|| ConfigError(format!("`parameters.{key}` is not above 0")))
        };
        let small = |key: &str| -> Result<NonZeroU8, ConfigError> {
            u8::try_from(positive(key)?)
                .ok()
                .and_then(NonZeroU8::new)
                .ok_or_else(|| ConfigError(format!("`parameters.{key}` is over 255")))
        };
        let batteries = small("victory_items_count")?;
        if batteries.get() > 16 {
            return Err(ConfigError("`parameters.victory_items_count` is over 16, the rule's mask".into()));
        }
        let seconds_to_win = positive("seconds_to_win")?;
        if seconds_to_win % MARK_SECONDS != 0 || seconds_to_win > u32::MAX / 1000 {
            return Err(ConfigError(format!(
                "`parameters.seconds_to_win` {seconds_to_win} is no whole number of {MARK_SECONDS} s marks"
            )));
        }
        Ok(Self {
            batteries,
            seconds_to_win: NonZeroU32::new(seconds_to_win).expect("above 0"),
            players_per_battery: small("players_per_battery")?,
            return_after_s: NonZeroU32::new(positive("return_after_s")?).expect("above 0"),
        })
    }

    /// The score marks a whole win counts (12): the most event 20 a place can count in a match.
    pub const fn marks(self) -> u32 {
        self.seconds_to_win.get() / MARK_SECONDS
    }
}

/// A place's time holding a battery, over the whole match, in ms of match time: the rule counts it
/// by the simulation's steps, and it never goes down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct HeldMs(u32);

impl HeldMs {
    pub const ZERO: Self = Self(0);

    pub const fn new(ms: u32) -> Self {
        Self(ms)
    }

    pub const fn ms(self) -> u32 {
        self.0
    }

    /// Whether it is held at all: a step or more.
    pub const fn any(self) -> bool {
        self.0 > 0
    }

    /// Whether it reaches the target: the rule counts no further.
    pub const fn reaches(self, params: Params) -> bool {
        self.0 as u64 >= params.seconds_to_win.get() as u64 * 1000
    }
}

/// The rule's state as a trusted snapshot has it, of what the server reads: each roster place's
/// held time. Its end is derived, never stored (the note's "The end"): a place at the target
/// ([`Self::reached`]), or the time rule's deadline, which the server keeps itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Holding {
    held: Vec<HeldMs>,
}

impl Holding {
    /// A state of `held`, by roster place.
    pub fn new(held: Vec<HeldMs>) -> Self {
        Self { held }
    }

    /// The rule's state read from a rules section's bytes between the timelimit and the kd stats
    /// (`middle`) of a match of `places` roster places: where its bytes start (the respawn rule's
    /// end) and the state; `None` when they do not read. The world check holds the bytes to the
    /// map's parameters; the server reads trusted worlds and checks the held times against them
    /// ([`Self::plausible`]).
    ///
    /// NOT YET: the rule's bytes are the crate `catch-battery-rule`'s one definition (the note's
    /// "Wire"), which the exe's branch adds; until it is merged, no snapshot gives a state: the
    /// match ends at its time limit and nobody wins it.
    pub fn read_back(middle: &[u8], places: usize) -> Option<(usize, Self)> {
        let _ = (middle, places);
        None
    }

    /// Each roster place's held time.
    pub fn held(&self) -> &[HeldMs] {
        &self.held
    }

    /// Roster place `place`'s held time; none for a place the rule does not have.
    pub fn of(&self, place: usize) -> Option<HeldMs> {
        self.held.get(place).copied()
    }

    /// Whether a place has held a battery for the target: the rule's end, after which it counts
    /// nothing.
    pub fn reached(&self, params: Params) -> bool {
        self.held.iter().any(|held| held.reaches(params))
    }

    /// Whether it could have come from play `played_ms` long on a map of `params`: no place held
    /// longer than the match was played, nor than the target (the rule counts no further).
    pub fn plausible(&self, played_ms: u32, params: Params) -> Result<(), String> {
        let most = u64::from(params.seconds_to_win.get()) * 1000;
        match self.held.iter().enumerate().find(|(_, held)| {
            held.ms() > played_ms || u64::from(held.ms()) > most
        }) {
            Some((place, held)) => Err(format!(
                "place {place} held {} ms after {played_ms} ms of a {} s target",
                held.ms(),
                params.seconds_to_win
            )),
            None => Ok(()),
        }
    }
}

/// The winners' held time: the longest anyone of `held` has, the winners all who have it (equal
/// times share the win); `None` when nobody held a battery for a step.
pub fn top_held(held: impl IntoIterator<Item = HeldMs>) -> Option<HeldMs> {
    held.into_iter().max().filter(|most| most.any())
}

/// What a place ranks by in a match of each place for himself
/// ([`super::maps::Sides::Own`]): its held time (Catch the Battery's; a free-for-all's is none),
/// then kills, score, fewer deaths, the roster place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SoloRank {
    pub held: HeldMs,
    pub kills: u32,
    pub score: u32,
    pub deaths: u32,
    pub place: u32,
}

impl SoloRank {
    /// The ranking's order: the first ahead.
    pub fn order(&self, other: &Self) -> Ordering {
        let key = |rank: &Self| {
            (Reverse(rank.held), Reverse(rank.kills), Reverse(rank.score), rank.deaths, rank.place)
        };
        key(self).cmp(&key(other))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The configs' parameters.
    fn params() -> Params {
        Params {
            batteries: NonZeroU8::new(3).unwrap(),
            seconds_to_win: NonZeroU32::new(120).unwrap(),
            players_per_battery: NonZeroU8::new(7).unwrap(),
            return_after_s: NonZeroU32::new(60).unwrap(),
        }
    }

    #[test]
    fn the_longest_hold_wins_and_equal_times_share() {
        let ms = |values: &[u32]| values.iter().map(|&ms| HeldMs::new(ms)).collect::<Vec<_>>();
        assert_eq!(top_held(ms(&[0, 40_000, 120_000, 120_000])), Some(HeldMs::new(120_000)));
        assert_eq!(top_held(ms(&[0, 0])), None);
        assert_eq!(top_held(ms(&[])), None);
        assert!(HeldMs::new(120_000).reaches(params()) && !HeldMs::new(119_999).reaches(params()));
        assert_eq!(params().marks(), 12);
    }

    #[test]
    fn held_time_ranks_before_kills() {
        let rank = |held, kills, score, deaths, place| SoloRank {
            held: HeldMs::new(held),
            kills,
            score,
            deaths,
            place,
        };
        let mut rows = [
            rank(0, 9, 90, 0, 0),
            rank(5_000, 1, 10, 3, 1),
            rank(5_000, 1, 10, 2, 2),
            rank(5_000, 2, 0, 9, 3),
        ];
        rows.sort_by(SoloRank::order);
        assert_eq!(rows.map(|row| row.place), [3, 2, 1, 0]);
    }

    #[test]
    fn a_state_is_plausible_within_play_and_the_goal() {
        let holding = |held: &[u32]| Holding::new(held.iter().map(|&ms| HeldMs::new(ms)).collect());
        assert!(holding(&[60_000, 0]).plausible(90_000, params()).is_ok());
        assert!(holding(&[60_000, 0]).plausible(50_000, params()).is_err());
        assert!(holding(&[120_000, 0]).plausible(200_000, params()).is_ok());
        assert!(holding(&[120_000, 0]).reached(params()));
        assert!(!holding(&[119_999, 0]).reached(params()));
        assert!(holding(&[120_001, 0]).plausible(200_000, params()).is_err());
    }
}
