//! How a sound gets from its source to the listener.

use engine_math::Vec3;

use crate::degrees;
use crate::listener::{Bearing, Listener};

/// Where a sound comes from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Source {
    /// The listener's own head: the interface, what they do and what is done to them.
    Head,
    /// A place, to all sides alike.
    Point { at: Vec3 },
    /// A place, and most of it one way.
    Cone { at: Vec3, along: Vec3 },
}

/// What gets to the listener of a sound.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arrival {
    /// How far it went, m: what its recording gets quieter by.
    pub distance: f32,
    /// Where it seems to come from; none for what is in their head.
    pub from: Option<Bearing>,
    /// How much of it the way leaves, beside that.
    pub share: f32,
}

/// Nearer than this nothing gets louder, m.
const NEAREST: f32 = 1.0;
/// A cone's sound is whole within INNER of its middle, degrees, and OUTSIDE of it is left past OUTER.
const INNER: f32 = 60.0;
const OUTER: f32 = 90.0;
const OUTSIDE: f32 = 0.5;

/// The original's way: straight, whatever stands between.
pub fn straight(source: Source, listener: &Listener) -> Arrival {
    let from = |at: Vec3| {
        let along = at - listener.at;
        (along.length().max(NEAREST), listener.bearing(along))
    };
    match source {
        Source::Head => Arrival { distance: NEAREST, from: None, share: 1.0 },
        Source::Point { at } => {
            let (distance, bearing) = from(at);
            Arrival { distance, from: Some(bearing), share: 1.0 }
        }
        Source::Cone { at, along } => {
            let (distance, bearing) = from(at);
            let aside = degrees(bearing.back().cosine(listener.bearing(along)));
            Arrival { distance, from: Some(bearing), share: of_cone(aside) }
        }
    }
}

fn of_cone(aside: f32) -> f32 {
    let out = ((aside - INNER) / (OUTER - INNER)).clamp(0.0, 1.0);
    1.0 + (OUTSIDE - 1.0) * out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cone_is_quieter_beside_and_behind_it() {
        let listener = Listener::new(Vec3::ZERO, Vec3::new(0.0, 0.0, 1.0), Vec3::Y);
        let share = |along: [f32; 3]| {
            straight(Source::Cone { at: Vec3::new(0.0, 0.0, 10.0), along: Vec3::from_array(along) }, &listener).share
        };
        assert_eq!([[0.0, 0.0, -1.0], [0.0, 0.0, 1.0]].map(share), [1.0, 0.5]);
        // 75 degrees aside: half the way from whole to a half
        assert!((share([0.965_925_8, 0.0, -0.258_819_04]) - 0.75).abs() < 1e-5);
    }

    #[test]
    fn a_metre_is_as_near_as_it_gets() {
        let listener = Listener::new(Vec3::ONE, Vec3::new(0.0, 0.0, 1.0), Vec3::Y);
        let distance = |at| straight(Source::Point { at }, &listener).distance;
        assert_eq!((distance(Vec3::ONE), distance(Vec3::new(1.0, 1.0, 4.0))), (1.0, 3.0));
    }
}
