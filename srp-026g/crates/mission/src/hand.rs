//! Where a player lays a hand on something: what his view has to do as he presses the use key.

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
