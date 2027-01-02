//! What a thing is called: an index into the columns of its kind, of a type of its own. No bare
//! integer names a thing across a function boundary.
//!
//! An id holds its index plus one in a `NonZero`, so `Option<Id>` is as wide as the id and "none"
//! is all bits zero: a row that names something or nothing has no sentinel and no padding.

/// An index bounded by its table.
pub trait Index: Copy + PartialEq + 'static {
    /// One past the highest index: the table's capacity.
    const BOUND: usize;

    /// The id of `index`, if the table has that row.
    fn new(index: usize) -> Option<Self>;

    fn index(self) -> usize;
}

/// Declares an id: `index! { /** doc */ pub struct BulletIx(u16) < MAX_BULLETS; }`.
#[macro_export]
macro_rules! index {
    ($($(#[$meta:meta])* $vis:vis struct $name:ident($repr:ident) < $bound:expr;)+) => {$(
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        #[repr(transparent)]
        $vis struct $name($crate::id::nonzero::$repr);

        impl $name {
            pub const BOUND: usize = $bound;
            pub const FIRST: Self = match Self::new(0) {
                Some(first) => first,
                None => panic!("a table of no rows has no id"),
            };

            pub const fn new(index: usize) -> Option<Self> {
                if index >= $bound || index >= $repr::MAX as usize {
                    return None;
                }
                match $crate::id::nonzero::$repr::new(index as $repr + 1) {
                    Some(held) => Some(Self(held)),
                    None => None,
                }
            }

            pub const fn index(self) -> usize {
                self.0.get() as usize - 1
            }

            /// Every id below `count`, ascending.
            pub fn first(count: usize) -> impl DoubleEndedIterator<Item = Self> + ExactSizeIterator + Clone {
                (0..count.min($bound)).map(|index| match Self::new(index) {
                    Some(id) => id,
                    None => Self::FIRST,
                })
            }

            pub fn all() -> impl DoubleEndedIterator<Item = Self> + ExactSizeIterator + Clone {
                Self::first($bound)
            }
        }

        // An id is its number and nothing else, and none of one is the number no id is (nought).
        $crate::told::one_number!($name($crate::id::nonzero::$repr), or none);

        impl $crate::id::Index for $name {
            const BOUND: usize = $bound;

            fn new(index: usize) -> Option<Self> {
                Self::new(index)
            }

            fn index(self) -> usize {
                self.index()
            }
        }

        impl $crate::column::Row for $name {
            const EMPTY: Self = Self::FIRST;
        }
        impl $crate::column::Row for Option<$name> {
            const EMPTY: Self = None;
        }
        const _: () = assert!(size_of::<Option<$name>>() == size_of::<$repr>());
    )+};
}

/// The `NonZero` an id of each width holds.
pub mod nonzero {
    #![allow(non_camel_case_types)]
    pub type u8 = core::num::NonZeroU8;
    pub type u16 = core::num::NonZeroU16;
}

use crate::bounds::{KITS, PLACES, SLOTS};

index! {
    /// A place of the match: the slot of a player in every per-player column, the bit of every
    /// place mask and the id the wire names a player by.
    pub struct Place(u8) < PLACES;

    /// One of a profile's kits.
    pub struct Kit(u8) < KITS;

    /// A slot of an inventory (`inventory::deserialize`'s loop of 0x17, 0x2FE7A9).
    pub struct Slot(u8) < SLOTS;
}

impl Place {
    /// The byte the wire names the place by.
    pub const fn wire(self) -> u8 {
        self.index() as u8
    }

    /// The place a wire byte names; `None` for a byte past the places.
    pub const fn of_wire(byte: u8) -> Option<Place> {
        Place::new(byte as usize)
    }
}

impl Kit {
    pub const fn wire(self) -> u8 {
        self.index() as u8
    }

    pub const fn of_wire(byte: u8) -> Option<Kit> {
        Kit::new(byte as usize)
    }
}

impl Slot {
    pub const fn wire(self) -> u8 {
        self.index() as u8
    }

    pub const fn of_wire(byte: u8) -> Option<Slot> {
        Slot::new(byte as usize)
    }
}

/// A set of places: a place mask of the wire, every bit below [`PLACES`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(transparent)]
pub struct PlaceSet(u32);

crate::told::one_number!(PlaceSet(u32));

impl PlaceSet {
    pub const EMPTY: PlaceSet = PlaceSet(0);

    /// The set a wire mask says; `None` when it has a bit past the places.
    pub const fn of_wire(mask: u32) -> Option<PlaceSet> {
        if mask >> PLACES == 0 { Some(PlaceSet(mask)) } else { None }
    }

    pub const fn wire(self) -> u32 {
        self.0
    }

    pub const fn has(self, place: Place) -> bool {
        self.0 >> place.index() & 1 != 0
    }

    #[must_use]
    pub const fn with(self, place: Place) -> PlaceSet {
        PlaceSet(self.0 | 1 << place.index())
    }

    #[must_use]
    pub const fn without(self, place: Place) -> PlaceSet {
        PlaceSet(self.0 & !(1 << place.index()))
    }

    pub const fn count(self) -> usize {
        self.0.count_ones() as usize
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Its places, ascending: the order of a world's player blocks and of every list a mask
    /// stands before.
    pub fn iter(self) -> impl Iterator<Item = Place> + Clone {
        Place::all().filter(move |place| self.has(*place))
    }
}

impl crate::column::Row for PlaceSet {
    const EMPTY: Self = PlaceSet::EMPTY;
}

/// One of the two weapon slots of an inventory: slots 7 and 10 (`srp_validate::world::WEAPON_SLOTS`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum WeaponSlot {
    First,
    Second,
}

impl WeaponSlot {
    /// The inventory slot it is.
    pub const fn slot(self) -> Slot {
        let slot = match self {
            WeaponSlot::First => Slot::new(7),
            WeaponSlot::Second => Slot::new(10),
        };
        match slot {
            Some(slot) => slot,
            None => panic!("an inventory has slots 7 and 10"),
        }
    }

    /// The weapon slot a wire byte names: 7 or 10.
    pub const fn of_wire(byte: u8) -> Option<WeaponSlot> {
        match byte {
            7 => Some(WeaponSlot::First),
            10 => Some(WeaponSlot::Second),
            _ => None,
        }
    }
}

crate::state_row! {
    WeaponSlot[size 1, align 1] = WeaponSlot::First;
    Option<WeaponSlot>[size 1, align 1] = None;
}

// What each of these says of a world, for its number (`crate::told`).

crate::told::a_set!(WeaponSlot);
