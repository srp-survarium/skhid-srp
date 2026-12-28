//! Where a hand gets at something: what a player's view has to do as he presses the use key, and from where a man's hands take a
//! thing that is carried and put it down.

use crate::map::Position;

/// The game's own use key reaches so far along the view, in metres.
pub const REACH_M: f64 = 1.8;
/// The view has to pass a point, or a part of a man, within so many metres.
pub const NEAR_M: f64 = 0.4;
/// The eyes of a player who stands are so high over his feet, in metres.
pub const EYES_M: f64 = 1.46;

/// Between a player's eyes and here nothing may stand when he uses this point. The point itself may lie on a floor, which would be in the
/// way.
pub fn clear_to(point: Position) -> Position {
    const OVER_IT_M: f64 = 0.3;
    Position {
        y: point.y + OVER_IT_M,
        ..point
    }
}

/// Whether some look from these eyes passes the point near enough.
pub fn is_in_reach(eyes: Position, point: Position) -> bool {
    eyes.distance(point) <= REACH_M + NEAR_M
}

/// A man's hands take a thing and put one down so far across from his feet at the most, in metres: over the depth of a desk, and
/// round the room that his body takes beside it.
pub const HANDS_ACROSS_M: f64 = 1.2;
/// The thing may lie so far under his feet,
pub const HANDS_UNDER_M: f64 = 0.5;
/// and so high over them: the top shelf that he gets at without climbing.
pub const HANDS_OVER_M: f64 = 1.8;

/// Whether whoever stands at `feet` gets a thing at `place` into his hands, or one from his hands there. `is_clear`: whether
/// nothing solid stands on the straight line from the first place to the second.
pub fn is_at_hand(feet: Position, place: Position, is_clear: impl FnOnce(Position, Position) -> bool) -> bool {
    let across = (place.x - feet.x).hypot(place.z - feet.z);
    let over = place.y - feet.y;
    let eyes = Position { y: feet.y + EYES_M, ..feet };
    across <= HANDS_ACROSS_M && (-HANDS_UNDER_M..=HANDS_OVER_M).contains(&over) && is_clear(eyes, clear_to(place))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f64, y: f64) -> Position {
        Position { x, y, z: 0.0 }
    }

    #[test]
    fn a_thing_is_at_hand_across_a_desk_and_up_to_a_shelf_and_with_nothing_in_the_way() {
        let takes = |place| is_at_hand(at(0.0, 0.0), place, |_, _| true);
        assert!(takes(at(1.2, 0.9)), "on a desk");
        assert!(takes(at(0.5, 1.8)), "on a shelf");
        assert!(takes(at(0.5, -0.5)), "a step under him");
        assert!(!takes(at(1.3, 0.0)), "too far across");
        assert!(!takes(at(0.5, 1.9)), "too high");
        assert!(!takes(at(0.5, -0.6)), "too low");
        assert!(!is_at_hand(at(0.0, 0.0), at(0.5, 0.0), |_, _| false), "behind a wall");
    }
}
