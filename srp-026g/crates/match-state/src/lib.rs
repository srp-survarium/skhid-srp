//! The state of a match, owned by Rust and laid out for the simulation.

#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(test)]
extern crate std;

pub mod anim;
pub mod bounds;
pub mod bullets;
pub mod column;
pub mod effects;
pub mod error;
pub mod id;
pub mod objects;
pub mod players;
pub mod ring;
pub mod rules;
pub mod statistics;
pub mod units;
pub mod wire;
pub mod world;

pub use ring::Ring;
pub use wire::{decode, encode};
pub use world::World;
