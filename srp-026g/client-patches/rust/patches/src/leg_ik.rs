//! Patch 572: no feet put on the ground (docs/PLAN-RUST-ENGINE.md, part A7). The game's own way to do it never ran: the
//! console's `ik_on_legs` is off in every game's startup.cfg, and with it on a game writes the solver into its worlds, which
//! no other game reads. So the solver is not made, and with the switch on nothing is done where it was asked, saved and loaded.

#![forbid(unsafe_code)]

pub use crate::vostok::ik::feet_told;
use crate::vostok::Context;

pub fn not_made(_: &mut Context<'_>) {}

pub fn not_placed(_: &mut Context<'_>) {}

pub fn not_saved(_: &mut Context<'_>) {}

pub fn not_kept(_: &mut Context<'_>) {}

pub fn not_loaded(_: &mut Context<'_>) {}
