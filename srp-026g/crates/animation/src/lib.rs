//! The animation of Survarium 0.26g (`vostok::animation`): what a clip says of a bone at a moment, and the pose several
//! clips make together (`docs/PLAN-RUST-ENGINE.md`, part 3).
//!
//! `no_std`, no addresses, no clock and no threads: what goes in decides what comes out, to the last bit, on every
//! machine. A pose is a function of time: a clip can be asked at any moment, not only at a tick's.
//!
//! - [`clip`]: a clip's bytes, and a channel's value at a moment;
//! - [`quaternion`]: turns, and turns mixed by weight;
//! - [`matrix`]: a place and a turn as the engine's row-vector 4x4;
//! - [`skeleton`]: whose child a bone is, and which clips' bones it takes;
//! - [`pose`]: the clips that play mixed bone by bone, layer over layer;
//! - [`movement`]: how the clips move their object.

#![no_std]
#![forbid(unsafe_code)]
#![feature(core_float_math)]

extern crate alloc;

pub mod clip;
pub mod matrix;
pub mod movement;
pub mod pose;
pub mod quaternion;
pub mod skeleton;

/// The square root, correctly rounded: the executable's `fsqrt` at 24-bit precision.
fn sqrt(x: f32) -> f32 {
    core::f32::math::sqrt(x)
}
