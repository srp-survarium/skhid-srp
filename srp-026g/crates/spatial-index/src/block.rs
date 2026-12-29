//! The index's rooms: four objects to a block, eight blocks to a group.

use core::num::NonZeroU32;

use crate::frustum::{Corners, Frustum, PLANES};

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

/// The objects of a block.
pub const LANES: usize = 4;
/// The blocks a group's box is around.
pub const GROUP: usize = 8;
/// The objects of a group: a bit each in its masks.
pub const GROUP_SLOTS: usize = GROUP * LANES;
const _: () = assert!(GROUP_SLOTS == u32::BITS as usize);

/// Four objects: their boxes' floats lane by lane (a row a coordinate), their
/// type bits (0 for an empty lane: no mask takes it), the objects and their keys.
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug)]
pub struct Block<T> {
    corners: [[f32; LANES]; 6],
    kinds: [u32; LANES],
    objects: [Option<T>; LANES],
    keys: [Option<Key>; LANES],
}

impl<T> Default for Block<T> {
    fn default() -> Self {
        Block { corners: [[0.0; LANES]; 6], kinds: [0; LANES], objects: [const { None }; LANES], keys: [None; LANES] }
    }
}

/// What a lane holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Held<T> {
    pub object: T,
    pub key: Key,
    pub corners: Corners,
    pub kinds: u32,
}

impl<T: Copy> Block<T> {
    pub(crate) fn held(&self, lane: usize) -> Option<Held<T>> {
        Some(Held {
            object: self.objects[lane]?,
            key: self.keys[lane]?,
            corners: core::array::from_fn(|row| self.corners[row][lane]),
            kinds: self.kinds[lane],
        })
    }

    pub(crate) fn put(&mut self, lane: usize, held: Option<Held<T>>) {
        match held {
            Some(held) => {
                for (row, corner) in self.corners.iter_mut().zip(held.corners) {
                    row[lane] = corner;
                }
                self.kinds[lane] = held.kinds;
                self.objects[lane] = Some(held.object);
                self.keys[lane] = Some(held.key);
            }
            None => {
                for row in &mut self.corners {
                    row[lane] = 0.0;
                }
                self.kinds[lane] = 0;
                self.objects[lane] = None;
                self.keys[lane] = None;
            }
        }
    }

    pub(crate) fn object(&self, lane: usize) -> Option<T> {
        self.objects[lane]
    }

    /// The type bits any of its objects has, and those all of them have
    /// (every bit for a block with none).
    pub(crate) fn kinds(&self) -> (u32, u32) {
        let (mut any, mut all) = (0, u32::MAX);
        for lane in 0..LANES {
            if self.objects[lane].is_some() {
                any |= self.kinds[lane];
                all &= self.kinds[lane];
            }
        }
        (any, all)
    }

    /// The lanes whose type bits share one with `mask`, as bits.
    #[inline(always)]
    pub(crate) fn of_kinds(&self, mask: u32) -> u32 {
        let mut bits = 0;
        for lane in 0..LANES {
            bits |= u32::from(self.kinds[lane] & mask != 0) << lane;
        }
        bits
    }

    /// The lanes none of the planes in `tested` (a bit a plane) has outside,
    /// as bits. Each lane's sum is the one [`Frustum::takes`] makes for that
    /// object alone: the same operations in the same order, four at a time.
    #[inline(always)]
    pub(crate) fn inside(&self, frustum: &Frustum, tested: u8) -> u32 {
        let mut outside = [0u32; LANES];
        let mut left = tested & ALL_PLANES;
        while left != 0 {
            let plane = &frustum.planes[left.trailing_zeros() as usize % PLANES];
            left &= left - 1;
            let [x, y, z] = plane.far_rows();
            let (x, y, z) = (&self.corners[x as usize], &self.corners[y as usize], &self.corners[z as usize]);
            for lane in 0..LANES {
                outside[lane] |= u32::from(plane.sum(x[lane], y[lane], z[lane]) < 0.0);
            }
        }
        let mut bits = 0;
        for lane in 0..LANES {
            bits |= u32::from(outside[lane] == 0) << lane;
        }
        bits
    }
}

/// Every plane, as [`Block::inside`]'s `tested`.
pub(crate) const ALL_PLANES: u8 = (1 << PLANES) - 1;

/// What a query needs to know of a group before it looks at its objects.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Summary {
    pub bounds: Bounds,
    /// The type bits any of its objects has.
    pub any: u32,
    /// The type bits every one of them has.
    pub all: u32,
}

impl Summary {
    pub(crate) fn of<T: Copy>(blocks: &[Block<T>]) -> Summary {
        let (any, all) = blocks.iter().map(Block::kinds).fold((0, u32::MAX), |(any, all), (a, b)| (any | a, all & b));
        Summary { bounds: Bounds::around(blocks), any, all }
    }
}

/// A group's summary and its objects' marks, a bit an object.
#[derive(Clone, Copy, Debug, Default)]
pub struct Group {
    /// None after its objects changed: made again by the next query that needs it.
    pub(crate) summary: Option<Summary>,
    /// The objects marked moved, until the frame's reset.
    pub(crate) moved: u32,
    /// The objects updated during the count running (the index's, of which objects move).
    pub(crate) stirred: u32,
}

/// Only finite, ordered corners can prove that a plane takes or rejects the
/// entire group. An unbounded group still has its per-lane tests.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Bounds {
    Finite(Corners),
    Unbounded,
}

/// What a query's planes make of a group's box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Coverage {
    /// A plane has the whole box outside: none of its objects is found.
    Outside,
    /// Every plane has the whole box inside: all of them are.
    Whole,
    /// Its objects are tested, against these planes only (a bit a plane):
    /// the others have the whole box inside.
    Crossing(u8),
}

impl Bounds {
    /// The box around the blocks' objects. An empty lane has zero corners:
    /// counting the origin in can only widen the box.
    pub(crate) fn around<T>(blocks: &[Block<T>]) -> Bounds {
        let mut corners = [0.0; 6];
        for axis in 0..3 {
            let (mut lo, mut hi) = ([f32::INFINITY; LANES], [f32::NEG_INFINITY; LANES]);
            let mut disordered = 0u32;
            for block in blocks {
                let (min, max) = (&block.corners[axis], &block.corners[axis + 3]);
                for lane in 0..LANES {
                    // not `min > max`: one that is not a number is disordered too
                    disordered |= u32::from(!(min[lane] <= max[lane]));
                    lo[lane] = if min[lane] < lo[lane] { min[lane] } else { lo[lane] };
                    hi[lane] = if max[lane] > hi[lane] { max[lane] } else { hi[lane] };
                }
            }
            if disordered != 0 {
                return Bounds::Unbounded;
            }
            let least = lo.into_iter().fold(f32::INFINITY, f32::min);
            let greatest = hi.into_iter().fold(f32::NEG_INFINITY, f32::max);
            // A zero normal component times an infinite coordinate is not a number.
            if !least.is_finite() || !greatest.is_finite() {
                return Bounds::Unbounded;
            }
            (corners[axis], corners[axis + 3]) = (least, greatest);
        }
        Bounds::Finite(corners)
    }

    /// On each plane the box's far and near corners bound every object's far
    /// corner from above and below, and the sums are made in the same order
    /// as an object's, so rounding keeps those inequalities.
    #[inline(always)]
    pub(crate) fn coverage(&self, frustum: &Frustum) -> Coverage {
        let Bounds::Finite(corners) = self else { return Coverage::Crossing(ALL_PLANES) };
        let mut crossing = 0;
        for (index, plane) in frustum.planes.iter().enumerate() {
            if plane.far_distance(corners) < 0.0 {
                return Coverage::Outside;
            }
            // not `< 0.0`: only a sum known to be 0 or more spares the objects that plane
            if !(plane.near_distance(corners) >= 0.0) {
                crossing |= 1 << index;
            }
        }
        if crossing == 0 { Coverage::Whole } else { Coverage::Crossing(crossing) }
    }
}
