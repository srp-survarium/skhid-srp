//! A mission's rule: what the world of a mission match holds of it ([`State`]) and how the match
//! server's commands are played ([`State::step`] over the profile-input values it sends, [`Value`]).
//!
//! The server tells the story and commands the games; the rule keeps what a game needs of it to
//! compute the same world as the others: where and as whom each body's next life begins, whose
//! body stays dead, which of the mission's own traps are laid, how it ended, and the command each
//! lane is in the middle of. All of it is in the world, so a game that is set right, rolls back or
//! comes back misses nothing.
//!
//! What a life's two rows mean, where and as whom, and what each trap is, stands in the match's
//! tables ([`Tables`]), which its options carry.
//!
//! Pure Rust, no engine pointers and no allocation: the exe patch, srp-validate, the match server
//! and the stand-in game share it, so a game, the world's check and the server's mirror step alike.

#![cfg_attr(not(any(test, feature = "runs")), no_std)]
#![forbid(unsafe_code)]

mod command;
#[cfg(any(test, feature = "runs"))]
pub mod runs;
mod sides;
mod state;
pub mod tables;
mod value;
mod wire;

pub use command::{CharacterRow, Command, Life, PointRow, TRAPS, TrapRow, Verdict};
pub use sides::{Side, Sides};
pub use state::{Fault, State, Stepped};
pub use tables::{TAG, Tables};
pub use value::{Bits, Code, Value};
pub use weapon_pickup::{PLACES, Place};

/// The tag of a mission's entry in srp's block of the match options, whose one byte is 1.
pub const TAG: u8 = 14;

#[cfg(test)]
mod tests;
