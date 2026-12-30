//! A world: the whole state of a match at one time, every column of it.

use core::mem::MaybeUninit;

use engine_math::GameTime;

use crate::bounds::PLACES;
use crate::column::{Cell, ColumnInfo, Each, Keep};
use crate::id::PlaceSet;
use crate::{anim, bullets, effects, group, objects, players, rules, statistics};

group! {
    /// The state of a match at one time. Its parts are the parts of a world on the wire, in
    /// the wire's order; what each holds is in its module.
    pub struct World {
        /// The world's time: on the wire it stands before the body, and in the body's bullets
        /// and its time limit.
        pub time: Cell<GameTime> = Cell::EMPTY,
        /// The places in the match now: the body's mask. A place's rows mean something only
        /// while it is in here.
        pub places: Cell<PlaceSet> = Cell::EMPTY,
        pub heads: players::head::State = players::head::State::EMPTY,
        pub items: players::items::State = players::items::State::EMPTY,
        pub rest: players::rest::State = players::rest::State::EMPTY,
        pub trees: anim::Trees = Each::of([anim::Tree::EMPTY; PLACES]),
        pub bullets: bullets::State = bullets::State::EMPTY,
        pub statistics: statistics::State = statistics::State::EMPTY,
        pub objects: objects::State = objects::State::EMPTY,
        pub rules: rules::State = rules::State::EMPTY,
        pub effects: effects::State = effects::State::EMPTY,
    }
}

/// The world nothing was written to: what a room is made before its first use, read from here
/// and never built on a stack (a world is some hundred kilobytes; the game's threads have less
/// stack to spare than that).
static EMPTY: World = World::EMPTY;

const _: () = assert!(!core::mem::needs_drop::<World>());

impl World {
    /// The bytes of a world's room: every column at its bound.
    pub const BYTES: usize = size_of::<World>();

    /// Makes `room` an empty world. The caller's memory, once: nothing here allocates.
    pub fn place(room: &mut MaybeUninit<World>) -> &mut World {
        // SAFETY: `EMPTY` is a valid `World` and `room` is room for one, not overlapping a
        // static. A `World` is columns of `Row`s (each `Copy`), lengths and flags, with no
        // `Drop` (asserted above) and no pointer, so its bytes copied are a `World`.
        unsafe { core::ptr::copy_nonoverlapping(&raw const EMPTY, room.as_mut_ptr(), 1) };
        // SAFETY: written just above.
        unsafe { room.assume_init_mut() }
    }

    /// Makes this the empty world again.
    pub fn clear(&mut self) {
        self.keep_from(&EMPTY);
    }

    /// Each column of a world: its table, its row's size and alignment, its bound.
    pub fn columns(to: &mut dyn FnMut(ColumnInfo)) {
        <World as Keep>::describe(to);
    }
}

impl PartialEq for World {
    /// The same state: every live row equal. What a column holds past its table's length, and
    /// whether it was written since it was last kept, is no part of the state.
    fn eq(&self, other: &Self) -> bool {
        self.same(other)
    }
}
