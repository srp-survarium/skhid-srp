//! Sensors in the game's memory, for patch 510 (sensors): who is in an anomaly's zone, in a base's, over a trap or where
//! somebody would come back. A sensor is a part of what it belongs to, which hears from it as its [`Watcher`]. All of it
//! goes on on the match's own thread; what a sensor remembers may be gone from the match since, and the game counts who
//! remembers it.
//!
//! The data of a step. A sensor has one to three shapes and, in the game's memory, the list of who is in it: players,
//! so at most a match's 20, each a word (the game's counted reference to what a body of the physics world is
//! remembered by). A match has some tens of sensors that are on, and each is asked once a tick: what its shapes meet in
//! the physics world is compared with the list, and whose it is hears who left, who came and who is there. All of a
//! step's own lists are [`Seen`]: a fixed place on the stack for [`MOST`] things, nothing from the heap. A thing in one
//! has no count of its own: it is read and written within the step, and is alive for that long by the count of the
//! list it was read from or of the body it was found by. Whose a thing is (the player) is asked of the game once and
//! kept with it.

use alloc::vec::Vec;
use core::cell::Cell;
use core::ffi::c_void;
use core::marker::PhantomData;
use core::mem::{ManuallyDrop, MaybeUninit};
use core::sync::atomic::{AtomicU32, Ordering};

use engine_math::{GameTime, Vec3};
use game_core::reach::{self, Solid, Stand};
use physics::primitive::Kind;

use super::context::Context;
use super::hook::Thread;
use super::shapes::{Primitive, QueriedObject, QueriedWorld, Shape};
use super::world::read;
use crate::frame::{GameMatrix, then, to_game};
use crate::raw::{self, image, site};
use crate::world_questions::are_in_each_other;

/// The line of the game's own file that gives such a count back.
const FREE_LINE: u32 = 0x14;

/// How many things a sensor has at once at the most: three times a match's players, for whatever else a sensor of a
/// mode may want beside them. More stop the game.
pub(super) const MOST: usize = 64;

/// Whose a thing is, once somebody asked: it is the same for as long as the thing is there.
#[derive(Clone, Copy)]
enum Whose {
    NotAsked,
    Nobodys,
    Players(raw::Player),
}

/// A thing of the physics world that is remembered. It may be gone.
pub(super) struct Thing {
    holder: raw::ZoneHolder,
    whose: Cell<Whose>,
}

impl Thing {
    /// One with a count of its own, which it gives back when it is dropped.
    ///
    /// # Safety
    /// `holder` is live: somebody has a count of it while the call runs.
    unsafe fn of(holder: raw::ZoneHolder) -> Thing {
        // SAFETY: the caller's.
        let thing = ManuallyDrop::into_inner(unsafe { Thing::seen(holder) });
        thing.counter().fetch_add(1, Ordering::SeqCst);
        thing
    }

    /// One without a count of its own: it is never dropped.
    ///
    /// # Safety
    /// `holder` is live for as long as what is made of it is used: somebody else has a count of it.
    unsafe fn seen(holder: raw::ZoneHolder) -> ManuallyDrop<Thing> {
        ManuallyDrop::new(Thing { holder, whose: Cell::new(Whose::NotAsked) })
    }

    fn counter(&self) -> &AtomicU32 {
        // SAFETY: alive while there is a count of it, as this is; its count is only ever changed so.
        unsafe { AtomicU32::from_ptr(self.holder.count()) }
    }

    fn object(&self) -> Option<raw::SensedBody> {
        // SAFETY: as in `counter`.
        unsafe { self.holder.object() }
    }

    pub fn is_gone(&self) -> bool {
        self.object().is_none()
    }

    /// The player that it is.
    pub fn player(&self) -> Option<raw::Player> {
        match self.whose.get() {
            Whose::Players(player) => Some(player),
            Whose::Nobodys => None,
            Whose::NotAsked => {
                // SAFETY: a thing that is not gone is live, and so is whose it is.
                let player = unsafe { raw::engine_collision_owner(Some(self.object()?.owner()?)) };
                self.whose.set(player.map_or(Whose::Nobodys, Whose::Players));
                player
            }
        }
    }

    /// Whose place in the match it is.
    fn place(&self) -> Option<u8> {
        // SAFETY: a live player.
        self.player().map(|player| unsafe { read(player.place()) })
    }

    /// Gives back a count that was taken for it, or that a list had of it: its memory with the last.
    ///
    /// # Safety
    /// There is such a count, and nobody else gives it back.
    unsafe fn release(&self) {
        if self.counter().fetch_sub(1, Ordering::SeqCst) != 1 {
            return;
        }
        // SAFETY: this was the last count of it: its memory goes back to whose it is.
        unsafe {
            raw::engine_mt_free(
                self.holder.allocator(),
                self.holder.address() as usize as *mut c_void,
                image::LOOSE_PTR_FREED_BY as usize as *const u8,
                image::LOOSE_PTR_FILE as usize as *const u8,
                FREE_LINE,
            );
        }
    }
}

impl Clone for Thing {
    fn clone(&self) -> Thing {
        // SAFETY: this one's count.
        let thing = unsafe { Thing::of(self.holder) };
        thing.whose.set(self.whose.get());
        thing
    }
}

impl PartialEq for Thing {
    fn eq(&self, other: &Thing) -> bool {
        self.object() == other.object()
    }
}

impl Drop for Thing {
    fn drop(&mut self) {
        // SAFETY: one that is dropped has a count of its own (`of`); `seen` ones never are.
        unsafe { self.release() }
    }
}

/// Things of one step of a sensor, in a fixed place: at most [`MOST`], none with a count of its own.
pub(super) struct Seen {
    things: [MaybeUninit<ManuallyDrop<Thing>>; MOST],
    count: usize,
}

impl Seen {
    /// None yet: made where it is used, so that its room is never copied.
    #[inline(always)]
    pub fn new() -> Seen {
        Seen { things: [const { MaybeUninit::uninit() }; MOST], count: 0 }
    }

    /// # Safety
    /// `holder` is live for as long as this is used: somebody has a count of it.
    unsafe fn push(&mut self, holder: raw::ZoneHolder) {
        assert!(self.count < MOST, "sensors: more things in one than a match has");
        // SAFETY: the caller's.
        self.things[self.count].write(unsafe { Thing::seen(holder) });
        self.count += 1;
    }

    pub fn things(&self) -> &[Thing] {
        // SAFETY: the first `count` are written, and a thing that is never dropped is laid out as a thing.
        unsafe { core::slice::from_raw_parts(self.things.as_ptr().cast::<Thing>(), self.count) }
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    pub fn has(&self, thing: &Thing) -> bool {
        self.things().iter().any(|one| one == thing)
    }

    /// Only those for whom `stays` holds, in their order.
    fn retain(&mut self, mut stays: impl FnMut(&Thing) -> bool) {
        let mut kept = 0;
        for at in 0..self.count {
            if stays(&self.things()[at]) {
                self.things.swap(kept, at);
                kept += 1;
            }
        }
        self.count = kept;
    }

    fn extend(&mut self, more: &Seen) {
        for thing in more.things() {
            // SAFETY: as live as in `more`.
            unsafe { self.push(thing.holder) };
            self.things()[self.count - 1].whose.set(thing.whose.get());
        }
    }

    /// By the players' places in the match, which are the same in every player's game; those of one place, and those
    /// of none, as they were.
    fn sort(&mut self) {
        if self.count < 2 {
            return;
        }
        let mut places = [None; MOST];
        for (place, thing) in places.iter_mut().zip(self.things()) {
            *place = thing.place();
        }
        for at in 1..self.count {
            let mut to = at;
            while to > 0 && places[to - 1] > places[to] {
                places.swap(to - 1, to);
                self.things.swap(to - 1, to);
                to -= 1;
            }
        }
    }

    /// A count for each, so that they outlive the list they were read from.
    pub fn keep(&self) {
        self.things().iter().for_each(|thing| {
            thing.counter().fetch_add(1, Ordering::SeqCst);
        });
    }

    /// Gives back the count that each was kept by, or that the list had which they were moved out of.
    ///
    /// # Safety
    /// Each has such a count.
    pub unsafe fn release(&self) {
        // SAFETY: the caller's.
        self.things().iter().for_each(|thing| unsafe { thing.release() });
    }
}

/// A list of such things that the game made, and frees with whose it is.
#[derive(Clone, Copy)]
pub(super) struct Things(raw::SensedList);

impl Things {
    /// # Safety
    /// `list` is a live thing's own, on the thread that changes it.
    pub unsafe fn of(list: raw::SensedList) -> Things {
        Things(list)
    }

    fn count(self) -> usize {
        // SAFETY: `of`'s contract.
        let (first, end) = unsafe { (self.0.begin(), self.0.end()) };
        first.zip(end).and_then(|(first, end)| end.index_from(first)).unwrap_or(0)
    }

    /// What the entry at a place remembers.
    fn holder(self, at: usize) -> raw::ZoneHolder {
        // SAFETY: `of`'s contract: one of the list's own entries, each of which has a thing.
        unsafe { self.0.begin().expect("sensors: a list's entries").at(at).holder().expect("sensors: a thing") }
    }

    pub fn is_empty(self) -> bool {
        self.count() == 0
    }

    /// Those in it now, each with a count of its own.
    pub fn read(self) -> Vec<Thing> {
        // SAFETY: an entry has a count of its own.
        (0..self.count()).map(|at| unsafe { Thing::of(self.holder(at)) }).collect()
    }

    /// Those in it now, for as long as nothing takes them out of it.
    pub fn see(self, seen: &mut Seen) {
        // SAFETY: the list has a count of each.
        (0..self.count()).for_each(|at| unsafe { seen.push(self.holder(at)) });
    }

    /// Nothing is in it any more.
    pub fn clear(self) {
        let count = self.count();
        // SAFETY: `of`'s contract; an entry's count goes with it.
        unsafe {
            self.0.set_end(self.0.begin());
            (0..count).for_each(|at| Thing::seen(self.holder(at)).release());
        }
    }

    /// One more in it, for which a count is taken.
    pub fn push(self, thing: &Thing) {
        thing.counter().fetch_add(1, Ordering::SeqCst);
        // SAFETY: the count that was just taken.
        unsafe { self.push_counted(thing.holder) };
    }

    /// # Safety
    /// The caller has a count of `holder` that is the list's from now on.
    unsafe fn push_counted(self, holder: raw::ZoneHolder) {
        // SAFETY: the entry after the list's last is its own, and has the thing's count from now on; a list without room
        // for it gets more, and counts the thing itself: the caller's count is given back then.
        unsafe {
            match self.0.end() {
                Some(end) if self.0.room() != Some(end) => {
                    end.set_holder(Some(holder));
                    self.0.set_end(Some(end.at(1)));
                }
                end => {
                    let mut entry = raw::ZoneEntryStorage::zeroed();
                    entry.handle().set_holder(Some(holder));
                    raw::engine_sensed_list_grow(Some(self.0), end, Some(entry.handle()));
                    Thing::seen(holder).release();
                }
            }
        }
    }

    /// Those for whom `goes` holds are in it no more: they are in `out`, each with the count the list had of it.
    fn move_out(self, mut goes: impl FnMut(&Thing) -> bool, out: &mut Seen) {
        let (count, mut kept) = (self.count(), 0);
        for at in 0..count {
            let holder = self.holder(at);
            // SAFETY: `of`'s contract: the list's own entries, and its count of the thing.
            unsafe {
                if goes(&Thing::seen(holder)) {
                    out.push(holder);
                } else {
                    if kept != at {
                        self.0.begin().expect("sensors: a list's entries").at(kept).set_holder(Some(holder));
                    }
                    kept += 1;
                }
            }
        }
        if kept != count {
            // SAFETY: as above.
            unsafe { self.0.set_end(Some(self.0.begin().expect("sensors: a list's entries").at(kept))) };
        }
    }

    /// Those for whom `goes` holds are in it no more. How many they were.
    pub fn let_go(self, goes: impl FnMut(&Thing) -> bool) -> usize {
        let mut gone = Seen::new();
        self.move_out(goes, &mut gone);
        // SAFETY: the counts that the list had.
        unsafe { gone.release() };
        gone.count
    }
}

/// The game's place of something, as our rules read it.
fn stand(place: &GameMatrix) -> Stand {
    let row = |at: usize| Vec3::new(place[4 * at], place[4 * at + 1], place[4 * at + 2]);
    Stand { ways: [row(0), row(1), row(2)], middle: row(3) }
}

fn solid(shape: &Primitive<'_>) -> Solid {
    let shape = shape.read();
    let [x, y, z] = shape.implicit;
    match shape.kind {
        Kind::Ball => Solid::Ball { radius: x * shape.scaling[0] },
        Kind::Box => Solid::Box { half: Vec3::new(x, y, z) },
        Kind::Cylinder => Solid::Cylinder { radius: x, half: y },
        Kind::Capsule => Solid::Capsule { radius: x, half: y },
    }
}

/// A shape that somebody can be in or use something by. It is in the physics world while anybody listens to it.
#[derive(Clone, Copy)]
pub(super) struct Area(raw::CollisionGeometry);

impl Area {
    /// The areas of a thing that has so many from `first` on.
    ///
    /// # Safety
    /// They are a live thing's own, on the thread that changes the physics world.
    pub unsafe fn all(first: Option<raw::CollisionGeometrySlot>, count: u32) -> impl Iterator<Item = Area> + Clone {
        (0..count as usize).map(move |at| {
            // SAFETY: the caller's.
            let area = unsafe { first.and_then(|first| first.at(at).geometry()) };
            Area(area.expect("sensors: a thing's shape"))
        })
    }

    fn ghost(self) -> raw::BtGhostObject {
        // SAFETY: `all`'s contract; an area is made with its ghost.
        unsafe { self.0.ghost() }.expect("sensors: a shape's ghost")
    }

    fn object(self) -> raw::BtCollisionObject {
        // SAFETY: as in `ghost`.
        unsafe { self.ghost().object() }.expect("sensors: a ghost's object")
    }

    /// `listener` hears of it from now on. The first brings it into the world.
    pub fn heard_by(self, listener: u32, physics: raw::BulletPhysicsWorld) {
        // SAFETY: `all`'s contract; the physics world is live, and who listens to an area stops before it ends.
        unsafe {
            let listeners = self.0.listeners();
            if listeners.begin() == listeners.end() {
                let ghost = self.ghost();
                self.0.set_physics(Some(physics));
                ghost.user().write(self.0.of_a_ghost().address());
                ghost.set_physics(Some(physics));
                let world = physics.collision_world().expect("sensors: a physics world's contents");
                let object = QueriedObject::of(self.object());
                QueriedWorld::of(world).put_in(&object, read(self.0.group()), read(self.0.mask()));
            }
            match listeners.end() {
                Some(end) if listeners.room() != Some(end) => {
                    end.listener().write(listener);
                    listeners.set_end(Some(end.at(1)));
                }
                end => raw::engine_listeners_grow(Some(listeners), end, &listener, &listener, 1, 1),
            }
        }
    }

    /// `listener` hears of it no more. The last takes it out of the world.
    pub fn left_by(self, listener: u32) {
        // SAFETY: as in `heard_by`; an area that is heard is in the physics world that its ghost knows.
        unsafe {
            let listeners = self.0.listeners();
            let (first, end) = listeners.begin().zip(listeners.end()).expect("sensors: a shape that is heard");
            let count = end.index_from(first).unwrap_or(0);
            let entry = |at: usize| first.at(at).listener();
            let own = (0..count).find(|&at| read(entry(at)) == listener).expect("sensors: a shape that it hears");
            for at in own + 1..count {
                entry(at - 1).write(read(entry(at)));
            }
            listeners.set_end(Some(first.at(count - 1)));
            if count == 1 {
                let physics = self.ghost().physics().expect("sensors: a physics world");
                let world = physics.collision_world().expect("sensors: a physics world's contents");
                QueriedWorld::of(world).take_out(&QueriedObject::of(self.object()));
                self.0.set_physics(None);
            }
        }
    }

    /// The game's place of it.
    pub fn place(self) -> GameMatrix {
        // SAFETY: `all`'s contract.
        to_game(&unsafe { QueriedObject::of(self.object()) }.place())
    }

    /// Goes through what the box around it meets now, by both sides' groups: a thing and its group.
    fn meets(self, mut visit: impl FnMut(raw::BtCollisionObject, u16)) {
        // SAFETY: `all`'s contract. One that is in no world meets nothing.
        unsafe {
            let world = self.0.physics().and_then(|physics| physics.collision_world());
            let Some(world) = world.map(|world| QueriedWorld::of(world)) else { return };
            world.met_by(self.object(), |other| visit(other.object().raw(), read(other.raw().group())));
        }
    }

    fn touches(self, other: raw::BtCollisionObject) -> bool {
        // SAFETY: `all`'s contract; what an area met is in the world while the match's thread asks.
        unsafe { are_in_each_other(&QueriedObject::of(other), &QueriedObject::of(self.object())) }
    }

    /// How far from its middle a point is: 0 there, 1 at its edge and beyond.
    fn out(self, point: Vec3) -> f32 {
        let place = self.place();
        // SAFETY: `all`'s contract.
        let object = unsafe { QueriedObject::of(self.object()) };
        match object.shape() {
            Shape::Primitive(shape) => reach::out_of([(solid(&shape), stand(&place))], point),
            Shape::Compound(parts) => {
                let part = |shape: &Shape<'_>, at: &GameMatrix| match shape {
                    Shape::Primitive(shape) => (solid(shape), stand(at)),
                    _ => unreachable!("sensors: a zone is made of simple shapes"),
                };
                reach::out_of(parts.children().map(|child| part(&child.shape(), &then(&to_game(&child.place), &place))), point)
            }
            Shape::Mesh(_) => unreachable!("sensors: a zone is no mesh"),
        }
    }

    /// The same parts, each told to `part` in the same order: for [`Reach`], which keeps them for a step.
    fn parts(self, mut part: impl FnMut(Solid, Stand)) {
        let place = self.place();
        // SAFETY: `all`'s contract.
        let object = unsafe { QueriedObject::of(self.object()) };
        match object.shape() {
            Shape::Primitive(shape) => part(solid(&shape), stand(&place)),
            Shape::Compound(parts) => {
                for child in parts.children() {
                    match child.shape() {
                        Shape::Primitive(shape) => part(solid(&shape), stand(&then(&to_game(&child.place), &place))),
                        _ => unreachable!("sensors: a zone is made of simple shapes"),
                    }
                }
            }
            Shape::Mesh(_) => unreachable!("sensors: a zone is no mesh"),
        }
    }
}

/// So many shapes of a sensor, of so many parts together, are read once for all who are in it in a step. A sensor
/// that has more is read for each of them.
const MOST_AREAS: usize = 8;
const MOST_PARTS: usize = 32;

/// A sensor's shapes as the rule of how deep somebody is in them reads them: their sizes and where they stand now,
/// read from the physics world once for a step. Each shape's parts lie one after another, as far as `ends` says.
/// It is 2 KB: made where it is used and filled there ([`Sensor::reach`]), never handed on by value.
pub(super) struct Reach {
    parts: [MaybeUninit<(Solid, Stand)>; MOST_PARTS],
    ends: [u8; MOST_AREAS],
    areas: usize,
}

impl Reach {
    /// Of no shapes yet.
    #[inline(always)]
    pub fn new() -> Reach {
        Reach { parts: [const { MaybeUninit::uninit() }; MOST_PARTS], ends: [0; MOST_AREAS], areas: 0 }
    }

    /// How far from the middle of them a point is, by the shape that it is the deepest in: 1 at its edge and beyond.
    pub fn out(&self, point: Vec3) -> f32 {
        let (mut least, mut from) = (1.0, 0);
        for &end in &self.ends[..self.areas] {
            // SAFETY: so many parts are written (`Sensor::reach`).
            let parts = unsafe { core::slice::from_raw_parts(self.parts.as_ptr().cast::<(Solid, Stand)>().add(from), usize::from(end) - from) };
            let out = reach::out_of(parts.iter().copied(), point);
            least = if least > out { out } else { least };
            from = end.into();
        }
        least
    }
}

/// Whose a sensor is. It hears who comes in, who is there and who leaves.
pub(super) trait Watcher {
    /// Whether what is of this group can be in it at all.
    fn wants(&self, _group: u16) -> bool {
        true
    }

    /// Whether it takes no notice of a thing that is in it.
    fn overlooks(&self, _thing: &Thing) -> bool {
        false
    }

    fn came(&self, _who: &[Thing], _now: GameTime) {}

    /// Those who are there in this step, who came in it too.
    fn holds(&self, _who: &[Thing], _elapsed: u32, _now: GameTime) {}

    fn left(&self, _who: &[Thing], _now: GameTime) {}

    /// Somebody who was there is gone from the match.
    fn lost(&self) {}
}

#[derive(Clone, Copy)]
pub(super) struct Sensor<'t> {
    raw: raw::CollisionSensor,
    ticked_on: PhantomData<&'t Thread>,
}

impl<'t> Sensor<'t> {
    /// # Safety
    /// `raw` is a live thing's, on the thread that ticks its world.
    pub unsafe fn of(raw: raw::CollisionSensor, _: &'t Thread) -> Self {
        Sensor { raw, ticked_on: PhantomData }
    }

    fn areas(self) -> impl Iterator<Item = Area> + Clone {
        // SAFETY: `of`'s contract.
        unsafe { Area::all(self.raw.geometries(), read(self.raw.geometry_count())) }
    }

    fn inside(self) -> Things {
        // SAFETY: `of`'s contract.
        unsafe { Things::of(self.raw.inside()) }
    }

    pub fn is_on(self) -> bool {
        // SAFETY: `of`'s contract.
        unsafe { read(self.raw.active()) != 0 }
    }

    pub fn turn_on(self, physics: raw::BulletPhysicsWorld) {
        // SAFETY: `of`'s contract.
        unsafe { self.raw.active().write(1) };
        self.areas().for_each(|area| area.heard_by(self.raw.address(), physics));
    }

    /// Nobody is told that they are not in it any more.
    pub fn turn_off(self) {
        // SAFETY: `of`'s contract.
        unsafe { self.raw.active().write(0) };
        self.areas().for_each(|area| area.left_by(self.raw.address()));
        self.inside().clear();
    }

    pub fn holds_anybody(self) -> bool {
        !self.inside().is_empty()
    }

    /// How many are in it.
    pub fn count(self) -> usize {
        self.inside().count()
    }

    /// Who is in it, each with a count of its own.
    pub fn who(self) -> Vec<Thing> {
        self.inside().read()
    }

    /// Who is in it, for as long as nothing takes them out of it.
    pub fn see(self, seen: &mut Seen) {
        self.inside().see(seen);
    }

    /// How far from the middle of it a point is, by the shape that it is the deepest in: 1 at its edge and beyond.
    /// Read from the shapes for this point alone: for a sensor of more shapes than [`Reach`] has room for.
    pub fn out(self, point: Vec3) -> f32 {
        self.areas().map(|area| area.out(point)).fold(1.0, |least, out| if least > out { out } else { least })
    }

    /// Its shapes, read once into `reach` for all who are in it. Whether they are all there: one of more shapes or parts
    /// than [`Reach`] has room for is read for each point by itself ([`Sensor::out`]).
    pub fn reach(self, reach: &mut Reach) -> bool {
        reach.areas = 0;
        let (mut count, mut fits) = (0, true);
        for area in self.areas() {
            area.parts(|solid, stand| {
                if let Some(part) = reach.parts.get_mut(count) {
                    part.write((solid, stand));
                }
                count += 1;
            });
            match reach.ends.get_mut(reach.areas) {
                Some(end) if count <= MOST_PARTS => *end = count as u8,
                _ => fits = false,
            }
            reach.areas += 1;
        }
        fits
    }

    /// What is in it now, by the places of the players in the match: each is in the physics world, which has a count of
    /// it for as long as the step goes on.
    fn look(self, watcher: &impl Watcher, found: &mut Seen) {
        let mut objects = [const { MaybeUninit::<raw::BtCollisionObject>::uninit() }; MOST];
        for area in self.areas() {
            area.meets(|object, group| {
                // SAFETY: a thing that is in the world is live, with its user, who has a count of it.
                unsafe {
                    let holder = object.user().and_then(|user| user.holder()).expect("sensors: whose object it is");
                    if watcher.wants(group) && !found.has(&Thing::seen(holder)) {
                        found.push(holder);
                        objects[found.count - 1].write(object);
                    }
                }
            });
        }
        let mut at = 0;
        found.retain(|_| {
            // SAFETY: as many objects were written as things were found, in their order.
            let object = unsafe { objects[at].assume_init() };
            at += 1;
            self.areas().any(|area| area.touches(object))
        });
        found.sort();
    }

    fn forget_gone(self, watcher: &impl Watcher) {
        if self.inside().let_go(Thing::is_gone) != 0 {
            watcher.lost();
        }
    }

    fn leave(self, watcher: &impl Watcher, now: GameTime, goes: impl FnMut(&Thing) -> bool) {
        let mut left = Seen::new();
        self.inside().move_out(goes, &mut left);
        if !left.is_empty() {
            watcher.left(left.things(), now);
        }
        // SAFETY: the counts that the list had of them.
        unsafe { left.release() };
    }

    /// A step: whose it is hears who left, who came and who is there. Any of that may turn it off.
    pub fn ask(self, watcher: &impl Watcher, elapsed: u32, now: GameTime) {
        self.forget_gone(watcher);
        let mut here = Seen::new();
        self.look(watcher, &mut here);
        here.retain(|thing| !watcher.overlooks(thing));
        self.leave(watcher, now, |thing| !here.has(thing));
        if !self.is_on() {
            return;
        }
        let mut inside = Seen::new();
        self.see(&mut inside);
        here.retain(|thing| !inside.has(thing));
        if !here.is_empty() {
            watcher.came(here.things(), now);
            if !self.is_on() {
                return;
            }
            // Those who were there and those who came, by their places: the list anew, with a count for each who came.
            inside = Seen::new();
            self.see(&mut inside);
            here.keep();
            inside.extend(&here);
            inside.sort();
            let list = self.inside();
            // SAFETY: `of`'s contract; the list's own counts of who was there, and those just taken of who came.
            unsafe {
                list.0.set_end(list.0.begin());
                inside.things().iter().for_each(|thing| list.push_counted(thing.holder));
            }
        }
        if !inside.is_empty() {
            watcher.holds(inside.things(), elapsed, now);
        }
        if !self.is_on() {
            return;
        }
        self.forget_gone(watcher);
        self.leave(watcher, now, is_dead);
    }

    /// Who is in it once a world was loaded. Nobody hears of it.
    pub fn ask_anew(self, watcher: &impl Watcher) {
        let inside = self.inside();
        inside.clear();
        let mut here = Seen::new();
        self.look(watcher, &mut here);
        here.things().iter().for_each(|thing| inside.push(thing));
    }
}

fn is_dead(thing: &Thing) -> bool {
    // SAFETY: a live player's.
    thing.player().is_some_and(|player| unsafe { read(player.alive()) == 0 })
}

/// A sensor of a level's own things comes into its physics world.
pub fn insert(ctx: &mut Context<'_>) {
    use site::sensors_insert as at;
    // SAFETY: at insert's start a live sensor and the physics world are on the stack.
    unsafe {
        let told = at::arguments(ctx).expect("sensors: insert's arguments");
        let sensor = Sensor::of(told.sensor().expect("sensors: which"), ctx.thread());
        sensor.turn_on(told.physics().expect("sensors: a physics world"));
    }
}

/// And out of it.
pub fn remove(ctx: &mut Context<'_>) {
    use site::sensors_remove as at;
    // SAFETY: at remove's start a live sensor is on the stack.
    unsafe {
        let told = at::arguments(ctx).expect("sensors: remove's arguments");
        Sensor::of(told.sensor().expect("sensors: which"), ctx.thread()).turn_off();
    }
}
