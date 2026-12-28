//! The story of a mission as it plays, and what its players do and see of it: all of it that needs no body and no map of the match
//! server, so that its tests build without the server.
//!
//! - [`handover`]: a friend and a player with one thing;
//! - [`blame`]: who of the players fired on their own on purpose;
//! - [`refuge`]: how a friend who is not to fight keeps alive;
//! - [`run`]: the story, from what happens in the match to what is to be done for it;
//! - [`tell`]: what the players' panels show of it;
//! - `scenes`: the talk that is open;
//! - `vote`: how the squad decides what changes the mission;
//! - [`watch`]: what the players do, as the story hears of it;
//! - [`word`]: what a player can tell a man who goes with them;
//! - [`turn_first`]: when a motion of two with a player actor may be begun;
//! - `director`: when a paced wave comes;
//! - [`in_play`]: a mission as a match plays it, of all of these.
//!
//! What it asks of the match is [`run::World`], [`tell::Around`] and [`watch::Sight`]: whoever plays a story answers them.

#![forbid(unsafe_code)]

pub mod black;
pub mod blame;
mod brief;
pub mod carried;
mod director;
pub mod handover;
pub mod doors;
pub mod glance;
mod hurts;
pub mod in_play;
pub mod refuge;
#[cfg(any(test, feature = "test-support"))]
pub mod meadow;
mod ready;
pub mod returns;
pub mod run;
mod scenes;
mod short_scenes;
pub mod speech;
pub mod scene_hold;
pub mod teleport;
pub mod tell;
pub mod turn_first;
mod vote;
pub mod watch;
pub mod word;
mod world_scenes;
