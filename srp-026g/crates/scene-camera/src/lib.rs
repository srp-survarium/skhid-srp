//! The camera of a mission's short scenes (docs/notes/client_patch.md): where it is, what it looks at and how
//! black the picture is, frame by frame, and how a player who is its actor steers himself. Which shot is shown since when is the mission rule's
//! ([`mission_rule::View`]), what the shot does is a row of the match's tables ([`mission_rule::Shot`]).
//!
//! All of it is for the picture alone: nothing here is in the world, and each game works it out for itself.
//! Pure Rust, no engine pointers and no allocation: the exe patch asks it each frame, and whoever checks a
//! mission's shots against its map can walk the same way.

#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

mod actor;
mod camera;
mod follow;
mod optics;
mod path;
mod picture;
mod pose;

pub use actor::{Body, Mark, Steer, Walker};
pub use camera::Camera;
pub use optics::{Light, Optics, light, optics};
pub use picture::{Frames, Framed, MAX_BLUR, Pass, pass};
pub use pose::{Man, Moment, Pose, STANDING_EYES_M, at, lens, view};
