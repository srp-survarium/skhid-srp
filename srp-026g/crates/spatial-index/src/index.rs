//! The index: objects by key, found by frustum.

use core::marker::PhantomData;

use crate::frustum::{Corners, Frustum, PLANES};
use crate::group::{ALL_PLANES, GROUP_SLOTS, Held, Key, Members, TOP, Top};

/// The rooms an index keeps its objects in. The host has them (a `Vec`, pages
/// of its own): the index never allocates.
pub trait Store<T> {
    fn rooms(&mut self) -> Rooms<'_, T>;
}

/// A store's rooms, lent together.
pub struct Rooms<'a, T> {
    /// The objects that keep still. The index holds as many objects as fit here.
    pub still: Dense<'a, T>,
    /// Those that keep moving, held apart. It may be smaller: the ones it
    /// has no room for stay among the still.
    pub moving: Dense<'a, T>,
    /// A place for every key: as many as the still part's objects.
    pub places: &'a mut [Place],
}

/// One part's rooms: a [`Members`] for every [`GROUP_SLOTS`] objects, a
/// [`Top`] for every [`TOP`] of those.
pub struct Dense<'a, T> {
    pub tops: &'a mut [Top],
    pub members: &'a mut [Members<T>],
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
    slot: usize,
}

impl Cursor {
    pub const START: Cursor = Cursor { part: Part::Still, slot: 0 };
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

/// The index's ways of saving work, each one a test can switch off to
/// measure what it saves. None changes which objects a query finds.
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

/// One part: its rooms and how many objects it holds, the slots below that
/// number all taken.
struct Live<'a, T> {
    tops: &'a mut [Top],
    members: &'a mut [Members<T>],
    len: usize,
}

/// A slot's group among all, its group within its top, and its bit in that group's masks.
fn group_of(slot: usize) -> (usize, usize, u32) {
    (slot / GROUP_SLOTS, slot / GROUP_SLOTS % TOP, 1 << (slot % GROUP_SLOTS))
}

/// The bits of a group's first `held` slots.
fn first_slots(held: usize) -> u32 {
    if held >= GROUP_SLOTS { u32::MAX } else { (1 << held) - 1 }
}

impl<T: Copy> Live<'_, T> {
    fn room(&self) -> usize {
        self.members.len().min(self.tops.len() * TOP) * GROUP_SLOTS
    }

    fn groups(&self) -> usize {
        self.len.div_ceil(GROUP_SLOTS)
    }

    /// The objects the group holds.
    fn held_in(&self, group: usize) -> usize {
        (self.len - group * GROUP_SLOTS).min(GROUP_SLOTS)
    }

    fn held(&self, slot: usize) -> Held<T> {
        self.members[slot / GROUP_SLOTS].held(slot % GROUP_SLOTS).expect("a slot below len holds an object")
    }

    fn moved(&self, slot: usize) -> bool {
        let (group, lane, bit) = group_of(slot);
        self.tops[group / TOP].moved[lane] & bit != 0
    }

    fn stirred(&self, slot: usize) -> bool {
        let (group, lane, bit) = group_of(slot);
        self.tops[group / TOP].stirred[lane] & bit != 0
    }

    /// A slot's marks, and its group's summary to be made again.
    fn mark(&mut self, slot: usize, marks: Marks) {
        let (group, lane, bit) = group_of(slot);
        let top = &mut self.tops[group / TOP];
        top.mark_stale(lane);
        top.moved[lane] = if marks.moved { top.moved[lane] | bit } else { top.moved[lane] & !bit };
        top.stirred[lane] = if marks.stirred { top.stirred[lane] | bit } else { top.stirred[lane] & !bit };
    }

    /// Fills or empties a slot. Its marks go with it: an empty slot leaves
    /// none behind for its next object.
    fn put(&mut self, slot: usize, entry: Option<(Held<T>, Marks)>) {
        self.members[slot / GROUP_SLOTS].put(slot % GROUP_SLOTS, entry.map(|(held, _)| held));
        self.mark(slot, entry.map_or(Marks::default(), |(_, marks)| marks));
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

    /// The summaries of a top's groups whose objects changed, made again.
    #[cold]
    fn sum_up(&mut self, top: usize) {
        let mut stale = self.tops[top].stale();
        while stale != 0 {
            let lane = stale.trailing_zeros() as usize;
            stale &= stale - 1;
            let group = top * TOP + lane;
            // a group past the last has no objects: its summary takes no type, so no query takes it
            let held = if group < self.groups() { self.held_in(group) } else { 0 };
            let summary = match self.members.get(group) {
                Some(members) => members.summary(held),
                None => Members::<T>::default().summary(0),
            };
            self.tops[top].sum_up(lane, summary);
        }
    }

    /// Each object the frustum takes, from slot `first` on, until `found`
    /// says no more: the slot to go on from then.
    /// - A group none of whose objects is wanted or has a wanted type, or
    ///   whose box a plane has outside, is passed over.
    /// - One inside every plane is handed out by its marks and type bits.
    /// - A crossing one is tested against the planes it crosses, 32 objects a plane.
    #[inline(always)]
    fn visit(&mut self, frustum: &Frustum, kinds: u32, selection: Selection, first: usize, policy: Policy,
             found: &mut impl FnMut(T) -> bool) -> Option<usize> {
        // objects removed since the query stopped can have ended the part before `first`
        if first >= self.len {
            return None;
        }
        let (groups, first_group) = (self.groups(), first / GROUP_SLOTS);
        for top_index in first_group / TOP..groups.div_ceil(TOP) {
            if self.tops[top_index].stale() != 0 {
                self.sum_up(top_index);
            }
            let top = &self.tops[top_index];
            if selection == Selection::Moved && top.moved == [0; TOP] {
                continue;
            }
            let sorted = top.sort(frustum);
            for lane in 0..TOP {
                let group = top_index * TOP + lane;
                if group < first_group || group >= groups || sorted.outside >> lane & 1 != 0 {
                    continue;
                }
                let mut taken = first_slots(self.len - group * GROUP_SLOTS);
                if selection == Selection::Moved {
                    taken &= top.moved[lane];
                }
                if group == first_group {
                    taken &= u32::MAX << (first % GROUP_SLOTS);
                }
                let (any, all) = top.kinds(lane);
                if taken == 0 || any & kinds == 0 {
                    continue;
                }
                let members = &self.members[group];
                let mut crossed = match sorted.crossed(lane) {
                    0 => 0,
                    planes if policy.crossed_only => planes,
                    _ => ALL_PLANES,
                };
                while crossed != 0 && taken != 0 {
                    let plane = &frustum.planes[crossed.trailing_zeros() as usize % PLANES];
                    crossed &= crossed - 1;
                    taken &= !members.outside(plane);
                }
                if !(policy.whole_groups && all & kinds != 0) {
                    taken &= members.of_kinds(kinds);
                }
                while taken != 0 {
                    let slot = taken.trailing_zeros() as usize;
                    taken &= taken - 1;
                    if let Some(object) = members.object(slot)
                        && !found(object) {
                        return Some(group * GROUP_SLOTS + slot + 1);
                    }
                }
            }
        }
        None
    }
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
            dense.tops.fill(Top::default());
            dense.members.fill(Members::default());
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

    /// The objects it holds.
    pub fn len(&self) -> usize {
        self.still + self.moving
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The still objects and the moving ones it holds.
    pub fn held(&self) -> (usize, usize) {
        (self.still, self.moving)
    }

    /// The objects it can hold: the next after that is refused.
    pub fn room(&mut self) -> usize {
        let (still, _, places) = self.parts();
        still.room().min(places.len())
    }

    fn parts(&mut self) -> (Live<'_, T>, Live<'_, T>, &mut [Place]) {
        let rooms = self.store.rooms();
        (Live { tops: rooms.still.tops, members: rooms.still.members, len: self.still },
         Live { tops: rooms.moving.tops, members: rooms.moving.members, len: self.moving }, rooms.places)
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
        dense.members[slot / GROUP_SLOTS].replace(slot % GROUP_SLOTS, corners, kinds);
        dense.mark(slot, Marks { moved, stirred: true });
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
            for group in 0..dense.groups() {
                let (top, lane) = (group / TOP, group % TOP);
                let mut moved = core::mem::take(&mut dense.tops[top].moved[lane]);
                while moved != 0 {
                    let slot = group * GROUP_SLOTS + moved.trailing_zeros() as usize;
                    moved &= moved - 1;
                    each(dense.held(slot).object);
                }
                if whole {
                    let all = first_slots(dense.held_in(group));
                    *wrong += (all & (dense.tops[top].stirred[lane] ^ wanted)).count_ones() as usize;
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
            for group in 0..dense.groups() {
                dense.tops[group / TOP].stirred[group % TOP] = 0;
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
        let mut first = from.slot;
        if from.part == Part::Still {
            if let Some(slot) = still.visit(frustum, kinds, selection, first, policy, &mut found) {
                return Some(Cursor { part: Part::Still, slot });
            }
            first = 0;
        }
        moving.visit(frustum, kinds, selection, first, policy, &mut found).map(|slot| Cursor { part: Part::Moving, slot })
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
        (into.still, into.moving, into.unordered) = (self.still, self.moving, self.unordered);
        (into.keys, into.free, into.frames, into.count) = (self.keys, self.free, self.frames, self.count);
        let from = self.store.rooms();
        let to = into.store.rooms();
        if to.places.len() < from.places.len() {
            return None;
        }
        to.places[..from.places.len()].copy_from_slice(from.places);
        for (from, to) in [(from.still, to.still), (from.moving, to.moving)] {
            if to.tops.len() < from.tops.len() || to.members.len() < from.members.len() {
                return None;
            }
            to.tops[..from.tops.len()].copy_from_slice(from.tops);
            to.members[..from.members.len()].copy_from_slice(from.members);
        }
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
