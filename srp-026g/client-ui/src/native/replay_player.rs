//! The controls over a `.sur` replay: play and pause, seek, speed, camera
//! smoothing, the players to follow and the free view.
//!
//! What is here has no picture. The game's calls (`message`) and what the
//! viewer does to a control (`state::Input`) are the events of one state
//! (`state::Replay`), which answers with what to ask of the game.
#![forbid(unsafe_code)]
#![allow(
    dead_code,
    reason = "used by the replay player's parts, which are not written yet"
)]

mod action;
mod message;
mod roster;
mod seek;
mod speed;
mod state;
