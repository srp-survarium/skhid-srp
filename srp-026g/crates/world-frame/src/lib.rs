//! The frame of a 0.26g world body, as a game reads it, held to the game's
//! fixed buffers (`docs/notes/world_frame_check.md`). One parse, shared by
//! two builds:
//! - the match server, before an uploaded world can go to another game
//!   (`match-server`, `game.rs::uploaded`);
//! - the game itself, in the exe's arena (patch 87,
//!   `client-patches/rust/patches/src/world_check.rs`), before its own
//!   reader takes a world it was sent (0xE8).
//!
//! So the crate is `no_std` with no `alloc` and no `unsafe`, and no read can
//! panic: a panic in the game is the crash the check is there to stop.
//!
//! The body (`game_state_history_item::serialize` 0x324BE0):
//!
//! ```text
//! u32 active_clients_mask
//! per set bit, ascending: u16 len, len bytes of state, u8 animated,
//!                         if animated: an animation bit stream
//! six times: u16 len + section (bullets, statistics, game objects,
//!                               physics, rules, effects)
//! ```
//!
//! A game reads it with no check of its own (0x324D80), so [`Frame::parse`]
//! takes only a body that:
//! - is at most [`MAX_BODY`] bytes: the game hashes every world it holds
//!   (`game_state_history_item::hash` 0x325150) in a buffer of that size;
//! - walks from the front to exactly its end: a length past the body reads
//!   past the game's buffer;
//! - has no mask bit at or past the match's [`Places`]: bit k goes into
//!   slot k with no bound, and the history item has 20;
//! - has no player state over [`PLAYER_STATE_CAP`]: a longer one reaches
//!   `mutable_buffer::reallocate` 0x7AB70, which has no allocator for it
//!   (the fatal "mutable buffer overflow", then a call through null);
//! - has animation streams a game decodes within its buffers
//!   ([`animation_validate`]), whose highest clip id it keeps: an index into
//!   the match's registered pairs, held below their count by
//!   [`Frame::clips_within`] with the match's [`Clips`].
//!
//! The six sections have no buffer of their own to fit: patch 98 gives each
//! the game's multithreaded allocator, so they grow (a section is under
//! [`MAX_BODY`] with the body).
//!
//! Each is a length or a bit against a hard limit of the game's, so a world
//! a game made can never be refused: it serializes into the same buffers.

#![no_std]
#![forbid(unsafe_code)]
// No panic is reachable in the game's build: every index and every sum is
// checked.
#![cfg_attr(
    not(test),
    deny(
        clippy::indexing_slicing,
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::arithmetic_side_effects
    )
)]

#[cfg(test)]
extern crate std;

pub mod animation;
#[cfg(test)]
mod tests;

use core::fmt;

pub use animation::{AnimFault, Tree, animation_len, animation_validate};

/// The player slots of a game's history item (constructor 0x324510): a
/// match has at most this many places.
pub const MAX_PLAYERS: u8 = 20;

/// The bytes of a body: `game_state_history_item::hash` (0x325150)
/// serializes the world into a stack buffer of this size, with no allocator
/// (0x8000 in the original exe; patch 98's 0xF000, which the snapshot
/// upload's u16 total holds). A longer world asserts there.
pub const MAX_BODY: usize = 0xF000;

/// The buffer of a player's state (`player_history_item` 0x3247D0, read by
/// 0x33FD80). Real states have at most 0x3A8 bytes.
pub const PLAYER_STATE_CAP: usize = 0x1000;

/// A section of the body, in body order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Bullets,
    Statistics,
    Objects,
    Physics,
    Rules,
    Effects,
}

impl Section {
    /// The six, in the order of the body.
    pub const ALL: [Section; 6] = [
        Section::Bullets,
        Section::Statistics,
        Section::Objects,
        Section::Physics,
        Section::Rules,
        Section::Effects,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Section::Bullets => "bullets",
            Section::Statistics => "statistics",
            Section::Objects => "game objects",
            Section::Physics => "physics",
            Section::Rules => "rules",
            Section::Effects => "effects",
        }
    }
}

/// The places a world may fill: the match's roster, at most
/// [`MAX_PLAYERS`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Places(u8);

impl Places {
    /// Every slot a game has: what a game checks against, which does not
    /// know the roster of the late join's growing matches.
    pub const ALL: Places = Places(MAX_PLAYERS);

    /// A roster of `roster` places; past [`MAX_PLAYERS`], all of them.
    pub fn of(roster: usize) -> Places {
        Places(u8::try_from(roster).map_or(MAX_PLAYERS, |roster| roster.min(MAX_PLAYERS)))
    }

    pub const fn count(self) -> u8 {
        self.0
    }
}

/// A player slot a world fills: a bit of its mask, below its [`Places`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot(u8);

impl Slot {
    pub const fn index(self) -> u8 {
        self.0
    }
}

/// The clip pairs a match's animations registry has numbered
/// (`animations_registry`, `animation-ids.md`): the table a world's clip ids
/// index. A player's tree names each clip by its pair's rank there, the index
/// the id resolvers read the ids' vector at (`game_world::animation_resolver`
/// 0x1F18B0, `base_player::animation_resolver` 0x2D7C50): an index bounded by
/// its table, every id is below their count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clips(usize);

impl Clips {
    /// A registry of `count` numbered pairs.
    pub const fn registered(count: usize) -> Clips {
        Clips(count)
    }

    pub const fn count(self) -> usize {
        self.0
    }
}

/// A clip id a world names: the highest of its trees' ([`Frame::highest_clip`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NamedClip {
    pub id: u16,
    /// Whose tree names it.
    pub slot: Slot,
    /// Where that tree starts in the body.
    pub at: usize,
}

/// The active-clients mask of a world, every bit a [`Slot`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slots(u32);

impl Slots {
    /// `mask` read against `places`.
    fn parse(mask: u32, places: Places) -> Result<Slots, Refusal> {
        let past = mask.checked_shr(u32::from(places.count())).unwrap_or(0);
        if past == 0 {
            return Ok(Slots(mask));
        }
        // The lowest bit at or past the places.
        let bit = places
            .count()
            .saturating_add(past.trailing_zeros() as u8);
        Err(Refusal::SlotPastPlaces { bit, places })
    }

    pub const fn mask(self) -> u32 {
        self.0
    }

    /// The slots, ascending (the order of the player blocks).
    pub fn iter(self) -> impl Iterator<Item = Slot> {
        (0..MAX_PLAYERS)
            .filter(move |&bit| self.0.checked_shr(u32::from(bit)).unwrap_or(0) & 1 != 0)
            .map(Slot)
    }
}

/// A section of a body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SectionBytes<'a> {
    /// Where its bytes start in the body (after the u16 length).
    pub at: usize,
    pub bytes: &'a [u8],
}

/// A body a game can load: its slots, their player states and its six
/// sections.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame<'a> {
    slots: Slots,
    /// The highest clip id the players' trees name, and where.
    highest_clip: Option<NamedClip>,
    /// Each slot's state (`base_player::serialize`'s bytes), by slot index;
    /// empty for a slot the mask does not have.
    states: [&'a [u8]; MAX_PLAYERS as usize],
    sections: [SectionBytes<'a>; 6],
}

impl<'a> Frame<'a> {
    /// `body` (from the mask on) read from the front, to its end.
    pub fn parse(body: &'a [u8], places: Places) -> Result<Frame<'a>, Refusal> {
        let (frame, rest) = Frame::parse_front(body, places)?;
        match rest.len() {
            0 => Ok(frame),
            len => Err(Refusal::Trailing {
                at: body.len().saturating_sub(len),
                len,
            }),
        }
    }

    /// The body at the front of `body`, as the game reads it, and the bytes
    /// after its effects: the game's reader stops there and never looks at
    /// its end (0x324D80), so a 0xE8 may carry more after the world
    /// (`srp_validate::carried`).
    pub fn parse_front(body: &'a [u8], places: Places) -> Result<(Frame<'a>, &'a [u8]), Refusal> {
        if body.len() > MAX_BODY {
            return Err(Refusal::OverBuffer { len: body.len() });
        }
        let mut reader = Reader::new(body);
        let mask = reader.u32().ok_or(Refusal::Short {
            part: Part::Mask,
            at: 0,
        })?;
        let slots = Slots::parse(mask, places)?;
        let mut states: [&'a [u8]; MAX_PLAYERS as usize] = [&[]; MAX_PLAYERS as usize];
        let mut highest_clip: Option<NamedClip> = None;
        for slot in slots.iter() {
            let short = |at| Refusal::Short {
                part: Part::Player(slot),
                at,
            };
            let len = usize::from(reader.u16().ok_or(short(reader.at))?);
            if len > PLAYER_STATE_CAP {
                return Err(Refusal::StateOverCap {
                    slot,
                    at: reader.at,
                    len,
                });
            }
            let state = reader.take(len).ok_or(short(reader.at))?;
            if let Some(room) = states.get_mut(usize::from(slot.0)) {
                *room = state;
            }
            if reader.u8().ok_or(short(reader.at))? != 0 {
                let at = reader.at;
                let len = animation_len(reader.rest()).ok_or(short(at))?;
                let tree = animation_validate(reader.rest())
                    .map_err(|fault| Refusal::Animation { slot, at, fault })?;
                if let Some(id) = tree.highest_clip
                    && highest_clip.is_none_or(|named| id > named.id)
                {
                    highest_clip = Some(NamedClip { id, slot, at });
                }
                reader.take(len).ok_or(short(at))?;
            }
        }
        let mut sections = [SectionBytes { at: 0, bytes: &[] }; 6];
        for (section, place) in Section::ALL.into_iter().zip(&mut sections) {
            let short = |at| Refusal::Short {
                part: Part::Section(section),
                at,
            };
            let len = usize::from(reader.u16().ok_or(short(reader.at))?);
            let at = reader.at;
            let bytes = reader.take(len).ok_or(short(at))?;
            *place = SectionBytes { at, bytes };
        }
        Ok((Frame { slots, highest_clip, states, sections }, reader.rest()))
    }

    /// A world as the game's reader has it at the load (0x2D0B70): its time
    /// (u32), then the body. Offsets are the body's.
    pub fn parse_state(state: &'a [u8], places: Places) -> Result<Frame<'a>, Refusal> {
        let (_time, body) = state.split_first_chunk::<4>().ok_or(Refusal::NoTime)?;
        Frame::parse(body, places)
    }

    pub fn slots(&self) -> Slots {
        self.slots
    }

    /// The highest clip id its players' trees name, and where: `None` when
    /// no tree has a node.
    pub fn highest_clip(&self) -> Option<NamedClip> {
        self.highest_clip
    }

    /// Whether every clip id it names is one of `clips`: each is an index
    /// into the match's numbered pairs, bounded by them ([`Clips`]).
    pub fn clips_within(&self, clips: Clips) -> Result<(), Refusal> {
        match self.highest_clip {
            Some(NamedClip { id, slot, at }) if usize::from(id) >= clips.count() => {
                Err(Refusal::ClipPastRegistry { slot, at, id, clips })
            }
            _ => Ok(()),
        }
    }

    /// Each slot's player state, ascending (the order of the player
    /// blocks): what `base_player::serialize` wrote.
    pub fn states(&self) -> impl Iterator<Item = (Slot, &'a [u8])> + '_ {
        self.slots
            .iter()
            .filter_map(|slot| Some((slot, *self.states.get(usize::from(slot.0))?)))
    }

    pub fn section(&self, section: Section) -> SectionBytes<'a> {
        let [bullets, statistics, objects, physics, rules, effects] = self.sections;
        match section {
            Section::Bullets => bullets,
            Section::Statistics => statistics,
            Section::Objects => objects,
            Section::Physics => physics,
            Section::Rules => rules,
            Section::Effects => effects,
        }
    }
}

/// Why a body could not be written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WriteFault<E> {
    /// The room ended inside `part`.
    NoRoom { part: Part },
    /// A player state over [`PLAYER_STATE_CAP`], a section over what its u16 length says, or a
    /// body over [`MAX_BODY`].
    TooLong { part: Part, len: usize },
    /// What wrote `part` failed.
    Part { part: Part, fault: E },
}

/// A part behind its u16 length: the part is written first, two bytes on, then its length.
fn write_sized<E>(
    at: &mut usize,
    out: &mut [u8],
    part: Part,
    cap: usize,
    write: impl FnOnce(&mut [u8]) -> Result<usize, E>,
) -> Result<(), WriteFault<E>> {
    let from = at.checked_add(2).ok_or(WriteFault::NoRoom { part })?;
    let room = out.get_mut(from..).ok_or(WriteFault::NoRoom { part })?;
    let room_len = room.len();
    let len = write(room).map_err(|fault| WriteFault::Part { part, fault })?;
    if len > room_len {
        return Err(WriteFault::NoRoom { part });
    }
    let said = u16::try_from(len)
        .ok()
        .filter(|_| len <= cap)
        .ok_or(WriteFault::TooLong { part, len })?;
    out.get_mut(*at..from)
        .ok_or(WriteFault::NoRoom { part })?
        .copy_from_slice(&said.to_le_bytes());
    *at = from.checked_add(len).ok_or(WriteFault::NoRoom { part })?;
    Ok(())
}

fn write_bytes<E>(at: &mut usize, out: &mut [u8], part: Part, bytes: &[u8]) -> Result<(), WriteFault<E>> {
    let end = at.checked_add(bytes.len()).ok_or(WriteFault::NoRoom { part })?;
    out.get_mut(*at..end)
        .ok_or(WriteFault::NoRoom { part })?
        .copy_from_slice(bytes);
    *at = end;
    Ok(())
}

/// Writes a body into `out` in the order [`Frame::parse`] reads it
/// (`game_state_history_item::serialize` 0x324BE0) and says how many bytes it took: the mask,
/// then for each of its slots what `state` writes and, when the player has a tree, what
/// `animation` writes (`None`: it has none), then what `section` writes of each of the six.
/// Each is handed the room left and says how much of it it filled. The frame's lengths and
/// flags are written here alone, so the order and the framing stand once beside their reader.
pub fn write<E>(
    out: &mut [u8],
    slots: Slots,
    mut state: impl FnMut(Slot, &mut [u8]) -> Result<usize, E>,
    mut animation: impl FnMut(Slot, &mut [u8]) -> Result<Option<usize>, E>,
    mut section: impl FnMut(Section, &mut [u8]) -> Result<usize, E>,
) -> Result<usize, WriteFault<E>> {
    let mut at = 0usize;
    write_bytes(&mut at, out, Part::Mask, &slots.mask().to_le_bytes())?;
    for slot in slots.iter() {
        let part = Part::Player(slot);
        write_sized(&mut at, out, part, PLAYER_STATE_CAP, |room| state(slot, room))?;
        let flag = at;
        write_bytes(&mut at, out, part, &[0x00])?;
        let room = out.get_mut(at..).ok_or(WriteFault::NoRoom { part })?;
        let room_len = room.len();
        if let Some(len) = animation(slot, room).map_err(|fault| WriteFault::Part { part, fault })? {
            if len > room_len {
                return Err(WriteFault::NoRoom { part });
            }
            // `animation_tree != 0` through the bool writer: 0x00 or 0xFF (0x33FE16).
            if let Some(byte) = out.get_mut(flag) {
                *byte = 0xFF;
            }
            at = at.checked_add(len).ok_or(WriteFault::NoRoom { part })?;
        }
    }
    for each in Section::ALL {
        write_sized(&mut at, out, Part::Section(each), usize::from(u16::MAX), |room| section(each, room))?;
    }
    if at > MAX_BODY {
        return Err(WriteFault::TooLong { part: Part::Body, len: at });
    }
    Ok(at)
}

impl Slots {
    /// The slots of `mask`, which names none past `places`.
    pub fn of_mask(mask: u32, places: Places) -> Result<Slots, Refusal> {
        Slots::parse(mask, places)
    }
}

/// Where in a body a refusal is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The body as a whole.
    Body,
    /// The world's time, before the body (a game's state only).
    Time,
    Mask,
    Player(Slot),
    Section(Section),
    /// After the effects.
    End,
}

impl Part {
    /// Its words, without a player's slot.
    pub const fn name(self) -> &'static str {
        match self {
            Part::Body => "body",
            Part::Time => "time",
            Part::Mask => "mask",
            Part::Player(_) => "player",
            Part::Section(section) => section.name(),
            Part::End => "end",
        }
    }
}

impl fmt::Display for Part {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Part::Player(slot) => write!(f, "player {}", slot.index()),
            part => f.write_str(part.name()),
        }
    }
}

/// Why a body is no world a game can load.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The state is shorter than the world's time.
    NoTime,
    /// A body of `len` bytes, over [`MAX_BODY`].
    OverBuffer { len: usize },
    /// The bytes end inside `part`, at `at`.
    Short { part: Part, at: usize },
    /// The mask has bit `bit`, at or past the places.
    SlotPastPlaces { bit: u8, places: Places },
    /// A player state of `len` bytes, over [`PLAYER_STATE_CAP`].
    StateOverCap { slot: Slot, at: usize, len: usize },
    /// `len` bytes after the effects.
    Trailing { at: usize, len: usize },
    /// A player's animation state at `at` is malformed in a way a native
    /// client over-reads on (`animation_validate`).
    Animation { slot: Slot, at: usize, fault: AnimFault },
    /// A player's tree at `at` names the clip `id`, which the match's
    /// registry has not numbered ([`Frame::clips_within`]).
    ClipPastRegistry { slot: Slot, at: usize, id: u16, clips: Clips },
}

impl Refusal {
    pub const fn part(self) -> Part {
        match self {
            Refusal::NoTime => Part::Time,
            Refusal::OverBuffer { .. } => Part::Body,
            Refusal::Short { part, .. } => part,
            Refusal::SlotPastPlaces { .. } => Part::Mask,
            Refusal::StateOverCap { slot, .. } => Part::Player(slot),
            Refusal::Trailing { .. } => Part::End,
            Refusal::Animation { slot, .. } | Refusal::ClipPastRegistry { slot, .. } => {
                Part::Player(slot)
            }
        }
    }

    /// Its offset in the body.
    pub const fn at(self) -> usize {
        match self {
            Refusal::NoTime | Refusal::OverBuffer { .. } | Refusal::SlotPastPlaces { .. } => 0,
            Refusal::Short { at, .. }
            | Refusal::StateOverCap { at, .. }
            | Refusal::Trailing { at, .. }
            | Refusal::Animation { at, .. }
            | Refusal::ClipPastRegistry { at, .. } => at,
        }
    }

    /// Its reason, in words without numbers (the game's log line).
    pub const fn reason(self) -> &'static str {
        match self {
            Refusal::NoTime => "shorter than a time",
            Refusal::OverBuffer { .. } => "over the game's world buffer",
            Refusal::Short { .. } => "the bytes end inside it",
            Refusal::SlotPastPlaces { .. } => "a player past the places",
            Refusal::StateOverCap { .. } => "a state over its buffer",
            Refusal::Trailing { .. } => "bytes after the effects",
            Refusal::Animation { .. } => "an animation a client over-reads",
            Refusal::ClipPastRegistry { .. } => "a clip the match's registry has not numbered",
        }
    }
}

/// `<part> at <offset>: <reason>`, the server's warning text.
impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} at {:#x}: ", self.part(), self.at())?;
        match *self {
            Refusal::SlotPastPlaces { bit, places } => write!(
                f,
                "a player in slot {bit}, past the {} places",
                places.count()
            ),
            Refusal::StateOverCap { len, .. } => {
                write!(f, "a state of {len:#x} bytes, over {PLAYER_STATE_CAP:#x}")
            }
            Refusal::OverBuffer { len } => write!(f, "{len:#x} bytes, over {MAX_BODY:#x}"),
            Refusal::Trailing { len, .. } => write!(f, "{len} bytes after the effects"),
            Refusal::ClipPastRegistry { id, clips, .. } => write!(
                f,
                "clip id {id}, past the {} pairs the match registered",
                clips.count()
            ),
            refusal => f.write_str(refusal.reason()),
        }
    }
}

/// A cursor over a body; every read is `None` past its end.
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Reader { bytes, at: 0 }
    }

    fn rest(&self) -> &'a [u8] {
        self.bytes.get(self.at..).unwrap_or_default()
    }

    fn take(&mut self, len: usize) -> Option<&'a [u8]> {
        let (taken, _) = self.rest().split_at_checked(len)?;
        self.at = self.at.checked_add(len)?;
        Some(taken)
    }

    fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (taken, _) = self.rest().split_first_chunk::<N>()?;
        self.at = self.at.checked_add(N)?;
        Some(*taken)
    }

    fn u8(&mut self) -> Option<u8> {
        self.array().map(u8::from_le_bytes)
    }

    fn u16(&mut self) -> Option<u16> {
        self.array().map(u16::from_le_bytes)
    }

    fn u32(&mut self) -> Option<u32> {
        self.array().map(u32::from_le_bytes)
    }
}
