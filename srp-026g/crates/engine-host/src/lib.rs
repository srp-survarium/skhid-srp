//! What stands around the engine in Rust, a part of stage 7 of `docs/PLAN-RUST-ENGINE.md`: the pieces between it and Windows,
//! the player and the files it is set up by. Nothing here knows the game's memory, a file or a clock: the client's arena
//! reads those, asks here, and does what it is told.
//!
//! - [`log`]: the game's log: what is written into it, how a line of it looks, and how the console reads it back.

#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod log;
