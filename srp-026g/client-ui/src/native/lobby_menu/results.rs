//! The results of a match, and every report since the game was started.
//!
//! What is here has no picture. The game's calls (`message::Message`), the
//! inventory's cards, the buy dialog's yes and what the player does
//! (`event::Input`) are the events of one state (`state::Results`), which
//! answers with what to do then. A report is read once and whole: its
//! players are a `listing::Listing`, its table `totals::Columns`. The one
//! thing of it that changes is its `card::Slot`.

pub(crate) mod action;
pub(crate) mod card;
pub(crate) mod event;
pub(crate) mod listing;
pub(crate) mod message;
pub(crate) mod state;
pub(crate) mod totals;

#[cfg(test)]
mod tests;
