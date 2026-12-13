//! The match core's cook and its room (patch 355; README "The cook's room
//! hosts three arenas").
//!
//! The cook (`pvp_match_core_cook`, a static the game makes once) builds
//! each match's world at the start of a room of 7000000h bytes of the
//! image's zero-filled data that lies right before it (`cook_room`): the
//! world, then a state for each tick it keeps (on_resources_loaded,
//! 0x2CC012..0x2CC029). A game keeps 11 to 26 states (21 with patch 353),
//! under 20 MiB; only `-debug_hash_mismatch`'s 128 need the 112 MiB. Image
//! pages cannot be given back, but what the cook does not use can hold
//! arenas the engine would otherwise reserve and commit from the address
//! space: their place is that room's tail, as the engine's own
//! "CRT allocator" arena is a static of the image.
//!
//! [`CookRoom`] is the one size: the bytes the cook keeps, which its room
//! is sized to ([`CookRoom::size_cook`]), whose count of kept states the
//! world is limited to ([`CookRoom::states`]) and past which the arenas go
//! ([`CookRoom::host`]).

use super::memory::Record;
use super::world::read;
use super::Context;
use crate::raw;
use srp_validate::memory::Name;

/// A kept state of the match world, and what the world takes beside them.
const STATE: u32 = raw::HistoryItem::SIZE as u32;
const WORLD: u32 = raw::MatchWorldBesideStates::SIZE as u32;
/// The address space's granularity: an arena starts on it, as one the
/// engine reserves does.
const GRANULE: u32 = 1 << 16;
/// The engine's fixed arenas at most (its list holds 32, memory.cpp).
const MAX_REGIONS: usize = 32;

/// The bytes of the room the cook keeps; the rest of it is the tail.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CookRoom {
    bytes: u32,
}

/// An arena made in the room's tail.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hosted {
    pub name: Name,
    pub start: u32,
    pub bytes: u32,
}

/// The arenas [`CookRoom::host`] made in the tail, in the list's order.
pub struct HostedArenas {
    items: [Option<Hosted>; MAX_REGIONS],
}

impl HostedArenas {
    pub fn iter(&self) -> impl Iterator<Item = &Hosted> {
        self.items.iter().flatten()
    }
}

/// The free part of the tail, from its start up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Tail {
    next: u32,
    end: u32,
}

impl Tail {
    /// The room `[start, end)` less the cook's first `kept` bytes, each end
    /// on the granularity.
    fn of(start: u32, end: u32, kept: u32) -> Tail {
        let next = start.checked_add(kept).and_then(|at| at.checked_next_multiple_of(GRANULE)).unwrap_or(u32::MAX);
        let end = end - end % GRANULE;
        Tail { next: next.min(end), end }
    }

    /// The start of `bytes` taken from the tail's free part, if they fit.
    fn take(&mut self, bytes: u32) -> Option<u32> {
        let start = self.next;
        let past = start.checked_add(bytes).filter(|&past| bytes > 0 && past <= self.end)?;
        self.next = past.checked_next_multiple_of(GRANULE).unwrap_or(self.end).min(self.end);
        Some(start)
    }
}

impl CookRoom {
    /// The cook keeps `bytes` of its room.
    pub const fn keeping(bytes: u32) -> CookRoom {
        CookRoom { bytes }
    }

    /// The states of a world that fit: the world's count is never above it.
    pub fn states(self) -> u32 {
        self.bytes.saturating_sub(WORLD) / STATE
    }

    /// The room as the image lays it out: from its start to the cook,
    /// which lies right past it.
    fn room() -> (u32, u32) {
        (raw::image::COOK_ROOM, raw::image::cook().address())
    }

    fn tail(self) -> Tail {
        let (start, end) = CookRoom::room();
        Tail::of(start, end, self.bytes)
    }

    /// At `cook.room_made`: the cook's room is these bytes, where its
    /// constructor made it the whole room. Its own test of a world then
    /// refuses one that would reach the tail (0x2CC029).
    pub fn size_cook(self, ctx: &Context<'_>) {
        let _ = ctx.thread();
        let (start, end) = CookRoom::room();
        let cook = raw::image::cook();
        // SAFETY: the cook is a static of the image, its constructor
        // running on this thread at this site; plain words.
        unsafe {
            let room = cook.room();
            let bytes = cook.room_bytes();
            if read(room) == start && self.bytes < read(bytes) && read(bytes) <= end - start {
                bytes.write_volatile(self.bytes);
            }
        }
    }

    /// At `memory.fixed_counted`: each arena of the fixed list that `wants`
    /// names and the tail has room for is made in the tail (its record's
    /// start) and taken off the list, so the engine reserves only the
    /// others. They stay in "engine(fixed)", which the engine has summed
    /// before this site, so the resource arenas and the video budget are
    /// sized as before. Arenas whose bytes are a u64 above 4 GiB, or
    /// that no longer fit, are left to the engine.
    pub fn host(self, ctx: &Context<'_>, wants: impl Fn(&Name) -> bool) -> HostedArenas {
        let mut hosted = HostedArenas { items: [None; MAX_REGIONS] };
        let _ = ctx.thread();
        // SAFETY: the site's ESP is platform::allocate_arenas' frame, its
        // regions allocate_region's list, on the main thread at the
        // process's start: nothing else runs over it.
        let Some(list) = (unsafe { raw::site::memory_fixed_counted::frame(ctx).and_then(|frame| frame.regions()) }) else {
            return hosted;
        };
        // SAFETY: as above.
        let (Some(begin), Some(end)) = (unsafe { (list.begin(), list.end()) }) else {
            return hosted;
        };
        let Some(count) = end.index_from(begin).filter(|&count| count <= MAX_REGIONS) else {
            return hosted;
        };
        let mut tail = self.tail();
        let mut kept = 0;
        for index in 0..count {
            // SAFETY: `index` is below the list's count; each region's
            // record is an arena of the engine's list (allocate_region
            // made the region of it, 0xE11AF).
            unsafe {
                let region = begin.at(index);
                let (low, high, record) = (read(region.bytes_low()), read(region.bytes_high()), region.record());
                let name = record.map(|record| Record::of(record).name());
                let start = name.filter(|name| high == 0 && wants(name)).and_then(|_| tail.take(low));
                match (start, record, name) {
                    (Some(start), Some(record), Some(name)) => {
                        record.arena_start().write_volatile(start);
                        if let Some(slot) = hosted.items.get_mut(index) {
                            *slot = Some(Hosted { name, start, bytes: low });
                        }
                    }
                    _ => {
                        if kept != index {
                            let to = begin.at(kept);
                            to.bytes_low().write_volatile(low);
                            to.bytes_high().write_volatile(high);
                            to.reserved_at().write_volatile(read(region.reserved_at()));
                            to.set_record(record);
                        }
                        kept += 1;
                    }
                }
            }
        }
        // SAFETY: `kept` is at most the count: its region is one of the
        // list's or the one past its last, inside the list's room.
        unsafe { list.set_end(Some(begin.at(kept))) };
        hosted
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOM: (u32, u32) = (0x2261E38, 0x9261E38);

    #[test]
    fn the_tail_is_the_room_past_the_cooks_bytes_on_the_granularity() {
        let tail = Tail::of(ROOM.0, ROOM.1, 24 << 20);
        assert_eq!(tail, Tail { next: 0x3A70000, end: 0x9260000 });
        assert_eq!(tail.end - tail.next, 0x57F0000);
    }

    #[test]
    fn arenas_are_taken_in_turn_while_they_fit() {
        let mut tail = Tail::of(ROOM.0, ROOM.1, 24 << 20);
        assert_eq!(tail.take(32 << 20), Some(0x3A70000));
        assert_eq!(tail.take(32 << 20), Some(0x5A70000));
        assert_eq!(tail.take(16 << 20), Some(0x7A70000));
        assert_eq!(tail.take(16 << 20), None);
        assert_eq!(tail.take(0x7F0000), Some(0x8A70000));
        assert_eq!(tail.take(1), None);
        assert_eq!(tail.take(0), None);
    }

    #[test]
    fn a_room_the_cook_keeps_whole_leaves_no_tail() {
        let mut tail = Tail::of(ROOM.0, ROOM.1, 0x7000000);
        assert_eq!(tail.take(1), None);
        let mut tail = Tail::of(ROOM.0, ROOM.1, u32::MAX);
        assert_eq!(tail.take(1), None);
    }

    #[test]
    fn the_states_that_fit() {
        assert_eq!(CookRoom::keeping(24 << 20).states(), 31);
        assert_eq!(CookRoom::keeping(0).states(), 0);
    }
}
