//! How loud a recording is where the listener is, and in itself at the moment.

use engine_math::curve::{self, Key};

/// What is no louder than this is not heard.
pub const FAINT: f32 = 0.01;

/// How a recording gets quieter with the distance.
#[derive(Clone, Debug)]
pub enum Falloff<K> {
    /// Half as loud twice as far, from WHOLE_WITHIN on.
    Open,
    /// By a line drawn for it.
    Drawn(K),
}

/// m
const WHOLE_WITHIN: f32 = 2.0;

impl<K: DoubleEndedIterator<Item = Key> + Clone> Falloff<K> {
    /// What is left of it after `distance`, 0 to 1.
    pub fn after(self, distance: f32) -> f32 {
        match self {
            Self::Open if distance > WHOLE_WITHIN => WHOLE_WITHIN / distance,
            Self::Open => 1.0,
            Self::Drawn(line) => curve::at(line, distance, 0.0).clamp(0.0, 1.0),
        }
    }
}

/// How a sound goes through its recording.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Playing {
    Once,
    Looped,
}

impl Playing {
    /// Where in a recording of `length` ms a sound is that began to be heard `since` ms ago; none when it is over.
    pub fn at(self, since: u32, length: u32) -> Option<u32> {
        match self {
            Self::Once => (since < length).then_some(since),
            Self::Looped => Some(since % length),
        }
    }
}

/// A recording's own loudness there, of 0 to 1: `rms`, and faint when it is over.
pub fn own(rms: Option<f32>) -> f32 {
    rms.map_or(FAINT, |rms| rms.clamp(FAINT, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_falls_off_past_two_metres() {
        let after = |distance| Falloff::<core::array::IntoIter<Key, 0>>::Open.after(distance);
        assert_eq!([1.0, 2.0, 4.0, 200.0].map(after), [1.0, 1.0, 0.5, 0.01]);
        let key = |x, value| Key { x, value, comes: 0.0, leaves: 0.0, bends: false };
        let drawn = |distance| Falloff::Drawn([key(1.0, 3.0), key(5.0, -1.0)].into_iter()).after(distance);
        assert_eq!([1.0, 4.0, 5.0].map(drawn), [1.0, 0.0, 0.0]);
    }

    #[test]
    fn a_recording_ends_or_begins_again() {
        assert_eq!([99, 100].map(|since| Playing::Once.at(since, 100)), [Some(99), None]);
        assert_eq!([99, 250].map(|since| Playing::Looped.at(since, 100)), [Some(99), Some(50)]);
    }
}
