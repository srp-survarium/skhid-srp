//! What a man of a mission's group makes of what he senses while he is not fighting: his awareness, from calm to fighting
//! ([`Awareness`]), and the signs that move it ([`Sign`]). And what his group has been told of it ([`Group`]).
//!
//! Pure: typed values in, typed values out. Nothing here reads a bot, the view or a clock, and no random number is drawn, so the
//! same signs at the same times always make the same man, however often he thinks between them.
//!
//! A man's knowledge is his own until he calls out ([`Call`]). Whoever sees or hears it first has a short time in which he turns
//! and his gun comes up ([`Tell::Startled`]); a man who is stopped in it has told nobody.

mod awareness;
mod calls;
mod group;
mod signs;
#[cfg(test)]
mod tests;

use std::time::Duration;

use mapdata::Vec3;

use super::tuning::{AlertTuning, Difficulty, Positive};

pub(crate) use awareness::{Awareness, Cause, Event, LookPhase, Order, Tell};
pub(crate) use calls::{Call, Trouble};
pub(crate) use group::{Group, GroupAlarm, GroupEvent, Known, Shot};
pub(crate) use signs::{News, Noise, Sign, SignKind, Strength};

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

/// Where a man thinks a thing is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Where {
    At(Vec3),
    /// He knows only the way it came from.
    Towards(Bearing),
}

impl Where {
    /// What he knows of it once he has learned `newer`: a direction does not take a place from him.
    fn then(self, newer: Self) -> Self {
        match (self, newer) {
            (Self::At(_), Self::Towards(_)) => self,
            (Self::Towards(_), Self::Towards(_)) | (_, Self::At(_)) => newer,
        }
    }
}

/// A direction on the ground as the view's yaw (`kin::yaw_of`), radians.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Bearing(pub(crate) f32);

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

/// The times that one man and his group go by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Numbers {
    turn: Duration,
    faces: Duration,
    second_sign: Duration,
    walk: Duration,
    look: Duration,
    report: Duration,
    wary: Duration,
    startle: Duration,
    contact: Duration,
    search: Duration,
    vain_look: Duration,
    vain_looks: u8,
}

impl Numbers {
    pub(crate) fn of(tuning: &AlertTuning, difficulty: Difficulty) -> Self {
        let time = |seconds: Positive| Duration::from_secs_f32(seconds.get());
        Self {
            turn: time(tuning.turn_s),
            faces: time(tuning.faces_s),
            second_sign: time(tuning.second_sign_s),
            walk: time(tuning.walk_s),
            look: time(tuning.look_s),
            report: time(tuning.report_s),
            wary: time(tuning.wary_s),
            startle: time(tuning.startle_s.at(difficulty)),
            contact: time(tuning.contact_s),
            search: time(tuning.search_s.at(difficulty)),
            vain_look: time(tuning.vain_look_s),
            vain_looks: tuning.vain_looks,
        }
    }

    fn wary_from(&self, start: Time) -> Guard {
        Guard::Wary { until: Until::At(start.after(self.wary)) }
    }
}
