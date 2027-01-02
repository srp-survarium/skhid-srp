//! A zone of an anomaly: when it hurts who is in it, and how much.

use engine_math::GameTime;

use crate::curve::{self, Key};
use crate::held;

/// How a zone hurts, by its config.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hurts {
    /// At every step, so that it makes what its config says in so many ms.
    Always { in_ms: u32 },
    /// At once, and then not for so many ms.
    AtOnce { rests_ms: u32 },
}

impl Hurts {
    /// Whether a zone that hurt somebody `last` does so again now.
    pub fn is_due(self, last: Option<GameTime>, now: GameTime) -> bool {
        match (self, last) {
            (Hurts::AtOnce { rests_ms }, Some(last)) => last.after(rests_ms).0 <= now.0,
            _ => true,
        }
    }

    /// Whether a zone looks and sounds as one that hurts.
    pub fn shows(self, last: Option<GameTime>, now: GameTime, holds_anybody: bool) -> bool {
        match self {
            Hurts::Always { .. } => holds_anybody,
            Hurts::AtOnce { rests_ms } => last.is_some_and(|last| last.after(rests_ms).0 >= now.0),
        }
    }

    /// What of a hit's damage a step of `elapsed` ms makes.
    pub fn damage(self, whole: f32, elapsed: u32) -> f32 {
        match self {
            Hurts::Always { in_ms } => elapsed as f32 * whole / in_ms as f32,
            Hurts::AtOnce { .. } => whole,
        }
    }
}

/// The part of a zone's hit that reaches who is `out` of its middle (0 to 1, `reach`) and goes so fast, by the zone's two
/// curves. One without points for the speed takes no notice of it.
pub fn share(
    by_place: impl DoubleEndedIterator<Item = Key> + Clone,
    by_speed: impl DoubleEndedIterator<Item = Key> + Clone,
    out: f32,
    speed: f32,
) -> f32 {
    let near = held(curve::at(by_place, held(out, 1.0), 0.0), 1.0);
    held(curve::at(by_speed, speed, 1.0), 1.0) * near
}

/// Where an effect is that a player sees `share` of. It is made of spans, each with its beginning and its length: which of
/// them it is in, and how far. It is at its very beginning if it is in none.
pub fn moment(spans: impl Iterator<Item = (f32, f32)> + Clone, share: f32) -> (usize, f32) {
    // How long it all is, in the original's order (0x31A560 to 0x31A5B6): the lengths of every other span are added
    // apart, two at a time, then the two sums, then the last of an odd number.
    let (mut even, mut odd, mut last) = (0.0_f32, 0.0_f32, 0.0_f32);
    let mut lengths = spans.clone().map(|(_, lasts)| lasts);
    while let Some(one) = lengths.next() {
        match lengths.next() {
            Some(other) => {
                even = one + even;
                odd = other + odd;
            }
            None => last = one,
        }
    }
    let at = share * (odd + even + last);
    let span = spans.enumerate().find(|&(_, (from, lasts))| from + lasts >= at);
    span.map_or((0, 0.0), |(span, (from, _))| (span, at - from))
}

#[cfg(test)]
mod tests {
    use super::*;

    const AT: fn(u32) -> GameTime = GameTime;

    #[test]
    fn one_that_hurts_at_once_rests() {
        let hurts = Hurts::AtOnce { rests_ms: 100 };
        assert_eq!([None, Some(AT(900)), Some(AT(901))].map(|last| hurts.is_due(last, AT(1000))), [true, true, false]);
        let shows = [None, Some(AT(899)), Some(AT(900))].map(|last| hurts.shows(last, AT(1000), true));
        assert_eq!(shows, [false, false, true]);
        assert_eq!(hurts.damage(30.0, 50), 30.0);
    }

    #[test]
    fn one_that_always_hurts_makes_its_damage_bit_by_bit() {
        let hurts = Hurts::Always { in_ms: 1000 };
        assert!(hurts.is_due(Some(AT(1000)), AT(1000)));
        assert_eq!([true, false].map(|anybody| hurts.shows(None, AT(0), anybody)), [true, false]);
        assert_eq!(hurts.damage(30.0, 50), 1.5);
    }

    #[test]
    fn a_hit_is_shared_out_by_place_and_speed() {
        let key = |x, value| Key { x, value, comes: 0.0, leaves: 0.0, bends: false };
        let (place, speed) = ([key(0.0, 1.0), key(1.0, 0.0)], [key(0.0, 0.5), key(4.0, 2.5)]);
        let of = |out, fast| share(place.into_iter(), speed.into_iter(), out, fast);
        assert_eq!([of(0.0, 0.0), of(0.5, 4.0), of(3.0, 4.0)], [0.5, 0.5, 0.0]);
        assert_eq!(share(place.into_iter(), [].into_iter(), 0.25, 9.0), 0.75);
        assert_eq!(share([].into_iter(), [].into_iter(), 0.0, 9.0), 0.0);
    }

    #[test]
    fn an_effect_is_as_far_as_the_share_that_a_player_sees() {
        let spans = [(0.0, 1.0), (1.0, 3.0)];
        assert_eq!([0.0, 0.25, 0.75, 1.0].map(|share| moment(spans.into_iter(), share)), [(0, 0.0), (0, 1.0), (1, 2.0), (1, 3.0)]);
        assert_eq!(moment([].into_iter(), 0.5), (0, 0.0));
        // Every other length apart: 1e8 + 1 + -1e8 + 1 is 2 so, and 1 from left to right.
        let apart = [(0.0, 1e8), (0.0, 1.0), (0.0, -1e8), (5.0, 1.0)];
        assert_eq!(moment(apart.into_iter(), 1.0), (0, 2.0));
    }
}
