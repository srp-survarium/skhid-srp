//! The files of the missions against bots: read from text into typed values, for the tool that checks and
//! compiles them. The server loads what the tool has compiled and has no reader of text.
//!
//! A file goes through the stops one after another, and a stop that has found a fault is the last one: a
//! later stop would only repeat what that fault causes.
//!
//! 1. [`kdl::read`]: every line is of the kind the language allows, and every block closes.
//! 2. `format`: the file begins with a format this reader knows.
//! 3. [`check`]: every line, value and number is one of the closed lists ([`lists`]), and every line that
//!    players read (`shown_text`) has room on the screen.
//! 4. The head of the mission as typed values, with what the lists cannot say of it.
//! 5. `names`: every name is given once and means one thing; then every name that is asked for is given, and
//!    the two sides of every comparison in a [`condition`] are of one kind.
//!
//! [`compile`] goes on from there.
//!
//! 6. `rules`: what the lines say together makes sense. No condition is decided before the match, every fact is
//!    set and asked, every step of a rule can come, every stage has a way out, every task that is shown ends,
//!    nothing has a name that nothing uses, calm men have a place and something to do, and what stands together
//!    on a screen has room there.
//! 7. The [`mission::Mission`] that the match server plays.

mod cast;
mod check;
mod compile;
pub mod condition;
mod definitions;
mod fault;
pub mod files;
mod format;
pub mod forms;
mod game;
mod head;
pub mod kdl;
pub mod lists;
mod map;
mod names;
mod read;
mod reader;
mod rules;
#[cfg(test)]
mod sample;
mod shared;
mod shown_text;
mod story;
mod talk;
mod trial;
mod unfit;

pub use check::{Misuse, Not, Unlike};
pub use compile::compile;
pub use fault::{Fault, What};
pub use files::{FileFault, Filing};
pub use format::NoFormat;
pub use game::GameData;
pub use names::Naming;
pub use rules::{
    AnswerSlip, Breach, CalmSlip, CastSlip, Clash, FactMisuse, MissionEnd, RuleSlip, StageSlip,
    TabSlip, TaskSlip,
};
pub use shown_text::Garbled;
pub use unfit::Unfit;
