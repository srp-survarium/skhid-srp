//! What a player of a mission sees from the moment of falling until up again or reborn
//! (docs/notes/client_patch.md): a calm view from just outside, over the body.
//!
//! From outside, because nothing has to be hidden then: through his own eyes the body, its gear and the gun are
//! round the camera in whatever way the pose has them, and only the head can be left out of the drawing. Outside,
//! the whole body is drawn, and the camera only has to keep off it and off the level, which a few rays say.
//!
//! The side it starts on is its own choice; once the player moves the mouse, the camera is turned by the mouse alone
//! until the next fall, and the level still pulls it in.
//!
//! All of it is for the picture alone: nothing here is in the world, and each game works it out for itself. Pure
//! Rust, no engine pointers and no allocation: the exe patch asks it each frame. Times are milliseconds and speeds
//! per second, so the answer does not depend on how often it is asked.

#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

mod orbit;
mod view;
mod watch;

pub use orbit::{Body, Mouse};
pub use view::View;
pub use watch::{Fallen, Shown, Watch};

use ragdoll::math::Vec3;

/// The level as the camera feels it.
pub trait Level {
    /// How far along the way `from` → `to` the first surface is, as a share of the way; none when the way is clear.
    fn first_hit(&mut self, from: Vec3, to: Vec3) -> Option<f32>;
}
