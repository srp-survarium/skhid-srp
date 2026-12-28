//! The physics world as its tick finds it (a bullet_physics_world), for patch 474 (world_tick): the bodies that move by
//! themselves, the controllers of the players and the bots, and who wants to be told of contacts. Every game runs the
//! tick in its simulation, so what is decided there is decided alike everywhere. Bullet's frame (z negated).

use core::ffi::c_void;
use core::marker::PhantomData;

use engine_math::Vec3;
use physics::motion::Motion;
use physics::thrown::{Make, Slow, State, Thing};

use super::closest_points::transform;
use super::hook::{Handle, Thread};
use super::shapes::{Candidate, Met, QueriedObject, QueriedWorld, Shape};
use super::world::{floats, read, write_floats};
use crate::raw;

super::shapes::handles! {
    /// The world whose tick the match asks for.
    TickedWorld(BulletPhysicsWorld);
}

/// A body of the world's that has a mass: something thrown or dropped, or a player's hit targets, which their player
/// moves.
#[derive(Clone, Copy)]
pub struct Moving<'t> {
    native: raw::BtRigidBody,
    _call: PhantomData<&'t Thread>,
}

/// The controller of a player or a bot, and where it stood when the tick began.
#[derive(Clone, Copy)]
pub struct Walker<'t> {
    native: raw::BulletCharacterController,
    stood: [f32; 16],
    _call: PhantomData<&'t Thread>,
}

/// As many as a match has places for.
const WALKERS: usize = srp_validate::MAX_PLAYERS;

/// The controllers a tick began with.
pub struct Walkers<'t> {
    held: [Option<Walker<'t>>; WALKERS],
}

/// What a contact's listener is given (0x77E50 makes it, on_contact 0x248980 reads it). The game's frame.
#[repr(C)]
struct Notice {
    own: u32,
    other: u32,
    /// On the own body.
    at: [f32; 3],
    /// Into the other.
    normal: [f32; 3],
    own_part: u32,
    /// 1 when the other's index is a child's, 0 when it is a triangle's.
    other_part: u32,
    own_index: u32,
    other_index: u32,
}

// m_collisionFlags
const STATIC: u32 = 1;
const KINEMATIC: u32 = 2;
/// CF_NO_CONTACT_RESPONSE: it is found, but goes through: a sensor, a controller's ghost.
const GOES_THROUGH: u32 = 4;

// m_activationState1
const ACTIVE: u32 = 1;
/// Active too: what the original writes within a step.
const FAST: u32 = 0;
const ASLEEP: u32 = 2;
/// Slow for long enough; asleep at the original's next step.
const TIRED: u32 = 3;
/// It never sleeps.
const RESTLESS: u32 = 4;

/// Numbers of a contact that has none (btManifoldPoint's, as btManifoldResult leaves them).
const NO_NUMBER: u32 = u32::MAX;

impl<'t> TickedWorld<'t> {
    /// What the tick was asked with, which the world keeps (0x75572).
    pub fn note(&mut self, value: u32) {
        // SAFETY: the world the game asks the tick of, alive while it runs, and its Bullet world, made with it.
        unsafe { self.bullet().asked_with().write(value) }
    }

    /// Everything in it, for rays and boxes.
    pub fn everything(&self) -> QueriedWorld<'t> {
        // SAFETY: as in `note`; it lives as long as the call.
        unsafe { QueriedWorld::of(self.bullet()) }
    }

    fn bullet(&self) -> raw::BtCollisionWorld {
        // SAFETY: as in `note`.
        unsafe { self.raw().collision_world().expect("physics_world: a world with its Bullet world") }
    }

    /// How many bodies have a mass.
    pub fn moving_count(&self) -> usize {
        // SAFETY: as in `note`.
        unsafe { read(self.bullet().body_count()) as usize }
    }

    pub fn moving(&self, which: usize) -> Moving<'t> {
        assert!(which < self.moving_count());
        // SAFETY: as in `note`; `which` was held against the array's count, and the world's bodies are alive in it.
        let native = unsafe { self.bullet().bodies().and_then(|first| first.at(which).body()) };
        Moving { native: native.expect("physics_world: a body in its place"), _call: PhantomData }
    }

    /// The controllers in it now, in the order they are stepped.
    pub fn walkers(&self) -> Walkers<'t> {
        // SAFETY: as in `note`: the array's count and its pointers, each of a controller the world has now. Its only
        // actions are the players' and the bots' controllers: the original's own tick takes each for one (0x755DC).
        unsafe {
            let world = self.bullet();
            let count = read(world.action_count()) as usize;
            assert!(count <= WALKERS, "physics_world: {count} controllers, more than a match has places");
            Walkers {
                held: core::array::from_fn(|at| {
                    (at < count).then(|| {
                        let native = world.actions().and_then(|first| first.at(at).controller());
                        Walker::of(native.expect("physics_world: a controller in its place"))
                    })
                }),
            }
        }
    }

    /// Tells those who asked for a body's contacts of one: where on the body, and the way into what it met.
    pub fn tell(&self, thing: &Moving<'t>, other: &Other<'t>, at: Vec3, into: Vec3) {
        let own = thing.user();
        let (other, (other_index, is_child)) = match other {
            Other::Standing(met) => (met.object().user(), met.number().unwrap_or((0, true))),
            Other::Moving(body) => (body.user(), (0, true)),
        };
        let notice = Notice {
            own,
            other,
            at: [at.x, at.y, -at.z],
            normal: [into.x, into.y, -into.z],
            own_part: NO_NUMBER,
            other_part: u32::from(is_child),
            own_index: NO_NUMBER,
            other_index,
        };
        // SAFETY: the world's own map of listeners (0x78310 adds to it, 0x783A0 takes from it): a tree whose nodes and
        // functions are alive while they are in it. A listener's node is left only after its call returns, as at
        // 0x780BE. Each function is one of ours or of the game's, all made by the one binder, whose invoker is called.
        unsafe {
            let header = self.raw().listeners();
            let mut next = header.parent();
            let mut first = header;
            while let Some(node) = next {
                next = if read(node.object()) < own { node.right() } else { first = node; node.left() };
            }
            let mut at = first;
            while at.address() != header.address() && read(at.object()) == own {
                let told = at.told().expect("physics_world: a listener's function");
                assert!(read(told.vtable()) & !1 == raw::image::CONTACT_FUNCTION_VTABLE);
                raw::engine_tell_contact(told.function().cast::<c_void>(), (&raw const notice).cast::<c_void>());
                at = raw::engine_next_listener(Some(at)).expect("physics_world: the map's next node");
            }
        }
    }

    /// Whether anybody asked for a body's contacts.
    pub fn is_listened_to(&self, thing: &Moving<'t>) -> bool {
        let own = thing.user();
        // SAFETY: as in `tell`.
        unsafe {
            let mut next = self.raw().listeners().parent();
            while let Some(node) = next {
                let object = read(node.object());
                if object == own {
                    return true;
                }
                next = if object < own { node.right() } else { node.left() };
            }
        }
        false
    }
}

/// What a body met.
pub enum Other<'t> {
    Standing(Met<'t>),
    Moving(Moving<'t>),
}

impl<'t> Moving<'t> {
    fn flags(&self) -> u32 {
        // SAFETY: a body in the world, alive while the tick runs.
        unsafe { read(self.native.object().flags()) }
    }

    fn proxy(&self) -> raw::BtBroadphaseProxy {
        // SAFETY: as in `flags`; a body in the world has its proxy.
        unsafe { self.native.object().broadphase() }.expect("physics_world: a body with its proxy")
    }

    /// The game's object it is of.
    fn user(&self) -> u32 {
        self.met().user()
    }

    fn met(&self) -> QueriedObject<'t> {
        // SAFETY: as in `flags`.
        unsafe { QueriedObject::of(self.native.object()) }
    }

    /// As the step takes it; none when others move it.
    pub fn read(&self) -> Option<Thing> {
        if self.flags() & (STATIC | KINEMATIC) != 0 {
            return None;
        }
        let Shape::Primitive(shape) = self.met().shape() else { panic!("physics_world: a thrown thing is one primitive") };
        let b = self.native;
        // SAFETY: as in `flags`; its own floats.
        unsafe {
            let object = b.object();
            let vector = |at| Vec3::from_array(floats(at));
            let slow = Slow { linear: read(b.slow_linear()), angular: read(b.slow_angular()) };
            let (tires, state) = match read(object.activation()) {
                ACTIVE | FAST | TIRED => (Some(slow), State::Awake { slow_for: read(object.slow_for()) }),
                ASLEEP => (Some(slow), State::Asleep),
                RESTLESS => (None, State::Awake { slow_for: 0.0 }),
                other => panic!("physics_world: a body in state {other}"),
            };
            Some(Thing {
                make: Make {
                    shape: shape.outline(),
                    inverse_mass: read(b.inverse_mass()),
                    inverse_inertia: vector(b.inverse_inertia()),
                    friction: read(object.friction()),
                    weight: vector(b.weight()),
                    ball: read(object.ball()),
                    far: read(object.far()),
                    tires,
                },
                place: transform(object.transform()),
                motion: Motion { linear: floats(b.linear()), angular: floats(b.angular()) },
                state,
            })
        }
    }

    /// Puts it back as a step left it.
    pub fn write(&self, body: &Thing) {
        let b = self.native;
        // SAFETY: as in `read`; the step is this body's writer until it ends. The original leaves both places and both
        // pairs of velocities alike (setCenterOfMassTransform 0x8C890), and a battery's save holds both places.
        unsafe {
            let object = b.object();
            for place in [object.transform(), object.drawn()] {
                write_rows(place.basis(), body.place.basis);
                write_floats(place.origin(), body.place.origin);
            }
            for at in [b.linear(), object.drawn_linear()] {
                write_floats(at, body.motion.linear);
            }
            for at in [b.angular(), object.drawn_angular()] {
                write_floats(at, body.motion.angular);
            }
            write_rows(b.inverse_inertia_there(), body.inverse_inertia());
            match (body.make.tires, body.state) {
                (None, _) => {}
                (Some(_), State::Asleep) => object.activation().write(ASLEEP),
                (Some(_), State::Awake { slow_for }) => {
                    object.activation().write(ACTIVE);
                    object.slow_for().write(slow_for);
                }
            }
        }
    }

    /// Whether something found stops it: both groups want each other, and neither is one that things go through.
    pub fn is_stopped_by(&self, found: &Candidate<'t>) -> bool {
        // SAFETY: as in `flags`: a proxy's own two numbers, and the object found, in the world too.
        let (group, mask) = unsafe { (read(self.proxy().group()), read(self.proxy().mask())) };
        let object = found.object();
        found.meets(group, mask)
            && !self.is(&object)
            && (self.flags() | object.flags()) & GOES_THROUGH == 0
    }

    /// Whether another body stops it.
    pub fn is_stopped_by_moving(&self, other: &Moving<'t>) -> bool {
        // SAFETY: a body in the world has a proxy of the world's.
        self.is_stopped_by(&unsafe { Candidate::of(other.proxy()) })
    }

    fn is(&self, object: &QueriedObject<'t>) -> bool {
        // SAFETY: as in `flags`: the object's address alone is taken.
        object.raw().address() == unsafe { self.native.object() }.address()
    }
}

impl QueriedObject<'_> {
    fn flags(&self) -> u32 {
        // SAFETY: an object in the world, alive while the call runs.
        unsafe { read(self.raw().flags()) }
    }

    pub(super) fn user(&self) -> u32 {
        // SAFETY: as in `flags`. Its address alone is taken.
        unsafe { self.raw().user() }.map_or(0, |user| user.address())
    }

    /// Whether it stands, or is moved by others: anything but what moves by itself.
    pub fn stands(&self) -> bool {
        self.flags() & (STATIC | KINEMATIC) != 0
    }

    pub fn friction(&self) -> f32 {
        // SAFETY: as in `flags`.
        unsafe { read(self.raw().friction()) }
    }
}

/// Three rows of four floats, the fourth of each left as it is.
///
/// # Safety
/// `at` is a matrix of the game's, the caller's to write now.
unsafe fn write_rows(at: *mut f32, rows: [[f32; 3]; 3]) {
    for (r, row) in rows.into_iter().enumerate() {
        // SAFETY: a row of the matrix (this function's contract).
        unsafe { write_floats(at.add(4 * r), row) }
    }
}

impl<'t> Walkers<'t> {
    pub fn iter(&self) -> impl Iterator<Item = &Walker<'t>> {
        self.held.iter().flatten()
    }
}

impl<'t> Walker<'t> {
    /// # Safety
    /// `native` is a controller of the world's, alive while the tick runs.
    unsafe fn of(native: raw::BulletCharacterController) -> Walker<'t> {
        let mut walker = Walker { native, stood: [0.0; 16], _call: PhantomData };
        walker.stood = walker.place();
        walker
    }

    /// Its place with the origin at its feet (get_transform 0x7F5C0).
    fn place(&self) -> [f32; 16] {
        // SAFETY: alive while the tick runs (`Walkers`); its own floats.
        unsafe {
            let mut place = floats::<16>(self.native.object().transform().basis());
            let [radius, half_height] = floats(self.native.dims());
            place[13] -= radius + half_height;
            place
        }
    }

    pub fn feet(&self) -> Vec3 {
        feet_of(&self.place())
    }

    /// Where its feet were when the tick began.
    pub fn stood(&self) -> Vec3 {
        feet_of(&self.stood)
    }

    /// Whether another is of its side.
    pub fn is_with(&self, other: &Walker<'_>) -> bool {
        // SAFETY: as in `place`.
        unsafe { read(self.native.side()) == read(other.native.side()) }
    }

    /// Its step of `dt` seconds (updateAction 0x7B730: patch 473).
    pub fn step(&self, world: &TickedWorld<'_>, dt: f32) {
        // SAFETY: as in `place`, and the world it is in, as updateActions 0x9B810 calls it.
        unsafe { raw::engine_step_controller(Some(self.native), Some(world.bullet()), dt) }
    }

    /// Puts it back where it stood, still, and marks it as one who walked into an enemy.
    pub fn put_back(&self) {
        let place = Place16(self.stood);
        // SAFETY: as in `place`; set_transform 0x7F6D0 reads the place and moves the controller's object and its box.
        unsafe {
            write_floats(self.native.velocity(), [0.0; 4]);
            self.native.meets_player().write(1);
            raw::engine_place_controller(place.0.as_ptr(), Some(self.native));
        }
    }
}

/// A place as the engine is handed one.
#[repr(C, align(16))]
struct Place16([f32; 16]);

fn feet_of(place: &[f32; 16]) -> Vec3 {
    Vec3::new(place[12], place[13], place[14])
}

/// The elapsed time as the tick is given it.
pub fn seconds(ms: u32) -> f32 {
    ms as f32 * 0.001
}
