//! What the modes' calls are made of, each read once from the game's
//! numbers: teams, places, points of the maps, and times.
use crate::Value;
use std::num::NonZeroU32;
use std::time::Duration;
use ui_model::{Fault, Reply};

pub(super) fn number(value: &Value) -> Reply<f64> {
    match value {
        Value::Number(n) if n.is_finite() => Ok(*n),
        _ => Err(Fault::Argument),
    }
}

pub(super) fn uint(value: &Value) -> Reply<u32> {
    let n = number(value)?;
    if n >= 0. && n <= f64::from(u32::MAX) && n.fract() == 0. {
        Ok(n as u32)
    } else {
        Err(Fault::Argument)
    }
}

pub(super) fn at_most(value: &Value, most: u32) -> Reply<u32> {
    let n = uint(value)?;
    if n <= most {
        Ok(n)
    } else {
        Err(Fault::Argument)
    }
}

pub(super) fn flag(value: &Value) -> Reply<bool> {
    match value {
        Value::Bool(flag) => Ok(*flag),
        _ => Err(Fault::Argument),
    }
}

pub(super) fn text(value: &Value) -> Reply<String> {
    match value {
        Value::String(text) => Ok(text.clone()),
        _ => Err(Fault::Argument),
    }
}

pub(super) fn exactly<const N: usize>(args: &[Value]) -> Reply<&[Value; N]> {
    args.try_into().map_err(|_| Fault::Argument)
}

/// What a match is played to: points, tickets, round wins.
pub(crate) type Goal = NonZeroU32;

pub(super) fn goal(value: &Value) -> Reply<Goal> {
    Goal::new(uint(value)?).ok_or(Fault::Argument)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Team {
    First,
    Second,
}

impl Team {
    pub(super) fn parse(value: &Value) -> Reply<Self> {
        Self::or_nobody(value)?.ok_or(Fault::Argument)
    }

    /// Both teams' values with this one's first.
    pub(super) fn first_of<T>(self, [first, second]: [T; 2]) -> [T; 2] {
        match self {
            Self::First => [first, second],
            Self::Second => [second, first],
        }
    }

    /// 2 is nobody.
    pub(super) fn or_nobody(value: &Value) -> Reply<Option<Self>> {
        match uint(value)? {
            0 => Ok(Some(Self::First)),
            1 => Ok(Some(Self::Second)),
            2 => Ok(None),
            _ => Err(Fault::Argument),
        }
    }
}

/// A player's place in the match: the id of its row in the Tab list and of
/// its dot on the maps.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Place(u8);

impl Place {
    pub const COUNT: usize = 20;

    pub fn new(id: u32) -> Option<Self> {
        u8::try_from(id)
            .ok()
            .filter(|id| usize::from(*id) < Self::COUNT)
            .map(Self)
    }

    pub(super) fn parse(value: &Value) -> Reply<Self> {
        Self::new(uint(value)?).ok_or(Fault::Argument)
    }

    pub fn index(self) -> usize {
        usize::from(self.0)
    }
}

/// A set of places, a bit each.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(crate) struct Places(u32);

impl Places {
    pub(super) fn parse(value: &Value) -> Reply<Self> {
        at_most(value, (1 << Place::COUNT) - 1).map(Self)
    }

    pub fn has(self, place: Place) -> bool {
        self.0 & (1 << place.0) != 0
    }

    pub(super) fn with(self, place: Place) -> Self {
        Self(self.0 | 1 << place.0)
    }
}

/// Where a thing is on the maps: the world's x and -z, as the game sends
/// its own objects.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub(super) fn parse(x: &Value, y: &Value) -> Reply<Self> {
        Ok(Self {
            x: number(x)?,
            y: number(y)?,
        })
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
