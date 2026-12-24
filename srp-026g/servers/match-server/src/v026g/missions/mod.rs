//! Missions against bots, as the match server plays them.
//!
//! - [`folder`]: the compiled missions that this server has, each on its map;
//! - [`run`]: the story, from what happens in the match to what is to be done for it;
//! - [`tables`]: what a mission's games are told of its points and its people's kits;
//! - [`tell`]: what the players' panels show of the story;
//! - [`watch`]: what the players do, as the story hears of it.

mod folder;
#[cfg(test)]
mod meadow;
pub mod run;
mod tables;
pub mod tell;
pub mod watch;

pub use folder::{Missions, OnMap, Refused};
