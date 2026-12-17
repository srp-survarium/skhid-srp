//! Patch 164: a vertex or index buffer with the same bytes as a live one in
//! the render's geometry pool takes that one's range of the pool instead of
//! a copy (`client_patch.md` section 3.88).
//!
//! A character's skin (profile_skin_visual_cook) is its own combined model:
//! skeleton_combined_model_cook makes every part's mesh again from the
//! part's file, so each skin holds its own copy of each part's vertices and
//! indices, and two skins that share a torso hold it twice. Faces make more
//! skins (two players in the same gear with other faces are two), and the
//! copies filled the 88 MiB vertex pool in a 10 v 10 (+21 MiB of vertices,
//! +4 MiB of indices for 30 more skins, of which the faces' own models are a
//! few MiB).
//!
//! A pooled buffer's bytes are never written after it is made (the pool
//! copies them in once, hw_buffer_pool_chunk::allocate_range 0x3D3D60; its
//! users only read the range), so buffers with the same bytes, stride and
//! pool can share one range. [`Table`] keeps each live range of at least
//! [`SMALLEST`] bytes with what is in it and how many buffers hold it, found
//! by either in a probe or a few of an [`Index`]:
//!
//! - hw_buffer_pool::allocate (`on_allocate`): the bytes hashed, once; bytes
//!   a range already holds get that range, the pool not asked;
//! - the buffer's constructor once it has a range (`on_pooled`): a new
//!   range is kept with what its allocate hashed;
//! - hw_buffer_pool::deallocate (`on_deallocate`): a range another buffer
//!   still holds stays in its chunk.
//!
//! The game's threads make and give back buffers: the table is a [`Lock`].
//! allocate's one caller is the buffer's constructor (0x3D116F, 0x3D12FD),
//! which comes to its pooled path (0x3D1178) as allocate returns, on the
//! same thread; the pool pushes and erases its ranges with no lock of its
//! own (allocate_range 0x3D3E43, deallocate's 0x3D47A0): it is not made for
//! two threads at once. What allocate leaves the constructor names its
//! thread ([`Pending`]): were another thread's allocate to come between, the
//! constructor would hash the bytes itself.
//! Drawn the same: a range's bytes are the bytes each buffer was made with.

#![forbid(unsafe_code)]

use core::num::{NonZeroU16, NonZeroU32};

use crate::vostok::memory::{released_range, Content, PoolAllocation, PoolRange, PooledBuffer};
use crate::vostok::{Context, Flow, GeometryShareOnAllocateExit, GeometryShareOnDeallocateExit, Lock, NoExit, Thread, ThreadId};

/// Ranges kept at most; past it a new range is not shared (counted).
const TRACKED: usize = 2048;
/// An index's cells: twice the ranges, so a probe meets an empty cell soon.
const CELLS: usize = 2 * TRACKED;
const _: () = assert!(CELLS.is_power_of_two() && TRACKED < 1 << 16);
/// The smallest buffer shared: below it a copy costs little and there are
/// many (a character's decals).
pub const SMALLEST: u32 = 8 * 1024;

static TABLE: Lock<Table> = Lock::new(Table::new());

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shared {
    content: Content,
    range: PoolRange,
    /// The buffers that hold the range.
    holders: NonZeroU32,
}

/// What the table holds, for the memory profile (patch 127).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sharing {
    /// Ranges kept.
    pub ranges: u32,
    /// Buffers that hold a range another buffer holds too.
    pub sharers: u32,
    /// The bytes those would take as copies of their own.
    pub saved: u64,
    pub peak_saved: u64,
    /// New ranges not kept, the table full.
    pub refused: u32,
}

/// What becomes of a range a buffer gives back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Release {
    /// Another buffer holds it: it stays in its chunk.
    Kept,
    /// The last buffer that held it: the pool takes it back.
    Freed,
    /// Not one of ours.
    Unknown,
}

/// An entry of the table: its place + 1, so an empty cell of an [`Index`]
/// takes no room of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Slot(NonZeroU16);

impl Slot {
    fn of(at: usize) -> Slot {
        Slot(NonZeroU16::MIN.saturating_add(at as u16))
    }

    fn at(self) -> usize {
        usize::from(self.0.get() - 1)
    }
}

/// The kept ranges' entries, and the free ones: those given back, the last
/// first, then those never used.
struct Entries {
    kept: [Option<Shared>; TRACKED],
    given_back: [Slot; TRACKED],
    count: usize,
    /// The entries from here on were never used.
    fresh: usize,
}

impl Entries {
    const fn new() -> Entries {
        Entries { kept: [None; TRACKED], given_back: [Slot(NonZeroU16::MIN); TRACKED], count: 0, fresh: 0 }
    }

    /// The range in `slot`, an entry an index files: kept.
    fn get(&self, slot: Slot) -> &Shared {
        self.kept[slot.at()].as_ref().expect("an index files kept entries alone")
    }

    fn get_mut(&mut self, slot: Slot) -> &mut Shared {
        self.kept[slot.at()].as_mut().expect("an index files kept entries alone")
    }

    /// `shared` in a free entry; none when every entry is kept.
    fn put(&mut self, shared: Shared) -> Option<Slot> {
        let slot = if self.count > 0 {
            self.count -= 1;
            self.given_back[self.count]
        } else if self.fresh < TRACKED {
            self.fresh += 1;
            Slot::of(self.fresh - 1)
        } else {
            return None;
        };
        self.kept[slot.at()] = Some(shared);
        Some(slot)
    }

    fn free(&mut self, slot: Slot) {
        self.kept[slot.at()] = None;
        self.given_back[self.count] = slot;
        self.count += 1;
    }
}

/// Entries by a key, open addressing with linear probing: an entry is in
/// its key's home cell or after it with no empty cell between. One taken
/// out has the cells after it moved back, so a probe ends at the first
/// empty cell (at most [`TRACKED`] of the [`CELLS`] are full).
struct Index {
    cells: [Option<Slot>; CELLS],
}

fn home(key: u32) -> usize {
    key as usize % CELLS
}

impl Index {
    const fn new() -> Index {
        Index { cells: [None; CELLS] }
    }

    /// The cell and entry from `key`'s home that `is` takes.
    fn find(&self, key: u32, is: impl Fn(Slot) -> bool) -> Option<(usize, Slot)> {
        let mut cell = home(key);
        loop {
            let slot = self.cells[cell]?;
            if is(slot) {
                return Some((cell, slot));
            }
            cell = (cell + 1) % CELLS;
        }
    }

    fn insert(&mut self, key: u32, slot: Slot) {
        let mut cell = home(key);
        while self.cells[cell].is_some() {
            cell = (cell + 1) % CELLS;
        }
        self.cells[cell] = Some(slot);
    }

    /// Empties `hole`, each later cell of its run moved back into it when the
    /// hole lies between that cell's home (its entry's `key`) and it.
    fn remove(&mut self, mut hole: usize, key: impl Fn(Slot) -> u32) {
        let mut cell = hole;
        loop {
            cell = (cell + 1) % CELLS;
            let Some(slot) = self.cells[cell] else { break };
            if cell.wrapping_sub(home(key(slot))) % CELLS >= cell.wrapping_sub(hole) % CELLS {
                self.cells[hole] = Some(slot);
                hole = cell;
            }
        }
        self.cells[hole] = None;
    }
}

/// What a thread's allocate of a buffer of [`SMALLEST`] bytes or more
/// leaves the buffer's constructor (`on_pooled`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Pending {
    thread: ThreadId,
    /// The bytes no kept range holds, to be kept with the range the pool
    /// makes; None when allocate gave a kept range or the bytes are not hashed.
    new: Option<Content>,
}

/// What a buffer's constructor has to do once it has its range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pooled {
    /// Nothing more: the range kept with what its allocate hashed, or one the
    /// table gave, or bytes not hashed.
    Done,
    /// Its allocate's word is not there (another thread's came between) and
    /// the range is not kept: its bytes are to be hashed here.
    Unasked,
}

struct Table {
    entries: Entries,
    /// Each kept entry filed by its bytes and by its range.
    by_content: Index,
    by_range: Index,
    pending: Option<Pending>,
    sharing: Sharing,
}

impl Table {
    const fn new() -> Table {
        Table {
            entries: Entries::new(),
            by_content: Index::new(),
            by_range: Index::new(),
            pending: None,
            sharing: Sharing { ranges: 0, sharers: 0, saved: 0, peak_saved: 0, refused: 0 },
        }
    }

    /// hw_buffer_pool::allocate asked on `thread` for a buffer's bytes (None:
    /// not hashed): a live range with them, one more buffer holding it; else
    /// the bytes are left for the buffer's constructor to keep.
    fn allocate(&mut self, thread: ThreadId, content: Option<Content>) -> Option<PoolRange> {
        let given = content.and_then(|content| self.give(content));
        self.pending = Some(Pending { thread, new: content.filter(|_| given.is_none()) });
        given
    }

    /// A live range with `content` in it, one more buffer holding it.
    fn give(&mut self, content: Content) -> Option<PoolRange> {
        let (_, slot) = self.by_content.find(content.key(), |slot| self.entries.get(slot).content == content)?;
        let shared = self.entries.get_mut(slot);
        shared.holders = shared.holders.saturating_add(1);
        self.sharing.sharers += 1;
        self.sharing.saved += u64::from(content.bytes());
        self.sharing.peak_saved = self.sharing.peak_saved.max(self.sharing.saved);
        Some(shared.range)
    }

    /// The cell of `by_range` and the entry `range` is kept in.
    fn filed(&self, range: PoolRange) -> Option<(usize, Slot)> {
        self.by_range.find(range.key(), |slot| self.entries.get(slot).range == range)
    }

    /// A buffer made on `thread` has taken `range`: what its allocate left
    /// is done.
    fn pooled(&mut self, thread: ThreadId, range: PoolRange) -> Pooled {
        match self.pending.take_if(|pending| pending.thread == thread) {
            Some(Pending { new: Some(content), .. }) => self.keep(range, content),
            Some(Pending { new: None, .. }) => {}
            None if self.filed(range).is_some() => {}
            None => return Pooled::Unasked,
        }
        Pooled::Done
    }

    /// A range a buffer has just taken from the pool, with `content` in it.
    fn keep(&mut self, range: PoolRange, content: Content) {
        if self.filed(range).is_some() {
            return;
        }
        let Some(slot) = self.entries.put(Shared { content, range, holders: NonZeroU32::MIN }) else {
            self.sharing.refused += 1;
            return;
        };
        self.by_content.insert(content.key(), slot);
        self.by_range.insert(range.key(), slot);
        self.sharing.ranges += 1;
    }

    fn release(&mut self, range: PoolRange) -> Release {
        let Some((cell, slot)) = self.filed(range) else { return Release::Unknown };
        let shared = self.entries.get_mut(slot);
        if let Some(fewer) = NonZeroU32::new(shared.holders.get() - 1) {
            shared.holders = fewer;
            self.sharing.sharers -= 1;
            self.sharing.saved -= u64::from(shared.content.bytes());
            return Release::Kept;
        }
        let key = shared.content.key();
        let (by_content, _) = self.by_content.find(key, |kept| kept == slot).expect("filed by its bytes too");
        self.by_range.remove(cell, |slot| self.entries.get(slot).range.key());
        self.by_content.remove(by_content, |slot| self.entries.get(slot).content.key());
        self.entries.free(slot);
        self.sharing.ranges -= 1;
        Release::Freed
    }
}

/// The table as it is now.
pub fn sharing(thread: &Thread) -> Sharing {
    TABLE.with(thread, |table| table.sharing)
}

pub fn on_allocate(ctx: &mut Context<'_>) -> Flow<GeometryShareOnAllocateExit> {
    let Some(allocation) = PoolAllocation::at(ctx) else { return Flow::Continue };
    if allocation.bytes() < SMALLEST {
        return Flow::Continue;
    }
    let (thread, content) = (ThreadId::current(ctx.thread()), allocation.content());
    match TABLE.with(ctx.thread(), |table| table.allocate(thread, content)) {
        Some(range) => {
            allocation.give(ctx, range);
            Flow::Exit(GeometryShareOnAllocateExit::Shared)
        }
        None => Flow::Continue,
    }
}

pub fn on_pooled(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(buffer) = PooledBuffer::at(ctx) else { return Flow::Continue };
    // the count allocate was given: its range's bytes (allocate_range 0x3D3E32)
    if buffer.bytes() < SMALLEST {
        return Flow::Continue;
    }
    let (thread, range) = (ThreadId::current(ctx.thread()), buffer.range());
    if TABLE.with(ctx.thread(), |table| table.pooled(thread, range)) == Pooled::Unasked
        && let Some(content) = buffer.content()
    {
        TABLE.with(ctx.thread(), |table| table.keep(range, content));
    }
    Flow::Continue
}

pub fn on_deallocate(ctx: &mut Context<'_>) -> Flow<GeometryShareOnDeallocateExit> {
    let Some(range) = released_range(ctx) else { return Flow::Continue };
    if range.bytes() < SMALLEST {
        return Flow::Continue;
    }
    match TABLE.with(ctx.thread(), |table| table.release(range)) {
        Release::Kept => Flow::Exit(GeometryShareOnDeallocateExit::Kept),
        Release::Freed | Release::Unknown => Flow::Continue,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn content(pool: u32, hash: u32) -> Content {
        Content::made_up(pool, 48, 0x4000, hash)
    }

    fn range(first: u32) -> PoolRange {
        PoolRange::made_up(0x1000, first, first + 0x3FFF)
    }

    #[test]
    fn the_same_bytes_get_the_same_range_until_the_last_holder_gives_it_back() {
        let mut table = Box::new(Table::new());
        assert_eq!(table.give(content(1, 7)), None);
        table.keep(range(0), content(1, 7));
        assert_eq!(table.give(content(1, 7)), Some(range(0)));
        assert_eq!(table.give(content(1, 7)), Some(range(0)));
        assert_eq!(table.sharing, Sharing { ranges: 1, sharers: 2, saved: 0x8000, peak_saved: 0x8000, refused: 0 });
        // the constructor sees the range it was given: not a second entry
        table.keep(range(0), content(1, 7));
        assert_eq!(table.sharing.ranges, 1);
        assert_eq!(table.release(range(0)), Release::Kept);
        assert_eq!(table.release(range(0)), Release::Kept);
        assert_eq!(table.release(range(0)), Release::Freed);
        assert_eq!(table.release(range(0)), Release::Unknown);
        assert_eq!(table.give(content(1, 7)), None);
        assert_eq!(table.sharing, Sharing { ranges: 0, sharers: 0, saved: 0, peak_saved: 0x8000, refused: 0 });
    }

    #[test]
    fn other_bytes_another_pool_or_stride_are_not_the_same() {
        let mut table = Box::new(Table::new());
        table.keep(range(0), content(1, 7));
        assert_eq!(table.give(content(1, 8)), None);
        assert_eq!(table.give(content(2, 7)), None);
        assert_eq!(table.give(Content::made_up(1, 24, 0x4000, 7)), None);
        assert_eq!(table.give(Content::made_up(1, 48, 0x4004, 7)), None);
    }

    #[test]
    fn a_full_table_shares_what_it_has_and_counts_the_rest() {
        let mut table = Box::new(Table::new());
        for at in 0..TRACKED as u32 {
            table.keep(range(at * 0x4000), content(1, at));
        }
        table.keep(range(u32::MAX - 0x3FFF), content(1, u32::MAX));
        assert_eq!(table.sharing.refused, 1);
        assert_eq!(table.give(content(1, u32::MAX)), None);
        assert_eq!(table.give(content(1, 5)), Some(range(5 * 0x4000)));
        assert_eq!(table.release(range(u32::MAX - 0x3FFF)), Release::Unknown);
    }

    #[test]
    fn allocate_hashes_for_its_constructor_and_another_threads_in_between_leaves_it_to_hash() {
        let mut table = Box::new(Table::new());
        let (one, two) = (ThreadId::made_up(1), ThreadId::made_up(2));
        assert_eq!(table.allocate(one, Some(content(1, 7))), None);
        assert_eq!(table.pooled(one, range(0)), Pooled::Done);
        assert_eq!(table.allocate(one, Some(content(1, 7))), Some(range(0)));
        assert_eq!(table.pooled(one, range(0)), Pooled::Done);
        // bytes not hashed (allocate's content None): nothing kept
        assert_eq!(table.allocate(one, None), None);
        assert_eq!(table.pooled(one, range(0x4000)), Pooled::Done);
        assert_eq!(table.filed(range(0x4000)), None);
        // two threads' allocates, then their constructors
        assert_eq!(table.allocate(one, Some(content(1, 8))), None);
        assert_eq!(table.allocate(two, Some(content(1, 9))), None);
        assert_eq!(table.pooled(one, range(0x8000)), Pooled::Unasked);
        table.keep(range(0x8000), content(1, 8));
        assert_eq!(table.pooled(two, range(0xC000)), Pooled::Done);
        // a range given, its thread's word taken by another's: held, nothing to hash
        assert_eq!(table.allocate(one, Some(content(1, 9))), Some(range(0xC000)));
        assert_eq!(table.allocate(two, Some(content(1, 10))), None);
        assert_eq!(table.pooled(one, range(0xC000)), Pooled::Done);
        assert_eq!(table.give(content(1, 8)), Some(range(0x8000)));
        assert_eq!(table.sharing.ranges, 3);
    }

    /// The table as patch 164 kept it before #3599, every entry scanned.
    #[derive(Default)]
    struct Scanned {
        entries: Vec<Option<(Content, PoolRange, u32)>>,
        refused: u32,
    }

    impl Scanned {
        fn give(&mut self, content: Content) -> Option<PoolRange> {
            let (_, range, holders) = self.entries.iter_mut().flatten().find(|(kept, ..)| *kept == content)?;
            *holders += 1;
            Some(*range)
        }

        fn take(&mut self, range: PoolRange, content: Content) {
            if self.entries.iter().flatten().any(|(_, kept, _)| *kept == range) {
                return;
            }
            let shared = Some((content, range, 1));
            match self.entries.iter().position(Option::is_none) {
                Some(at) => self.entries[at] = shared,
                None if self.entries.len() < TRACKED => self.entries.push(shared),
                None => self.refused += 1,
            }
        }

        fn release(&mut self, range: PoolRange) -> Release {
            let Some(slot) = self.entries.iter_mut().find(|slot| slot.is_some_and(|(_, kept, _)| kept == range)) else {
                return Release::Unknown;
            };
            match slot {
                Some((_, _, holders)) if *holders > 1 => {
                    *holders -= 1;
                    Release::Kept
                }
                _ => {
                    *slot = None;
                    Release::Freed
                }
            }
        }
    }

    #[test]
    fn the_same_buffers_share_as_with_every_entry_scanned() {
        let mut table = Box::new(Table::new());
        let mut scanned = Scanned::default();
        let thread = ThreadId::made_up(1);
        let mut seed = 0x2545_F491u32;
        let mut random = move |below: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as usize % below
        };
        let (mut held, mut made) = (Vec::new(), 0u32);
        for _ in 0..30_000 {
            if held.is_empty() || random(5) < 3 {
                // 3000 contents, a third of them filed at one home near the
                // cells' end (runs that wrap), the rest spread
                let which = random(3000) as u32;
                let hash = match which % 3 {
                    0 => which * CELLS as u32 + CELLS as u32 - 2,
                    _ => which.wrapping_mul(0x9E37_79B9),
                };
                let content = Content::made_up(1 + which % 2, 48, 0x4000, hash);
                let given = table.allocate(thread, Some(content));
                assert_eq!(given, scanned.give(content));
                let range = given.unwrap_or_else(|| {
                    made += 1;
                    PoolRange::made_up(0x1000 + made % 7 * 0x10000, made * 0x4000, made * 0x4000 + 0x3FFF)
                });
                if given.is_none() {
                    assert_eq!(table.pooled(thread, range), Pooled::Done);
                    scanned.take(range, content);
                }
                held.push(range);
            } else {
                let range = held.swap_remove(random(held.len()));
                assert_eq!(table.release(range), scanned.release(range));
            }
        }
        assert_eq!(table.sharing.ranges as usize, scanned.entries.iter().flatten().count());
        assert_eq!(table.sharing.refused, scanned.refused);
        assert!(scanned.refused > 0 && table.sharing.sharers > 0, "full a while, and shared");
    }
}
