//! What the lobby tells the player by itself: popups at the bottom right,
//! History, which keeps their lines, and the prompt of a match's replay.
//!
//! What is here has no picture. The game's calls and our server's word on a
//! replay (`message::Message`), the results beside them, the clock and what
//! the player does (`event::Input`) are the events of one state
//! (`state::Notifications`), which answers with what to do then. A line is a
//! `notice::Notice`, the same one in History and in its popup.

pub(crate) mod action;
pub(crate) mod event;
pub(crate) mod message;
pub(crate) mod notice;
pub(crate) mod popups;
pub(crate) mod replay;
pub(crate) mod state;

#[cfg(test)]
mod tests;
