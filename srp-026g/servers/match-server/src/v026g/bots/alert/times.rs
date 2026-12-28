//! Moments of the match, how long a man stays wary, and the numbers he goes by.

use std::time::Duration;

use super::super::tuning::{AlertTuning, BACK_WITHIN_S, LevelTimes, Metres, Positive};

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

    /// The time from `earlier` to this moment; none if this one is not later.
    pub(crate) fn since(self, earlier: Time) -> Duration {
        Duration::from_millis(u64::from(self.0.saturating_sub(earlier.0)))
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

/// The numbers that one man and his group go by.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Numbers {
    pub(super) turn: Duration,
    pub(super) faces: Duration,
    pub(super) second_sign: Duration,
    pub(super) look: Duration,
    pub(super) one_look: Metres,
    pub(super) report: Duration,
    pub(super) answer: Duration,
    pub(super) wary: Duration,
    pub(super) startle: Duration,
    pub(super) contact: Duration,
    /// The level's time of a search; a man draws his own between the two below, and his group counts on the later one.
    pub(super) search: Duration,
    pub(crate) search_soonest: Duration,
    pub(crate) search_latest: Duration,
    pub(super) vain_look: Duration,
    pub(super) vain_looks: u8,
    /// So long a man takes to the place of a sign at the most.
    pub(crate) walk: Duration,
    /// So far a man's shout carries.
    pub(crate) shout: Metres,
    /// How long it takes to ring the bell.
    pub(crate) ring: Duration,
    /// A factor on every time he needs to be sure of somebody ([`super::Eyes`]).
    pub(crate) notice: Positive,
}

impl Numbers {
    /// Those of a mission's level, or why no man can go by its times.
    pub(crate) fn of(tuning: &AlertTuning, level: &LevelTimes) -> Result<Self, String> {
        tuning.takes(level)?;
        let search_s = level.search_s.get();
        let search_soonest = Duration::from_secs_f32(search_s * tuning.tires_soonest.get());
        let search_latest = (search_s * tuning.tires_latest.get()).min(BACK_WITHIN_S - tuning.contact_s.get());
        let search_latest = Duration::from_secs_f32(search_latest).max(search_soonest);
        let time = |seconds: Positive| Duration::from_secs_f32(seconds.get());
        Ok(Self {
            turn: time(tuning.turn_s),
            faces: time(tuning.faces_s),
            second_sign: time(tuning.second_sign_s),
            walk: time(tuning.walk_s),
            look: time(tuning.look_s),
            one_look: tuning.one_look_m,
            report: time(tuning.report_s),
            answer: time(tuning.answer_s),
            wary: time(tuning.wary_s),
            startle: time(level.startle_s),
            contact: time(tuning.contact_s),
            search: time(level.search_s),
            search_soonest,
            search_latest,
            vain_look: time(tuning.vain_look_s),
            vain_looks: tuning.vain_looks,
            shout: tuning.shout_m,
            ring: time(tuning.bell.ring_s),
            notice: level.notice,
        })
    }

    pub(super) fn wary_from(&self, start: Time) -> Guard {
        Guard::Wary { until: Until::At(start.after(self.wary)) }
    }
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
