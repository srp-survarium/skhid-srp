//! The game passes zero catch-up frames to MovieImpl::Advance. A long
//! update advances the timeline once and keeps only the fractional part
//! of the next frame. The clock used for script timers still sees all
//! elapsed time. The old implementation accumulates seconds as floats
//! at +0x200, compares with +0x204 and uses fmod at 0x51FB6B.
#![forbid(unsafe_code)]

use std::time::Duration;

#[derive(Default)]
pub(super) struct Timeline {
    remainder_seconds: f32,
}

impl Timeline {
    pub fn advance(&mut self, elapsed: Duration, rate: f64) -> bool {
        let period = rate.recip() as f32;
        if !period.is_finite() || period <= 0. {
            return false;
        }
        let seconds = self.remainder_seconds + elapsed.as_secs_f32();
        if seconds < period {
            self.remainder_seconds = seconds;
            return false;
        }
        self.remainder_seconds = seconds % period;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_steps_preserve_the_fraction_across_a_frame() {
        let mut clock = Timeline::default();
        let advances =
            [8, 8, 8, 8, 8, 8, 8, 8, 8].map(|ms| clock.advance(Duration::from_millis(ms), 30.));
        assert_eq!(
            advances,
            [false, false, false, false, true, false, false, false, true]
        );
    }

    #[test]
    fn slow_game_and_fast_movie_do_not_run_a_burst_of_scripts() {
        let mut clock = Timeline::default();
        assert!(clock.advance(Duration::from_millis(40), 120.));
        assert!(!clock.advance(Duration::ZERO, 120.));
        assert!(clock.advance(Duration::from_millis(2), 120.));
        assert!(clock.advance(Duration::from_millis(996), 30.));
        assert!(!clock.advance(Duration::ZERO, 30.));
        assert!(clock.advance(Duration::from_millis(8), 30.));
    }
}
