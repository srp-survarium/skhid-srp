//! What can go wrong at the boundary to the wire, and where; and why an operation on the state
//! is refused.

use srp_validate::writer::NoRoom;
use world_frame::AnimFault;

pub use crate::column::Full;
use crate::id::Place;

/// A part of a world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The mask, the lengths and the order of the parts.
    Frame,
    /// A player's state to the end of its inventory's header.
    Head(Place),
    /// Its items.
    Items(Place),
    /// What its state has after the items.
    Rest(Place),
    /// Its animation tree.
    Tree(Place),
    Bullets,
    Statistics,
    Objects,
    Physics,
    Rules,
    Effects,
}

/// What a context lacks to read a part with. The game's own check has none of them (its world
/// is read by the game's objects); a world is decoded where the match is known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Needs {
    /// The places' profiles: how many items a state's head counts.
    Profiles,
    /// The match's kits: which items a state has, and each one's shape.
    Kits,
    /// The world's game objects, in its order.
    Objects,
}

/// Why a part was not read into the state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeFault {
    /// The format's views refuse the bytes: the world was not checked with this context first.
    Unchecked,
    Missing(Needs),
    /// The world has more of something than its table holds.
    Full(Full),
    /// A tree the animation reader refuses.
    Tree(AnimFault),
}

impl From<Full> for DecodeFault {
    fn from(full: Full) -> Self {
        DecodeFault::Full(full)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecodeError {
    pub part: Part,
    pub fault: DecodeFault,
}

/// Why a part was not written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EncodeFault {
    NoRoom(NoRoom),
    /// The state holds what the format has no bytes for: what, in a few words.
    Unsayable(&'static str),
    /// A tree the animation writer refuses.
    Tree(AnimFault),
}

impl From<NoRoom> for EncodeFault {
    fn from(short: NoRoom) -> Self {
        EncodeFault::NoRoom(short)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EncodeError {
    Part { part: Part, fault: EncodeFault },
    /// The room for the world ended inside `part`.
    NoRoom { part: Part },
    /// A player state over its buffer, a section over its u16 length or a body over
    /// [`MAX_BODY`](crate::bounds::MAX_BODY): `len` bytes.
    TooLong { part: Part, len: usize },
}

/// Why an operation on the state did nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// A table had no room for a row: the table.
    Full(Full),
    /// A row was to name a thing its table has not (a grenade past the world's list, an
    /// artefact the map did not make): the table. No row is written that names nothing.
    Missing { table: &'static str },
}

impl From<Full> for Refused {
    fn from(full: Full) -> Self {
        Refused::Full(full)
    }
}
