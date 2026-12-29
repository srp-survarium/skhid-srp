//! What the lobby's calls count, name and place, a type for each, so that
//! an item's id is never taken for its kind or a price for a level.
use super::wire;
use crate::Value;
use std::num::{NonZeroU16, NonZeroU32};
use ui_model::{Fault, Reply, slots::Slot};

macro_rules! numbered {
    ($($(#[$doc:meta])* $name:ident($inner:ty);)+) => {
        $(
            $(#[$doc])*
            #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
            pub(crate) struct $name(pub $inner);
        )+
    };
}

numbered! {
    /// A thing the account owns.
    ItemId(NonZeroU32);
    /// A kind of thing: its entry in the item dictionary.
    DictId(NonZeroU16);
    /// A modification or a defect, an entry of its own dictionary.
    ModifierId(u32);
    /// A property of items or skills, whose name and unit `set_props_data` gives.
    PropertyId(u32);
    SkillId(u32);
    /// A tree of skills.
    BranchId(u32);
    /// The kit as the server knows it, not its place among the three tabs.
    KitId(u32);
    AccountId(u32);
    /// A set of items sold as one.
    BundleId(u32);
    MatchId(u32);
    /// A message the game waits an answer to, among them its own dialogs.
    MessageId(u32);
    /// A map's picture, by the map's `loading_screen_id`.
    PictureId(u32);
    Silver(u32);
    /// Points with a faction.
    Reputation(u32);
    /// A level as the server and the item dictionary count it, before the
    /// movie makes the shown one of it.
    Level(u32);
    /// The three levels of a modified item, 0 for a plain one.
    Rarity(u8);
}

impl ItemId {
    pub fn read(value: &Value) -> Reply<Self> {
        Self::or_none(value)?.ok_or(Fault::Argument)
    }

    pub fn or_none(value: &Value) -> Reply<Option<Self>> {
        Ok(wire::nonzero(value)?.map(Self))
    }
}

impl DictId {
    pub fn read(value: &Value) -> Reply<Self> {
        Self::or_none(value)?.ok_or(Fault::Argument)
    }

    pub fn or_none(value: &Value) -> Reply<Option<Self>> {
        Ok(wire::nonzero_word(value)?.map(Self))
    }

    pub fn get(self) -> u32 {
        self.0.get().into()
    }
}

/// One of the six factions. The shop's goods of no faction are `None`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) enum Faction {
    Scavengers = 1,
    BlackMarket,
    Renaissance,
    Border,
    Scientists,
    Mercenaries,
}

impl Faction {
    const ALL: [Self; 6] = [
        Self::Scavengers,
        Self::BlackMarket,
        Self::Renaissance,
        Self::Border,
        Self::Scientists,
        Self::Mercenaries,
    ];

    pub fn read(value: &Value) -> Reply<Self> {
        Self::or_none(value)?.ok_or(Fault::Argument)
    }

    pub fn or_none(value: &Value) -> Reply<Option<Self>> {
        match wire::uint(value)? {
            0 => Ok(None),
            code => Self::of(code).map(Some).ok_or(Fault::Argument),
        }
    }

    pub fn of(code: u32) -> Option<Self> {
        Self::ALL.into_iter().find(|faction| faction.code() == code)
    }

    pub fn code(self) -> u32 {
        self as u32
    }
}

pub(crate) fn slot(value: &Value) -> Reply<Slot> {
    Slot::from_index(wire::int(value)?).ok_or(Fault::Argument)
}

/// One of the three kits' tabs.
pub(crate) fn kit_tab(value: &Value) -> Reply<ui_model::kit::Index> {
    ui_model::kit::Index::parse(wire::int(value)?).ok_or(Fault::Argument)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn item(id: u32) -> ItemId {
        ItemId(NonZeroU32::new(id).unwrap())
    }

    pub(crate) fn dict(id: u16) -> DictId {
        DictId(NonZeroU16::new(id).unwrap())
    }

    #[test]
    fn zero_is_no_thing_and_a_kind_fits_a_word() {
        assert_eq!(ItemId::or_none(&0u32.into()), Ok(None));
        assert_eq!(ItemId::read(&0u32.into()), Err(Fault::Argument));
        assert_eq!(DictId::or_none(&65_535u32.into()), Ok(Some(dict(65_535))));
        assert_eq!(DictId::read(&65_536u32.into()), Err(Fault::Argument));
        assert_eq!(Faction::or_none(&0u32.into()), Ok(None));
        assert_eq!(Faction::read(&6u32.into()), Ok(Faction::Mercenaries));
        assert_eq!(Faction::read(&7u32.into()), Err(Fault::Argument));
        assert_eq!(slot(&22u32.into()), Ok(Slot::Ammo8));
        assert_eq!(slot(&23u32.into()), Err(Fault::Argument));
        assert_eq!(kit_tab(&3u32.into()), Err(Fault::Argument));
    }
}
