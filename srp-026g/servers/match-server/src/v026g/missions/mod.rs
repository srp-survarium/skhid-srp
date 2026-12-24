//! Missions against bots, as the match server plays them.
//!
//! - [`folder`]: the compiled missions that this server has, each on its map;
//! - [`tables`]: what a mission's games are told of its points and its people's kits;
//! - [`bodies`]: when and where its people come into the match;
//! - [`entries`]: where one can come in while players are about;
//! - [`cast`]: where each of a mission's people is when it begins, and where he comes in if the story brings him;
//! - [`posts`]: who holds which post of a site;
//! - [`crowd`]: who lives and who is where, as a condition asks of it;
//! - [`run`]: the story, from what happens in the match to what is to be done for it;
//! - [`tell`]: what the players' panels show of the story;
//! - [`watch`]: what the players do, as the story hears of it.

mod bodies;
mod cast;
mod crowd;
mod entries;
mod folder;
#[cfg(test)]
mod meadow;
mod posts;
pub mod run;
mod tables;
pub mod tell;
pub mod watch;

pub use bodies::{Bodies, Entry, Presence};
pub use cast::comes_to;
pub use crowd::{Crowd, Somebody};
pub use entries::Field;
pub use folder::{Missions, OnMap, Refused};
pub use tables::life_at;
