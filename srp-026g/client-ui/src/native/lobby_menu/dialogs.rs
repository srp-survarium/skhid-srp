//! The boxes over everything, one at a time: what the game tells and asks,
//! what the lobby asks before it does something, a name typed.
//!
//! What is here has no picture. One state (`state::Dialogs`) owns the queue,
//! and a part that wants a box asks for one (`event::Request`) and hears its
//! answer (`event::Action`). A box is a `body::Body`, by its kind. The boxes
//! whose inside is another part's (`event::Guest`) only have their turn here.

pub(crate) mod action;
pub(crate) mod body;
pub(crate) mod event;
pub(crate) mod field;
pub(crate) mod message;
mod queue;
pub(crate) mod state;
pub(crate) mod words;

#[cfg(test)]
mod tests;
