//! The search for a player by a part of the name. Five parts of the lobby
//! search by one call, and its answer names neither the part nor the text.
//!
//! - `asked::Searches` is the one owner of who asked: every search goes
//!   through it, and each answer goes back to its asker alone.
//! - `field::Field` is the state of the box that four of them show: the
//!   squad's, the founder's, the clan's and the clan team's. The friends
//!   list has a field of its own (`friends::state`).

pub(crate) mod asked;
pub(crate) mod field;

#[cfg(test)]
mod tests;
