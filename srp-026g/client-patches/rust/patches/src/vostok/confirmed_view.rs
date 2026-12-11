//! What patch 324 (`confirmed_view`, docs/notes/confirmed-view-trial.md)
//! reads of the world and keeps in it: a step's end (`core.ticked`), each
//! place's kit choices (the profile inputs its declared age rides in), and
//! the place's record in its player's state (`carry.save` / `carry.load`,
//! before the observer turn's record and patch 78's carry). Every field is
//! fields_026g.tsv's, every function engine_026g.tsv's.

use core::sync::atomic::{AtomicU32, Ordering};

use rewind::Record;

use super::carry_runtime::{self, PlayerSite};
use super::context::Context;
use super::hook::Thread;
use super::types::{GameTime, Place};
use super::world::{Player, read};
use crate::raw;

/// Nodes of a place's kit choices walked at most: more than its pool holds.
const KIT_CHOICES_WALKED: usize = 64;

/// The world core at `core.ticked`: atomic_tick has run a step's seven
/// delegate lists to [`CoreTick::time`] (the players moved, the bullets
/// ticked), and writes the time next; on the grid, tick_events saves that
/// point after it.
pub struct CoreTick<'t> {
    core: raw::CoreWorld,
    time: GameTime,
    thread: &'t Thread,
}

impl<'t> CoreTick<'t> {
    pub fn at(ctx: &'t Context<'_>) -> Option<CoreTick<'t>> {
        use raw::site::core_ticked as site;
        // SAFETY: the context is this site's: the core atomic_tick steps,
        // alive while it does, on its thread; EDI the step's time.
        let (core, time) = unsafe { (site::core(ctx)?, site::time(ctx)) };
        Some(CoreTick { core, time: GameTime(time), thread: ctx.thread() })
    }

    /// The time the step ends at.
    pub fn time(&self) -> GameTime {
        self.time
    }

    /// The world's event horizon, ms (500 on a client): a step this long before the newest one
    /// played is never played again.
    pub fn horizon(&self) -> u32 {
        // SAFETY: the core is alive for the hook; a plain word.
        unsafe { read(self.core.event_horizon()) }
    }

    /// Each place in the world (its bit of the active mask, the world's own
    /// state) and its current player, if it has one, to `f`.
    pub fn each_place(&self, mut f: impl FnMut(Place, Option<Player<'_>>)) {
        // SAFETY: the core is alive for the hook.
        let active = unsafe { read(self.core.active_places()) };
        for place in Place::all() {
            if active >> place.get() & 1 == 0 {
                continue;
            }
            f(place, active_player(self.core, place, self.thread));
        }
    }

    /// The place's newest kit choice at or before `at` (what its tick
    /// 0x321790 takes: the first from the newest end whose time is not
    /// after it, compared unsigned as there), its time and its byte.
    pub fn newest_kit_choice(&self, place: Place, at: GameTime) -> Option<(GameTime, u8)> {
        // SAFETY: the core's lists, a place's 480h bytes of them, its
        // nodes linked from the newest: alive for the hook (the network
        // thread inserts only between moves, on this thread).
        unsafe {
            let mut node = self.core.kit_choices()?.at(place.index()).newest();
            for _ in 0..KIT_CHOICES_WALKED {
                let this = node?;
                let time = read(this.time());
                if time <= at.0 {
                    return Some((GameTime(time), read(this.value())));
                }
                node = this.older();
            }
            None
        }
    }
}

/// The place's current player in `core` (core_active_player: a place in the
/// world, its current kit's player). The lookup adds a reference; it is
/// given back at once (the place holds its own), as NetworkClient::player
/// does.
fn active_player<'t>(core: raw::CoreWorld, place: Place, thread: &'t Thread) -> Option<Player<'t>> {
    let mut out = None;
    // SAFETY: the live core; the native lookup bounds the place by the
    // places' vector and the world's mask, and writes `out`.
    unsafe { raw::engine_core_active_player(Some(core), u32::from(place.get()), &mut out) };
    let this = out?;
    // SAFETY: a player, its reference count a u32 the game changes with
    // locked instructions.
    unsafe {
        let count = this.references();
        if AtomicU32::from_ptr(count).fetch_sub(1, Ordering::AcqRel) == 1 {
            raw::engine_release_object(Some(this), count);
            return None;
        }
    }
    Some(Player { this, thread })
}

/// The place of the player base_player::serialize writes at `carry.save`.
pub fn saved_place(ctx: &Context<'_>) -> Option<Place> {
    Place::new(u32::from(carry_runtime::player(ctx, PlayerSite::Save)?.place()))
}

/// The block after the player's last native field: its tag and the record's
/// bytes, with the game's byte writer (it grows the state as the carry's do).
pub fn write_record(ctx: &Context<'_>, record: &[u8; Record::SIZE]) {
    // SAFETY: base_player::serialize's epilogue, its live writer (EDI).
    let Some(writer) = (unsafe { raw::site::carry_save::writer(ctx) }) else { return };
    carry_runtime::write_bytes(writer, &[Record::TAG]);
    carry_runtime::write_bytes(writer, record);
}

/// What a loaded state holds where the block goes.
pub enum Loaded {
    /// No block: the next byte is another record's (the turn's, the carry's).
    Absent,
    /// The block's bytes after its tag; the reader is past them.
    Block([u8; Record::SIZE]),
    /// The tag, and fewer bytes after it than a record has; the reader is
    /// where it was.
    Cut,
}

/// The place of the player base_player::deserialize read at `carry.load`
/// (its last native field read, nothing of ours yet), and the block there.
pub fn loaded_record(ctx: &Context<'_>) -> Option<(Place, Loaded)> {
    let place = Place::new(u32::from(carry_runtime::player(ctx, PlayerSite::Load)?.place()))?;
    // SAFETY: base_player::deserialize's live reader (ESI).
    let reader = unsafe { raw::site::carry_load::reader(ctx) }?;
    if carry_runtime::peek(reader) != Some(Record::TAG) {
        return Some((place, Loaded::Absent));
    }
    let block = carry_runtime::read_bytes::<{ Record::SIZE + 1 }>(reader);
    Some((place, block.map_or(Loaded::Cut, |block| {
        let mut record = [0; Record::SIZE];
        record.copy_from_slice(&block[1..]);
        Loaded::Block(record)
    })))
}
