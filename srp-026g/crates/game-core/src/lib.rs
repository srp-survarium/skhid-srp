//! The rules of a match in Rust, part 2 of `docs/PLAN-RUST-ENGINE.md`: what the game computes of its players, their guns
//! and the world. Every game of a match computes the same, to the bit. Nothing here knows the game's memory: the client's
//! arena reads it, asks here, and writes the answer back, until that memory is ours too.
//!
//! - [`armour`]: what a worn piece adds to a body, and how it wears;
//! - [`body`]: a body's parts, their health and what is wrong with them;
//! - [`hit`]: what of a hit reaches a part of a body, and what it does there;
//! - [`modifiers`]: what skills, worn items, artefacts and drugs change of a player;
//! - [`stamina`]: the bar that sprinting and jumping empty.

#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

pub mod armour;
pub mod body;
pub mod hit;
pub mod modifiers;
pub mod stamina;

/// Between nothing and the most. What is no number is the most.
fn held(value: f32, most: f32) -> f32 {
    if 0.0 >= value {
        0.0
    } else if most >= value {
        value
    } else {
        most
    }
}
