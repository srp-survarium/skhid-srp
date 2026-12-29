//! The skill trees and the account's five builds of them.
//!
//! What is here has no picture. The game's calls (`message::Message`), our
//! server's list of the loadouts and what the player does (`event::Input`)
//! are the events of one state (`state::Skills`), which answers with the
//! call to make then. What the window draws is asked of `board::Board`: the
//! trees with a build's ranks on them. The authority for what a build may
//! hold is the server, `crates/survarium/src/v026g/skills.rs` and
//! `set_skill_points.rs`.

pub(crate) mod action;
pub(crate) mod board;
pub(crate) mod event;
pub(crate) mod message;
pub(crate) mod ranks;
pub(crate) mod state;
pub(crate) mod tree;

#[cfg(test)]
mod tests;
