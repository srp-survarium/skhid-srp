//! What is in a physics world, for patch 476 (world_contents): a [`World`] of ours, at the place where the game keeps
//! Bullet's (bullet_physics_world +3Ch). The game puts things in and takes them out through the world's table of
//! methods, as it did with Bullet's, and finds at an object's +C8h, where Bullet kept its proxy, our [`Entry`]: the
//! object, its group and its mask. All else goes through this module.

use alloc::boxed::Box;
use alloc::vec::Vec;
use core::ffi::c_void;

use physics::bounds::Bounds;
use physics::space::{Seat, Space};

use super::context::Context;
use super::controller::SteppedController;
use super::physics_world::TickedWorld;
use super::shapes::{Candidate, QueriedObject, QueriedWorld};
use super::world::{floats, read, write_floats};
use crate::raw;

/// m_worldTransform's gravity (0x74E2E), m/s2.
const GRAVITY: [f32; 4] = [0.0, -10.0, 0.0, 0.0];
/// How far around a thing's shape its box reaches, m (gContactBreakingThreshold, 0xA7AA8C).
const AROUND_M: f32 = 0.02;

// m_internalType
const RIGID_BODY: u32 = 2;
const GHOST: u32 = 4;

// m_collisionFlags
const STATIC: u32 = 1;
const KINEMATIC: u32 = 2;

// m_activationState1
const ACTIVE: u32 = 1;
const ASLEEP: u32 = 2;
const RESTLESS: u32 = 4;
const OFF: u32 = 5;

/// BT_DISABLE_WORLD_GRAVITY
const WEIGHTLESS: u32 = 1;

/// The physics world's contents.
#[repr(C)]
struct World {
    /// What the game reads.
    native: raw::BtCollisionWorldStorage,
    space: Space<raw::BtCollisionObject>,
    /// The bodies that can move, in the order they joined.
    moving: Vec<raw::BtRigidBody>,
    /// The controllers, in the order they joined.
    walkers: Vec<raw::BulletCharacterController>,
}

/// A thing's place in its world.
#[repr(C)]
struct Entry {
    /// What the game reads.
    native: raw::BtBroadphaseProxyStorage,
    seat: Seat,
    /// Of a sensor: what its box met when it asked last.
    found: Vec<raw::BtCollisionObject>,
}

/// The world's table of methods, as far as the game reads it: how things join and leave. A slot without a method is 0, so
/// that a call of it stops the game there.
#[repr(transparent)]
struct Methods([*const c_void; 22]);

// SAFETY: addresses of functions, never written.
unsafe impl Sync for Methods {}

static METHODS: Methods = {
    let put_in = raw::engine_put_in as *const c_void;
    let take_out = raw::engine_take_out as *const c_void;
    let mut slots = [core::ptr::null(); 22];
    slots[0x1C / 4] = put_in;
    slots[0x20 / 4] = take_out;
    slots[0x38 / 4] = raw::engine_put_in_walker as *const c_void;
    slots[0x3C / 4] = raw::engine_take_out_walker as *const c_void;
    // bodies have slots of their own
    slots[0x4C / 4] = put_in;
    slots[0x54 / 4] = take_out;
    Methods(slots)
};

impl TickedWorld<'_> {
    /// Gives the game's new physics world its contents: nothing yet.
    pub fn make(&mut self) {
        let mut world = Box::new(World {
            native: raw::BtCollisionWorldStorage::zeroed(),
            space: Space::default(),
            moving: Vec::new(),
            walkers: Vec::new(),
        });
        let native = world.native.handle();
        // SAFETY: the world the game makes, alive while the call runs. Its contents are ours alone until `unmake`. The
        // game's own allocator is given to what is left of Bullet, as at 0x74B33, before any shape or body is made.
        unsafe {
            native.methods().write((&raw const METHODS) as u32);
            for (at, function) in [
                (raw::image::GIVE_MEMORY, raw::image::BULLET_ALLOC),
                (raw::image::TAKE_MEMORY, raw::image::BULLET_FREE),
                (raw::image::SAY, raw::image::BULLET_LOG),
            ] {
                (at as usize as *mut u32).write(function);
            }
            self.raw().set_collision_world(Some(native));
        }
        let _ = Box::into_raw(world);
    }

    /// The physics world ends: what is still in it is in none.
    pub fn unmake(&mut self) {
        // SAFETY: the world the game ends, with the contents `make` gave it, which nobody asks for after this.
        unsafe {
            let Some(native) = self.raw().collision_world() else { return };
            let mut contents = QueriedWorld::of(native);
            for object in contents.held().space.meeting(|_| true) {
                contents.forget(object);
            }
            self.raw().set_collision_world(None);
            drop(Box::from_raw(contents.contents()));
        }
    }

    /// Something that is in it was moved: the box around it is another one.
    pub fn update_box(&mut self, object: &QueriedObject<'_>) {
        self.everything().moved(object);
    }

    /// The boxes of what moves by itself, as the original has them when a tick begins.
    pub fn update_boxes(&mut self) {
        let mut contents = self.everything();
        // SAFETY: the bodies and controllers in the world, alive while they are in it; nothing joins or leaves meanwhile.
        unsafe {
            for at in 0..contents.held().moving.len() {
                contents.moved(&QueriedObject::of(contents.held().moving[at].object()));
            }
            for at in 0..contents.held().walkers.len() {
                contents.moved(&QueriedObject::of(contents.held().walkers[at].object()));
            }
        }
    }

    /// Wakes the bodies whose boxes meet a thing's (0x75180).
    pub fn wake_around(&mut self, object: &QueriedObject<'_>) {
        let contents = self.everything();
        // SAFETY: the thing the game asks about is in the world.
        let (bounds, own) = unsafe {
            let native = object.raw();
            let entry = entry_of(native).expect("contents: a thing that is in the world");
            (contents.held().space.bounds((*entry).seat), Candidate::of(native.broadphase().expect("contents: its entry")))
        };
        contents.walk(|other| other.meets(&bounds), |found| {
            let native = found.object().raw();
            // SAFETY: a thing in the world, alive while it is in it.
            unsafe {
                if native != object.raw() && own.wants(found) && read(native.flags()) & (STATIC | KINEMATIC) == 0 {
                    if !matches!(read(native.activation()), RESTLESS | OFF) {
                        native.activation().write(ACTIVE);
                    }
                    native.slow_for().write(0.0);
                }
            }
        });
    }

    /// The triangles of everything in it, as the game counts them for its log.
    pub fn count_triangles(&self) -> u32 {
        let mut count = 0;
        self.everything().walk(|_| true, |found| {
            count += found.object().shape().triangles();
        });
        count
    }

    /// The bodies that can move, as many as there are now.
    pub(super) fn moving_bodies(&self) -> usize {
        self.everything().held().moving.len()
    }

    pub(super) fn moving_body(&self, which: usize) -> raw::BtRigidBody {
        self.everything().held().moving[which]
    }

    pub(super) fn controllers(&self) -> Vec<raw::BulletCharacterController> {
        self.everything().held().walkers.clone()
    }
}

impl<'t> QueriedWorld<'t> {
    /// Its contents, which `make` made.
    fn contents(&self) -> *mut World {
        self.raw().address() as usize as *mut World
    }

    fn held(&self) -> &World {
        // SAFETY: a world of the game's has its contents until `unmake`. The game changes a physics world on the thread
        // that runs its match, and asks from others only while that one waits; and no function of this module keeps hold
        // of the contents while it calls anything that could ask for them again.
        unsafe { &*self.contents() }
    }

    fn held_mut(&mut self) -> &mut World {
        // SAFETY: as in `held`.
        unsafe { &mut *self.contents() }
    }

    /// Goes through the things whose boxes meet what is asked for, in the order they joined.
    pub fn walk(&self, meets: impl Fn(&Bounds) -> bool, mut visit: impl FnMut(&Candidate<'t>)) {
        for object in self.held().space.meeting(meets) {
            // SAFETY: a thing in the world has its entry.
            visit(&unsafe { Candidate::of(object.broadphase().expect("contents: a thing with its entry")) });
        }
    }

    /// The box around something found in it.
    pub(super) fn bounds(&self, found: &Candidate<'t>) -> Bounds {
        // SAFETY: a candidate's entry, there while the thing is in the world.
        let seat = unsafe { (*(found.raw().address() as usize as *const Entry)).seat };
        self.held().space.bounds(seat)
    }

    /// A thing's box: its shape's, and a little room.
    fn box_of(object: raw::BtCollisionObject) -> Bounds {
        // SAFETY: an object of the game's with its shape, alive while the call runs.
        let object = unsafe { QueriedObject::of(object) };
        let Bounds { min, max } = object.shape().around(&object.place());
        Bounds { min: min.map(|a| a - AROUND_M), max: max.map(|a| a + AROUND_M) }
    }

    /// Puts a thing in. `group` is what it is, `mask` what it meets.
    pub fn put_in(&mut self, object: &QueriedObject<'_>, group: u16, mask: u16) {
        let object = object.raw();
        // SAFETY: an object of the game's; it stays alive until it is taken out.
        unsafe {
            assert!(entry_of(object).is_none(), "contents: a thing put in twice");
            if read(object.kind()) == RIGID_BODY {
                self.put_in_body(object.body());
            }
            let seat = self.held_mut().space.join(object, Self::box_of(object));
            let mut entry =
                Box::new(Entry { native: raw::BtBroadphaseProxyStorage::zeroed(), seat, found: Vec::new() });
            let native = entry.native.handle();
            native.set_object(Some(object));
            native.group().write(group);
            native.mask().write(mask);
            object.set_broadphase(Some(native));
            let _ = Box::into_raw(entry);
        }
    }

    /// What a body gets when it joins (addRigidBody 0x9B6C0).
    ///
    /// # Safety
    /// A body of the game's, alive until it is taken out.
    unsafe fn put_in_body(&mut self, body: raw::BtRigidBody) {
        // SAFETY: this function's contract.
        unsafe {
            let object = body.object();
            let flags = read(object.flags());
            if flags & (STATIC | KINEMATIC) == 0 && read(body.rigid_flags()) & WEIGHTLESS == 0 {
                let inverse_mass = read(body.inverse_mass());
                if inverse_mass != 0.0 {
                    let mass = 1.0 / inverse_mass;
                    write_floats(body.weight(), GRAVITY.map(|a| a * mass));
                }
                write_floats(body.gravity(), GRAVITY);
            }
            if flags & STATIC == 0 {
                self.held_mut().moving.push(body);
            } else if !matches!(read(object.activation()), RESTLESS | OFF) {
                object.activation().write(ASLEEP);
            }
        }
    }

    pub fn take_out(&mut self, object: &QueriedObject<'_>) {
        let object = object.raw();
        // SAFETY: an object of the game's, alive while the call runs.
        unsafe {
            if read(object.kind()) == RIGID_BODY {
                let body = object.body();
                self.held_mut().moving.retain(|&other| other != body);
            }
        }
        self.forget(object);
    }

    /// Gives a thing's entry back; one that is in no world has none.
    fn forget(&mut self, object: raw::BtCollisionObject) {
        // SAFETY: an object of the game's, alive while the call runs; its entry is the one `put_in` made.
        unsafe {
            let Some(entry) = entry_of(object) else { return };
            let entry = Box::from_raw(entry);
            object.set_broadphase(None);
            self.held_mut().space.leave(entry.seat);
            if read(object.kind()) == GHOST {
                lend(object.ghost(), &[]);
            }
        }
    }

    pub fn put_in_walker(&mut self, walker: &SteppedController<'_>) {
        self.held_mut().walkers.push(walker.raw());
    }

    pub fn take_out_walker(&mut self, walker: &SteppedController<'_>) {
        self.held_mut().walkers.retain(|&other| other != walker.raw());
    }

    /// Something was moved: the box around it is another one.
    pub fn moved(&mut self, object: &QueriedObject<'_>) {
        // SAFETY: an object of the game's, alive while the call runs, with the entry `put_in` made.
        let entry = unsafe { entry_of(object.raw()) }.expect("contents: a thing that is in the world");
        // SAFETY: as above.
        let seat = unsafe { (*entry).seat };
        self.held_mut().space.moved(seat, Self::box_of(object.raw()));
    }
}

/// A thing's entry, None when it is in no world.
///
/// # Safety
/// `object` is alive; what it has at +C8h is ours, as every world is.
unsafe fn entry_of(object: raw::BtCollisionObject) -> Option<*mut Entry> {
    // SAFETY: this function's contract.
    unsafe { object.broadphase() }.map(|native| native.address() as usize as *mut Entry)
}

/// Gives a ghost a list to read, which stays its lender's.
///
/// # Safety
/// `ghost` is alive, and nobody reads its list once `found` is no more.
unsafe fn lend(ghost: raw::BtGhost, found: &[raw::BtCollisionObject]) {
    // SAFETY: this function's contract. An array of the game's own that was there would have been lost: a ghost has none
    // before a list is lent it.
    unsafe {
        ghost.found_count().write(found.len() as u32);
        ghost.found_room().write(found.len() as u32);
        ghost.set_found(if found.is_empty() { core::ptr::null_mut() } else { found.as_ptr().cast_mut().cast() });
        ghost.found_owned().write(0);
    }
}

/// A sensor that is about to look at what its ghosts' boxes meet.
pub struct Sensor {
    native: raw::CollisionSensor,
}

impl Sensor {
    /// At physics.sensor_asks.
    pub fn asking(ctx: &Context<'_>) -> Sensor {
        // SAFETY: ESI holds the sensor at this site.
        Sensor { native: unsafe { raw::site::physics_sensor_asks::sensor(ctx) }.expect("contents: a sensor") }
    }

    /// At physics.sensor_asks_anew.
    pub fn asking_anew(ctx: &Context<'_>) -> Sensor {
        // SAFETY: EBX holds the sensor at this site.
        Sensor { native: unsafe { raw::site::physics_sensor_asks_anew::sensor(ctx) }.expect("contents: a sensor") }
    }

    /// Hands each of its ghosts what its box meets now; how many that is.
    pub fn look(&self) -> u32 {
        let mut sum = 0;
        // SAFETY: the sensor's own geometries, each with its ghost. One that is in no world meets nothing: its list was
        // emptied when it was taken out. The list lent is the entry's, which goes no sooner.
        unsafe {
            for at in 0..read(self.native.geometry_count()) as usize {
                let geometry = self.native.geometries().and_then(|first| first.at(at).geometry());
                let geometry = geometry.expect("contents: a sensor's geometry");
                let Some(world) = geometry.physics().and_then(|physics| physics.collision_world()) else { continue };
                let object = geometry.ghost().and_then(|ghost| ghost.object()).expect("contents: a geometry's ghost");
                let Some(entry) = entry_of(object) else { continue };
                let contents = QueriedWorld::of(world);
                let own = Candidate::of(object.broadphase().expect("contents: its entry"));
                let bounds = contents.held().space.bounds((*entry).seat);
                let mut found = Vec::new();
                contents.walk(|other| other.meets(&bounds), |other| {
                    let native = other.object().raw();
                    if native != object && own.wants(other) {
                        found.push(native);
                    }
                });
                sum += found.len() as u32;
                (*entry).found = found;
                lend(object.ghost(), &(*entry).found);
            }
        }
        sum
    }

    /// Answers requery_overlapping_objects with the sum.
    pub fn counted(ctx: &Context<'_>, sum: u32) {
        // SAFETY: EBP is the function's frame at this site, and the count its own.
        unsafe {
            let frame = raw::site::physics_sensor_asks_anew::frame(ctx).expect("contents: a frame");
            frame.found().write(sum);
        }
    }
}

/// The groups of what stays where it is: bits 1 and 3 (0x758E1). A thrown thing and a case to take have such bits too, and
/// this one: a game that joined later never saw where they were put, so they count for nothing here (bullet_bounds.md).
const STAYS: u16 = 0xA;
const PASSES: u16 = 0x800;

/// The world's bounds grow by what came to stay, at physics.bounds.
pub fn bounds(ctx: &Context<'_>) {
    use raw::site::physics_bounds as site;
    // SAFETY: the thing being added and the world it is added to, alive while the call runs on the match's thread, which
    // alone changes a world.
    unsafe {
        let group = read(site::arguments(ctx).expect("contents: a call's arguments").group());
        if group & STAYS == 0 || group & PASSES != 0 {
            return;
        }
        let object = raw::engine_object_in_world(site::thing(ctx)).expect("contents: a thing's object");
        let world = site::frame(ctx).and_then(|frame| frame.world()).expect("contents: a world");
        let object = QueriedObject::of(object);
        let Bounds { min: [left, low, front], max: [right, high, back] } = object.shape().around(&object.place());
        // The game's z is the other way round. A zero is written without its sign (0x7597D).
        let [min, max] = [[left, low, -back], [right, high, -front]].map(|corner| corner.map(|a| a + 0.0));
        let (lowest, highest) = (world.bounds(), world.bounds().add(3));
        let Bounds { min, max } = Bounds { min: floats(lowest), max: floats(highest) }.with(&Bounds { min, max });
        write_floats(lowest, min);
        write_floats(highest, max);
    }
}

/// A thing that was moved, at physics.moved.
pub fn moved_at<'t>(ctx: &Context<'t>) -> (QueriedWorld<'t>, QueriedObject<'t>) {
    use raw::site::physics_moved as site;
    // SAFETY: ESI holds the world and EDI the object at this site, both alive while the call runs.
    unsafe {
        let world = site::world(ctx).expect("contents: a world");
        let object = site::object(ctx).expect("contents: an object");
        (QueriedWorld::of(world), QueriedObject::of(object))
    }
}

impl Candidate<'_> {
    /// Whether two things in the world meet each other.
    fn wants(&self, other: &Candidate<'_>) -> bool {
        // SAFETY: an entry of a thing in the world.
        let (group, mask) = unsafe { (read(self.raw().group()), read(self.raw().mask())) };
        other.meets(group, mask)
    }
}
