//! The index's rooms, laid out for the processor's cache lines.
//!
//! A query reads memory in three steps, each over floats that lie together:
//!
//! 1. Every [`Top`]: the boxes around four groups, a row a coordinate, two
//!    64-byte lines for 128 objects. Four groups are tested a plane at once.
//! 2. For a group whose box a plane crosses, that plane's three rows of its
//!    [`Members`]: 32 floats each, two lines a row, read front to back, four
//!    objects a test. Rows of planes the box does not cross are not read.
//! 3. For the objects found, their names: a line for every sixteen.
//!
//! What only an update, a removal or an ordering needs (the keys) comes
//! after, on lines of its own.

use core::num::NonZeroU32;
use core::simd::prelude::*;

use crate::frustum::{Corners, Frustum, PLANES, Plane};

/// An object's name in an index, good until it is removed. It stays the same
/// while the index moves the object about in its rooms.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Key(NonZeroU32);

impl Key {
    pub(crate) fn at(index: usize) -> Key {
        Key(u32::try_from(index + 1).ok().and_then(NonZeroU32::new).expect("an index has fewer than 2^32 keys"))
    }

    pub(crate) fn index(self) -> usize {
        self.0.get() as usize - 1
    }

    /// The key as one word that is never 0, for a host that keeps it in a
    /// field of its own object.
    pub fn word(self) -> NonZeroU32 {
        self.0
    }

    /// The key a word of [`Key::word`] was.
    pub fn from_word(word: NonZeroU32) -> Key {
        Key(word)
    }
}

/// The floats of one test.
pub const LANES: usize = 4;
/// The objects of a group: a bit each in its masks.
pub const GROUP_SLOTS: usize = 32;
/// The groups one [`Top`] sums up.
pub const TOP: usize = LANES;
const _: () = assert!(GROUP_SLOTS == u32::BITS as usize && GROUP_SLOTS.is_multiple_of(LANES));

/// Every plane, as a mask of planes.
pub(crate) const ALL_PLANES: u8 = (1 << PLANES) - 1;

/// A group's objects.
#[repr(C, align(64))]
#[derive(Clone, Copy, Debug)]
pub struct Members<T> {
    /// Their boxes' floats, a row a coordinate (least x, y, z, greatest x, y, z): 0 for an empty slot.
    rows: [[f32; GROUP_SLOTS]; 6],
    /// Their type bits: 0 for an empty slot, which no mask takes.
    kinds: [u32; GROUP_SLOTS],
    objects: [Option<T>; GROUP_SLOTS],
    keys: [Option<Key>; GROUP_SLOTS],
}

impl<T> Default for Members<T> {
    fn default() -> Self {
        Members {
            rows: [[0.0; GROUP_SLOTS]; 6],
            kinds: [0; GROUP_SLOTS],
            objects: [const { None }; GROUP_SLOTS],
            keys: [None; GROUP_SLOTS],
        }
    }
}

/// What a slot holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Held<T> {
    pub object: T,
    pub key: Key,
    pub corners: Corners,
    pub kinds: u32,
}

impl<T: Copy> Members<T> {
    pub(crate) fn held(&self, slot: usize) -> Option<Held<T>> {
        Some(Held {
            object: self.objects[slot]?,
            key: self.keys[slot]?,
            corners: core::array::from_fn(|row| self.rows[row][slot]),
            kinds: self.kinds[slot],
        })
    }

    pub(crate) fn put(&mut self, slot: usize, held: Option<Held<T>>) {
        let corners = held.map_or([0.0; 6], |held| held.corners);
        for (row, corner) in self.rows.iter_mut().zip(corners) {
            row[slot] = corner;
        }
        self.kinds[slot] = held.map_or(0, |held| held.kinds);
        self.objects[slot] = held.map(|held| held.object);
        self.keys[slot] = held.map(|held| held.key);
    }

    /// A slot's new box and type bits: its object and key stay.
    pub(crate) fn replace(&mut self, slot: usize, corners: Corners, kinds: u32) {
        for (row, corner) in self.rows.iter_mut().zip(corners) {
            row[slot] = corner;
        }
        self.kinds[slot] = kinds;
    }

    #[inline(always)]
    pub(crate) fn object(&self, slot: usize) -> Option<T> {
        self.objects[slot]
    }

    /// The slots the plane has outside, a bit each. Every lane's sum is the
    /// one [`Frustum::takes`] makes for that object alone.
    #[inline(always)]
    pub(crate) fn outside(&self, plane: &Plane) -> u32 {
        let [x, y, z] = plane.far_rows();
        let (x, y, z) = (&self.rows[x as usize], &self.rows[y as usize], &self.rows[z as usize]);
        let mut bits = 0;
        for at in (0..GROUP_SLOTS).step_by(LANES) {
            let lanes = |row: &[f32; GROUP_SLOTS]| f32x4::from_slice(&row[at..at + LANES]);
            let sums = plane.sums(lanes(x), lanes(y), lanes(z));
            bits |= (sums.simd_lt(f32x4::splat(0.0)).to_bitmask() as u32) << at;
        }
        bits
    }

    /// The slots whose type bits share one with `mask`, a bit each.
    #[inline(always)]
    pub(crate) fn of_kinds(&self, mask: u32) -> u32 {
        let mut bits = 0;
        for at in (0..GROUP_SLOTS).step_by(LANES) {
            let kinds = u32x4::from_slice(&self.kinds[at..at + LANES]);
            bits |= ((kinds & u32x4::splat(mask)).simd_ne(u32x4::splat(0)).to_bitmask() as u32) << at;
        }
        bits
    }

    /// The box around its first `held` objects, with the type bits any of
    /// them has and those all of them have. Only finite, ordered corners can
    /// prove that a plane takes or rejects them all: otherwise the box is
    /// all of space, which every plane crosses.
    pub(crate) fn summary(&self, held: usize) -> Summary {
        let (mut any, mut all) = (0, u32::MAX);
        for &kinds in &self.kinds[..held] {
            any |= kinds;
            all &= kinds;
        }
        let unbounded = Summary { corners: EVERYWHERE, any, all };
        let mut corners = [0.0; 6];
        for axis in 0..3 {
            let (min, max) = (&self.rows[axis][..held], &self.rows[axis + 3][..held]);
            let (mut lo, mut hi, mut disordered) = (f32::INFINITY, f32::NEG_INFINITY, false);
            for slot in 0..held {
                // not `min > max`: one that is not a number is disordered too
                disordered |= min[slot].partial_cmp(&max[slot]).is_none_or(|order| order == core::cmp::Ordering::Greater);
                lo = if min[slot] < lo { min[slot] } else { lo };
                hi = if max[slot] > hi { max[slot] } else { hi };
            }
            // a zero normal component times an infinite coordinate is not a number
            if disordered || !lo.is_finite() || !hi.is_finite() {
                return unbounded;
            }
            (corners[axis], corners[axis + 3]) = (lo, hi);
        }
        Summary { corners, any, all }
    }
}

/// The box that is all of space.
const EVERYWHERE: Corners = [f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY, f32::INFINITY, f32::INFINITY, f32::INFINITY];

/// What a query needs to know of a group before it looks at its objects.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Summary {
    pub corners: Corners,
    pub any: u32,
    pub all: u32,
}

/// Four groups summed up: what a query reads of them first.
#[repr(C, align(64))]
#[derive(Clone, Copy, Debug, Default)]
pub struct Top {
    /// The groups whose summary is to be made again (their objects changed), a bit each.
    stale: u32,
    _reserved: [u32; 3],
    /// The boxes around the groups' objects, a row a coordinate, a lane a group.
    rows: [[f32; TOP]; 6],
    /// Each group's objects marked moved, until the frame's reset.
    pub(crate) moved: [u32; TOP],
    /// The type bits any object of each group has, and those all of them have.
    any: [u32; TOP],
    all: [u32; TOP],
    /// Each group's objects updated during the count running (the index's, of which objects move).
    pub(crate) stirred: [u32; TOP],
}

// the stale bits, the boxes and the moved marks are the first two lines: all a query reads of
// a top whose groups it passes over
const _: () = assert!(core::mem::offset_of!(Top, any) == 128 && core::mem::size_of::<Top>() == 192);

/// What a query's planes make of a top's four groups.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Sorted {
    /// The groups a plane has wholly outside, a bit each: none of their objects is found.
    pub outside: u8,
    /// For each plane, the groups it does not have wholly inside.
    crossing: [u8; PLANES],
}

impl Sorted {
    /// The planes the group's objects are tested against (a bit a plane):
    /// the others have its whole box inside. None: all its objects are found.
    #[inline(always)]
    pub(crate) fn crossed(&self, group: usize) -> u8 {
        let mut planes = 0;
        for (index, crossing) in self.crossing.iter().enumerate() {
            planes |= (crossing >> group & 1) << index;
        }
        planes
    }
}

impl Top {
    pub(crate) fn stale(&self) -> u32 {
        self.stale
    }

    pub(crate) fn mark_stale(&mut self, group: usize) {
        self.stale |= 1 << group;
    }

    pub(crate) fn sum_up(&mut self, group: usize, summary: Summary) {
        for (row, corner) in self.rows.iter_mut().zip(summary.corners) {
            row[group] = corner;
        }
        (self.any[group], self.all[group]) = (summary.any, summary.all);
        self.stale &= !(1 << group);
    }

    #[inline(always)]
    pub(crate) fn kinds(&self, group: usize) -> (u32, u32) {
        (self.any[group], self.all[group])
    }

    /// The four groups' boxes against the planes, a plane at a time. On each
    /// plane a box's far and near corners bound every one of its objects' far
    /// corners from above and below, and the sums are made in the same order
    /// as an object's, so rounding keeps those inequalities.
    #[inline(always)]
    pub(crate) fn sort(&self, frustum: &Frustum) -> Sorted {
        let zero = f32x4::splat(0.0);
        let corner = |rows: [crate::frustum::Row; 3]| rows.map(|row| f32x4::from_array(self.rows[row as usize]));
        let mut outside = mask32x4::splat(false);
        let mut crossing = [0; PLANES];
        for (plane, crossing) in frustum.planes.iter().zip(&mut crossing) {
            let [x, y, z] = corner(plane.far_rows());
            outside |= plane.sums(x, y, z).simd_lt(zero);
            let [x, y, z] = corner(plane.near_rows());
            // not `< 0`: only a sum known to be 0 or more spares the objects that plane
            *crossing = (!plane.sums(x, y, z).simd_ge(zero)).to_bitmask() as u8;
        }
        Sorted { outside: outside.to_bitmask() as u8, crossing }
    }
}
