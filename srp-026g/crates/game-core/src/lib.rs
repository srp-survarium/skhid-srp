//! The rules of a match in Rust, part 2 of `docs/PLAN-RUST-ENGINE.md`: what the game computes of its players, their guns
//! and the world. Every game of a match computes the same, to the bit. Nothing here knows the game's memory: the client's
//! arena reads it, asks here, and writes the answer back, until that memory is ours too.
//!
//! - [`modifiers`]: what skills, worn items, artefacts and drugs change of a player;
//! - [`stamina`]: the bar that sprinting and jumping empty;
//! - [`spread`]: how far from its sight a gun shoots, [`scatter`]: where in that each shot goes;
//! - [`breath`]: how a gun at the eye sways, and holding one's breath;
//! - [`gun`]: what a gun does, one thing after another, and what is in it, [`action`]: how each of these goes on;
//! - [`posture`]: how a player stands, moves and jumps, [`pace`]: how fast.

#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]
#![feature(core_float_math)]

pub mod action;
pub mod breath;
pub mod gun;
pub mod modifiers;
pub mod pace;
pub mod posture;
pub mod scatter;
pub mod spread;
pub mod stamina;
