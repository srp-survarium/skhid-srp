//! The rules of a match in Rust, part 2 of `docs/PLAN-RUST-ENGINE.md`: what the game computes of its players, their guns
//! and the world. Every game of a match computes the same, to the bit. Nothing here knows the game's memory: the client's
//! arena reads it, asks here, and writes the answer back, until that memory is ours too.
//!
//! - [`modifiers`]: what skills, worn items, artefacts and drugs change of a player;
//! - [`stamina`]: the bar that sprinting and jumping empty;
//! - [`statistics`]: what each place of a match did, and its score.

#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

pub mod modifiers;
pub mod stamina;
pub mod statistics;
