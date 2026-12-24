//! Moments of the match, and how long a man stays wary.

use std::time::Duration;

/// A moment of the match's information clock (`MatchView::clock`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Time(u32);

impl Time {
    pub(crate) fn of_clock(ms: u32) -> Self {
        Self(ms)
    }

    pub(crate) fn after(self, span: Duration) -> Self {
        let ms = u32::try_from(span.as_millis()).unwrap_or(u32::MAX);
        Self(self.0.saturating_add(ms))
    }
}

/// How watchful a man is while nothing moves him, the least first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Guard {
    Calm,
    Wary { until: Until },
}

impl Guard {
    pub(crate) const WARY_FOR_GOOD: Self = Self::Wary { until: Until::EndOfRun };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Until {
    At(Time),
    EndOfRun,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn of_two_guards_the_one_that_lasts_longer_is_the_greater() {
        let start = Time::of_clock(500);
        let wary = |s: u64| Guard::Wary { until: Until::At(start.after(Duration::from_secs(s))) };
        assert_eq!(wary(90), Guard::Wary { until: Until::At(Time::of_clock(90_500)) });
        assert!(Guard::Calm < wary(0) && wary(0) < wary(90) && wary(90) < Guard::WARY_FOR_GOOD);
        assert_eq!(start.after(Duration::MAX), Time::of_clock(u32::MAX));
    }
}
