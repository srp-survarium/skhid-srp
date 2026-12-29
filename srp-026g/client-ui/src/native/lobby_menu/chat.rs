//! The chat: a tab in the bottom bar and a window for each channel the
//! player is in and each talk with another one, and their lines.
//!
//! What is here has no picture. The game's calls (`message::Message`), the
//! room of the player, the game's answer to a line that was sent and what
//! the player does (`event::Input`) are the events of one state
//! (`state::Chat`), which answers with what to do then.
//!
//! No line is ever markup. A line's text and its sender's name stay the
//! letters they came as, `line::Line::runs` gives them out piece by piece,
//! each with a style of ours, and nothing reads a style or a link out of
//! them: a `<b>` in one is three letters.

pub(crate) mod action;
pub(crate) mod event;
pub(crate) mod line;
pub(crate) mod message;
pub(crate) mod state;
pub(crate) mod tab;

#[cfg(test)]
mod tests;
