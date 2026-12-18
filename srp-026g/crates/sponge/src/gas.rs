//! Gas left by Sponge II. Each live cloud owns one native zone until it expires,
//! independent of the item, its holder, and any subsequent throws.
use crate::{GameTime, Place, machine::Rules};

/// At 15 s and 70% retention the seventeenth cloud lasts less than one
/// 50 ms tick. Each throw also requires picking up and throwing the same copy.
pub const CAPACITY: usize = u16::BITS as usize;

/// Index into the fixed array of separately cooked damage zones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Index(u8);

impl Index {
    pub fn get(self) -> usize { usize::from(self.0) }

    pub fn all() -> impl Iterator<Item = Self> { (0..CAPACITY as u8).map(Self) }

    /// The first idle zone. Even a completely occupied pool (e.g. after loading a
    /// world) has a deterministic replacement, the cloud closest to expiry.
    pub fn choose(mut remaining: impl FnMut(Self) -> Option<u32>) -> Self {
        let mut soonest = (Self(0), u32::MAX);
        for index in Self::all() {
            let Some(ms) = remaining(index) else { return index };
            if ms < soonest.1 { soonest = (index, ms); }
        }
        soonest.0
    }
}

/// A snapshot keeps the indices so restoring one never changes zone tick order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mask(u16);

impl Mask {
    pub fn from_bits(bits: u16) -> Self { Self(bits) }
    pub fn bits(self) -> u16 { self.0 }
    pub fn insert(&mut self, index: Index) { self.0 |= 1 << index.0; }
    pub fn contains(self, index: Index) -> bool { self.0 & (1 << index.0) != 0 }
}

impl Iterator for Mask {
    type Item = Index;

    fn next(&mut self) -> Option<Index> {
        if self.0 == 0 { return None; }
        let index = Index(self.0.trailing_zeros() as u8);
        self.0 &= self.0 - 1;
        Some(index)
    }
}

/// The position of an upright cloud on the floor, the original thrower and
/// the charge *before* this throw. A pickup never changes any of these.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gas {
    pub started: GameTime,
    pub owner: Place,
    pub prior_uses: u16,
    pub centre: [f32; 3],
}

impl Gas {
    pub fn remaining(self, now: GameTime, rules: Rules) -> u32 {
        rules.duration_ms.saturating_sub(now.since(self.started))
    }
}

/// Kept at +8 of skhid::sponge_gas. A zeroed slot is vacant.
#[repr(C, u32)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Slot {
    Vacant,
    Active(Gas),
}

const _: () = assert!(core::mem::size_of::<Slot>() == 24 && core::mem::align_of::<Slot>() == 4);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_first_then_earliest_expiry_and_stable_order() {
        let free = Index::choose(|i| (i.get() != 15).then_some(1));
        assert_eq!(free.get(), 15);
        let soon = Index::choose(|i| Some(if i.get() == 7 { 1 } else { 2 }));
        let mut mask = Mask::default();
        mask.insert(free);
        mask.insert(soon);
        assert_eq!(mask.bits(), 0x8080);
        assert!(mask.contains(soon));
        assert_eq!(mask.next(), Some(soon));
        assert_eq!(mask.next(), Some(free));
        assert_eq!(mask.next(), None);
    }

    #[test]
    fn separate_clocks_survive_wrap_and_rethrows() {
        let first = Gas { started: GameTime(u32::MAX - 99), owner: Place::new(0).unwrap(), prior_uses: 0, centre: [0.; 3] };
        let second = Gas { started: GameTime(900), owner: Place::new(1).unwrap(), prior_uses: 1, centre: [1.; 3] };
        let full = Rules { duration_ms: 15_000 };
        assert_eq!(first.remaining(GameTime(11_400), full), 3500);
        assert_eq!(second.remaining(GameTime(11_399), full.at_charge(0.7)), 1);
        assert_eq!(second.remaining(GameTime(11_400), full.at_charge(0.7)), 0);
        assert_eq!(full.at_charge(0.49).duration_ms, 7350);
        assert_eq!(full.at_charge(0.343).duration_ms, 5145);
    }
}
