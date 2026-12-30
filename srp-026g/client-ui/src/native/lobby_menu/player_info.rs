//! Another player's kits and skills, asked from the results, the ranking or
//! a room.
//!
//! What is here has no picture. The answer (`message::Message`), who is
//! asked for, the clock and what the player does (`event::Input`) are the
//! events of one state (`state::PlayerInfo`), which answers with the calls
//! to make then.

pub(crate) mod action;
pub(crate) mod event;
pub(crate) mod message;
pub(crate) mod state;

#[cfg(test)]
mod tests;
