//! A compiled mission: what the tool that checks missions writes and the match server plays. Every value in it
//! has been checked; nothing here reads a mission's own files. A mission's tests are in it too: the
//! stand-in game of the match server's tests plays them from the compiled mission.
//!
//! A thing is named by its [`Name`], and whatever names it finds it in the table of its kind.

pub mod condition;
mod head;
pub mod map;
pub mod motions;
mod name;
pub mod shared;
mod subject;
mod units;
pub mod words;

pub use head::{Alias, Choice, Distances, Fact, Head, Humans, Variant};
pub use map::Map;
pub use motions::Motions;
pub use name::Name;
pub use shared::Shared;
pub use subject::{Company, Place, Who};
pub use units::{Degrees, Metres, Seconds, Span};

#[derive(Clone, Debug, PartialEq)]
pub struct Mission {
    pub head: Head,
    pub shared: Shared,
    pub map: Map,
}
