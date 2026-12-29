//! Motion and waiting on the movie's clock, as values the part that uses
//! them owns and asks.
//!
//! A motion is asked in the screen's `frame`, with `Scene::moment`: the
//! movies' tweens moved once a frame, before the clock did. A `Deadline`
//! or an `Interval` is asked in `tick`, with `Scene::now`: their timers
//! fired whenever the clock moved.
//!
//! The numbers are the movies' own to the last bit, because places and
//! alphas are cut, not rounded, to the picture's steps: half of a fade
//! that comes out as 0.49999999999999994 is drawn a step darker.
#![forbid(unsafe_code)]
#![allow(dead_code, reason = "the screens in work take their pieces from here")]
use crate::ui::{Moment, TweenStart};

mod timers;
pub(crate) use timers::{Deadline, HeldRepeat, Interval};

#[cfg(test)]
mod compared;

/// How far a motion has come, of 1, when a part of its time is gone.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Ease {
    /// CLIK's `Tween` without an ease.
    Linear,
    /// Slowing down by a square. `TweenLite` without an ease.
    OutSquare,
    /// Slowing down by a fifth power. `Strong.easeOut`.
    OutStrong,
    /// Past its end by a tenth and back. GreenSock's `Back.easeOut`.
    OutBack,
    /// Slow at both ends. What the movies wrote themselves.
    Smooth,
}

impl Ease {
    const OVERSHOOT: f64 = 1.70158;

    pub fn at(self, part: f64) -> f64 {
        match self {
            Self::Linear => part,
            Self::OutSquare => {
                let r = 1. - part;
                1. - r * r
            }
            Self::OutStrong => {
                let t = part - 1.;
                t * t * t * t * t + 1.
            }
            Self::OutBack => {
                let t = part - 1.;
                t * t * ((Self::OVERSHOOT + 1.) * t + Self::OVERSHOOT) + 1.
            }
            Self::Smooth => part * part * (3. - 2. * part),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Progress {
    /// Still in its delay. The old tweens did not touch their target yet.
    Waiting,
    /// The part of its time that is gone, from 0 and below 1.
    Running(f64),
    /// The first frame at or past its end. The tween's `onComplete` ran in
    /// this frame, after the last value was set.
    Finished,
}

/// When a motion runs. The movies have two tween libraries and count
/// differently in each.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Span {
    /// GreenSock: seconds since the movie's first tween.
    Seconds {
        origin: Moment,
        start: f64,
        duration: f64,
    },
    /// CLIK and the movies' own: whole milliseconds since a moment.
    Millis {
        from: Moment,
        delay: f64,
        duration: f64,
    },
}

impl Span {
    /// `TweenLite.to` from `Scene::tween_start`. With no duration and a
    /// delay it is `TweenLite.delayedCall`: over at the first frame past it.
    pub fn seconds(start: TweenStart, duration: f64) -> Self {
        Self::Seconds {
            origin: start.origin,
            start: start.at.millis() / 1000. - start.origin.millis() / 1000.,
            duration,
        }
    }

    /// CLIK's `new Tween` from `Scene::last_frame`, or a motion the movie
    /// timed itself with `getTimer`, from `Scene::moment`.
    pub fn millis(from: Moment, duration: f64) -> Self {
        Self::Millis {
            from,
            delay: 0.,
            duration,
        }
    }

    /// Begins so much later, in the span's own unit.
    pub fn after(self, wait: f64) -> Self {
        match self {
            Self::Seconds {
                origin,
                start,
                duration,
            } => Self::Seconds {
                origin,
                start: start + wait,
                duration,
            },
            Self::Millis {
                from,
                delay,
                duration,
            } => Self::Millis {
                from,
                delay: delay + wait,
                duration,
            },
        }
    }

    /// One that begins where this ends, whatever frame that falls into.
    pub fn then(self, next: f64) -> Self {
        let (Self::Seconds { duration, .. } | Self::Millis { duration, .. }) = self;
        let mut after = self.after(duration);
        let (Self::Seconds { duration, .. } | Self::Millis { duration, .. }) = &mut after;
        *duration = next;
        after
    }

    pub fn progress(self, now: Moment) -> Progress {
        let part = match self {
            Self::Seconds {
                origin,
                start,
                duration,
            } => {
                let time = now.millis() / 1000. - origin.millis() / 1000.;
                if time < start {
                    return Progress::Waiting;
                }
                let gone = time - start;
                if gone >= duration {
                    return Progress::Finished;
                }
                // GreenSock takes less than this for its first moment.
                if gone < 1e-7 { 0. } else { gone / duration }
            }
            Self::Millis {
                from,
                delay,
                duration,
            } => {
                let gone = now.since(from) as f64;
                if gone <= delay {
                    return Progress::Waiting;
                }
                (gone - delay) / duration
            }
        };
        if part >= 1. {
            Progress::Finished
        } else {
            Progress::Running(part)
        }
    }

    pub fn over(self, now: Moment) -> bool {
        self.progress(now) == Progress::Finished
    }
}

/// What a tween moves: a number, or several that move together.
pub(crate) trait Blend: Copy {
    fn blend(from: Self, to: Self, ratio: f64) -> Self;
}

impl Blend for f64 {
    fn blend(from: Self, to: Self, ratio: f64) -> Self {
        (to - from) * ratio + from
    }
}

impl<const N: usize> Blend for [f64; N] {
    fn blend(from: Self, to: Self, ratio: f64) -> Self {
        std::array::from_fn(|i| f64::blend(from[i], to[i], ratio))
    }
}

/// What a frame makes of a tween.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Step<T> {
    /// In its delay: leave the picture as it is.
    Waiting,
    Running(T),
    /// Draw this and drop the tween.
    Finished(T),
}

/// Values on their way. The old tweens read where they start from the node
/// at their first frame, so `from` is what the scene gives back (an alpha
/// in 1/256, a place in 1/20 pixel), not what was asked of it last.
///
/// A part keeps one slot a value. A tween put in it takes the place of the
/// running one, as `killTweensOf` and a new tween did.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Tween<T> {
    span: Span,
    ease: Ease,
    from: T,
    to: T,
}

impl<T: Blend> Tween<T> {
    pub fn new(span: Span, ease: Ease, from: T, to: T) -> Self {
        Self {
            span,
            ease,
            from,
            to,
        }
    }

    /// A tween with the same ease that begins where this one ends.
    pub fn then(&self, duration: f64, from: T, to: T) -> Self {
        Self::new(self.span.then(duration), self.ease, from, to)
    }

    pub fn at(&self, now: Moment) -> Step<T> {
        let blend = |ratio| T::blend(self.from, self.to, ratio);
        match self.span.progress(now) {
            Progress::Waiting => Step::Waiting,
            Progress::Running(part) => Step::Running(blend(self.ease.at(part))),
            Progress::Finished => Step::Finished(blend(1.)),
        }
    }
}

/// This frame's value of a part's tween, if it has one to draw. The frame
/// that finishes it gives the last value and empties the slot.
pub(crate) fn step<T: Blend>(slot: &mut Option<Tween<T>>, now: Moment) -> Option<T> {
    match slot.as_ref()?.at(now) {
        Step::Waiting => None,
        Step::Running(value) => Some(value),
        Step::Finished(value) => {
            *slot = None;
            Some(value)
        }
    }
}

/// Tweens of the same values one after the other, each made by the last
/// one's `then`: finished with the last. A frame may pass over a whole one.
pub(crate) fn in_turn<T: Blend>(tweens: &[Tween<T>], now: Moment) -> Step<T> {
    let last = tweens.len().saturating_sub(1);
    for (i, tween) in tweens.iter().enumerate().rev() {
        match tween.at(now) {
            Step::Waiting => {}
            Step::Finished(value) if i < last => return Step::Running(value),
            step => return step,
        }
    }
    Step::Waiting
}

/// Full, gone and full again, over and over from when it began.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Pulse {
    since: Moment,
    period: u32,
}

impl Pulse {
    pub fn new(since: Moment, period_ms: u32) -> Self {
        Self {
            since,
            period: period_ms,
        }
    }

    pub fn alpha(self, now: Moment) -> f64 {
        let gone = now.since(self.since) % u64::from(self.period);
        let phase = gone as f64 / f64::from(self.period);
        (1. - phase * 2.).abs()
    }
}

/// A short message that comes in, stays and goes: the HUD's messages in the
/// middle of the screen.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Notice {
    /// When its way in began. Told again while it shows, it goes on from
    /// the alpha it has, so this can lie before it was told.
    start: f64,
    /// When its way out begins. `None` until it is told to go.
    until: Option<f64>,
}

impl Notice {
    /// The way in and the way out, each.
    const FADE: f64 = 500.;

    /// Shows a message for `hold` milliseconds from now, or until it is
    /// told to go. `shown` is the one it takes the place of.
    pub fn show(shown: Option<Self>, now: Moment, hold: Option<u32>) -> Self {
        let now = now.millis();
        let alpha = shown.map_or(0., |shown| shown.level(now));
        Self {
            start: now - alpha * Self::FADE,
            until: hold.map(|hold| now + f64::from(hold)),
        }
    }

    /// Goes from now on, unless it is going already.
    pub fn leave(self, now: Moment) -> Self {
        let now = now.millis();
        let until = self.until.map_or(now, |until| until.min(now));
        Self {
            until: Some(until),
            ..self
        }
    }

    /// `None` once it is gone.
    pub fn alpha(self, now: Moment) -> Option<f64> {
        let now = now.millis();
        let gone = |until: f64| now - until >= Self::FADE;
        (!self.until.is_some_and(gone)).then(|| self.level(now))
    }

    fn level(self, now: f64) -> f64 {
        let coming = (now - self.start) / Self::FADE;
        let going = |until: f64| 1. - (now - until) / Self::FADE;
        coming.min(self.until.map_or(1., going)).clamp(0., 1.)
    }
}

#[cfg(test)]
mod tests;
