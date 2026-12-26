//! Some of the match's places.

use match_place::{PLACES, Place};

/// A set of places, which may be empty.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Places(u32);

impl Places {
    pub(crate) const BYTES: usize = (PLACES as usize).div_ceil(8);
    pub(crate) const NONE: Places = Places(0);

    pub(crate) fn put(&mut self, place: Place) {
        self.0 |= 1 << place.get();
    }

    pub(crate) fn remove(&mut self, place: Place) {
        self.0 &= !(1 << place.get());
    }

    pub const fn contains(self, place: Place) -> bool {
        self.0 >> place.get() & 1 == 1
    }

    /// Those of either set.
    pub(crate) const fn and(self, other: Places) -> Places {
        Places(self.0 | other.0)
    }

    /// A bit each, the first place's the lowest.
    pub(crate) const fn bits(self) -> u32 {
        self.0
    }

    /// None if a place is among them that no match has.
    pub(crate) fn of(bits: u32) -> Option<Places> {
        (bits >> PLACES == 0).then_some(Places(bits))
    }

    /// [`bits`](Self::bits), as the world holds them.
    pub(crate) fn encode(self) -> [u8; Self::BYTES] {
        let [low, middle, high, _] = self.bits().to_le_bytes();
        [low, middle, high]
    }

    /// None if a place is among them that no match has.
    pub(crate) fn decode([low, middle, high]: [u8; Self::BYTES]) -> Option<Places> {
        Places::of(u32::from_le_bytes([low, middle, high, 0]))
    }
}

impl FromIterator<Place> for Places {
    fn from_iter<I: IntoIterator<Item = Place>>(places: I) -> Places {
        let bits = places.into_iter().map(|place| 1 << place.get());
        Places(bits.fold(0, |all, bit| all | bit))
    }
}
