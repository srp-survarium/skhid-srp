//! The clan: founding, members, ranks, and its team for a tournament.
//!
//! What is here has no picture. The game's calls (`message::Message`) and
//! what the player does (`event::Input`) are the events of one state
//! (`state::Membership`), which answers with the calls to make then, or
//! with why the server would refuse. The authority for who may do what is
//! the server, `crates/session/src/v026g/clans.rs`.

pub(crate) mod action;
pub(crate) mod edit;
pub(crate) mod event;
pub(crate) mod founding;
pub(crate) mod member;
pub(crate) mod message;
pub(crate) mod ranks;
pub(crate) mod roster;
pub(crate) mod settings;
pub(crate) mod state;
pub(crate) mod team;

#[cfg(test)]
mod tests;
