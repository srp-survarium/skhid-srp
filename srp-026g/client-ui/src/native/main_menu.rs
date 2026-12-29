//! The Esc menu, its message boxes and Settings. Only the parts without a
//! picture so far: the game's calls in (`message`) and out (`call`), and
//! the state of the settings.
//!
//! The game answers most calls before they return, by calling the menu
//! again. Here such a reply is a message like any other. A model finishes
//! its own change first and returns the calls it wants made. The screen
//! makes the first one, gives the model every reply to it, makes the calls
//! those replies led to, and then goes on with the rest. Nothing in a model
//! waits for a reply: it holds what the player sees, and a reply that comes
//! late or twice says something it already knows.
#![forbid(unsafe_code)]
#![allow(
    dead_code,
    reason = "used by the main menu's parts, which are not written yet"
)]

pub(crate) mod call;
mod keys;
mod message;
mod ours;
mod scale;
mod settings;
mod stock;
mod texts;
