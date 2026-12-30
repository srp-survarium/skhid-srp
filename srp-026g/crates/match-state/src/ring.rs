//! The worlds a game keeps: one for each tick of the last second, to play again from.
//!
//! A keep copies the world's live rows into a kept world's room, a restore copies them back
//! ([`Keep`]): no walk over objects, no field written by name. The rooms are the caller's memory,
//! given once.
//!
//! Every column has a mark that says it was written since the world was last kept or restored
//! ([`Keep::changed`], cleared by [`Ring::keep`] and [`Ring::restore`]). A keep copies every
//! column today, marked or not. What copying only the marked ones needs is said at
//! [`Ring::keep`].

use core::mem::MaybeUninit;

use engine_math::GameTime;

use crate::bounds::KEPT;
use crate::column::Keep;
use crate::world::World;

/// The room of one kept world.
pub struct Kept {
    /// Whether a world is kept here.
    held: bool,
    world: World,
}

static NOTHING_KEPT: Kept = Kept { held: false, world: World::EMPTY };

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
            // SAFETY: `NOTHING_KEPT` is a valid `Kept` and `each` is room for one, apart from
            // the static; a `Kept` is a flag and a `World`, which has no `Drop` and no pointer
            // (`World::place`), so its bytes copied are a `Kept`.
            unsafe { core::ptr::copy_nonoverlapping(&raw const NOTHING_KEPT, each.as_mut_ptr(), 1) };
        }
        // SAFETY: every element of `room` was written just above, and `MaybeUninit<Kept>` has
        // the layout of `Kept`.
        let kept = unsafe { &mut *(core::ptr::from_mut(room) as *mut [Kept]) };
        Ok(Ring { kept })
    }

    fn room_of(&self, time: GameTime) -> Option<usize> {
        self.kept.iter().position(|kept| kept.held && *kept.world.time.get() == time)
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
            .or_else(|| self.kept.iter().position(|kept| !kept.held))
            .or_else(|| {
                // The oldest: the one furthest behind this world's time on the wrapping clock.
                (0..self.kept.len()).max_by_key(|&room| time.since(*self.kept[room].world.time.get()))
            });
        if let Some(kept) = room.and_then(|room| self.kept.get_mut(room)) {
            kept.world.keep_from(world);
            kept.held = true;
        }
        world.settle();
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
            if kept.held && kept.world.time.get().since(time) > 0 {
                kept.held = false;
            }
        }
    }

    pub fn clear(&mut self) {
        self.kept.iter_mut().for_each(|kept| kept.held = false);
    }

    /// The times of the kept worlds, in no order.
    pub fn times(&self) -> impl Iterator<Item = GameTime> + '_ {
        self.kept.iter().filter(|kept| kept.held).map(|kept| *kept.world.time.get())
    }

    /// The bytes a keep of `world` copies.
    pub fn keep_bytes(world: &World) -> usize {
        world.live_bytes()
    }
}
