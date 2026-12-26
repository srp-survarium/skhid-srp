//! A mission's friends and the players have no body for each other: two of one side pass through each other in
//! the game (`docs/notes/collision_world.md`, section 3). What keeps a player from standing in a friend instead:
//!
//! - [`way`]: a friend who stands where a player comes steps out of his way (the match server);
//! - [`eye`]: a friend in whom a player's eye is all the same is not drawn for that player (the game);
//! - [`leg`]: a man's way is walked only as far as the world has him, so that a doorpost does not keep him (the
//!   match server).
//!
//! Nobody is stopped or pushed by a player, so nobody can be shut in a door. Pure: times in milliseconds, speeds per second.

#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

pub mod eye;
pub mod leg;
pub mod way;
