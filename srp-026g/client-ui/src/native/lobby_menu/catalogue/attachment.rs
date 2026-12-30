//! The kinds of attachments. The dictionary has one category for them all.
use super::super::ids::DictId;
use super::entry::IconCell;
use super::tables::ATTACHMENTS;

/// Where a weapon's own part goes, by the number the game and the server
/// have for it (`BodySlot`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum PartPlace {
    Magazine = 7,
    Barrel,
    Bipod,
    Stock,
    Forend,
    PistolGrip,
    Handle,
}

impl PartPlace {
    pub const ALL: [Self; 7] = [
        Self::Magazine,
        Self::Barrel,
        Self::Bipod,
        Self::Stock,
        Self::Forend,
        Self::PistolGrip,
        Self::Handle,
    ];
}

/// What an attachment is, on every weapon that takes it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Attachment {
    /// Some weapons take it as their second sight too.
    Scope,
    Muzzle,
    Grip,
    Part(PartPlace),
    /// The sight some weapons come with: paired with them, and no item
    /// anyone owns or fits.
    BuiltIn,
}

impl Attachment {
    /// Of those no table names, a sight that is an item has a picture and a
    /// built-in one has none.
    pub fn of(dict: DictId, icon: Option<IconCell>) -> Self {
        match ATTACHMENTS.binary_search_by_key(&dict, |&(dict, _)| dict) {
            Ok(row) => ATTACHMENTS[row].1,
            Err(_) if icon.is_some() => Self::Scope,
            Err(_) => Self::BuiltIn,
        }
    }
}
