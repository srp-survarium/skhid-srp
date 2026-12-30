//! Where things are, for finding the ones a camera or a light can see.
//!
//! The 0.26g renderer asks a loose octree for the models in a frustum, many
//! times a frame, by walking its nodes (`docs/notes/spatial-index.md`). This
//! is the same question answered from flat rooms laid out for the
//! processor's cache lines ([`Top`], [`Members`]): the boxes around groups of
//! 32 objects first, four groups a test, then the objects of the groups a
//! plane crosses, four objects a test, the objects in space order so those
//! boxes are small.
//!
//! - An object is found when no plane of the query has its box outside
//!   ([`Frustum::takes`]): every faster path gives exactly that answer for
//!   every object, with the same sums in the same order.
//! - The order objects are found in is the index's own. It changes when the
//!   index puts its objects in order; a caller that needs one sorts.
//! - Nothing here knows an address, a thread, a clock or an allocator: the
//!   host lends the rooms ([`Store`]) and names its objects by any `Copy`
//!   value. The patched game and a renderer of our own use the same code.

#![cfg_attr(not(any(test, feature = "alloc")), no_std)]
#![forbid(unsafe_code)]
// four floats an instruction without `unsafe`: core::arch's intrinsics cannot be called from safe
// code, and the tests of a plane are written lane by lane as the game's scalar code sums them
#![feature(portable_simd)]

mod frustum;
mod group;
mod index;

pub use frustum::{Corners, Frustum, PLANES, Plane, Side};
pub use group::{GROUP_SLOTS, Key, LANES, Members, TOP, Top};
pub use index::{Cursor, Dense, Full, Index, Ordered, Place, Rooms, Selection, Store};

/// Rooms on the heap, for a host that has one.
#[cfg(any(test, feature = "alloc"))]
pub struct HeapStore<T> {
    still: (Vec<Top>, Vec<Members<T>>),
    moving: (Vec<Top>, Vec<Members<T>>),
    places: Vec<Place>,
}

#[cfg(any(test, feature = "alloc"))]
impl<T: Copy> HeapStore<T> {
    /// Rooms for `objects` objects (rounded up to whole groups), an eighth
    /// of them held apart as moving.
    pub fn new(objects: usize) -> HeapStore<T> {
        let groups = objects.div_ceil(GROUP_SLOTS).max(1);
        let dense = |groups: usize| (vec![Top::default(); groups.div_ceil(TOP)], vec![Members::default(); groups]);
        HeapStore { still: dense(groups), moving: dense(groups.div_ceil(8)), places: vec![Place::default(); groups * GROUP_SLOTS] }
    }
}

#[cfg(any(test, feature = "alloc"))]
impl<T> Store<T> for HeapStore<T> {
    fn rooms(&mut self) -> Rooms<'_, T> {
        Rooms {
            still: Dense { tops: &mut self.still.0, members: &mut self.still.1 },
            moving: Dense { tops: &mut self.moving.0, members: &mut self.moving.1 },
            places: &mut self.places,
        }
    }
}

#[cfg(test)]
mod tests;
