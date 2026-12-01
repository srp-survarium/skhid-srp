//! Catch the Battery (mode 19, `docs/notes/catch-the-battery.md`): a free-for-all around the
//! battery modes' battery, whoever first held one for the map's `seconds_to_win` in all wins.
//!
//! The server knows the match by one value, [`Holding`]: each roster place's held time and
//! whether the rule has its end, read from a trusted snapshot's rules section by
//! [`Holding::read_back`]. The end, the winners, the ranking and the results are built on it
//! alone. What the game saves of the rule is the exe's design, not made yet: `read_back` is the
//! one place that reads it, and reads nothing until it is.

use std::cmp::{Ordering, Reverse};

/// The rule classes a Catch the Battery config loads (`mode.rules`), in its world's order: Free
/// for all's (timelimit 93, respawn 91, kd stats 94) until the exe's rule is designed. The one
/// place the server keeps them ([`super::maps::RuleMode::rule_classes`]); the configs' are
/// `scripts/mode-maps/make.py`'s `CTB_RULES`, and the server refuses data whose differ.
pub const RULE_CLASSES: &[u16] = &[93, 91, 94];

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

    /// Whether it reaches the map's `seconds_to_win`.
    pub const fn reaches(self, seconds_to_win: u32) -> bool {
        self.0 as u64 >= seconds_to_win as u64 * 1000
    }
}

/// Where the rule is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Phase {
    /// Nobody has held a battery for `seconds_to_win` yet.
    Running,
    /// A place has: the match ends, after the usual end delay.
    Ended,
}

/// The rule's state as a trusted snapshot has it: each roster place's held time, and its phase.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Holding {
    held: Vec<HeldMs>,
    phase: Phase,
}

impl Holding {
    /// A state of `held` (by roster place) in `phase`.
    pub fn new(held: Vec<HeldMs>, phase: Phase) -> Self {
        Self { held, phase }
    }

    /// The rule's state read from the end of a rules section's bytes between the timelimit and
    /// the kd stats (`middle`, as [`srp_validate::world::freeze::FreezeTag::read_back`] reads
    /// Freeze Tag's) of a match of `places` roster places: where its bytes start (the respawn
    /// rule's end) and the state; `None` when they do not read.
    ///
    /// NOT DESIGNED: the rule's saved state is the exe's, and is not made yet. Until it is, no
    /// snapshot gives a state: the match ends at its time limit and nobody wins it.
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

    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// Whether the rule has its end.
    pub fn ended(&self) -> bool {
        self.phase == Phase::Ended
    }

    /// Whether it could have come from play `played_ms` long and a match of `seconds_to_win`: no
    /// place held longer than the match was played, nor, once a place reached the goal, longer
    /// than the goal and the end delay after it (`end_delay_ms`). Its phase is Ended exactly when
    /// a place reached the goal.
    pub fn plausible(&self, played_ms: u32, seconds_to_win: u32, end_delay_ms: u32) -> Result<(), String> {
        if let Some((place, held)) = self.held.iter().enumerate().find(|(_, held)| held.ms() > played_ms) {
            return Err(format!("place {place} held {} ms after {played_ms} ms", held.ms()));
        }
        let most = u64::from(seconds_to_win) * 1000 + u64::from(end_delay_ms);
        if let Some((place, held)) = self.held.iter().enumerate().find(|(_, held)| u64::from(held.ms()) > most) {
            return Err(format!("place {place} held {} ms of {seconds_to_win} s", held.ms()));
        }
        let reached = self.held.iter().any(|held| held.reaches(seconds_to_win));
        if reached != self.ended() {
            return Err(format!("{:?} with a place at the goal: {reached}", self.phase));
        }
        Ok(())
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

    #[test]
    fn the_longest_hold_wins_and_equal_times_share() {
        let ms = |values: &[u32]| values.iter().map(|&ms| HeldMs::new(ms)).collect::<Vec<_>>();
        assert_eq!(top_held(ms(&[0, 40_000, 120_000, 120_000])), Some(HeldMs::new(120_000)));
        assert_eq!(top_held(ms(&[0, 0])), None);
        assert_eq!(top_held(ms(&[])), None);
        assert!(HeldMs::new(120_000).reaches(120) && !HeldMs::new(119_999).reaches(120));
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
        let holding = |held: &[u32], phase| Holding::new(held.iter().map(|&ms| HeldMs::new(ms)).collect(), phase);
        assert!(holding(&[60_000, 0], Phase::Running).plausible(90_000, 120, 5_000).is_ok());
        assert!(holding(&[60_000, 0], Phase::Running).plausible(50_000, 120, 5_000).is_err());
        assert!(holding(&[120_000, 0], Phase::Running).plausible(200_000, 120, 5_000).is_err());
        assert!(holding(&[120_000, 0], Phase::Ended).plausible(200_000, 120, 5_000).is_ok());
        assert!(holding(&[126_000, 0], Phase::Ended).plausible(200_000, 120, 5_000).is_err());
        assert!(holding(&[60_000], Phase::Ended).plausible(200_000, 120, 5_000).is_err());
    }
}
