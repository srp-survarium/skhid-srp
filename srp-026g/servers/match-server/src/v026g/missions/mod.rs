//! Missions against bots, as the match server plays them.
//!
//! - [`folder`]: the compiled missions that this server has, each on its map;
//! - [`tables`]: what a mission's games are told of its points and its people's kits.

mod folder;
mod tables;

pub use folder::{Missions, OnMap, Refused};
