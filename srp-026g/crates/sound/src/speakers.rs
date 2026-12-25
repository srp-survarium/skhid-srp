//! What of a sound comes out of which of the two speakers.

use core::f32::consts::FRAC_1_SQRT_2;
use core::f32::math::sqrt;

use engine_math::floor;

use crate::degrees;
use crate::listener::Bearing;
use crate::way::Arrival;

/// What a recording has in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channels {
    One,
    Two,
    /// Two, of which only the left one plays (patch 269: out of another room).
    LeftOfTwo,
}

/// How loud something is left and right.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sides {
    pub left: f32,
    pub right: f32,
}

/// What a voice does with its recording.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mix {
    /// One channel to both sides, through a filter that lets the lows pass: open 1, shut 0.
    One { to: Sides, open: f32 },
    /// Of each of two channels, what goes to each side.
    Two { left: Sides, right: Sides },
}

/// Two channels are never quite gone from a side.
const LEAST_OF_TWO: f32 = 0.25;

impl Sides {
    const BOTH: Self = Self { left: 1.0, right: 1.0 };
    const NONE: Self = Self { left: 0.0, right: 0.0 };
}

/// `placed`: whether the recording is heard from where it is.
pub fn mix(channels: Channels, placed: bool, arrival: &Arrival) -> Mix {
    let from = arrival.from.filter(|_| placed);
    let to = from.map(|from| sides(from, arrival.share));
    match channels {
        // The original shuts the filter of a single channel that comes from nowhere.
        Channels::One => Mix::One { to: to.unwrap_or(Sides::BOTH), open: from.map_or(0.0, |from| opened(behind(from))) },
        Channels::Two | Channels::LeftOfTwo => {
            let Sides { left, right } =
                to.map_or(Sides::BOTH, |to| Sides { left: to.left.max(LEAST_OF_TWO), right: to.right.max(LEAST_OF_TWO) });
            if channels == Channels::Two {
                Mix::Two { left: Sides { left, right: 0.0 }, right: Sides { left: 0.0, right } }
            } else {
                Mix::Two { left: Sides { left, right }, right: Sides::NONE }
            }
        }
    }
}

/// The original knows this many directions in a quarter turn.
const STEPS: f32 = 128.0;

/// How loud `share` of a sound is on each side: always as strong together, alike when it is ahead, behind, above or below.
pub fn sides(from: Bearing, share: f32) -> Sides {
    let (aside, ahead) = (from.left().abs(), from.ahead().abs());
    let across = aside + ahead;
    let step = if across > 0.0 { floor(aside / across * STEPS + 0.5) as f32 } else { 0.0 };
    let straight = STEPS - step;
    let hypotenuse = sqrt(step * step + straight * straight);
    let near = sqrt((1.0 + step / hypotenuse) * 0.5);
    let far = straight / hypotenuse / (2.0 * near);
    // how much of it is level with the ears
    let level = sqrt(aside * aside + ahead * ahead);
    let [near, far] = [near, far].map(|side| ((side - FRAC_1_SQRT_2) * level + FRAC_1_SQRT_2) * share);
    if from.left() < 0.0 { Sides { left: far, right: near } } else { Sides { left: near, right: far } }
}

/// What a head leaves of the highs of a sound for each degree that it is behind the ears.
const LOST_BEHIND: f32 = 0.011_098_779 * 0.25;

/// How much of a sound's highs gets past the listener's head.
fn behind(from: Bearing) -> f32 {
    let past_the_ears = degrees(from.ahead()) - 90.0;
    if past_the_ears > 0.0 { 1.0 - past_the_ears * LOST_BEHIND } else { 1.0 }
}

/// The cosine of 5 kHz's turn between two samples of a recording: what "the highs" are.
const HIGHS: f32 = 0.756_808_84;
/// How much further than its share a filter shuts.
const SHUT_MORE: f32 = 1.5;

/// How far a filter is open that leaves so much of the highs.
fn opened(highs: f32) -> f32 {
    let gain = sqrt(highs).max(0.01);
    if gain >= 0.9999 {
        return 1.0;
    }
    let under = 2.0 * gain * (1.0 - HIGHS) - gain * gain * (1.0 - HIGHS * HIGHS);
    let shut = (1.0 - gain * HIGHS - sqrt(under)) / (1.0 - gain);
    (1.0 - shut * SHUT_MORE).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use engine_math::Vec3;

    use super::*;
    use crate::listener::Listener;

    fn from(x: f32, y: f32, z: f32) -> Bearing {
        Listener::new(Vec3::ZERO, Vec3::new(0.0, 0.0, 1.0), Vec3::Y).bearing(Vec3::new(-x, y, z))
    }

    #[test]
    fn both_sides_together_are_always_as_strong() {
        for (x, z) in [(0.0, 1.0), (0.3, 0.9), (-0.7, 0.7), (0.9, -0.1), (-0.2, -0.6)] {
            let Sides { left, right } = sides(from(x, 0.0, z), 1.0);
            assert!((left * left + right * right - 1.0).abs() < 1e-6, "{left} {right}");
            assert_eq!(left > right, x > 0.0);
        }
        assert_eq!(sides(from(1.0, 0.0, 0.0), 0.5), Sides { left: 0.5, right: 0.0 });
        assert_eq!(sides(from(0.0, 1.0, 0.0), 1.0), Sides { left: FRAC_1_SQRT_2, right: FRAC_1_SQRT_2 });
    }

    #[test]
    fn a_filter_shuts_a_little_behind_the_head() {
        assert_eq!([from(0.0, 0.0, 1.0), from(1.0, 0.0, 0.0)].map(behind), [1.0; 2]);
        assert!((behind(from(0.0, 0.0, -1.0)) - 0.750_28).abs() < 1e-5);
        assert_eq!(opened(1.0), 1.0);
        assert!((0.6..0.8).contains(&opened(0.75)));
    }

    #[test]
    fn two_channels_stay_on_their_sides() {
        let arrival = |from| Arrival { distance: 1.0, from, share: 1.0 };
        let right = arrival(Some(from(-1.0, 0.0, 0.0)));
        let quarter = Mix::Two { left: Sides { left: 0.25, right: 0.0 }, right: Sides { left: 0.0, right: 1.0 } };
        assert_eq!(mix(Channels::Two, true, &right), quarter);
        let whole = Mix::Two { left: Sides { left: 1.0, right: 0.0 }, right: Sides { left: 0.0, right: 1.0 } };
        assert_eq!(mix(Channels::Two, false, &right), whole);
        assert_eq!(mix(Channels::LeftOfTwo, false, &arrival(None)), Mix::Two { left: Sides::BOTH, right: Sides::NONE });
    }
}
