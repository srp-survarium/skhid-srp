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

/// The same channels of four bones that are side by side in a clip, each channel's four numbers together.
pub(crate) type Rows<const N: usize> = [Lanes; N];

/// Up to four of the bones asked, side by side. No clip plays on a lane without one.
#[derive(Debug)]
pub(crate) struct Four {
    bones: [Option<Sought>; LANES],
    parts: u32x4,
    /// Which four of a clip's rows they are, if each has its lane there too.
    together: Option<usize>,
}

impl Four {
    #[optimize(speed)]
    pub(crate) fn of(bones: [Option<Sought>; LANES]) -> Self {
        let (mut parts, mut first, mut together) = (u32x4::splat(0), None, true);
        for (lane, bone) in bones.iter().enumerate() {
            if let Some(bone) = bone {
                parts[lane] = bone.parts;
                // the row that lane 0 has if this one is where it should be
                let row = (bone.track as usize).wrapping_sub(lane);
                together &= *first.get_or_insert(row) == row;
            }
        }
        Self { bones, parts, together: first.filter(|first| together && first.is_multiple_of(LANES)).map(|first| first / LANES) }
    }

    /// The bones, each with its lane.
    pub(crate) fn bones(&self) -> impl Iterator<Item = (usize, &Sought)> {
        self.bones.iter().enumerate().filter_map(|(lane, bone)| Some((lane, bone.as_ref()?)))
    }

    /// The parts of the body that a lane's bone is in.
    pub(crate) fn parts(&self, lane: usize) -> u32 {
        self.parts[lane]
    }

    /// Which of them a clip of these parts plays on.
    pub(crate) fn played(&self, parts: u32) -> Which {
        (self.parts & u32x4::splat(parts)).simd_ne(u32x4::splat(0))
    }

    /// What that clip says of them, if it plays on any. A lane it does not play on has some other bone's.
    #[inline(always)]
    pub(crate) fn told<const N: usize>(&self, clip: &[Rows<N>], played: Which) -> Option<Rows<N>> {
        let one = played.first_set()?;
        if let Some(four) = self.together {
            return Some(clip[four]);
        }
        // written out for each lane: made by the functions of arrays it goes through memory
        let row = |lane: usize| {
            let bone = &self.bones[if played.test(lane) { lane } else { one }];
            bone.as_ref().map_or(0, |bone| bone.track as usize)
        };
        let (a, b, c, d) = (row(0), row(1), row(2), row(3));
        let (of_a, of_b, of_c, of_d) = (&clip[a / LANES], &clip[b / LANES], &clip[c / LANES], &clip[d / LANES]);
        let mut told = [ZERO; N];
        for (channel, told) in told.iter_mut().enumerate() {
            let [a, b, c, d] = [of_a[channel][a % LANES], of_b[channel][b % LANES], of_c[channel][c % LANES], of_d[channel][d % LANES]];
            *told = Lanes::from_array([a, b, c, d]);
        }
        Some(told)
    }
}

/// `new` where a lane is one of `which`, what was there elsewhere.
pub(crate) fn put(which: Which, new: Lanes, into: &mut Lanes) {
    *into = which.select(new, *into);
}
