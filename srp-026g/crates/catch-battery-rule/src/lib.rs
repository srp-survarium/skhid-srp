//! Catch the Artifact (mode 19; Catch the Battery until revision 81): the mode's rule, apart from
//! the game (`docs/notes/catch-the-battery.md`, "The exe").
//!
//! The artefacts are the rule's own, as Artifact Hunt's: each in play lies still at a point or is
//! carried by a place, and nothing else of the world holds them. This crate decides which are in
//! play, where one appears, who takes and drops one, when a lying one returns, each place's held
//! time and the end. The game's side (exe patch `catch_battery`) turns the world into an [`Event`],
//! counts the score [`Action`]s, draws the state and writes it into the world ([`Rule::fields`]);
//! srp and the world check read it back ([`Rule::read_back`]). No pointer into the game, no static
//! storage, no allocation, `no_std`, positions in whole millimetres: every game computes the same.

#![no_std]
#![forbid(unsafe_code)]

mod params;
mod place;
mod rule;
mod time;
mod wire;

pub use artefact_hunt_rule::{Place, Position, REACH, View, along};
pub use params::{Limits, MAX_SPAWNERS, ParamError, Params, RawItem, RawParams};
pub use place::{CLEAR_MM, choose};
pub use rule::{Action, Actions, Artefact, Event, MARK_MS, Play, Rule, Tick};
pub use time::{HeldMs, Time};
pub use wire::{Field, ReadBack, Value, WireError};

/// The roster places a world keeps (each has a held time).
pub const PLACES: usize = 20;
/// The most artefacts a match plays (a map config's `victory_items_count`).
pub const MAX_ARTEFACTS: usize = 3;

/// The map's origin: the filler of the artefacts not in play.
pub(crate) const ORIGIN: Position = match Position::from_mm([0; 3]) {
    Some(origin) => origin,
    None => panic!("the origin is a position"),
};

#[cfg(test)]
mod tests;
