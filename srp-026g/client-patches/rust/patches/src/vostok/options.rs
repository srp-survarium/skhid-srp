//! A match's options as the static info gives them: survarium::match_options
//! (0x578A0 bytes, read by match_options::deserialize 0x1F0E70) and the
//! reader of the message's bytes it read from, after the read, at the sites
//! `static_info.options_read` (process_static_match_info, 0x27B92D: ESI the
//! options, the reader its frame's local at EBP-2Ch) and
//! `replay.options_read` (a replay's chunk 1, 0x1F0971: the options its
//! first argument, the reader its local; both by the site's ESP).

use srp_validate::world::Stored;

use super::context::Context;
use super::hook::Thread;
use super::breadcrumbs::Match;
use super::parse::Reader;
use super::shown::{NAME_ROOM, Shown};
use super::world::read;
use crate::raw;

/// The bytes `reader` has not read: from its cursor to its end; none when the
/// cursor is outside its bytes.
///
/// # Safety
/// `reader` is a live reader of a message, its bytes alive for `'a`.
pub(super) unsafe fn unread<'a>(reader: raw::BufferReader) -> Reader<'a> {
    // SAFETY: the caller's.
    let (begin, cursor, size) = unsafe { (reader.begin(), reader.cursor(), *reader.size()) };
    let (first, at) = (begin as usize, cursor as usize);
    let end = first.wrapping_add(size as usize);
    if cursor.is_null() || at < first || at > end || end < first {
        return Reader::new(&[]);
    }
    // SAFETY: begin..begin+size are the message's bytes, alive for 'a, and
    // cursor..end lies inside them.
    unsafe { Reader::of_memory(cursor, end - at) }
}

/// A maps_dict id: the map and mode a match names. The options' byte holds
/// one up to 255, or the low byte of a wider one whose whole id srp's block
/// gives (patch 154 keeps it in the options' +577B8h, `map_id`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MapId(u16);

impl MapId {
    pub const fn new(id: u16) -> Self {
        Self(id)
    }

    pub const fn get(self) -> u16 {
        self.0
    }

    pub const fn low_byte(self) -> u8 {
        self.0.to_le_bytes()[0]
    }

    /// Whether the options' byte cannot hold it.
    pub const fn over_a_byte(self) -> bool {
        self.0 > u8::MAX as u16
    }
}

impl From<u8> for MapId {
    fn from(id: u8) -> Self {
        Self(u16::from(id))
    }
}

/// The map id every reader of `options` takes (+577B8h): what patch 154
/// wrote at their read, a u16 in a u32.
///
/// # Safety
/// `options` are alive on the hook's thread.
pub(in crate::vostok) unsafe fn map_id_of(options: raw::MatchOptions) -> MapId {
    // SAFETY: the caller's; a plain value of the options.
    MapId::new(unsafe { read(options.map_id()) } as u16)
}

/// A match's places: the options hold room for 20, whatever the roster.
pub const PLACES: usize = 20;

/// Where the places of a match's options are: a profile at one of them is
/// that place's (a player object's profile is its place in the options;
/// initialize_match 0x234EEF: place i at the options + i x 45FCh), any
/// other profile is none of the match's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Places {
    first: u32,
}

impl Places {
    /// The places whose first is at `first`.
    pub const fn at(first: u32) -> Places {
        Places { first }
    }

    /// The place whose profile is at `address`, if it is one of these.
    pub fn place_of(self, address: u32) -> Option<usize> {
        let size = raw::MatchPlace::SIZE as u32;
        let offset = address.checked_sub(self.first)?;
        let place = (offset / size) as usize;
        (offset % size == 0 && place < PLACES).then_some(place)
    }
}

/// The options just read and the reader they were read from (its cursor
/// where the options end).
pub struct OptionsRead<'t> {
    options: raw::MatchOptions,
    reader: raw::BufferReader,
    _thread: &'t Thread,
}

impl<'t> OptionsRead<'t> {
    /// At `static_info.options_read`.
    pub fn at_static_info(ctx: &'t Context<'_>) -> Option<OptionsRead<'t>> {
        use raw::site::static_info_options_read as site;
        // SAFETY: the context is this site's: the options just read and the
        // function's frame, whose local reader they were read from, alive while
        // it runs on the game's thread.
        let (options, reader) = unsafe { (site::options(ctx)?, site::frame(ctx)?.reader()) };
        Some(OptionsRead { options, reader, _thread: ctx.thread() })
    }

    /// At `replay.options_read`.
    pub fn at_replay(ctx: &'t Context<'_>) -> Option<OptionsRead<'t>> {
        // SAFETY: the context is this site's: the frame, its argument the
        // options just read and its local reader, alive while it runs on the
        // game's thread.
        let (options, reader) = unsafe {
            let frame = raw::site::replay_options_read::frame(ctx)?;
            (frame.options()?, frame.reader())
        };
        Some(OptionsRead { options, reader, _thread: ctx.thread() })
    }

    /// The bytes after the options (srp's block, if any): from the reader's
    /// cursor to its end; none when the cursor is outside its bytes.
    pub fn rest(&self) -> Reader<'t> {
        // SAFETY: a live reader, for the hook.
        unsafe { unread(self.reader) }
    }

    /// Srp's block after the options from its first entry of `tag` on, if it has one.
    pub fn srp_block_from(&self, tag: u8) -> Option<&'t [u8]> {
        block_from(self.rest(), tag)
    }

    /// Where these options' places are.
    pub fn place_array(&self) -> Places {
        // SAFETY: the options are alive for the hook; only the address of
        // their first place is taken.
        Places::at(unsafe { self.options.first_place() }.address())
    }

    /// How `place` is shown by its profile. None: the match has not this place.
    pub fn shown(&self, place: u8) -> Option<Shown> {
        if place >= self.places() {
            return None;
        }
        // SAFETY: the options are alive for the hook, the place under their count, its name 64 bytes.
        unsafe {
            let record = self.options.first_place().at(usize::from(place));
            let team = u8::try_from(read(record.team())).ok()?;
            let mut name = [0; NAME_ROOM];
            core::ptr::copy_nonoverlapping(record.name(), name.as_mut_ptr(), name.len());
            Some(Shown { team, name })
        }
    }

    /// What the items of `place`'s profile have in store as the match begins. None: the match has not this place.
    pub fn stored(&self, place: u8) -> Option<Stored> {
        if place >= self.places() {
            return None;
        }
        // SAFETY: the options are alive for the hook, the place under their count, each item under the place's.
        unsafe {
            let place = self.options.first_place().at(usize::from(place));
            let items = place.items();
            Stored::of((0..usize::from(read(place.item_count()))).map(|at| read(items.at(at).condition_or_stack())))
        }
    }

    /// The match's places' count: the roster the rules and the hud state are
    /// filled for.
    pub fn places(&self) -> u8 {
        // SAFETY: the options are alive for the hook; a plain value of theirs.
        unsafe { read(self.options.places()) }
    }

    /// The options' map byte (+577B4h): the map id, or its low byte.
    pub fn map_byte(&self) -> u8 {
        // SAFETY: the options are alive for the hook; a plain value of theirs.
        unsafe { read(self.options.map()) }
    }

    /// Patch 154: the map id every reader of the options takes from now on
    /// (+577B8h, the game's "match maker id", logged only).
    pub fn set_map_id(&mut self, id: MapId) {
        // SAFETY: the options are alive for the hook; the field is a plain u32
        // nothing else writes.
        unsafe { *self.options.map_id() = u32::from(id.get()) }
    }

    /// What names the match, for the crash report's breadcrumbs.
    pub fn context(&self, blackout: bool) -> Match {
        // SAFETY: the options are alive for the hook; plain values of theirs.
        unsafe {
            Match {
                id: read(self.options.seed()),
                map: map_id_of(self.options),
                places: read(self.options.places()),
                level: read(self.options.level()),
                blackout,
            }
        }
    }

    /// Patch 65's mark in the options: "SRBO" for a Blackout match, else
    /// zeros.
    pub fn set_blackout_mark(&mut self, blackout: bool) {
        let mark = u32::from_le_bytes(*b"SRBO");
        // SAFETY: the options are alive for the hook; the mark is in their
        // unused "Mode" string.
        unsafe { *self.options.srp_blackout() = if blackout { mark } else { 0 } }
    }
}

/// srp's block after the options begins with this; its entries follow, `{u8 tag, u8 length, bytes}`.
const SRPX: [u8; 4] = *b"SRPX";

/// The block from its first entry of `tag` on. An entry before it that is cut ends the block.
fn block_from<'a>(mut block: Reader<'a>, tag: u8) -> Option<&'a [u8]> {
    if block.array::<4>()? != SRPX {
        return None;
    }
    loop {
        let from_here = block.remaining();
        let (of, length) = (block.u8()?, block.u8()?);
        if of == tag {
            return Some(from_here);
        }
        block.take(usize::from(length))?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_is_found_among_others_and_a_cut_block_has_none_past_the_cut() {
        let from = |block, tag| block_from(Reader::new(block), tag);
        assert_eq!(from(b"SRPX\x04\x02\x2c\x01\x0e\x01\x01\x0f\x00", 14), Some(&b"\x0e\x01\x01\x0f\x00"[..]));
        assert_eq!(from(b"SRPX\x0e\x02\x01", 14), Some(&b"\x0e\x02\x01"[..]), "a cut one is its reader's to refuse");
        for (block, why) in [(&b""[..], "no block"), (b"SRPY\x0e\x01\x01", "another block"), (b"SRPX", "no entry"),
                             (b"SRPX\x04\x02\x0e\x01", "the tag in another's bytes"), (b"SRPX\x0e", "no length"),
                             (b"SRPX\x04\x05\x01\x0e\x01\x01", "after a cut one")] {
            assert_eq!(from(block, 14), None, "{why}");
        }
    }
}
