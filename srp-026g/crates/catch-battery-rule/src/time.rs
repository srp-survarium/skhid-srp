//! The world's time and a place's held time, in milliseconds.

/// A moment of the world's clock, ms: a u32 that wraps, compared by distance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Time(u32);

/// Half the clock's range: a moment less than this after another is after it.
const HALF: u32 = 1 << 31;

impl Time {
    pub const fn from_ms(ms: u32) -> Time {
        Time(ms)
    }

    pub const fn ms(self) -> u32 {
        self.0
    }

    /// The ms from `earlier` to this moment, 0 when this one is before it.
    pub const fn since(self, earlier: Time) -> u32 {
        let passed = self.0.wrapping_sub(earlier.0);
        if passed < HALF { passed } else { 0 }
    }
}

/// A place's time holding a battery, ms of match time, at most the goal
/// ([`crate::Limits`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct HeldMs(u32);

impl HeldMs {
    pub const ZERO: HeldMs = HeldMs(0);

    pub const fn ms(self) -> u32 {
        self.0
    }

    /// Whole seconds, rounded down (what the hud shows).
    pub const fn seconds(self) -> u32 {
        self.0 / 1000
    }

    /// `ms` when it is at most `limit`.
    pub(crate) const fn at_most(ms: u32, limit: HeldMs) -> Option<HeldMs> {
        if ms <= limit.0 { Some(HeldMs(ms)) } else { None }
    }

    /// This and `ms` more, at most `limit`.
    pub(crate) const fn plus(self, ms: u32, limit: HeldMs) -> HeldMs {
        let sum = self.0.saturating_add(ms);
        if sum > limit.0 { limit } else { HeldMs(sum) }
    }
}

impl HeldMs {
    /// A goal of `seconds` (at most an hour: [`crate::Limits`]).
    pub(crate) const fn goal(seconds: u32) -> HeldMs {
        HeldMs(seconds * 1000)
    }
}
