//! Changes over time. They are stepped by the movie's frames: one starts
//! at the frame before it was asked for, and is where a frame finds it.
#![forbid(unsafe_code)]
use crate::ui::Scene;

/// The movie's clock at one of its frames, in seconds, by the whole
/// millisecond.
#[derive(Clone, Copy, PartialEq, PartialOrd, Debug, Default)]
pub(super) struct Moment(f64);

impl Moment {
    pub fn now(scene: &Scene<'_>) -> Self {
        Self(f64::from(scene.now().as_millis() as u32) / 1000.)
    }
}

/// Runs out over its length, quickly at first (a quadratic).
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Motion {
    start: f64,
    length: f64,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Progress {
    Waiting,
    /// The share of the way done, below 1.
    Moving(f64),
    Done,
}

impl Motion {
    pub fn new(last_frame: Moment, delay: f64, length: f64) -> Self {
        Self {
            start: last_frame.0 + delay,
            length,
        }
    }

    pub fn at(self, frame: Moment) -> Progress {
        let time = frame.0 - self.start;
        if time < 0. {
            Progress::Waiting
        } else if time >= self.length {
            Progress::Done
        } else {
            let left = 1. - time / self.length;
            Progress::Moving(1. - left * left)
        }
    }
}

impl Progress {
    /// Where a value on its way is. It stands at its start while waiting.
    pub fn between(self, from: f64, to: f64) -> f64 {
        match self {
            Self::Waiting => from,
            Self::Moving(share) => (to - from) * share + from,
            Self::Done => to,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_motion_waits_slows_down_and_ends() {
        let motion = Motion::new(Moment(1.), 0.5, 0.8);
        assert_eq!(motion.at(Moment(1.4)), Progress::Waiting);
        let half = motion.at(Moment(1.9));
        assert!((half.between(0., 1.) - 0.75).abs() < 1e-9);
        assert_eq!(motion.at(Moment(2.4)), Progress::Done);
        assert_eq!(Progress::Waiting.between(3., 7.), 3.);
        assert_eq!(Progress::Done.between(3., 7.), 7.);
    }
}
