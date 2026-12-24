//! Missions against bots, as the match server plays them.
//!
//! - [`folder`]: the compiled missions that this server has, each on its map;
//! - [`tables`]: what a mission's games are told of its points and its people's kits;
//! - [`bodies`]: when and where its people come into the match;
//! - [`entries`]: where one can come in while players are about;
//! - [`cast`]: where each of a mission's people is when it begins;
//! - [`posts`]: who holds which post of a site;
//! - [`run`]: the story, from what happens in the match to what is to be done for it;
//! - [`tell`]: what the players' panels show of the story;
//! - [`watch`]: what the players do, as the story hears of it.

mod bodies;
mod cast;
mod entries;
mod folder;
#[cfg(test)]
mod meadow;
mod posts;
pub mod run;
mod tables;
pub mod tell;
pub mod watch;

pub use bodies::{Bodies, Entry};
pub use entries::Field;
pub use folder::{Missions, Refused};
pub use tables::{Unfit, laid_at_the_start, life_at, tables_of};
