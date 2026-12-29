//! The index: objects by key, found by frustum.

use core::marker::PhantomData;

use crate::block::{ALL_PLANES, Block, Coverage, GROUP, GROUP_SLOTS, Group, Held, Key, LANES, Summary};
use crate::frustum::{Corners, Frustum};

/// The rooms an index keeps its objects in. The host has them (a `Vec`, pages
/// of its own): the index never allocates.
pub trait Store<T> {
    fn rooms(&mut self) -> Rooms<'_, T>;
}

/// A store's rooms, lent together.
pub struct Rooms<'a, T> {
    /// The objects that keep still: one block for four objects, one group
    /// for [`GROUP`] blocks. The index holds as many objects as fit here.
    pub still: Dense<'a, T>,
    /// Those that keep moving, held apart. It may be smaller: the ones it
    /// has no room for stay among the still.
    pub moving: Dense<'a, T>,
    /// A place for every key: as many as the still part's objects.
    pub places: &'a mut [Place],
}

/// One part's rooms.
pub struct Dense<'a, T> {
    pub blocks: &'a mut [Block<T>],
    pub groups: &'a mut [Group],
}

/// Where a key's object is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Place {
    /// Never handed out.
    #[default]
    Unused,
    /// Handed out and given back; the next free key after it.
    Free(Option<Key>),
    Still(u32),
    Moving(u32),
}

/// Which of an index's two parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Still,
    Moving,
}

/// The index has no room for another object: the host gives it more
/// ([`Index::grown`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Full;

/// Which objects a query wants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Selection {
    All,
    /// Only those marked moved since the frame's reset.
    Moved,
}

/// Where a query that was stopped goes on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cursor {
    part: Part,
    block: usize,
}

impl Cursor {
    pub const START: Cursor = Cursor { part: Part::Still, block: 0 };
}

/// A slot's sort key, for [`Index::ordered`]: room the host lends.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Ordered {
    curve: u32,
    part: u8,
    slot: u32,
}

/// The frames of one count of which objects were updated.
const COUNT_FRAMES: u32 = 64;
/// The still objects updated during a count that make setting them apart worth an ordering:
/// each widens the box around its group for as long as it stays.
const RESTLESS_WORTH: usize = 4;
/// The moving objects no update touched during a count that make putting them back worth one:
/// one costs only its own test.
const CALM_WORTH: usize = GROUP_SLOTS;
/// The still objects added since the last ordering that make another worth it, at least.
const UNORDERED_WORTH: usize = 256;

/// One part: its rooms and how many objects it holds, the slots below that
/// number all taken.
struct Live<'a, T> {
    blocks: &'a mut [Block<T>],
    groups: &'a mut [Group],
    len: usize,
}

impl<T: Copy> Live<'_, T> {
    fn room(&self) -> usize {
        (self.blocks.len() * LANES).min(self.groups.len() * GROUP_SLOTS)
    }

    fn held(&self, slot: usize) -> Held<T> {
        self.blocks[slot / LANES].held(slot % LANES).expect("a slot below len holds an object")
    }

    fn bit(slot: usize) -> u32 {
        1 << (slot % GROUP_SLOTS)
    }

    fn moved(&self, slot: usize) -> bool {
        self.groups[slot / GROUP_SLOTS].moved & Self::bit(slot) != 0
    }

    fn stirred(&self, slot: usize) -> bool {
        self.groups[slot / GROUP_SLOTS].stirred & Self::bit(slot) != 0
    }

    /// Fills or empties a slot. Its marks go with it: an empty slot leaves
    /// none behind for its next object.
    fn put(&mut self, slot: usize, entry: Option<(Held<T>, Marks)>) {
        let marks = entry.map_or(Marks::default(), |(_, marks)| marks);
        self.blocks[slot / LANES].put(slot % LANES, entry.map(|(held, _)| held));
        let group = &mut self.groups[slot / GROUP_SLOTS];
        let bit = Self::bit(slot);
        group.summary = None;
        group.moved = if marks.moved { group.moved | bit } else { group.moved & !bit };
        group.stirred = if marks.stirred { group.stirred | bit } else { group.stirred & !bit };
    }

    /// Adds an object at the end; its slot.
    fn push(&mut self, held: Held<T>, marks: Marks) -> usize {
        let slot = self.len;
        self.len += 1;
        self.put(slot, Some((held, marks)));
        slot
    }

    /// Takes a slot's object out. The last object moves into its place: that
    /// object's key, for the caller to note its new slot.
    fn swap_remove(&mut self, slot: usize) -> Option<Key> {
        let last = self.len - 1;
        let moved = (slot != last).then(|| {
            let held = self.held(last);
            let marks = Marks { moved: self.moved(last), stirred: self.stirred(last) };
            self.put(slot, Some((held, marks)));
            held.key
        });
        self.put(last, None);
        self.len = last;
        moved
    }

    /// The group's summary, made again on its first use after its objects changed.
    #[inline(always)]
    fn summary(&mut self, group: usize) -> Summary {
        if let Some(summary) = self.groups[group].summary {
            return summary;
        }
        let end = ((group + 1) * GROUP).min(self.len.div_ceil(LANES));
        let summary = Summary::of(&self.blocks[(group * GROUP).min(end)..end]);
        self.groups[group].summary = Some(summary);
        summary
    }

    /// Each object the frustum takes, from block `first` on, until `found`
    /// says no more: the block to go on from then.
    /// - A group none of whose objects has a wanted type, or whose box a
    ///   plane has outside, is passed over.
    /// - One inside every plane whose objects all have a wanted type is
    ///   handed out as it lies.
    /// - A crossing one is tested against the planes it crosses.
    #[inline(always)]
    fn visit(&mut self, frustum: &Frustum, kinds: u32, selection: Selection, first: usize, policy: Policy,
             found: &mut impl FnMut(T) -> bool) -> Option<usize> {
        let blocks = self.len.div_ceil(LANES);
        // objects removed since the query stopped can have ended the part before `first`
        if first >= blocks {
            return None;
        }
        for group in first / GROUP..blocks.div_ceil(GROUP) {
            let wanted = match selection {
                Selection::All => u32::MAX,
                Selection::Moved => self.groups[group].moved,
            };
            if wanted == 0 {
                continue;
            }
            let summary = self.summary(group);
            if summary.any & kinds == 0 {
                continue;
            }
            let tested = match summary.bounds.coverage(frustum) {
                Coverage::Outside => continue,
                Coverage::Whole => 0,
                Coverage::Crossing(planes) if policy.crossed_only => planes,
                Coverage::Crossing(_) => ALL_PLANES,
            };
            let every_kind = summary.all & kinds != 0;
            let start = first.max(group * GROUP);
            let end = blocks.min((group + 1) * GROUP);
            let blocks = self.blocks[start..end].iter().enumerate().map(|(offset, block)| (start + offset, block));
            if policy.whole_groups && tested == 0 && every_kind && wanted == u32::MAX {
                for (index, block) in blocks {
                    let mut more = true;
                    for lane in 0..LANES {
                        if let Some(object) = block.object(lane) {
                            more &= found(object);
                        }
                    }
                    if !more {
                        return Some(index + 1);
                    }
                }
                continue;
            }
            for (index, block) in blocks {
                let eligible = (wanted >> ((index % GROUP) * LANES)) & 0xF;
                if eligible == 0 {
                    continue;
                }
                let inside = if tested == 0 { 0xF } else { block.inside(frustum, tested) };
                let of_kinds = if policy.whole_groups && every_kind { 0xF } else { block.of_kinds(kinds) };
                let mut taken = eligible & inside & of_kinds;
                let mut more = true;
                while taken != 0 {
                    let lane = taken.trailing_zeros() as usize;
                    taken &= taken - 1;
                    if let Some(object) = block.object(lane) {
                        more &= found(object);
                    }
                }
                if !more {
                    return Some(index + 1);
                }
            }
        }
        None
    }
}

/// The index's ways of saving work, each one a test can switch off to
/// measure what it saves. Neither changes which objects a query finds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Policy {
    /// The objects updated lately are held apart from the others.
    pub apart: bool,
    /// A crossing group's objects are tested against the planes it crosses only.
    pub crossed_only: bool,
    /// A group's type bits are looked at once for all its objects.
    pub whole_groups: bool,
}

/// An object's marks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Marks {
    moved: bool,
    stirred: bool,
}

/// Objects with a box and type bits each, found by frustum.
///
/// The objects that keep being updated are held apart from the others, so the
/// boxes around groups of still objects stay small. Which is which is counted
/// over [`COUNT_FRAMES`] frame resets and acted on when the index is put in
/// order ([`Index::ordered`]): an update itself leaves an object where it is.
pub struct Index<T, S> {
    store: S,
    still: usize,
    moving: usize,
    /// The still objects added since they were last put in space order.
    unordered: usize,
    /// The keys ever handed out, and the first of those given back.
    keys: usize,
    free: Option<Key>,
    /// The frame resets of the count running.
    frames: u32,
    /// What the last whole count found.
    count: Count,
    policy: Policy,
    _objects: PhantomData<T>,
}

/// The objects' update marks at the end of a whole count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Count {
    /// Too few objects in the wrong part: the marks were cleared for the next count.
    Settled,
    /// Enough to order by: the marks are kept until [`Index::ordered`] has read them.
    Unsettled,
}

impl<T: Copy, S: Store<T>> Index<T, S> {
    /// An empty index in `store`'s rooms, whatever they held.
    pub fn new(mut store: S) -> Index<T, S> {
        let rooms = store.rooms();
        for dense in [rooms.still, rooms.moving] {
            dense.blocks.fill(Block::default());
            dense.groups.fill(Group::default());
        }
        rooms.places.fill(Place::Unused);
        Index {
            store,
            still: 0,
            moving: 0,
            unordered: 0,
            keys: 0,
            free: None,
            frames: 0,
            count: Count::Settled,
            policy: Policy { apart: true, crossed_only: true, whole_groups: true },
            _objects: PhantomData,
        }
    }

    #[cfg(test)]
    pub(crate) fn with_policy(mut self, policy: Policy) -> Index<T, S> {
        self.policy = policy;
        self
    }

    /// The still objects and the moving ones it holds.
    pub fn held(&self) -> (usize, usize) {
        (self.still, self.moving)
    }

    /// The objects it holds.
    pub fn len(&self) -> usize {
        self.still + self.moving
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The objects it can hold: the next after that is refused.
    pub fn room(&mut self) -> usize {
        let still = self.still;
        let rooms = self.store.rooms();
        let places = rooms.places.len();
        Live { blocks: rooms.still.blocks, groups: rooms.still.groups, len: still }.room().min(places)
    }

    fn parts(&mut self) -> (Live<'_, T>, Live<'_, T>, &mut [Place]) {
        let rooms = self.store.rooms();
        (Live { blocks: rooms.still.blocks, groups: rooms.still.groups, len: self.still },
         Live { blocks: rooms.moving.blocks, groups: rooms.moving.groups, len: self.moving }, rooms.places)
    }

    fn place(&mut self, key: Key) -> Option<(Part, usize)> {
        match self.store.rooms().places.get(key.index()).copied()? {
            Place::Still(slot) => Some((Part::Still, slot as usize)),
            Place::Moving(slot) => Some((Part::Moving, slot as usize)),
            Place::Unused | Place::Free(_) => None,
        }
    }

    /// Adds an object among the still ones; its key.
    pub fn insert(&mut self, object: T, corners: Corners, kinds: u32, moved: bool) -> Result<Key, Full> {
        if self.len() >= self.room() {
            return Err(Full);
        }
        let key = match self.free {
            Some(key) => {
                let Place::Free(next) = self.store.rooms().places[key.index()] else { unreachable!("a free key's place says so") };
                self.free = next;
                key
            }
            None => {
                self.keys += 1;
                Key::at(self.keys - 1)
            }
        };
        let (mut still, _, places) = self.parts();
        let slot = still.push(Held { object, key, corners, kinds }, Marks { moved, stirred: false });
        places[key.index()] = Place::Still(slot as u32);
        self.still += 1;
        self.unordered += 1;
        Ok(key)
    }

    /// The object's new box, type bits and moved mark. False for a key that names none.
    pub fn update(&mut self, key: Key, corners: Corners, kinds: u32, moved: bool) -> bool {
        let Some((part, slot)) = self.place(key) else { return false };
        let (mut still, mut moving, _) = self.parts();
        let dense = if part == Part::Still { &mut still } else { &mut moving };
        let object = dense.held(slot).object;
        dense.put(slot, Some((Held { object, key, corners, kinds }, Marks { moved, stirred: true })));
        true
    }

    /// Takes the object out; its key is free for another.
    pub fn remove(&mut self, key: Key) -> Option<T> {
        let (part, slot) = self.place(key)?;
        let free = self.free;
        let (mut still, mut moving, places) = self.parts();
        let (dense, place): (&mut Live<'_, T>, fn(u32) -> Place) = match part {
            Part::Still => (&mut still, Place::Still),
            Part::Moving => (&mut moving, Place::Moving),
        };
        let object = dense.held(slot).object;
        if let Some(filler) = dense.swap_remove(slot) {
            places[filler.index()] = place(slot as u32);
        }
        places[key.index()] = Place::Free(free);
        self.free = Some(key);
        match part {
            Part::Still => self.still -= 1,
            Part::Moving => self.moving -= 1,
        }
        Some(object)
    }

    /// The object a key names, with its box and whether it is marked moved.
    pub fn get(&mut self, key: Key) -> Option<(T, Corners, bool)> {
        let (part, slot) = self.place(key)?;
        let (still, moving, _) = self.parts();
        let dense = if part == Part::Still { still } else { moving };
        let held = dense.held(slot);
        Some((held.object, held.corners, dense.moved(slot)))
    }

    /// The frame's reset: every object marked moved, once, its mark cleared.
    pub fn clear_moved(&mut self, mut each: impl FnMut(T)) {
        let (whole, apart) = (self.frames + 1 >= COUNT_FRAMES && self.count == Count::Settled, self.policy.apart);
        let (mut still, mut moving, _) = self.parts();
        // the still objects updated during the count, the moving ones not
        let (mut restless, mut calm) = (0, 0);
        for (dense, wrong, wanted) in [(&mut still, &mut restless, 0), (&mut moving, &mut calm, u32::MAX)] {
            for group in 0..dense.len.div_ceil(GROUP_SLOTS) {
                let mut moved = core::mem::take(&mut dense.groups[group].moved);
                while moved != 0 {
                    let slot = group * GROUP_SLOTS + moved.trailing_zeros() as usize;
                    moved &= moved - 1;
                    each(dense.held(slot).object);
                }
                if whole {
                    let held = (dense.len - group * GROUP_SLOTS).min(GROUP_SLOTS);
                    let all = if held == GROUP_SLOTS { u32::MAX } else { (1 << held) - 1 };
                    *wrong += (all & (dense.groups[group].stirred ^ wanted)).count_ones() as usize;
                }
            }
        }
        if !whole {
            self.frames = (self.frames + 1).min(COUNT_FRAMES);
            return;
        }
        if apart && (restless >= RESTLESS_WORTH || calm >= CALM_WORTH) {
            self.count = Count::Unsettled;
            return;
        }
        for dense in [&mut still, &mut moving] {
            for group in &mut dense.groups[..dense.len.div_ceil(GROUP_SLOTS)] {
                group.stirred = 0;
            }
        }
        self.frames = 0;
    }

    /// Each object the frustum takes whose type bits share one with `kinds`,
    /// from `from` on, until `found` says no more: where to go on then, None
    /// at the end. Objects may be removed between two parts of one query;
    /// one removed is not handed out afterwards.
    #[inline]
    pub fn visit(&mut self, frustum: &Frustum, kinds: u32, selection: Selection, from: Cursor,
                 mut found: impl FnMut(T) -> bool) -> Option<Cursor> {
        let policy = self.policy;
        let (mut still, mut moving, _) = self.parts();
        let mut first = from.block;
        if from.part == Part::Still {
            if let Some(block) = still.visit(frustum, kinds, selection, first, policy, &mut found) {
                return Some(Cursor { part: Part::Still, block });
            }
            first = 0;
        }
        moving.visit(frustum, kinds, selection, first, policy, &mut found).map(|block| Cursor { part: Part::Moving, block })
    }

    /// Whether [`Index::ordered`] would pay: a quarter of the still objects
    /// (or [`UNORDERED_WORTH`]) are new, or a count found enough objects in the wrong part.
    pub fn wants_order(&self) -> bool {
        self.unordered >= (self.still / 4).max(UNORDERED_WORTH) || self.count == Count::Unsettled
    }

    /// The same objects under the same keys in `into`'s rooms: those not
    /// updated lately in space order (by their boxes' centres along a Morton
    /// curve), so a group's box is small, the others apart from them.
    /// `scratch` is room for a key an object; None when it or `into` is too small.
    pub fn ordered(&mut self, scratch: &mut [Ordered], into: S) -> Option<Index<T, S>> {
        let mut into = Index::new(into);
        into.policy = self.policy;
        if scratch.len() < self.len() || into.room() < self.len() {
            return None;
        }
        let (keys, free, frames, apart) = (self.keys, self.free, self.frames, self.policy.apart);
        // after a whole count an unmarked object rests; during one it has only not been updated yet
        let whole = self.count == Count::Unsettled;
        let (still, moving, places) = self.parts();
        let rests = |part: u8, slot: usize| match part {
            0 => !(apart && still.stirred(slot)),
            _ => whole && !moving.stirred(slot),
        };
        let centre = |corners: &Corners| [0, 1, 2].map(|axis| (corners[axis] + corners[axis + 3]) * 0.5);
        let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        let mut count = 0;
        {
            let (mut new_still, mut new_moving, new_places) = into.parts();
            let shared = places.len().min(new_places.len());
            new_places[..shared].copy_from_slice(&places[..shared]);
            for (part, dense) in [(0u8, &still), (1, &moving)] {
                for slot in 0..dense.len {
                    let held = dense.held(slot);
                    if !rests(part, slot) && new_moving.len < new_moving.room() {
                        // a whole count is used up: the next starts with no marks
                        let marks = Marks { moved: dense.moved(slot), stirred: dense.stirred(slot) && !whole };
                        let at = new_moving.push(held, marks);
                        new_places[held.key.index()] = Place::Moving(at as u32);
                        continue;
                    }
                    let at = centre(&held.corners);
                    for axis in 0..3 {
                        (lo[axis], hi[axis]) = (lo[axis].min(at[axis]), hi[axis].max(at[axis]));
                    }
                    scratch[count] = Ordered { curve: 0, part, slot: slot as u32 };
                    count += 1;
                }
            }
            for ordered in &mut scratch[..count] {
                let dense = if ordered.part == 0 { &still } else { &moving };
                let at = centre(&dense.held(ordered.slot as usize).corners);
                let cell = |axis: usize| ((at[axis] - lo[axis]) / (hi[axis] - lo[axis]).max(f32::MIN_POSITIVE) * 1023.0) as u32;
                ordered.curve = morton(cell(0)) | morton(cell(1)) << 1 | morton(cell(2)) << 2;
            }
            scratch[..count].sort_unstable();
            for ordered in &scratch[..count] {
                let dense = if ordered.part == 0 { &still } else { &moving };
                let slot = ordered.slot as usize;
                let held = dense.held(slot);
                // an object the moving part had no room for keeps its mark for the count running
                let marks = Marks { moved: dense.moved(slot), stirred: dense.stirred(slot) && !whole };
                let at = new_still.push(held, marks);
                new_places[held.key.index()] = Place::Still(at as u32);
            }
            (into.still, into.moving) = (new_still.len, new_moving.len);
        }
        (into.keys, into.free, into.frames) = (keys, free, if whole { 0 } else { frames });
        Some(into)
    }

    /// The same objects under the same keys, in the same order, in `into`'s
    /// (larger) rooms; None when they are too small.
    pub fn grown(&mut self, into: S) -> Option<Index<T, S>> {
        let mut into = Index::new(into);
        into.policy = self.policy;
        if into.room() < self.len() {
            return None;
        }
        (into.still, into.moving, into.unordered) = (self.still, self.moving, self.unordered);
        (into.keys, into.free, into.frames, into.count) = (self.keys, self.free, self.frames, self.count);
        let from = self.store.rooms();
        let to = into.store.rooms();
        for (from, to) in [(from.still, to.still), (from.moving, to.moving)] {
            let blocks = from.blocks.len().min(to.blocks.len());
            to.blocks[..blocks].copy_from_slice(&from.blocks[..blocks]);
            let groups = from.groups.len().min(to.groups.len());
            to.groups[..groups].copy_from_slice(&from.groups[..groups]);
        }
        let places = from.places.len().min(to.places.len());
        to.places[..places].copy_from_slice(&from.places[..places]);
        Some(into)
    }

    /// Every object with its key, in no order that means anything (a check's).
    pub fn each(&mut self, mut each: impl FnMut(Key, T, Corners, bool)) {
        let (still, moving, _) = self.parts();
        for dense in [still, moving] {
            for slot in 0..dense.len {
                let held = dense.held(slot);
                each(held.key, held.object, held.corners, dense.moved(slot));
            }
        }
    }

    /// The rooms, the index let go.
    pub fn into_store(self) -> S {
        self.store
    }
}

/// A 10-bit cell index's bits three apart (a Morton key's axis).
fn morton(cell: u32) -> u32 {
    (0..10).fold(0, |key, bit| key | (cell >> bit & 1) << (3 * bit))
}

const _: () = assert!(ALL_PLANES == 0x3F);
