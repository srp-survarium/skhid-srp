//! Patch 182: a streamed texture that wants a size whose pool slots are all taken gets a new
//! slot of that size, while the slots made so stay within [`GROWN_BUDGET`] and the pool and the
//! device can take one (`NoSlot::grow`); otherwise it takes the largest smaller size that has a
//! free slot (client_patch.md 3.99).
//!
//! The pools are a fixed table of slots per size (60 of 2048x2048 BC1, 30 of BC3, 120 of
//! 1024x1024, ...; `vostok::texture_pool`), whatever the video memory. Stock, a request for a
//! size whose slots are all taken is cancelled, so the texture keeps the mips it has, however
//! few (often the small ones it was loaded with), until a slot of exactly that size frees: a
//! surface stays blurred while other textures hold every slot of its size. Some sizes have few:
//! 30 of 2048x2048 BC3, which a map such as Cologne fills with its own, 10 of 512x256 BC1, which
//! the players' boots, helmets and torsos fill. A request now makes its slot as a load with no
//! slot left does (texture_pool::take), and asks again at the next batch when it took a smaller
//! one. A texture that wants fewer mips goes on as stock.
//!
//! With `SKHID_TEXTURE_STREAMING_LOG=on` (read once) each such request is logged, once a texture
//! while what it wants and gets stays the same: the texture, the sizes, its pool's slots and
//! whose textures fill them (the scene's, or textures still alive that no scene streams).

#![forbid(unsafe_code)]

use crate::vostok::log::{Piece, Piece::*, parts};
use crate::vostok::texture_pool::{Batch, Level, NoSlot, Pool, PoolRef, Want};
use core::sync::atomic::{AtomicU8, AtomicU64, Ordering};

use crate::vostok::{Context, Flow, GameCell, Lock, NoExit, TexturePoolOnNoSlotExit, Thread};

/// The sizes a request may take instead of `wanted`, largest first: each above `resident`.
fn smaller_levels(resident: Level, wanted: Level) -> impl Iterator<Item = Level> {
    (1..wanted.mips.saturating_sub(resident.mips)).filter_map(move |steps| wanted.smaller(steps))
}

/// process_streaming at a request whose size has no free slot (`streaming.no_slot`).
pub fn on_no_slot(ctx: &mut Context<'_>) -> Flow<TexturePoolOnNoSlotExit> {
    let Some(mut request) = NoSlot::at_site(ctx) else {
        return Flow::Continue;
    };
    let thread = ctx.thread();
    let want = request.want();
    let grown = GROWN.load(Ordering::Relaxed);
    let more = want.wanted.mips > want.resident.mips;
    let lobby = lobby_mode();
    let outcome = match slot_bytes(want.wanted, want.format) {
        // the lobby's own slots, let go at a match's connect
        Some(bytes) if more && lobby == Lobby::Grow && lobby_grown() + bytes <= LOBBY_BUDGET && request.grow(want.wanted) => {
            note_lobby_slot(thread, request.pool_ref(want.wanted), bytes);
            Outcome::Grew
        }
        // the lobby's slots are being let go: nothing grows meanwhile (they must stay the last)
        Some(_) if lobby == Lobby::Release => match smaller_levels(want.resident, want.wanted).find(|&level| request.take(level)) {
            Some(level) => Outcome::Took(level),
            None => Outcome::Stays,
        },
        Some(bytes) if more && grown + bytes <= GROWN_BUDGET && request.grow(want.wanted) => {
            GROWN.store(grown + bytes, Ordering::Relaxed);
            Outcome::Grew
        }
        _ => match smaller_levels(want.resident, want.wanted).find(|&level| request.take(level)) {
            Some(level) => Outcome::Took(level),
            None => Outcome::Stays,
        },
    };
    if log_on(thread) {
        report(thread, &request, want, outcome, GROWN.load(Ordering::Relaxed));
    }
    match outcome {
        Outcome::Grew | Outcome::Took(_) => Flow::Exit(TexturePoolOnNoSlotExit::Next),
        Outcome::Stays => Flow::Continue,
    }
}

/// The video memory the slots made for requests may take in all, for the game's life (they
/// stay in their pools for any texture of their size, as the table's do), and only while the
/// table is at full size: a card that holds it and 60 MB more (vostok::texture_pool). The
/// camouflage a game bakes holds big slots of the table at full size, outside the streaming
/// (none when patch 70 had the bakes on disk): on a live Cologne match with an empty bake
/// folder, 39 of 2048x2048 BC1, 43 of 1024x1024, 10 of 2048x2048 BC3, about 200 MB. As much
/// as patch 70 keeps of them (KEPT_BYTES).
const GROWN_BUDGET: u64 = 256 << 20;

/// The bytes the slots made so far take: written by the render thread alone (a request with
/// no slot), read by the lobby's timing on the game's.
static GROWN: AtomicU64 = AtomicU64::new(0);

/// The bytes of the slots made for requests so far (the lobby's timing says them).
pub(crate) fn grown() -> u64 {
    GROWN.load(Ordering::Relaxed)
}

/// The slots the lobby may add for the looks it keeps (its own, not [`GROWN_BUDGET`]'s): they
/// are let go when a match is connected to, slots and video memory both.
const LOBBY_BUDGET: u64 = 192 << 20;

/// What the lobby's slots do now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lobby {
    /// None is made (a match, or no lobby yet).
    Off,
    /// The lobby is shown: a request with no slot of its size may get one of the lobby's.
    Grow,
    /// A match was connected to: each of the lobby's slots goes at a batch when it is free; none
    /// is made meanwhile.
    Release,
}

static LOBBY: AtomicU8 = AtomicU8::new(0);
/// The bytes of the lobby's slots alive.
static LOBBY_GROWN: AtomicU64 = AtomicU64::new(0);

/// The lobby's slots of each pool: the pool, how many, the bytes of one.
type LobbySlots = [Option<(PoolRef, u32, u64)>; 32];
static LOBBY_SLOTS: Lock<LobbySlots> = Lock::new([None; 32]);

fn lobby_mode() -> Lobby {
    match LOBBY.load(Ordering::Acquire) {
        1 => Lobby::Grow,
        2 => Lobby::Release,
        _ => Lobby::Off,
    }
}

/// The lobby is shown (`Grow`) or a match was connected to (`Release`): lobby_dress's. A release
/// asked while nothing is the lobby's is none.
pub fn set_lobby(mode: Lobby) {
    let value = match mode {
        Lobby::Grow => 1,
        Lobby::Release if lobby_grown() > 0 => 2,
        Lobby::Release | Lobby::Off => 0,
    };
    LOBBY.store(value, Ordering::Release);
}

/// The bytes of the lobby's slots alive (the lobby's timing says them).
pub(crate) fn lobby_grown() -> u64 {
    LOBBY_GROWN.load(Ordering::Relaxed)
}

/// Whether the lobby may still add slots for a look: while it is shown, a look's worth of its
/// budget left (a parked look takes up to 7 MiB of slots, lobby-dress.md).
pub fn lobby_room() -> bool {
    lobby_mode() == Lobby::Grow && lobby_grown() + (8 << 20) <= LOBBY_BUDGET
}

fn note_lobby_slot(thread: &Thread, pool: Option<PoolRef>, bytes: u64) {
    LOBBY_GROWN.fetch_add(bytes, Ordering::Relaxed);
    let Some(pool) = pool else { return };
    LOBBY_SLOTS.with(thread, |slots| {
        if let Some(entry) = slots.iter_mut().flatten().find(|entry| entry.0 == pool) {
            entry.1 += 1;
        } else if let Some(room) = slots.iter_mut().find(|room| room.is_none()) {
            *room = Some((pool, 1, bytes));
        }
    });
}

/// process_streaming before a batch is given slots (`streaming.batch`): while the lobby's slots
/// are let go, each that is the last of its pool and free goes; when none is left, none is
/// made until the lobby is shown again.
pub fn on_batch(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if lobby_mode() != Lobby::Release {
        return Flow::Continue;
    }
    let Some(batch) = Batch::at_site(ctx) else { return Flow::Continue };
    let thread = ctx.thread();
    let left = LOBBY_SLOTS.with(thread, |slots| {
        for room in slots.iter_mut() {
            let Some((pool, count, bytes)) = room.as_mut() else { continue };
            while *count > 0 && batch.pop_free(*pool) {
                *count -= 1;
                LOBBY_GROWN.fetch_sub(*bytes, Ordering::Relaxed);
            }
            if *count == 0 {
                *room = None;
            }
        }
        slots.iter().flatten().count()
    });
    if left == 0 {
        LOBBY_GROWN.store(0, Ordering::Relaxed);
        let _ = LOBBY.compare_exchange(2, 0, Ordering::AcqRel, Ordering::Acquire);
    }
    Flow::Continue
}

/// What a request with no slot of its size got.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Outcome {
    /// A new slot of the size it wants.
    Grew,
    /// A free slot of a smaller size.
    Took(Level),
    /// Nothing: it keeps the mips it has (stock).
    Stays,
}

/// A slot's video memory: the BC1 (46h) or BC3 (4Ch) blocks of each of its mips; none for
/// another format (the table has none).
pub(crate) fn slot_bytes(level: Level, format: u32) -> Option<u64> {
    let block = match format {
        0x46 => 8,
        0x4C => 16,
        _ => return None,
    };
    let blocks = |side: u32| u64::from(side.max(1).div_ceil(4));
    let mip_bytes = |mip: u32| blocks(level.width >> mip) * blocks(level.height >> mip) * block;
    Some((0..level.mips.min(32)).map(mip_bytes).sum())
}

/// The textures logged, by their index in the scene, with what they wanted and got then.
const LOGGED: usize = 4096;

#[derive(Clone, Copy, PartialEq, Eq)]
struct Logged {
    wanted: u8,
    outcome: Outcome,
}

static LAST: Lock<[Option<Logged>; LOGGED]> = Lock::new([None; LOGGED]);

fn report(thread: &Thread, request: &NoSlot, want: Want, outcome: Outcome, grown: u64) {
    let now = Logged { wanted: want.wanted.mips as u8, outcome };
    let fresh = match LAST.with(thread, |last| last.get_mut(want.texture as usize).map(|at| at.replace(now))) {
        Some(before) => before != Some(now),
        None => true,
    };
    if !fresh {
        return;
    }
    let path = core::str::from_utf8(request.path()).unwrap_or("(a path not text)");
    let slots;
    let pool: &[Piece] = match request.pool(want.wanted) {
        Pool::Absent => &[Text(": no pool of that size")],
        Pool::Slots { total, reserved, occupied } => {
            slots = [
                Text(": its pool "),
                Dec(total),
                Text(" slots, "),
                Dec(reserved),
                Text(" reserved, occupied by "),
                Dec(occupied.in_scene),
                Text(" of the scene's, "),
                Dec(occupied.baked_elsewhere),
                Text(" baked and "),
                Dec(occupied.other_elsewhere),
                Text(" other textures it does not stream"),
            ];
            &slots
        }
    };
    let grown_mb = [Text("; grows it ("), Dec((grown >> 20) as u32), Text(" MB grown)")];
    let took;
    let outcome: [&[Piece]; 2] = match outcome {
        Outcome::Grew => [&grown_mb, &[]],
        Outcome::Took(level) => {
            took = size(level);
            [&[Text("; takes ")], &took]
        }
        Outcome::Stays => [&[Text("; stays")], &[]],
    };
    parts(&[
        &[Text("texture_pool: "), Text(path), Text(" wants ")],
        &size(want.wanted),
        &[Text(" (format "), Dec(want.format), Text(") from ")],
        &size(want.resident),
        pool,
        outcome[0],
        outcome[1],
    ]);
}

fn size(level: Level) -> [Piece<'static>; 5] {
    [Dec(level.width), Text("x"), Dec(level.height), Text("/"), Dec(level.mips)]
}

/// SKHID_TEXTURE_STREAMING_LOG as the game was started with it, read at the first request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Switch {
    Unread,
    Off,
    On,
}

static LOG: GameCell<Switch> = GameCell::new(Switch::Unread);

fn log_on(thread: &Thread) -> bool {
    let switch = match LOG.get(thread) {
        Switch::Unread => {
            let mut room = [0u8; 8];
            let len = crate::vostok::renderer::get_environment(thread, c"SKHID_TEXTURE_STREAMING_LOG", &mut room);
            let value = room.get(..len).unwrap_or(&[]);
            let read = if value.eq_ignore_ascii_case(b"on") || value == b"1" { Switch::On } else { Switch::Off };
            LOG.set(thread, read);
            read
        }
        known => known,
    };
    switch == Switch::On
}

#[cfg(test)]
mod tests {
    use super::*;

    fn level(width: u32, height: u32, mips: u32) -> Level {
        Level { width, height, mips }
    }

    #[test]
    fn the_sizes_between_largest_first() {
        let got: Vec<Level> = smaller_levels(level(64, 64, 5), level(2048, 2048, 10)).collect();
        assert_eq!(got, [level(1024, 1024, 9), level(512, 512, 8), level(256, 256, 7), level(128, 128, 6)]);
        let got: Vec<Level> = smaller_levels(level(256, 128, 6), level(2048, 1024, 9)).collect();
        assert_eq!(got, [level(1024, 512, 8), level(512, 256, 7)]);
    }

    #[test]
    fn slot_bytes_of_bc1_and_bc3() {
        assert_eq!(slot_bytes(level(2048, 2048, 1), 0x46), Some(2 << 20));
        assert_eq!(slot_bytes(level(2048, 2048, 12), 0x46), Some(2_796_216));
        assert_eq!(slot_bytes(level(1024, 512, 2), 0x4C), Some(512 << 10 | 128 << 10));
        assert_eq!(slot_bytes(level(64, 64, 1), 0x1C), None);
    }

    #[test]
    fn none_for_one_mip_more_or_fewer() {
        assert_eq!(smaller_levels(level(1024, 1024, 9), level(2048, 2048, 10)).count(), 0);
        assert_eq!(smaller_levels(level(2048, 2048, 10), level(1024, 1024, 9)).count(), 0);
        assert_eq!(smaller_levels(level(512, 512, 8), level(512, 512, 8)).count(), 0);
    }
}
