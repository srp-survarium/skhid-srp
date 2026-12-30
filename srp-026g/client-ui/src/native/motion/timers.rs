//! Waiting: the movies' `setTimeout`, `setInterval` and `Timer`, against
//! the view's clock.
//!
//! The clock moves in whole microseconds, and a timer fires when its time
//! is strictly behind the clock: half a second at 60 frames a second is
//! the 31st frame, not the 30th. Nothing waits less than ten milliseconds.
use std::time::Duration;

const LEAST: Duration = Duration::from_millis(10);

/// Once, some time from now. A part drops it when it has passed:
/// `slot.take_if(|due| due.passed(now))`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Deadline(Duration);

impl Deadline {
    pub fn after(now: Duration, wait: Duration) -> Self {
        Self(now.saturating_add(wait.max(LEAST)))
    }

    pub fn passed(self, now: Duration) -> bool {
        self.0 < now
    }
}

/// Again and again, each time a period after the last was due and not after
/// it was noticed, so a slow frame does not shift the later ones.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Interval {
    next: Duration,
    period: Duration,
}

impl Interval {
    pub fn every(now: Duration, period: Duration) -> Self {
        let period = period.max(LEAST);
        Self {
            next: now.saturating_add(period),
            period,
        }
    }

    /// How many times it was due since it was last asked. The old timers
    /// fired every missed time at once after a long frame: a part that
    /// counts does so as often as this says, and one that only asks or
    /// blinks takes any number for once.
    pub fn fired(&mut self, now: Duration) -> u32 {
        let late = now.saturating_sub(self.next).as_nanos();
        let times = late.div_ceil(self.period.as_nanos()) as u32;
        self.next = self.next.saturating_add(self.period * times);
        times
    }
}

/// A control held down that acts again while it is: CLIK's `autoRepeat`.
/// The first repeat comes a period after the wait, 700 ms after the press.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum HeldRepeat {
    Waiting(Deadline),
    Repeating(Interval),
}

impl HeldRepeat {
    const WAIT: Duration = Duration::from_millis(500);
    const PERIOD: Duration = Duration::from_millis(200);

    pub fn pressed(now: Duration) -> Self {
        Self::Waiting(Deadline::after(now, Self::WAIT))
    }

    /// How many times to act now, besides the press itself.
    pub fn fired(&mut self, now: Duration) -> u32 {
        match self {
            Self::Waiting(wait) if wait.passed(now) => {
                *self = Self::Repeating(Interval::every(now, Self::PERIOD));
                0
            }
            Self::Waiting(_) => 0,
            Self::Repeating(interval) => interval.fired(now),
        }
    }
}
