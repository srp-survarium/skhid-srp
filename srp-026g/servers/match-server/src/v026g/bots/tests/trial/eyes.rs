//! Where a test player turns his eyes.

use super::super::geom::yaw_to;
use super::super::kin::wrap;
use super::super::pitch::Pitch;
use super::*;

/// He looks for a thing with his eyes no lower than this, degrees: nobody looks for one at his feet, unless a pin shows it there. What the
/// server lets him miss it by adds some 12 degrees at an arm's length.
const LOOKS_DOWN_DEG: f32 = 25.0;

/// A turn of his eyes to this place; if no pin shows it on the ground, no lower than a player looks by himself.
pub(super) fn looks_at(body: &Body, at: Vec3, on_ground: bool) -> (f32, f32) {
    let straight = elevation_to(body, at);
    let elevation = if on_ground { straight } else { straight.max(-LOOKS_DOWN_DEG.to_radians()) };
    (turn_to(body, at), Pitch::of_elevation(elevation).units() - body.pitch)
}

/// How far over the horizon it is from his eyes, radians.
pub(super) fn elevation_to(body: &Body, at: Vec3) -> f32 {
    let to = at - Game::eye(body);
    to.y.atan2(to.x.hypot(to.z))
}

pub(super) fn turn_to(body: &Body, at: Vec3) -> f32 {
    wrap(yaw_to(body.feet, at) - body.yaw)
}

/// His eyes go back to the horizon.
pub(super) fn level(body: &Body) -> f32 {
    -body.pitch
}
