//! Catch the Battery: the mode's rule, apart from the game
//! (`docs/notes/catch-the-battery.md`, "The exe").
//!
//! The batteries are the game's own objects; this crate decides which are in
//! play, where one appears, when a lying one returns, each place's held
//! time and the end. The game's side (exe patch `catch_battery`) turns the
//! world into a [`Tick`], applies the [`Action`]s with the game's battery
//! code and writes the state into the world ([`Rule::fields`]); srp and the
//! world check read it back ([`Rule::read_back`]). No pointer into the game,
//! no static storage, no allocation, `no_std`: every game computes the same.

#![no_std]
#![forbid(unsafe_code)]

mod params;
mod place;
mod rule;
mod spawner;
mod time;
mod wire;

pub use params::{Limits, ParamError, Params, RawParams};
pub use place::{Point, choose};
pub use rule::{Action, Actions, BatteryNow, Carriers, MARK_MS, Play, Rule, Tick};
pub use spawner::{MAX_SPAWNERS, RawSpawner, SPAWNER_CLEAR_M, Spawner, SpawnerError, Spawners};
pub use time::{HeldMs, Time};
pub use wire::{Field, ReadBack, Value, WireError};

/// The roster places a world keeps (each has a held time).
pub const PLACES: usize = 20;
/// The most batteries a match plays (a map config's `victory_items_count`).
pub const MAX_BATTERIES: usize = 3;

#[cfg(test)]
mod tests;
