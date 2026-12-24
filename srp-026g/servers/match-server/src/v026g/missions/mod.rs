//! Missions against bots, as the match server plays them.
//!
//! - [`folder`]: the compiled missions that this server has, each on its map;
//! - [`tables`]: what a mission's games are told of its points and its people's kits;
//! - [`cast`]: where each of a mission's people is when it begins;
//! - [`posts`]: who holds which post of a site.

mod cast;
mod folder;
mod posts;
mod tables;

pub use cast::{Begins, begins};
pub use folder::{Missions, OnMap, Refused};
pub use tables::life_at;
