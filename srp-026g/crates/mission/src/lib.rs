//! A compiled mission: what the tool that checks missions writes and the match server plays. Every value in it
//! has been checked; nothing here reads a mission's own files.

pub mod condition;
mod head;
mod name;
mod subject;
mod units;
pub mod words;

pub use head::{Alias, Choice, Distances, Fact, Head, Humans, Variant};
pub use name::Name;
pub use subject::{Company, Place, Who};
pub use units::{Metres, Seconds};
