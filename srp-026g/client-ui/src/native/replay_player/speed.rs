//! The playback speed: 0.01 to 0.1 by hundredths, then to 10 by tenths.
use std::fmt;
use ui_abi::PlaybackRate;

/// In hundredths. Only the ladder's own rungs can be made.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Speed(u16);

impl Speed {
    pub const NORMAL: Self = Self(100);
    const SLOWEST: Self = Self(1);
    const FASTEST: Self = Self(1000);
    /// The last rung of the small steps.
    const TENTH: u16 = 10;

    /// `None` at the top.
    pub fn faster(self) -> Option<Self> {
        let step = if self.0 < Self::TENTH { 1 } else { Self::TENTH };
        (self != Self::FASTEST).then(|| Self(self.0 + step))
    }

    /// `None` at the bottom.
    pub fn slower(self) -> Option<Self> {
        let step = if self.0 <= Self::TENTH {
            1
        } else {
            Self::TENTH
        };
        (self != Self::SLOWEST).then(|| Self(self.0 - step))
    }

    /// The step times its count, to the bit what the movie sent.
    pub fn rate(self) -> PlaybackRate {
        let value = if self.0 <= Self::TENTH {
            0.01 * f64::from(self.0)
        } else {
            0.1 * f64::from(self.0 / Self::TENTH)
        };
        PlaybackRate::new(value).expect("every rung is a rate the game takes")
    }
}

/// As the speed box shows it: `0.3`, `1`, `10`.
impl fmt::Display for Speed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", f64::from(self.0) / 100.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// NumericStepperSrv: `value += step` through `lockValue`, with the
    /// step of MainTimeline.updateSpeedStepper.
    fn movie(value: f64, direction: f64) -> f64 {
        let step = if value <= 0.1 { 0.01 } else { 0.1 };
        let rounded = ((value + direction * step) / step + 0.5).floor();
        (step * rounded).clamp(0.01, 10.)
    }

    /// Every speed a run of clicks passes, as the game gets it.
    fn run(from: Speed, next: fn(Speed) -> Option<Speed>) -> Vec<f64> {
        std::iter::successors(Some(from), |&speed| next(speed))
            .map(|speed| speed.rate().get())
            .collect()
    }

    fn movie_run(from: f64, direction: f64, end: f64) -> Vec<f64> {
        std::iter::successors(Some(from), |&value| {
            (value != end).then(|| movie(value, direction))
        })
        .collect()
    }

    #[test]
    fn the_ladder_is_the_movies_to_the_bit() {
        let down = run(Speed::NORMAL, Speed::slower);
        assert_eq!(down, movie_run(1., -1., 0.01));
        assert_eq!(down.len(), 19);
        let up = run(Speed::NORMAL, Speed::faster);
        assert_eq!(up, movie_run(1., 1., 10.));
        assert_eq!(up.len(), 91);
        assert!(up.contains(&1.2000000000000002));
        let slow = run(Speed::SLOWEST, Speed::faster);
        assert_eq!(slow[..10], movie_run(0.01, 1., 0.1));
    }

    #[test]
    fn a_tenth_steps_the_same_both_ways() {
        // The movie went 0.1, 0.11, 0.2 up, and from 0.11 down to 0.01.
        assert_eq!((movie(0.1, 1.), movie(0.11, -1.)), (0.11, 0.01));
        let tenth = Speed(10);
        assert_eq!(tenth.faster(), Some(Speed(20)));
        assert_eq!(Speed(20).slower(), Some(tenth));
        assert_eq!(tenth.slower(), Some(Speed(9)));
        assert_eq!(Speed::SLOWEST.slower(), None);
        assert_eq!(Speed::FASTEST.faster(), None);
    }

    #[test]
    fn the_box_shows_a_plain_number() {
        let shown = |hundredths| Speed(hundredths).to_string();
        assert_eq!(
            [1, 10, 30, 100, 120, 1000].map(shown),
            ["0.01", "0.1", "0.3", "1", "1.2", "10"]
        );
    }
}
