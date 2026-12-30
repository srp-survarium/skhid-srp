//! A track: where something is that no clip moves, by Maya's animation curves (`anm_track`, `EtCurve`, `EtKey`). A camera
//! flies along one.

use alloc::vec::Vec;

use engine_math::Vec3;

use crate::matrix::Matrix;

/// What a track moves, in the order the game counts them: its place, then its turn about x, y and z.
pub const CHANNELS: [&[u8]; 6] = [b"translateX", b"translateY", b"translateZ", b"rotateX", b"rotateY", b"rotateZ"];

/// A moment and its value. A tangent is how far its handle is in time and in value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Key {
    pub time: f32,
    pub value: f32,
    pub arrives: [f32; 2],
    pub leaves: [f32; 2],
}

/// One number over time.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Curve {
    keys: Vec<Key>,
}

/// Maya's marks in the place of the tangent a key is left with: its value stays until the next key, or is the next one's at
/// once. No track of the game has either, and what the original makes of them hangs on what it was asked before.
const MARKS: [[f32; 2]; 2] = [[0.0; 2], [f32::MAX; 2]];

impl Curve {
    /// None for keys that do not go up in time, and for one that goes to the next by a mark.
    pub fn new(keys: Vec<Key>) -> Option<Self> {
        let bends = |pair: &[Key]| pair[0].time < pair[1].time && !MARKS.contains(&pair[0].leaves);
        keys.windows(2).all(bends).then_some(Self { keys })
    }

    /// Its value at a time in seconds (`engineAnimEvaluate` 0x3A80B0). Before its first key and after its last it stands
    /// still, and without a key it is nought.
    pub fn at(&self, time: f32) -> f32 {
        let after = self.keys.partition_point(|key| key.time <= time);
        match (after.checked_sub(1).map(|at| self.keys[at]), self.keys.get(after)) {
            (None, None) => 0.0,
            (None, Some(key)) => key.value,
            (Some(key), None) => key.value,
            (Some(from), _) if from.time == time => from.value,
            (Some(from), Some(to)) => bend(from, *to, time),
        }
    }

    fn first(&self) -> f32 {
        self.keys.first().map_or(0.0, |key| key.time)
    }

    fn last(&self) -> f32 {
        self.keys.last().map_or(0.0, |key| key.time)
    }
}

/// The cubic through two keys by their tangents (`engineHermiteCreate` 0x3A7CB0), at a time between them. Only the
/// steepness of a tangent counts, not its length; one that takes no time is flat.
fn bend(from: Key, to: Key, time: f32) -> f32 {
    const THIRD: f32 = 1.0 / 3.0;
    let left = (from.leaves[0] * THIRD + from.time, from.leaves[1] * THIRD + from.value);
    let right = (to.time - to.arrives[0] * THIRD, to.value - to.arrives[1] * THIRD);
    let steep = |time: f32, value: f32| if time == 0.0 { 0.0 } else { value / time };
    let start = steep(left.0 - from.time, left.1 - from.value);
    let end = steep(to.time - right.0, to.value - right.1);
    let (span, rise) = (to.time - from.time, to.value - from.value);
    let squared = 1.0 / (span * span);
    let (at_start, at_end) = (start * span, end * span);
    let cubic = (at_end + at_start - rise - rise) / span * squared;
    let square = (rise * 3.0 - at_start - at_start - at_end) * squared;
    let into = time - from.time;
    ((cubic * into + square) * into + start) * into + from.value
}

/// Six curves that move one thing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Track {
    curves: [Curve; CHANNELS.len()],
}

impl Track {
    /// A curve that is not told is nought all the time.
    pub fn new(curves: [Curve; CHANNELS.len()]) -> Self {
        Self { curves }
    }

    /// When its first curve starts, and its last ends (0x3943C0, 0x394410).
    pub fn seconds(&self) -> (f32, f32) {
        let ends = |of: fn(&Curve) -> f32| self.curves.iter().map(of);
        (ends(Curve::first).fold(f32::INFINITY, f32::min), ends(Curve::last).fold(f32::NEG_INFINITY, f32::max))
    }

    /// Where it is at a time in seconds (0x394140): turned, then put in its place.
    pub fn at(&self, seconds: f32) -> Matrix {
        let [x, y, z, pitch, yaw, roll] = self.curves.each_ref().map(|curve| curve.at(seconds));
        let Matrix([first, second, third, _]) = Matrix::IDENTITY.then(&Matrix::angled(Vec3::new(pitch, yaw, roll)));
        Matrix([first, second, third, [x, y, z, 1.0]])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(time: f32, value: f32, arrives: [f32; 2], leaves: [f32; 2]) -> Key {
        Key { time, value, arrives, leaves }
    }

    #[test]
    fn a_curve_stands_still_outside_its_keys_and_meets_each_of_them() {
        let flat = [1.0, 0.0];
        let curve = Curve::new([key(1.0, 5.0, flat, flat), key(3.0, 9.0, flat, flat)].into()).unwrap();
        assert_eq!([0.0, 1.0, 2.0, 3.0, 4.0].map(|time| curve.at(time)), [5.0, 5.0, 7.0, 9.0, 9.0]);
        assert_eq!(Curve::default().at(1.0), 0.0);
    }

    #[test]
    fn keys_that_are_no_curve_are_refused() {
        let flat = [1.0, 0.0];
        assert_eq!(Curve::new([key(1.0, 0.0, flat, flat), key(1.0, 1.0, flat, flat)].into()), None);
        for mark in MARKS {
            assert_eq!(Curve::new([key(0.0, 0.0, flat, mark), key(1.0, 1.0, flat, flat)].into()), None);
            // after the last key there is nothing to go to
            assert!(Curve::new([key(0.0, 0.0, flat, flat), key(1.0, 1.0, flat, mark)].into()).is_some());
        }
    }

    #[test]
    fn a_track_is_as_long_as_its_longest_curve() {
        let mut curves: [Curve; 6] = Default::default();
        curves[4] = Curve::new([key(2.0, 0.0, [1.0; 2], [1.0; 2]), key(8.0, 0.0, [1.0; 2], [1.0; 2])].into()).unwrap();
        // the others have no key, and start and end at once
        assert_eq!(Track::new(curves).seconds(), (0.0, 8.0));
    }
}
