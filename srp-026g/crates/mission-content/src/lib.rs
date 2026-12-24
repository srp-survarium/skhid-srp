//! The files of the missions against bots: read from text into typed values, for the tool that checks and
//! compiles them. The server loads what the tool has compiled and has no reader of text.
//!
//! A file goes through the stops one after another, and a stop that has found a fault is the last one: a
//! later stop would only repeat what that fault causes.
//!
//! 1. [`kdl::read`]: every line is of the kind the language allows, and every block closes.
//! 2. [`format`]: the file begins with a format this reader knows.
//! 3. `check`: every line, value and number is one of the closed lists (`lists`).
//! 4. The typed value (a [`mission::Mission`]), with what the lists cannot say of it.

mod check;
mod fault;
pub mod format;
pub mod kdl;
mod lists;
pub mod mission;
mod name;
mod units;

pub use check::{Misuse, Not, Unlike};
pub use fault::{Fault, What};
pub use name::Name;
pub use units::{Metres, Seconds};
