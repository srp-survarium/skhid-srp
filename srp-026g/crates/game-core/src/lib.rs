//! The rules of a match in Rust, part 2 of `docs/PLAN-RUST-ENGINE.md`: what the game computes of its players, their guns
//! and the world. Every game of a match computes the same, to the bit. Nothing here knows the game's memory: the client's
//! arena reads it, asks here, and writes the answer back, until that memory is ours too.
//!
//! - [`artefact`]: how artefacts grow, work and cool down;
//! - [`medicine`]: medkits, bandages, painkillers and antitoxins in use;
//! - [`modifiers`]: what skills, worn items, artefacts and drugs change of a player;
//! - [`oxygen`]: oxygen tanks: their air and their condition;
//! - [`protection`]: what a thing in use keeps off a part of the body;
//! - [`stamina`]: the bar that sprinting and jumping empty.

#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

pub mod artefact;
pub mod medicine;
pub mod modifiers;
pub mod oxygen;
pub mod protection;
pub mod stamina;
