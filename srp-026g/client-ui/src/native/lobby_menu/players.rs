//! The Players window: the ranking's first hundred, and the hundred around
//! the player.
//!
//! What is here has no picture. The game's calls and the server's pages
//! (`message::Message`) and what the player does (`event::Input`) are the
//! events of one state (`state::Players`), which answers with what to do
//! then.

pub(crate) mod action;
pub(crate) mod event;
pub(crate) mod message;
pub(crate) mod state;

#[cfg(test)]
mod tests;
