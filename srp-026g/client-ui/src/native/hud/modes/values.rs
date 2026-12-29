//! What only the modes' calls are made of, each read once from the game's
//! numbers: goals, sets of places, counts and times.
use crate::Value;
use crate::native::hud::{
    ids::Place,
    read::{at_most, uint},
};
use std::num::NonZeroU32;
use std::time::Duration;
use ui_model::{Fault, Reply};

/// What a match is played to: points, tickets, round wins.
pub(crate) type Goal = NonZeroU32;

pub(super) fn goal(value: &Value) -> Reply<Goal> {
    Goal::new(uint(value)?).ok_or(Fault::Argument)
}

/// A set of places, a bit each.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(crate) struct Places(u32);

impl Places {
    pub(super) fn parse(value: &Value) -> Reply<Self> {
        at_most(value, (1 << Place::COUNT) - 1).map(Self)
    }

    pub fn has(self, place: Place) -> bool {
        self.0 & (1 << place.get()) != 0
    }

    pub(super) fn with(self, place: Place) -> Self {
        Self(self.0 | 1 << place.get())
    }
}

/// The two counts over the match, the viewed player's side first.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(crate) struct Points {
    pub own: u32,
    pub enemy: u32,
}

/// How many of a team still play.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(crate) struct Heads {
    pub alive: u32,
    pub total: u32,
}

impl Heads {
    pub(super) fn parse(alive: &Value, total: &Value) -> Reply<Self> {
        let total = at_most(total, Place::COUNT as u32)?;
        Ok(Self {
            alive: at_most(alive, total)?,
            total,
        })
    }
}

/// Both teams' heads, the viewed player's side first.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(crate) struct Standing {
    pub own: Heads,
    pub enemy: Heads,
}

/// A moment of the view's clock, in the whole milliseconds the old movie's
/// timer counted.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) struct Moment(u64);

impl Moment {
    pub fn at(now: Duration) -> Self {
        Self(now.as_secs() * 1000 + u64::from(now.subsec_millis()))
    }

    /// None of it when `earlier` is later.
    pub fn since(self, earlier: Self) -> Millis {
        Millis(u32::try_from(self.0.saturating_sub(earlier.0)).unwrap_or(u32::MAX))
    }

    pub(super) fn after(self, time: Millis) -> Self {
        Self(self.0 + u64::from(time.0))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Debug)]
pub(crate) struct Millis(u32);

impl Millis {
    pub const fn new(ms: u32) -> Self {
        Self(ms)
    }

    pub(super) fn parse(value: &Value) -> Reply<Self> {
        uint(value).map(Self)
    }

    pub fn get(self) -> u32 {
        self.0
    }

    /// A time left shows 0 only once it is over.
    pub fn seconds_up(self) -> Seconds {
        Seconds(self.0.div_ceil(1000))
    }

    pub(super) fn part_of(self, whole: Self) -> f64 {
        f64::from(self.0) / f64::from(whole.0)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Debug)]
pub(crate) struct Seconds(u32);

impl Seconds {
    pub(super) fn parse(value: &Value, most: u32) -> Reply<Self> {
        at_most(value, most).map(Self)
    }

    pub(super) const fn new(seconds: u32) -> Self {
        Self(seconds)
    }

    pub fn get(self) -> u32 {
        self.0
    }

    /// `0:12`, under a unit, an artefact and in the Tab list.
    pub fn short(self) -> String {
        format!("{}:{:02}", self.0 / 60, self.0 % 60)
    }

    /// `00:12`, as the game writes its own countdowns.
    pub fn long(self) -> String {
        format!("{:02}:{:02}", self.0 / 60, self.0 % 60)
    }
}

/// What is left of a time, and all of it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Span {
    left: Millis,
    whole: Millis,
}

impl Span {
    pub(super) fn parse(left: &Value, whole: &Value) -> Reply<Self> {
        let whole = Millis::parse(whole)?;
        let left = Millis(at_most(left, whole.0)?);
        Ok(Self { left, whole })
    }

    pub fn left(self) -> Millis {
        self.left
    }

    pub fn whole(self) -> Millis {
        self.whole
    }

    pub fn gone(self) -> Millis {
        Millis(self.whole.0 - self.left.0)
    }

    /// What is left of it once `time` more has passed.
    pub fn after(self, time: Millis) -> Self {
        Self {
            left: Millis(self.left.0.saturating_sub(time.0)),
            ..self
        }
    }

    /// The part left, 0 to 1. A time of no length has none.
    pub fn part_left(self) -> f64 {
        if self.whole.0 == 0 {
            0.
        } else {
            self.left.part_of(self.whole)
        }
    }
}
