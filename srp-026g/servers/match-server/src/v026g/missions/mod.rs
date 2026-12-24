//! Missions against bots, as the match server plays them.
//!
//! - [`folder`]: the compiled missions that this server has, each on its map;
//! - [`tables`]: what a mission's games are told of its points and its people's kits;
//! - [`bodies`]: when and where its people come into the match;
//! - [`entries`]: where one can come in while players are about;
//! - [`cast`]: where each of a mission's people is when it begins;
//! - [`posts`]: who holds which post of a site.

mod bodies;
mod cast;
mod entries;
mod folder;
mod posts;
mod tables;

pub use bodies::{Bodies, Entry};
pub use entries::Field;
pub use folder::{Missions, OnMap, Refused};
pub use tables::life_at;
