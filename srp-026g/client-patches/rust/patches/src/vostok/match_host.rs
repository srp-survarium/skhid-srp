//! The state of a match that is Rust's (docs/PLAN-RUST-ENGINE.md, "The match's state in Rust: how"): one world of
//! `match-state`'s columns and the ring of kept ones, in a room the process gives when the first match begins and that every
//! later match uses again, empty.
//!
//! A world is rewritten part by part, so a kept world is in two places until the last part: the parts named in [`OURS`] are
//! columns here, kept and restored by copy; the others are bytes in the game's own kept state, written and read by its
//! objects. The game still decides which state it goes back to and when it makes one, so each of its states has a room of the
//! ring ([`Host::keep`]), which lives as long as that state: a room is found by the state it is of, never by a time.
//!
//! Who may do what:
//! - a part's own adapter (`bullet_manager` for the bullets) reads and writes its part of the live world, inside [`with`];
//! - the world's save keeps a part at its place in the game's order ([`Host::keep`]), its load restores it there
//!   ([`Host::restore`]): nothing else copies a world;
//! - where a world's bytes are made, a part is written from the kept world ([`Host::kept_and_room`]), never from the live
//!   one.
//!
//! Nothing of the game is called while the host is held: a hook that is reached from inside and asks for the host again
//! would stop the game (`Lock`). An adapter takes what it needs out, calls, and puts the answer back.

use core::mem::MaybeUninit;

use engine_math::GameTime;
use match_state::World;
use match_state::bounds::KEPT;
use match_state::bullets::MAX_BULLETS;
use match_state::ring::{Kept, Ring, Room};
use match_state::world::{Part, Parts};

use super::bullet_manager::Shells;
use super::hook::Thread;
use super::sync::Lock;
use crate::raw;

/// The parts of a world that are Rust's. The game's save and load pass over them; the ring keeps them. A part comes in here
/// with the change that puts its state on the columns, and nowhere else is it said whose a part is.
pub const OURS: Parts = Parts::NONE.with(Part::Bullets);

/// The most bytes the bullets of a kept world and what our patches write behind them take, as a world's bytes: where they
/// are put together for the game's writer (`MAX_BULLETS` bullets are 13,264 of them, the lamps and the fire 1,108 at most).
pub(super) const BYTES_ROOM: usize = 0x4000;

/// One of the game's kept states, by its address: compared, never read through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct StateId(u32);

impl StateId {
    pub(super) fn of(state: raw::HistoryItem) -> StateId {
        StateId(state.address())
    }
}

/// The room of a match's state, as the process gives it: zeros.
#[repr(C)]
struct Region {
    world: MaybeUninit<World>,
    kept: [MaybeUninit<Kept>; KEPT],
    /// The bullets' shells: what the game and our other patches read of a bullet in place.
    shells: [raw::BulletStorage; MAX_BULLETS],
    /// The record the game's writer of a kept state's bullets is handed in place of the state's own.
    item: raw::BulletsItemStorage,
    bytes: [u8; BYTES_ROOM],
}

/// The match's state, and what stands beside it for the game.
pub(super) struct Host {
    world: &'static mut World,
    ring: Ring<'static>,
    /// The game's kept state each room is of.
    states: [Option<StateId>; KEPT],
    pub(super) shells: Shells,
    /// The address of [`Region::item`].
    item: u32,
    bytes: &'static mut [u8; BYTES_ROOM],
}

static HOST: Lock<Option<Host>> = Lock::new(None);

/// The process's room for a match's state: asked for once.
fn place() -> Host {
    const MEM_COMMIT: u32 = 0x1000;
    const MEM_RESERVE: u32 = 0x2000;
    const PAGE_READWRITE: u32 = 0x04;
    let bytes = size_of::<Region>() as u32;
    // SAFETY: the exe's import: fresh pages of our own, zeroed, aligned to 64 KiB, or null.
    let base = unsafe { (raw::engine_virtual_alloc)(core::ptr::null_mut(), bytes, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE) };
    let region = base.cast::<Region>();
    assert!(!region.is_null(), "match host: the process has no room for a match's state");
    // SAFETY: `region` is room for a `Region`, zeroed, which nothing else has and nothing frees: each of its fields is
    // borrowed once, here, for as long as the process runs. Zeros are a `MaybeUninit`, a storage and bytes.
    unsafe {
        let world = World::place(&mut (*region).world);
        let ring = Ring::place(&mut (*region).kept).unwrap_or_else(|_| panic!("match host: a ring of {KEPT} rooms"));
        let shells = (&raw mut (*region).shells).cast::<raw::BulletStorage>();
        let shells = Shells::new(raw::BulletStorage::first(core::slice::from_raw_parts_mut(shells, MAX_BULLETS)));
        let item = (*region).item.handle().address();
        Host { world, ring, states: [None; KEPT], shells, item, bytes: &mut (*region).bytes }
    }
}

/// A match begins: its state is empty, in the room the first match asked for.
pub(super) fn begin(thread: &Thread) {
    HOST.with(thread, |host| host.get_or_insert_with(place).clear());
}

/// A match is over: nothing of it is kept.
pub(super) fn end(thread: &Thread) {
    HOST.with(thread, |host| {
        if let Some(host) = host {
            host.clear();
        }
    });
}

/// The match's state, for one use of it. Nothing of the game is called from `f`.
pub(super) fn with<R>(thread: &Thread, f: impl FnOnce(&mut Host) -> R) -> R {
    HOST.with(thread, |host| f(host.as_mut().expect("match host: a match's state before the match began")))
}

fn ours(part: Part) {
    assert!(OURS.has(part), "match host: the {} are the game's still", part.name());
}

impl Host {
    fn clear(&mut self) {
        self.world.clear();
        self.ring.clear();
        self.states = [None; KEPT];
        self.shells.clear();
    }

    /// The live bullets with their shells' list: the bullets' adapter's.
    pub(super) fn bullets(&mut self) -> (&mut match_state::bullets::State, &mut Shells) {
        (&mut self.world.bullets, &mut self.shells)
    }

    fn room_of(&self, state: StateId) -> Option<Room> {
        self.states.iter().position(|held| *held == Some(state)).and_then(Room::new)
    }

    /// The room a state is kept in from now on: its own, a free one, or the one whose world is the oldest. The game keeps
    /// as many states as the ring has rooms, and makes a new one of its oldest.
    fn room_for(&mut self, state: StateId, time: GameTime) -> Room {
        let room = self.room_of(state).or_else(|| self.states.iter().position(Option::is_none).and_then(Room::new));
        let room = room.unwrap_or_else(|| {
            let oldest = Room::all().max_by_key(|room| self.ring.time_of(*room).map_or(i32::MAX, |kept| time.since(kept)));
            oldest.expect("match host: a ring with rooms")
        });
        self.states[room.index()] = Some(state);
        room
    }

    /// Keeps a part of the live world, which is at `time`, with the game's kept state `state`: at the part's place in the
    /// order of a save.
    pub(super) fn keep(&mut self, part: Part, state: StateId, time: GameTime) {
        ours(part);
        let room = self.room_for(state, time);
        self.world.time.set(time);
        self.ring.keep_part(room, part, time, self.world);
    }

    /// Makes a part of the live world what was kept with `state`, a world of `time`: at the part's place in the order of a
    /// load.
    pub(super) fn restore(&mut self, part: Part, state: StateId, time: GameTime) {
        ours(part);
        let room = self.room_of(state);
        let kept = room.and_then(|room| self.ring.restore_part(room, part, self.world).ok());
        assert!(
            kept == Some(time),
            "match host: the game loads a state of {} ms whose {} were not kept ({:?})",
            time.0,
            part.name(),
            kept.map(|kept| kept.0),
        );
        self.world.time.set(time);
    }

    /// The world kept with `state` and the room its bytes are put together in.
    pub(super) fn kept_and_room(&mut self, part: Part, state: StateId) -> (&World, &mut [u8; BYTES_ROOM]) {
        ours(part);
        let room = self.room_of(state).and_then(|room| self.ring.part_of(room, part).ok());
        let kept = room.unwrap_or_else(|| panic!("match host: the bytes of a state whose {} were not kept", part.name()));
        (kept, self.bytes)
    }

    /// The record that stands for a kept state's bullets where the game writes them, and the room its bytes are in.
    pub(super) fn bullets_item(&mut self) -> (raw::BulletsItem, *const u8) {
        // SAFETY: the record is in the host's room, which lives as long as the process.
        let item = unsafe { raw::BulletsItem::at_address(self.item) }.expect("match host: its record");
        (item, self.bytes.as_ptr())
    }
}
