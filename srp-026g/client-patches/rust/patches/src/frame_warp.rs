//! Frame warp (issue #3864, docs/notes/frame-warp.md): pictures turned to
//! the newest mouse reading at the display's rate, shots from the shown view.
//! The maths here are pure: [`look`] the turn a mouse's counts make and the
//! look the simulation makes of it, exactly as the game; [`homography`] the
//! matrix the warp shader turns a frame's picture by; [`half`] the game's
//! half floats the inputs carry.
#![forbid(unsafe_code)]

pub mod half;
pub mod homography;
pub mod look;
