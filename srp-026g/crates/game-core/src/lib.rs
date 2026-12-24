//! The rules of a match in Rust, part 2 of `docs/PLAN-RUST-ENGINE.md`: what the game computes of its players, their guns
//! and the world. Every game of a match computes the same, to the bit. Nothing here knows the game's memory: the client's
//! arena reads it, asks here, and writes the answer back, until that memory is ours too.
//!
//! - [`batteries`]: the batteries two teams carry to their containers;
//! - [`deliveries`]: who brought a battery to its container;
//! - [`kills`]: whose kill a death is;
//! - [`modifiers`]: what skills, worn items, artefacts and drugs change of a player;
//! - [`order`]: the shuffle and the sort a match goes by;
//! - [`respawn`]: when and where a player comes back;
//! - [`stamina`]: the bar that sprinting and jumping empty;
//! - [`statistics`]: what each place of a match did, and its score;
//! - [`tickets`]: Team Deathmatch;
//! - [`time_limit`]: when a match begins and ends.

#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]
#![feature(core_float_math)]

pub mod batteries;
pub mod deliveries;
pub mod kills;
pub mod modifiers;
pub mod order;
pub mod respawn;
pub mod stamina;
pub mod statistics;
pub mod tickets;
pub mod time_limit;
