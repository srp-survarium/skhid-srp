//! The animation of Survarium 0.26g (`vostok::animation`): what a clip says of a bone at a moment, and the pose several
//! clips make together (`docs/PLAN-RUST-ENGINE.md`, parts A1 through A3).
//!
//! `no_std`, no addresses, no clock and no threads: what goes in decides what comes out, to the last bit, on every
//! machine. A pose is a function of time: a clip can be asked at any moment, not only at a tick's.
//!
//! - [`spline`]: a clip as its file has it, and [`cook`]: as the game keeps it, made of that one;
//! - [`clip`]: a clip's bytes, and a channel's value at a moment;
//! - [`quaternion`]: turns, and turns mixed by weight;
//! - [`matrix`]: a place and a turn as the engine's row-vector 4x4;
//! - [`skeleton`]: how a skeleton is made of its config, whose child a bone is, and which of a clip's tracks is its own;
//! - [`pose`]: the clips that play mixed bone by bone, layer over layer, as a bullet meets them; `shown` is the same for the
//!   picture, faster and to a hundredth of a millimetre;
//! - [`movement`]: their weighted displacement from the last object transform;
//! - [`detail`]: how much of a far player's pose is worked out on a frame;
//! - [`scene`]: a few clips, their mixes and what plays after what, for an object of a map;
//! - [`track`]: another kind, curves of keys with tangents, along which a camera flies.
//!
//! What plays is a tree of lexemes, and it goes on in time:
//!
//! - [`blend`], [`weight`], [`speed`]: a lexeme's weights and its speed, and how they change;
//! - [`lexeme`]: a lexeme, where it is, and how it gets on;
//! - [`events`]: what it comes to and when;
//! - [`listen`] delivers completions and named clip events in subscription order.
//! - [`order`] compares nodes and manages the event queue.
//! - [`tree`]: all of them together, from one event to the next, and where they bring their objects;
//! - [`saved`]: what a world has of them, and what a game makes of that;
//! - [`build`]: a tree made of what the game says is to play;
//! - [`transition`]: another mix is given, and the tree that plays becomes one with the changes to it.
//!
//! What is done to the bones after their pose, for the picture alone:
//!
//! - [`ik`]: the hands go to where the gun is held, and the fingers around it.

#![no_std]
#![forbid(unsafe_code)]
#![feature(core_float_math, optimize_attribute, portable_simd)]

extern crate alloc;

pub mod blend;
pub mod build;
pub mod clip;
pub mod cook;
pub mod detail;
pub mod events;
pub mod ik;
mod lanes;
pub mod lexeme;
pub mod listen;
pub mod matrix;
pub mod movement;
pub mod order;
pub mod pose;
pub mod quaternion;
pub mod saved;
pub mod scene;
mod shown;
pub mod skeleton;
pub mod speed;
pub mod spline;
pub mod track;
pub mod transition;
pub mod tree;
mod turns;
pub mod weight;

/// The square root, correctly rounded: the executable's `fsqrt` at 24-bit precision.
fn sqrt(x: f32) -> f32 {
    core::f32::math::sqrt(x)
}

/// Milliseconds as the executable's `fild` has them: exactly, but for those past the sign, which it rounds to a float.
fn exact(milliseconds: u32) -> f64 {
    if milliseconds > i32::MAX as u32 { f64::from(milliseconds as f32) } else { f64::from(milliseconds) }
}

fn seconds(milliseconds: u32) -> f32 {
    (exact(milliseconds) * f64::from(0.001_f32)) as f32
}

/// A time from nought to `length`.
fn kept_within(time: f32, length: f32) -> f32 {
    let time = if time > 0.0 { time } else { 0.0 };
    if length > time { time } else { length }
}
