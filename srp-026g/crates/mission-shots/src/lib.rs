//! What a mission's short scenes show: the rows of the table of shots that a match's games play, and for whoever looks
//! at a scene without a game, where its men stand, where its camera is and how it goes from shot to shot.

#![forbid(unsafe_code)]

mod cuts;
mod rows;
mod stage;
#[cfg(test)]
mod tests;

pub use cuts::{Cut, CutFault, NEAR_M, cuts};
pub use rows::rows_of;
// The camera's own reckoning, for whoever takes a [`Picture`] apart.
pub use scene_camera::{Man, Pose, view};
pub use stage::{Picture, Stage, Stance, Stood, Unstageable};
