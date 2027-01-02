//! The state of a match that is Rust's (docs/PLAN-RUST-ENGINE.md, "The match's state in Rust: how"): one world of
//! `match-state`'s columns, the ring of kept ones and the match's setup, in a room the process gives when the first match
//! begins and that every later match uses again, empty.
//!
//! A world is rewritten part by part, so a kept world is in two places until the last part: the parts named in [`OURS`] are
//! columns here, kept and restored by copy; the others are bytes in the game's own kept state, written and read by its
//! objects. The game still decides which state it goes back to and when it makes one, so each of its states has a room of the
//! ring ([`Host::keep`]), which lives as long as that state: a room is found by the state it is of, never by a time.
//!
//! When it is: from where a match is made ([`begin`], `match_core.made`) to where the game's world has unloaded it ([`end`],
//! `match_core.unloaded`), with what is fixed at its start read when it is ready ([`ready`], `match_core.insert`).
//!
//! Who may do what:
//! - a part's own adapter reads and writes its part of the live world, and nothing else of it, through the part's accessor
//!   ([`Host::bullets`], [`Host::heads`] and the others), inside [`with`]; the setup beside it is only read there;
//! - `match_setup` alone writes the setup ([`Host::setup`]);
//! - the world's save keeps a part at its place in the game's order ([`Host::keep`]), its load restores it there
//!   ([`Host::restore`]): nothing else copies a world;
//! - a world of another game is read where the game reads it ([`Host::receive`], `world_load.read`): each part that is
//!   ours from its bytes, by `match-state`'s reader of that part, into a room of the ring like any kept one. Its load is
//!   then the same copy;
//! - where a world's bytes are made, a part is written from the kept world ([`Host::kept_and_room`]), never from the live
//!   one;
//! - a player's head is the first part of its state, and the state's own bytes are the items and the rest: where a world
//!   of another game is read into a state, the head's bytes are taken out of the state's ([`Host::head_read`]), so that a
//!   state holds no head, whoever made it.
//!
//! What a load works out of a kept state and of nothing else is kept with the state's room too ([`Derived`]): no byte
//! of a world, good for exactly the state it was made of, and gone when that state is kept anew or comes of another
//! game's bytes. A load of the same state again takes it from there (every drawn frame loads the newest kept state).
//!
//! Nothing of the game is called while the host is held: a hook that is reached from inside and asks for the host again
//! would stop the game (`Lock`). An adapter takes what it needs out, calls, and puts the answer back.

use core::mem::MaybeUninit;

use engine_math::GameTime;
use match_state::bounds::{KEPT, PLACES};
use match_state::bullets::MAX_BULLETS;
use match_state::ring::{Kept, Ring, Room};
use match_state::setup::{ALL_GUNS, GunIx};
use match_state::world::{Part, Parts};
use match_state::error::DecodeError;
use match_state::{Setup, World, anim, bullets, effects, objects, players, rules, statistics};
use srp_validate::world::{Context, Frame};

use super::bullet_manager::Shells;
use super::hook::Thread;
use super::sync::Lock;
use crate::raw;

/// The parts of a world that are Rust's. The game's save and load pass over them; the ring keeps them. A part comes in here
/// with the change that puts its state on the columns, and nowhere else is it said whose a part is.
pub const OURS: Parts = Parts::NONE.with(Part::Heads).with(Part::Bullets);

/// The most bytes the bullets of a kept world and what our patches write behind them take, as a world's bytes: where they
/// are put together for the game's writer (`MAX_BULLETS` bullets are 13,264 of them, the lamps and the fire 1,108 at most).
/// A player's state, its head before what the game's state keeps of it, is put together there too: 1000h bytes at most
/// behind a head of under 400h.
pub(super) const BYTES_ROOM: usize = 0x4000;

/// One of the game's kept states, by its address: compared, never read through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct StateId(u32);

impl StateId {
    pub(super) fn of(state: raw::HistoryItem) -> StateId {
        StateId(state.address())
    }
}

/// A state the game loads: one it kept itself, or the one it read a world of another game into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Loaded {
    Kept(StateId),
    Read(StateId),
}

impl Loaded {
    /// # Safety
    /// `state` is a live kept state.
    pub(super) unsafe fn of(state: raw::HistoryItem) -> Loaded {
        // SAFETY: the caller's.
        match unsafe { super::world::read(state.resolves()) } {
            0 => Loaded::Kept(StateId::of(state)),
            _ => Loaded::Read(StateId::of(state)),
        }
    }
}

/// What a load restored a part from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Restored {
    /// What was kept with the state.
    Kept,
    /// What another game's bytes say, read where the world was and not handed to the part's adapter before: a part that
    /// binds what it read to this game's things does it now, and keeps the part again ([`Host::keep`]).
    Read,
}

/// What a load makes of a kept state and of nothing else, by place: kept beside the state's rows, so that the next load
/// of the same state does not work it out again.
#[derive(Clone, Copy)]
pub(super) struct Derived {
    /// A place's eye (`base_player` +44Ch: its head's bone at the state's time, by where it stands), once a load of
    /// the state made it (`player_kept::head`).
    pub(super) eyes: [Option<[f32; 16]>; PLACES],
}

impl Derived {
    const NONE: Derived = Derived { eyes: [None; PLACES] };
}

/// The room of a match's state, as the process gives it: zeros.
#[repr(C)]
struct Region {
    world: MaybeUninit<World>,
    /// A world of another game, from where it is read to where the game loads the state it read it into.
    received: MaybeUninit<World>,
    setup: MaybeUninit<Setup>,
    kept: [MaybeUninit<Kept>; KEPT],
    /// What loads made of each room's state.
    derived: [MaybeUninit<Derived>; KEPT],
    /// The bullets' shells: what the game and our other patches read of a bullet in place.
    shells: [raw::BulletStorage; MAX_BULLETS],
    /// The record the game's writer of a kept state's bullets is handed in place of the state's own.
    item: raw::BulletsItemStorage,
    /// The record the game's writer of a kept state's player is handed in place of the state's own.
    player: raw::SavedPlaceStorage,
    bytes: [u8; BYTES_ROOM],
}

/// A live gun of each of the match's guns, by its address: what a bullet's shell names of the game for who reads it
/// there. No part of the match's state: each game has its own, noted where a gun is met and forgotten where it is
/// destroyed.
pub(super) struct LiveGuns([Option<u32>; ALL_GUNS]);

impl LiveGuns {
    pub(super) fn note(&mut self, gun: GunIx, live: raw::Weapon) {
        self.0[gun.index()] = Some(live.address());
    }

    pub(super) fn of(&self, gun: GunIx) -> Option<raw::Weapon> {
        // SAFETY: the address of a gun that was live when it was noted, and that is forgotten here when it is destroyed.
        self.0[gun.index()].and_then(|address| unsafe { raw::Weapon::at_address(address) })
    }

    /// The gun at an address is destroyed.
    fn forget(&mut self, address: u32) {
        for live in self.0.iter_mut().filter(|live| **live == Some(address)) {
            *live = None;
        }
    }
}

/// The bullets' rows with what stands beside them: the bullets' adapter's.
pub(super) struct Bullets<'a> {
    pub(super) state: &'a mut bullets::State,
    pub(super) shells: &'a mut Shells,
    pub(super) setup: &'a Setup,
    pub(super) guns: &'a mut LiveGuns,
}

/// The match's state, and what stands beside it for the game.
pub(super) struct Host {
    world: &'static mut World,
    setup: &'static mut Setup,
    received: &'static mut World,
    /// The time of the world in `received`, until the game loads the state it read it into.
    waits: Option<GameTime>,
    /// How many bytes the head takes of each place's state in the world read last, as its bytes came.
    heads_read: [Option<u16>; PLACES],
    /// The state the world read last was read into, and the parts of it no adapter was handed yet.
    as_read: Option<(StateId, Parts)>,
    ring: Ring<'static>,
    /// The game's kept state each room is of.
    states: [Option<StateId>; KEPT],
    derived: &'static mut [Derived; KEPT],
    /// The state the world's load is at work on, from its first part to its last.
    loading: Option<Loaded>,
    shells: Shells,
    guns: LiveGuns,
    /// The address of [`Region::item`].
    item: u32,
    /// The address of [`Region::player`].
    player: u32,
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
        let received = World::place(&mut (*region).received);
        let setup = Setup::place(&mut (*region).setup);
        let ring = Ring::place(&mut (*region).kept).unwrap_or_else(|_| panic!("match host: a ring of {KEPT} rooms"));
        let shells = (&raw mut (*region).shells).cast::<raw::BulletStorage>();
        let shells = Shells::new(raw::BulletStorage::first(core::slice::from_raw_parts_mut(shells, MAX_BULLETS)));
        let item = (*region).item.handle().address();
        let player = (*region).player.handle().address();
        for derived in (&mut (*region).derived).iter_mut() {
            derived.write(Derived::NONE);
        }
        Host {
            world,
            setup,
            received,
            waits: None,
            heads_read: [None; PLACES],
            as_read: None,
            ring,
            states: [None; KEPT],
            derived: &mut *(&raw mut (*region).derived).cast::<[Derived; KEPT]>(),
            loading: None,
            shells,
            guns: LiveGuns([None; ALL_GUNS]),
            item,
            player,
            bytes: &mut (*region).bytes,
        }
    }
}

/// A match is made: its state is empty, in the room the first match asked for.
pub(super) fn begin(thread: &Thread) {
    HOST.with(thread, |host| host.get_or_insert_with(place).clear());
}

/// A match is unloaded: nothing of it is kept. Each part let go of what it had of the game before (the bullets where the
/// game forgets them, `bullets.forget`).
pub(super) fn end(thread: &Thread) {
    HOST.with(thread, |host| {
        if let Some(host) = host {
            host.clear();
        }
    });
}

/// The match's state, for one use of it. Nothing of the game is called from `f`.
pub(super) fn with<R>(thread: &Thread, f: impl FnOnce(&mut Host) -> R) -> R {
    HOST.with(thread, |host| f(host.as_mut().expect("match host: a match's state before the match was made")))
}

/// A gun of the game is destroyed: no bullet's shell is handed it from now on.
pub(super) fn gun_destroyed(thread: &Thread, address: u32) {
    HOST.with(thread, |host| {
        if let Some(host) = host {
            host.guns.forget(address);
        }
    });
}

fn ours(part: Part) {
    assert!(OURS.has(part), "match host: the {} are the game's still", part.name());
}

/// The accessors of the parts whose adapters take their rows and the setup alone.
macro_rules! parts {
    ($($(#[$doc:meta])* $name:ident: $state:ty,)+) => {
        // Each is its part's lane's to use; until then nothing calls it.
        #[allow(dead_code)]
        impl Host {$(
            $(#[$doc])*
            pub(super) fn $name(&mut self) -> (&mut $state, &Setup) {
                (&mut self.world.$name, self.setup)
            }
        )+}
    };
}

parts! {
    /// A player's state to the end of its inventory's header, every place's: the players' adapter's (`player_state`).
    heads: players::head::State,
    /// The kits' items and the guns' state: the players' adapter's.
    items: players::items::State,
    /// The bodies and what a player's state has after the items: the players' adapter's.
    rest: players::rest::State,
    /// The players' animation trees: the trees' adapter's.
    trees: anim::Trees,
    /// What each place did: the statistics' adapter's (`match_statistics`).
    statistics: statistics::State,
    /// The things of the map: their adapter's (`world_things`).
    objects: objects::State,
    /// The rules' state: the rules' adapter's (`match_rules`).
    rules: rules::State,
    /// The effects that are no player's: their adapter's.
    effects: effects::State,
}

impl Host {
    fn clear(&mut self) {
        self.world.clear();
        self.received.clear();
        self.setup.clear();
        self.waits = None;
        self.heads_read = [None; PLACES];
        self.as_read = None;
        self.ring.clear();
        self.states = [None; KEPT];
        self.derived.fill(Derived::NONE);
        self.loading = None;
        self.shells.clear();
        self.guns = LiveGuns([None; ALL_GUNS]);
    }

    /// The live bullets with their shells, the setup they fly by and the guns their shells name: the bullets' adapter's
    /// (`bullet_manager`).
    pub(super) fn bullets(&mut self) -> Bullets<'_> {
        Bullets { state: &mut self.world.bullets, shells: &mut self.shells, setup: self.setup, guns: &mut self.guns }
    }

    /// The match's setup, to write: `match_setup`'s alone, at the match's start and where a gun is first met.
    pub(super) fn setup(&mut self) -> &mut Setup {
        self.setup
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
        // the state is what the world is now: what loads made of what it was before is of no state any more
        self.derived[room.index()] = Derived::NONE;
        // and the part is what this game made of it, no more what another game's bytes said
        if let Some((read, parts)) = &mut self.as_read
            && *read == state
        {
            *parts = parts.without(part);
        }
        self.world.time.set(time);
        self.ring.keep_part(room, part, time, self.world);
    }

    /// The world's load begins on a state, or is through with it.
    pub(super) fn loads(&mut self, state: Option<Loaded>) {
        self.loading = state;
    }

    /// What loads made of the state the world's load is at work on, a world of `time`: to take from or to add to. None
    /// when no load is at work, when the state is one of another game's world (its room is given it only where its
    /// first part of ours is restored, so what a room held under its address before is not its own), or when no room
    /// keeps a world of that time for it.
    pub(super) fn derived_of_load(&mut self, time: GameTime) -> Option<&mut Derived> {
        let Some(Loaded::Kept(state)) = self.loading else { return None };
        let room = self.room_of(state).filter(|room| self.ring.time_of(*room) == Some(time))?;
        Some(&mut self.derived[room.index()])
    }

    /// Reads each part that is ours of another game's world, from its bytes into the room such a world is read into.
    fn read(&mut self, frame: &Frame<'_>, context: &Context<'_>) -> Result<(), DecodeError> {
        // Each part's reader is named by itself, and only where the part is ours: the game has no reader of a part that
        // is its own still (the nine together are some 90 KB of the arena).
        macro_rules! read {
            ($($part:ident: $reader:ident,)+) => {$(
                if const { OURS.has(Part::$part) } {
                    match_state::wire::part::$reader(frame, context, self.received)?;
                }
            )+};
        }
        read! {
            Heads: heads,
            Items: items,
            Rest: rest,
            Trees: trees,
            Bullets: bullets,
            Statistics: statistics,
            Objects: objects,
            Rules: rules,
            Effects: effects,
        }
        Ok(())
    }

    /// Whether the parts that are ours read of a world the game was sent: the world's check asks it (patch 87,
    /// `world_check`), with the reader [`Host::receive`] has, so every world that passes the check is one it reads.
    pub(super) fn reads(&mut self, frame: &Frame<'_>, context: &Context<'_>) -> Result<(), DecodeError> {
        // what this reads lies where a world that was read waits for its load: none waits while one is checked
        self.waits = None;
        self.read(frame, context)
    }

    /// Reads a world of another game, where the game reads it: each part that is ours, from its bytes into the room that
    /// waits for the state the game reads this world into. `frame` is the world as the check passed it, `context` what it
    /// was checked with (`world_check::read_with`: the one place it is made).
    pub(super) fn receive(&mut self, frame: &Frame<'_>, context: &Context<'_>) {
        if let Err(error) = self.read(frame, context) {
            panic!("match host: a world of {} ms that passed its check is not read: {error:?}", context.time);
        }
        self.heads_read = [None; PLACES];
        if const { OURS.has(Part::Heads) } {
            // where each place's items begin in its state's bytes: as far as the head's reader came
            for block in frame.blocks() {
                let items = context.profiles.and_then(|profiles| profiles.get(usize::from(block.place))).map(|profile| profile.items);
                let head = items.and_then(|items| match_state::wire::head_len(block.state, items, context.artefacts));
                let (Some(head), Some(read)) = (head, self.heads_read.get_mut(usize::from(block.place))) else {
                    panic!("match host: the head of place {} of a world of {} ms has no end", block.place, context.time);
                };
                *read = u16::try_from(head).ok();
            }
        }
        self.waits = Some(GameTime(context.time));
    }

    /// How many bytes the head takes of a place's state in the world read last, as its bytes came: taken once, by who
    /// takes them out of the state the world is read into (`player_rows::read`).
    pub(super) fn head_read(&mut self, place: usize) -> Option<usize> {
        self.heads_read.get_mut(place)?.take().map(usize::from)
    }

    /// Makes a part of the live world what the state `from`, a world of `time`, has of it: at the part's place in the
    /// order of a load. Of a state the game read a world of another game into, that is what [`Host::receive`] read: the
    /// first part asked gives every part of ours the state's room, and the state is a kept one from then on; each part
    /// is said to be as read the first time it is asked.
    pub(super) fn restore(&mut self, part: Part, from: Loaded, time: GameTime) -> Restored {
        ours(part);
        let state = match from {
            Loaded::Read(state) if self.waits.is_some() => {
                assert!(
                    self.waits == Some(time),
                    "match host: the game loads the world it read of {} ms, and the one read last is of {:?}",
                    time.0,
                    self.waits.map(|waits| waits.0),
                );
                self.waits = None;
                let room = self.room_for(state, time);
                self.derived[room.index()] = Derived::NONE;
                for part in OURS.iter() {
                    self.ring.keep_part(room, part, time, self.received);
                }
                self.as_read = Some((state, OURS));
                state
            }
            Loaded::Read(state) | Loaded::Kept(state) => state,
        };
        let restored = match &mut self.as_read {
            Some((read, parts)) if *read == state && parts.has(part) => {
                *parts = parts.without(part);
                Restored::Read
            }
            _ => Restored::Kept,
        };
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
        restored
    }

    /// The world kept with `state` and the room its bytes are put together in.
    pub(super) fn kept_and_room(&mut self, part: Part, state: StateId) -> (&World, &mut [u8; BYTES_ROOM]) {
        ours(part);
        let room = self.room_of(state).and_then(|room| self.ring.part_of(room, part).ok());
        let kept = room.unwrap_or_else(|| panic!("match host: the bytes of a state whose {} were not kept", part.name()));
        (kept, self.bytes)
    }

    /// The record that stands for a place of a kept state where the game writes its player's state, and the room its
    /// bytes are in.
    pub(super) fn player_record(&mut self) -> (raw::SavedPlace, *const u8) {
        // SAFETY: the record is in the host's room, which lives as long as the process.
        let record = unsafe { raw::SavedPlace::at_address(self.player) }.expect("match host: its record");
        (record, self.bytes.as_ptr())
    }

    /// The record that stands for a kept state's bullets where the game writes them, and the room its bytes are in.
    pub(super) fn bullets_item(&mut self) -> (raw::BulletsItem, *const u8) {
        // SAFETY: the record is in the host's room, which lives as long as the process.
        let item = unsafe { raw::BulletsItem::at_address(self.item) }.expect("match host: its record");
        (item, self.bytes.as_ptr())
    }
}
