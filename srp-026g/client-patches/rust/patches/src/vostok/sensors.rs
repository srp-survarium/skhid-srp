//! Sensors in the game's memory, for patch 510 (sensors): who is in an anomaly's zone, in a base's, over a trap or where
//! somebody would come back. A sensor is a part of what it belongs to, which hears from it as its [`Watcher`]. All of it
//! goes on on the match's own thread; what a sensor remembers may be gone from the match since, and the game counts who
//! remembers it.

use alloc::vec::Vec;
use core::ffi::c_void;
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

/// A thing of the physics world that is remembered. It may be gone.
pub(super) struct Thing(raw::ZoneHolder);

impl Thing {
    /// # Safety
    /// `holder` is live: somebody has a count of it while the call runs.
    unsafe fn of(holder: raw::ZoneHolder) -> Thing {
        let thing = Thing(holder);
        thing.counter().fetch_add(1, Ordering::SeqCst);
        thing
    }

    fn counter(&self) -> &AtomicU32 {
        // SAFETY: alive while there is a count of it, as this is; its count is only ever changed so.
        unsafe { AtomicU32::from_ptr(self.0.count()) }
    }

    fn object(&self) -> Option<raw::SensedBody> {
        // SAFETY: as in `counter`.
        unsafe { self.0.object() }
    }

    pub fn is_gone(&self) -> bool {
        self.object().is_none()
    }

    /// The player that it is.
    pub fn player(&self) -> Option<raw::Player> {
        // SAFETY: a thing that is not gone is live, and so is whose it is.
        unsafe { raw::engine_collision_owner(Some(self.object()?.owner()?)) }
    }

    /// Whose place in the match it is.
    fn place(&self) -> Option<u8> {
        // SAFETY: a live player.
        self.player().map(|player| unsafe { read(player.place()) })
    }
}

impl Clone for Thing {
    fn clone(&self) -> Thing {
        // SAFETY: this one's count.
        unsafe { Thing::of(self.0) }
    }
}

impl PartialEq for Thing {
    fn eq(&self, other: &Thing) -> bool {
        self.object() == other.object()
    }
}

impl Drop for Thing {
    fn drop(&mut self) {
        if self.counter().fetch_sub(1, Ordering::SeqCst) != 1 {
            return;
        }
        // SAFETY: this was the last count of it: its memory goes back to whose it is.
        unsafe {
            raw::engine_mt_free(
                self.0.allocator(),
                self.0.address() as usize as *mut c_void,
                image::LOOSE_PTR_FREED_BY as usize as *const u8,
                image::LOOSE_PTR_FILE as usize as *const u8,
                FREE_LINE,
            );
        }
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

    fn entries(self) -> impl Iterator<Item = raw::ZoneEntry> {
        // SAFETY: `of`'s contract.
        let (first, end) = unsafe { (self.0.begin(), self.0.end()) };
        let count = first.zip(end).and_then(|(first, end)| end.index_from(first)).unwrap_or(0);
        // SAFETY: the list's own entries.
        first.into_iter().flat_map(move |first| (0..count).map(move |at| unsafe { first.at(at) }))
    }

    pub fn is_empty(self) -> bool {
        self.entries().next().is_none()
    }

    /// Those in it now.
    pub fn read(self) -> Vec<Thing> {
        // SAFETY: an entry has a count of its own.
        self.entries().map(|entry| unsafe { Thing::of(entry.holder().expect("sensors: a thing")) }).collect()
    }

    /// All of them out of it.
    pub fn take(self) -> Vec<Thing> {
        // SAFETY: an entry's count goes with it, and the list has none of them any more.
        unsafe {
            let things = self.entries().map(|entry| Thing(entry.holder().expect("sensors: a thing"))).collect();
            self.0.set_end(self.0.begin());
            things
        }
    }

    pub fn push(self, thing: Thing) {
        // SAFETY: the entry after the list's last is its own, and has the thing's count from now on; a list without room
        // for it gets more, and counts the thing itself.
        unsafe {
            match self.0.end() {
                Some(end) if self.0.room() != Some(end) => {
                    end.set_holder(Some(thing.0));
                    core::mem::forget(thing);
                    self.0.set_end(Some(end.at(1)));
                }
                end => {
                    let mut entry = raw::ZoneEntryStorage::zeroed();
                    entry.handle().set_holder(Some(thing.0));
                    raw::engine_sensed_list_grow(Some(self.0), end, Some(entry.handle()));
                }
            }
        }
    }

    pub fn put(self, things: impl IntoIterator<Item = Thing>) {
        things.into_iter().for_each(|thing| self.push(thing));
    }

    /// Those for whom `goes` holds, in it no more.
    pub fn let_go(self, goes: impl FnMut(&Thing) -> bool) -> Vec<Thing> {
        let (gone, stay): (Vec<_>, Vec<_>) = self.take().into_iter().partition(goes);
        self.put(stay);
        gone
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
    thread: &'t Thread,
}

impl<'t> Sensor<'t> {
    /// # Safety
    /// `raw` is a live thing's, on the thread that ticks its world.
    pub unsafe fn of(raw: raw::CollisionSensor, thread: &'t Thread) -> Self {
        Sensor { raw, thread }
    }

    pub fn thread(self) -> &'t Thread {
        self.thread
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
        self.inside().take();
    }

    pub fn holds_anybody(self) -> bool {
        !self.inside().is_empty()
    }

    /// Who is in it.
    pub fn who(self) -> Vec<Thing> {
        self.inside().read()
    }

    /// How far from the middle of it a point is, by the shape that it is the deepest in: 1 at its edge and beyond.
    pub fn out(self, point: Vec3) -> f32 {
        self.areas().map(|area| area.out(point)).fold(1.0, |least, out| if least > out { out } else { least })
    }

    /// What is in it now, by the places of the players in the match.
    fn look(self, watcher: &impl Watcher) -> Vec<Thing> {
        let mut found: Vec<(Thing, raw::BtCollisionObject)> = Vec::new();
        for area in self.areas() {
            area.meets(|object, group| {
                // SAFETY: a thing that is in the world is live, with its user, who has a count of it.
                let thing = unsafe {
                    let holder = object.user().and_then(|user| user.holder()).expect("sensors: whose object it is");
                    Thing::of(holder)
                };
                if watcher.wants(group) && !found.iter().any(|(known, _)| *known == thing) {
                    found.push((thing, object));
                }
            });
        }
        found.retain(|&(_, object)| self.areas().any(|area| area.touches(object)));
        in_order(found.into_iter().map(|(thing, _)| thing).collect())
    }

    fn forget_gone(self, watcher: &impl Watcher) {
        if !self.inside().let_go(Thing::is_gone).is_empty() {
            watcher.lost();
        }
    }

    fn leave(self, watcher: &impl Watcher, now: GameTime, goes: impl FnMut(&Thing) -> bool) {
        let left = self.inside().let_go(goes);
        if !left.is_empty() {
            watcher.left(&left, now);
        }
    }

    /// A step: whose it is hears who left, who came and who is there. Any of that may turn it off.
    pub fn ask(self, watcher: &impl Watcher, elapsed: u32, now: GameTime) {
        self.forget_gone(watcher);
        let mut here = self.look(watcher);
        here.retain(|thing| !watcher.overlooks(thing));
        self.leave(watcher, now, |thing| !here.contains(thing));
        if !self.is_on() {
            return;
        }
        let known = self.who();
        here.retain(|thing| !known.contains(thing));
        if !here.is_empty() {
            watcher.came(&here, now);
            if !self.is_on() {
                return;
            }
            let inside = self.inside();
            inside.put(in_order(inside.take().into_iter().chain(here).collect()));
        }
        let who = self.who();
        if !who.is_empty() {
            watcher.holds(&who, elapsed, now);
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
        inside.take();
        inside.put(self.look(watcher));
    }
}

/// By the players' places in the match, which are the same in every player's game.
fn in_order(things: Vec<Thing>) -> Vec<Thing> {
    let mut sorted = Vec::with_capacity(things.len());
    for thing in things {
        let at = sorted.partition_point(|before: &Thing| before.place() <= thing.place());
        sorted.insert(at, thing);
    }
    sorted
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
