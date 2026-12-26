//! The files of the missions against bots: read from text into typed values, for the tool that checks and
//! compiles them. The server loads what the tool has compiled and has no reader of text.
//!
//! The tool needs [`files`], [`compile`], [`answer`], [`warnings`] and [`unreached`]. All the rest is the crate's own, so that the
//! compiler tells what nothing uses.
//!
//! A file goes through the stops one after another, and a stop that has found a fault is the last one: a
//! later stop would only repeat what that fault causes.
//!
//! 1. [`kdl::read`]: every line is of the kind the language allows, and every block closes. [`tables::read`] reads
//!    a table into such lines.
//! 2. `format`: the file begins with a format this reader knows. A table has none.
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
//!
//! What the files cannot say of themselves is asked apart, with what was made of the map: [`answer`] whether
//! people can come to where the mission needs them.

mod ambush;
mod cast;
mod check;
mod compile;
mod condition;
pub mod darkness;
mod definitions;
mod encounter;
mod fault;
mod framing;
pub mod files;
mod format;
mod forms;
mod game;
mod head;
mod kdl;
mod lists;
mod map;
mod names;
mod reach;
mod read;
mod reader;
mod remarks;
mod rules;
mod cutscene;
mod scenes;
mod scene;
#[cfg(test)]
mod sample;
mod shared;
mod shown_text;
mod story;
mod tables;
mod talk;
mod things;
mod translations;
mod trial;
mod unfit;
mod walks;

pub use compile::compile;
pub use files::FileFault;
pub use game::GameData;
pub use translations::rewrite::{Rewritten, rewritten};
pub use reach::{Answer, Floors, Gait, answer, players_start, project};
pub use scenes::{Scenes, scenes};

pub(crate) use fault::Fault;
pub(crate) use unfit::Unfit;

/// What is told of a mission that is compiled and may yet be stuck: not faults, each with its file and line.
pub fn warnings(sources: &files::Sources) -> Vec<FileFault> {
    rules::warnings(sources)
}

/// What an author is told of each short scene that has players as actors: how long it lasts for each number of them.
pub fn scene_forms(mission: &mission::Mission) -> Vec<String> {
    rules::scene_forms(mission)
}
