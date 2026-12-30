//! What the player has: the things, the silver, the kit shown, the names and
//! the marks on them, without a picture. The server decides all of it. The
//! lobby shows what was asked before the answer comes, and takes it back when
//! the server says no (`docs/notes/lobby-prediction.md`).
//!
//! - `state.rs` holds the server's word and what waits for an answer, apart.
//! - `known.rs` is one state of the account, and `ask.rs` what may be asked of
//!   it: a `Guess` is made on it at once, a `Request` changes nothing here.
//! - `shown.rs` is what the views read: one function of all of the state.
//! - `register.rs` has the ids of what was just bought.
//! - `rolls.rs` draws modifications as the server does, `names.rs` has the
//!   player's own names.

pub(crate) mod ask;
pub(crate) mod event;
pub(crate) mod kit;
pub(crate) mod known;
pub(crate) mod names;
pub(crate) mod register;
pub(crate) mod rolls;
pub(crate) mod shown;
pub(crate) mod state;

#[cfg(test)]
mod tests;
