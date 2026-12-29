//! Four numbers at once. The arithmetic is written on `core::simd`'s vectors and not on arrays: the arena is compiled for size,
//! where the compiler makes no vectors of a loop by itself. Each lane has the bits of the same operation on one number.

use core::simd::cmp::SimdPartialEq;
use core::simd::{Mask, Select, ToBytes, f32x4, u8x16, u32x4};

use crate::skeleton::Sought;

pub(crate) type Lanes = f32x4;
pub(crate) type Which = Mask<i32, LANES>;
pub(crate) const LANES: usize = Lanes::LEN;

pub(crate) const ZERO: Lanes = Lanes::splat(0.0);
pub(crate) const ONE: Lanes = Lanes::splat(1.0);

/// Four little-endian words as numbers, wherever they lie.
pub(crate) fn words(words: &[[u8; 4]; LANES]) -> Lanes {
    Lanes::from_le_bytes(u8x16::from_slice(words.as_flattened()))
}

/// The first of each, the second of each, and so on.
pub(crate) fn turned_over([a, b, c, d]: [Lanes; LANES]) -> [Lanes; LANES] {
    let ((ac, ac_after), (bd, bd_after)) = (a.interleave(c), b.interleave(d));
    let ((first, second), (third, fourth)) = (ac.interleave(bd), ac_after.interleave(bd_after));
    [first, second, third, fourth]
}

/// Up to four of the bones asked, side by side; no clip plays on a lane past the last.
pub(crate) struct Four<'b> {
    pub(crate) bones: &'b [Sought],
    parts: u32x4,
}

impl<'b> Four<'b> {
    pub(crate) fn of(bones: &'b [Sought]) -> Self {
        Self { bones, parts: u32x4::from_array(core::array::from_fn(|lane| bones.get(lane).map_or(0, |bone| bone.parts))) }
    }

    /// Which of them a clip of these parts plays on.
    pub(crate) fn played(&self, parts: u32) -> Which {
        (self.parts & u32x4::splat(parts)).simd_ne(u32x4::splat(0))
    }

    /// The tracks to ask that clip for, if it plays on any: a lane it does not play on repeats one that it does, which costs
    /// no memory of its own.
    pub(crate) fn tracks(&self, played: Which) -> Option<[u32; LANES]> {
        let played = played.to_bitmask() as u32;
        let one = self.bones.get(played.trailing_zeros() as usize)?.track;
        Some(core::array::from_fn(|lane| if played >> lane & 1 != 0 { self.bones[lane].track } else { one }))
    }
}

/// `new` where a lane is one of `which`, what was there elsewhere.
pub(crate) fn put(which: Which, new: Lanes, into: &mut Lanes) {
    *into = which.select(new, *into);
}
