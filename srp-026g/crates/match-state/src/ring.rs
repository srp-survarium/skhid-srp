//! The worlds a game keeps: one for each tick of the last second, to play again from.
//!
//! A keep copies the world's live rows into a kept world's room, a restore copies them back
//! ([`Keep`]): no walk over objects, no field written by name. The rooms are the caller's memory,
//! given once.
//!
//! A kept world is found in one of two ways. A match whose every part is here keeps a world
//! under its time ([`Ring::keep`], [`Ring::restore`]). A game that still keeps states of its
//! own, with some parts of a world in them, gives each of those states a [`Room`] and keeps the
//! parts that are here in it ([`Ring::keep_part`], [`Ring::restore_part`]): a room then lives
//! exactly as long as the game's state does, whatever the game does with its states.
//!
//! Every column has a mark that says it was written since the world was last kept or restored
//! ([`Keep::changed`], cleared by [`Ring::keep`] and [`Ring::restore`]). A keep copies every
//! column today, marked or not. What copying only the marked ones needs is said at
//! [`Ring::keep`].

use core::mem::MaybeUninit;

use engine_math::GameTime;

use crate::bounds::KEPT;
use crate::column::Keep;
use crate::index;
use crate::world::{Part, Parts, World};

index! {
    /// One of the ring's rooms.
    pub struct Room(u8) < KEPT;
}

/// The room of one kept world.
pub struct Kept {
    /// The parts of a world that are kept here: none in a room nothing is kept in.
    held: Parts,
    world: World,
}


/// A part was asked of a room that has it not: nothing is kept there, or not that part.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotHeld {
    pub room: Room,
    pub part: Part,
}

/// The ring's room is smaller than [`KEPT`] worlds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooSmall {
    pub rooms: usize,
}

/// No world of that time is kept: it is older than the ring reaches, or was never played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotKept {
    pub time: GameTime,
}

/// The kept worlds, each by its time.
pub struct Ring<'a> {
    kept: &'a mut [Kept],
}

impl<'a> Ring<'a> {
    /// The bytes of the ring's room.
    pub const BYTES: usize = KEPT * size_of::<Kept>();

    /// A ring of nothing kept, in the first [`KEPT`] rooms of `room`.
    pub fn place(room: &'a mut [MaybeUninit<Kept>]) -> Result<Ring<'a>, TooSmall> {
        let rooms = room.len();
        let room = room.get_mut(..KEPT).ok_or(TooSmall { rooms })?;
        for each in room.iter_mut() {
            let kept = each.as_mut_ptr();
            // SAFETY: `each` is room for a `Kept`: its two fields are written once, where they lie.
            unsafe {
                (&raw mut (*kept).held).write(Parts::NONE);
                World::place(&mut *(&raw mut (*kept).world).cast::<MaybeUninit<World>>());
            }
        }
        // SAFETY: every element of `room` was written just above, and `MaybeUninit<Kept>` has
        // the layout of `Kept`.
        let kept = unsafe { &mut *(core::ptr::from_mut(room) as *mut [Kept]) };
        Ok(Ring { kept })
    }

    fn room_of(&self, time: GameTime) -> Option<usize> {
        self.kept.iter().position(|kept| !kept.held.is_empty() && *kept.world.time.get() == time)
    }

    /// Keeps `world` under its time. A world kept under that time before is replaced (a tick
    /// played again); with every room taken, the oldest goes.
    ///
    /// Every live row is copied. To copy only the columns marked changed, a room must hold the
    /// world of the tick before in every other column: so each column needs a ring of its own
    /// that advances only when it changes, and a kept world becomes one index a column. The
    /// marks are what that needs of the state; the rooms' layout is the rest.
    pub fn keep(&mut self, world: &mut World) {
        let time = *world.time.get();
        let room = self
            .room_of(time)
            .or_else(|| self.kept.iter().position(|kept| kept.held.is_empty()))
            .or_else(|| {
                // The oldest: the one furthest behind this world's time on the wrapping clock.
                (0..self.kept.len()).max_by_key(|&room| time.since(*self.kept[room].world.time.get()))
            });
        if let Some(kept) = room.and_then(|room| self.kept.get_mut(room)) {
            kept.world.keep_from(world);
            kept.held = Parts::ALL;
        }
        world.settle();
    }

    /// Keeps one part of `world`, which is at `time`, in `room`. A room that held a world of
    /// another time holds nothing of that one any more.
    pub fn keep_part(&mut self, room: Room, part: Part, time: GameTime, world: &mut World) {
        let Some(kept) = self.kept.get_mut(room.index()) else { return };
        if *kept.world.time.get() != time {
            kept.held = Parts::NONE;
            kept.world.time.set(time);
        }
        kept.world.keep_part(part, world);
        kept.held = kept.held.with(part);
        world.settle_part(part);
    }

    /// Makes one part of `world` what `room` keeps of it, and says the time of the room's world.
    pub fn restore_part(&self, room: Room, part: Part, world: &mut World) -> Result<GameTime, NotHeld> {
        let kept = self.part_of(room, part)?;
        world.keep_part(part, kept);
        Ok(*kept.time.get())
    }

    /// The world a room keeps `part` of: where that part's bytes are made of.
    pub fn part_of(&self, room: Room, part: Part) -> Result<&World, NotHeld> {
        self.kept
            .get(room.index())
            .filter(|kept| kept.held.has(part))
            .map(|kept| &kept.world)
            .ok_or(NotHeld { room, part })
    }

    /// The time of the world a room keeps something of.
    pub fn time_of(&self, room: Room) -> Option<GameTime> {
        self.kept.get(room.index()).filter(|kept| !kept.held.is_empty()).map(|kept| *kept.world.time.get())
    }

    /// Makes `world` the one kept under `time`.
    pub fn restore(&self, time: GameTime, world: &mut World) -> Result<(), NotKept> {
        world.keep_from(self.get(time).ok_or(NotKept { time })?);
        world.settle();
        Ok(())
    }

    /// The world kept under `time`: the one a hash or an upload is made of.
    pub fn get(&self, time: GameTime) -> Option<&World> {
        self.room_of(time).and_then(|room| self.kept.get(room)).map(|kept| &kept.world)
    }

    /// Forgets every world after `time`: what a load of an older world makes stale.
    pub fn forget_after(&mut self, time: GameTime) {
        for kept in self.kept.iter_mut() {
            if !kept.held.is_empty() && kept.world.time.get().since(time) > 0 {
                kept.held = Parts::NONE;
            }
        }
    }

    pub fn clear(&mut self) {
        self.kept.iter_mut().for_each(|kept| kept.held = Parts::NONE);
    }

    /// The times of the kept worlds, in no order.
    pub fn times(&self) -> impl Iterator<Item = GameTime> + '_ {
        self.kept.iter().filter(|kept| !kept.held.is_empty()).map(|kept| *kept.world.time.get())
    }

    /// The bytes a keep of `world` copies.
    pub fn keep_bytes(world: &World) -> usize {
        world.live_bytes()
    }
}
