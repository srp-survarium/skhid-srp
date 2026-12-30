//! Rooms, the players' "servers": the list of them, the player's own with
//! its vote and its members, and the making of one.
//!
//! What is here has no picture. An answer of the server (`message::Answer`),
//! what the game tells the lobby, the clock and what the player does to a
//! control (`event::Input`) are the events of one state (`state::Rooms`),
//! which answers with what to do then. The server's writers are the
//! authority for its rows: `crates/survarium/src/v026g/lobby/rooms.rs`.
//!
//! A request that takes more than one answer (a join: the loadouts' offer,
//! its PIN, the join) is `ui_model::rooms`, shared with the converted
//! panels while they last.

pub(super) mod action;
pub(super) mod barred;
pub(super) mod event;
mod fields;
mod form;
pub(super) mod list;
mod members;
pub(super) mod message;
mod own;
mod pool;
mod refusal;
pub(super) mod state;
pub(super) mod terms;

#[cfg(test)]
mod tests;
