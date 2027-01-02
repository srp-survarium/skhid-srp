//! What the match hands its physics world with a question, for patch 475 (world_questions), and where the answers go:
//! the points and places in the game's space, the lists the world fills, and the hit models, which their players pose
//! when somebody asks for them.

use core::ffi::c_void;
use core::marker::PhantomData;

use physics::pair_detector::{Transform, Vec3};

use super::context::Context;
use super::hook::{Handle, Thread};
use super::shapes::{Candidate, QueriedObject, QueriedWorld, Shape};
use super::world::{floats, read, write_floats};
use crate::frame::{flip, to_game, to_physics};
use crate::raw;

super::shapes::handles! {
    /// The world that is asked (a bullet_physics_world).
    AskedWorld(BulletPhysicsWorld);
    /// Where a ray's answer goes (a closest_ray_result).
    RayAnswer(RayResult);
    /// A shape of the game's that somebody holds (a collision_shape).
    HeldShape(CollisionShape);
}

impl<'t> AskedWorld<'t> {
    /// Everything in it.
    pub fn everything(&self) -> QueriedWorld<'t> {
        // SAFETY: the world the game asks, alive while the call runs, and its Bullet world, made with it.
        unsafe { QueriedWorld::of(self.raw().collision_world().expect("questions: a world with its Bullet world")) }
    }
}

/// Floats of the game's that an argument points to, read when the call begins.
macro_rules! read_at_once {
    ($($(#[$doc:meta])* $name:ident: $from:ident($count:literal) -> $into:ty;)*) => {$(
        $(#[$doc])*
        pub struct $name($into);

        impl $name {
            /// # Safety
            /// `at` is the argument the game hands a hooked call: as many floats, alive while it runs.
            pub(super) unsafe fn from_raw(_: &Thread, at: *const f32) -> $name {
                // SAFETY: this function's contract.
                let read: [f32; $count] = unsafe { floats(at.cast_mut()) };
                $name($from(&read))
            }

            /// In the physics world's space.
            pub fn there(&self) -> $into {
                self.0
            }
        }
    )*};
}

read_at_once! {
    /// A point or a direction.
    GamePoint: flip_point(3) -> Vec3;
    /// A place: a matrix.
    GamePlace: to_physics(16) -> Transform;
}

fn flip_point(at: &Vec3) -> Vec3 {
    flip(*at)
}

/// Where a place goes that a call answers with.
pub struct PlaceAnswer<'t> {
    at: *mut f32,
    _call: PhantomData<&'t Thread>,
}

impl<'t> PlaceAnswer<'t> {
    /// # Safety
    /// `at` is the argument the game hands a hooked call: a matrix of its own, to be written.
    pub(super) unsafe fn from_raw(_: &'t Thread, at: *mut f32) -> PlaceAnswer<'t> {
        PlaceAnswer { at, _call: PhantomData }
    }

    pub fn give(&mut self, place: &Transform) {
        // SAFETY: the caller's matrix (`from_raw`).
        unsafe { write_floats(self.at, to_game(place)) }
    }
}

/// Who asks for a ray that may meet hit models: what their players' delegates are given to tell their own side (a
/// bullet, or nobody).
#[derive(Clone, Copy)]
pub struct Requester(*const c_void);

impl Requester {
    pub(super) fn from_raw(at: *const c_void) -> Requester {
        Requester(at)
    }

    pub(super) fn raw(self) -> *const c_void {
        self.0
    }
}

/// The group of a player's hit targets.
const HIT_MODEL: u16 = 0x40;

impl Candidate<'_> {
    /// Whether a ray of `group` for the groups of `mask` is tried at it (needsCollision 0x75BD0). A hit model is posed
    /// for its player's time first, and is none for its own side.
    pub fn is_shot_at(&self, group: u16, mask: u16, by: Requester) -> bool {
        // SAFETY: a proxy of the world's, alive while the call runs, and of a hit model the body that made it, whose
        // player gave it the delegate (0x2D6F77). It writes the places of the body's own targets alone.
        self.meets(group, mask) && unsafe {
            read(self.raw().group()) & HIT_MODEL == 0 || {
                let body = self.object().raw().user().expect("questions: a hit model of a player");
                raw::engine_pose_hit_model(body.poser().cast::<c_void>(), by.raw()) != 0
            }
        }
    }
}

impl Shape<'_> {
    /// Whether it is the ball a hit model has around its targets, to be found by whatever its limbs could meet: the last
    /// child, whose own word is the body's address and one (0x715E5).
    pub fn is_bound(&self) -> bool {
        let Shape::Primitive(ball) = self else { return false };
        // SAFETY: a shape is alive as long as its value.
        unsafe { read(ball.raw().mark()) & 1 != 0 }
    }
}

/// What a ray hit, as the game keeps it (a closest_ray_result), in the game's space.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RayHit {
    pub point: Vec3,
    /// How far along the ray, of its length.
    pub fraction: f32,
    pub normal: Vec3,
    /// The game's object, none when it met nothing.
    pub(super) object: Option<raw::HitObject>,
    /// The number of its part: a triangle, or a compound's child.
    pub part: u32,
    /// Whether the part is a child.
    pub is_child: bool,
}

const NO_PART: u32 = u32::MAX;

impl RayHit {
    /// What the game reads where a ray met nothing.
    const NOTHING: RayHit =
        RayHit { point: [0.0; 3], fraction: 0.0, normal: [0.0; 3], object: None, part: NO_PART, is_child: false };

    /// A hit on an object, its point and normal in the physics world's space. Without a part it is one of an object that
    /// is a single primitive.
    pub fn on(object: &QueriedObject<'_>, part: Option<(u32, bool)>, point: Vec3, normal: Vec3, fraction: f32) -> RayHit {
        let (part, is_child) = part.unwrap_or((NO_PART, false));
        // SAFETY: an object in the world, alive while the call runs.
        let object = unsafe { object.raw().user() };
        RayHit { point: flip(point), fraction, normal: flip(normal), object, part, is_child }
    }

    /// # Safety
    /// `at` is a closest_ray_result that was answered, the caller's to read.
    pub(super) unsafe fn read(at: raw::RayResult) -> Option<RayHit> {
        // SAFETY: this function's contract; its own fields.
        unsafe {
            Some(RayHit {
                object: Some(at.object()?),
                point: floats(at.point()),
                fraction: read(at.fraction()),
                normal: floats(at.normal()),
                part: read(at.part()),
                is_child: read(at.part_kind()) != 0,
            })
        }
    }

    /// # Safety
    /// `at` is a closest_ray_result, the caller's to write.
    pub(super) unsafe fn write(at: raw::RayResult, hit: Option<RayHit>) {
        // SAFETY: this function's contract; it has `RayHit`'s layout.
        unsafe { (at.address() as usize as *mut RayHit).write(hit.unwrap_or(RayHit::NOTHING)) }
    }

    /// Room with it in it, for a call of the game's that takes one.
    pub(super) fn stored(hit: Option<RayHit>) -> raw::RayResultStorage {
        let mut room = raw::RayResultStorage::zeroed();
        // SAFETY: the room is ours.
        unsafe { RayHit::write(room.handle(), hit) };
        room
    }
}

/// That a ray's answer was written: what ray_test 0x75E20 returns.
pub struct Answered(raw::RayResult);

impl Answered {
    pub(super) fn address(&self) -> u32 {
        self.0.address()
    }
}

impl RayAnswer<'_> {
    pub fn give(&mut self, hit: Option<RayHit>) -> Answered {
        // SAFETY: the caller's own closest_ray_result.
        unsafe { RayHit::write(self.raw(), hit) };
        Answered(self.raw())
    }
}

/// An object a list names: what the game has at a found object's +F8h.
#[repr(transparent)]
#[derive(Clone, Copy)]
pub struct Found(raw::HitObject);

impl Found {
    /// Where it stands, in the physics world's space.
    pub fn at(&self) -> Vec3 {
        // SAFETY: an object of the game's found in the world within this call, and its Bullet object.
        unsafe {
            let object = raw::engine_object_in_world(Some(self.0)).expect("questions: an object in the world");
            floats(object.transform().origin())
        }
    }

    /// The player it is of, if one, and as what of the game's.
    pub(super) fn player(&self) -> Option<(raw::HitObject, raw::GameObject, raw::Player)> {
        // SAFETY: as in `at`.
        unsafe {
            let owner = self.0.user()?;
            Some((self.0, owner, raw::engine_collision_owner(Some(owner.owner()))?))
        }
    }
}

impl QueriedObject<'_> {
    /// Itself, for a list.
    pub fn found(&self) -> Found {
        // SAFETY: an object in the world, alive while the call runs.
        Found(unsafe { self.raw().user() }.expect("questions: an object of the game's"))
    }
}

/// A list the caller gave the call to fill (a buffer_vector: its begin, its end, its allocator and its room's end).
pub struct FilledList<'t, T> {
    native: raw::FilledList,
    _call: PhantomData<(&'t Thread, T)>,
}

/// The hits of a ray.
pub type HitList<'t> = FilledList<'t, RayHit>;
/// The objects within a reach.
pub type FoundList<'t> = FilledList<'t, Found>;

macro_rules! filled_lists {
    ($($name:ident($raw:ident);)*) => {$(
        impl<'t> Handle<'t> for $name<'t> {
            type Raw = raw::$raw;
            unsafe fn from_raw(_: &'t Thread, native: Option<Self::Raw>) -> Option<Self> {
                // SAFETY: the list the game handed the call; the view of it is the same words.
                Some(FilledList { native: unsafe { native?.list() }, _call: PhantomData })
            }
        }
    )*};
}

filled_lists! {
    HitList(RayHits);
    FoundList(FoundObjects);
}

impl<T: Copy> FilledList<'_, T> {
    pub fn as_mut_slice(&mut self) -> &mut [T] {
        // SAFETY: the caller's own list, which nothing else reads until the call returns: `begin..end` are values of `T`
        // it or `push` wrote.
        unsafe {
            let begin = read(self.native.begin());
            if begin == 0 {
                return &mut [];
            }
            let count = (read(self.native.end()) - begin) as usize / size_of::<T>();
            core::slice::from_raw_parts_mut(begin as usize as *mut T, count)
        }
    }

    pub fn push(&mut self, value: T) {
        // SAFETY: as in `as_mut_slice`. The room is the allocator's block, which it makes larger, or makes; the caller
        // gives it back to the same allocator.
        unsafe {
            if read(self.native.end()) == read(self.native.room_end()) {
                self.grow();
            }
            let end = read(self.native.end());
            (end as usize as *mut T).write(value);
            self.native.end().write(end + size_of::<T>() as u32);
        }
    }

    /// Doubles its room.
    ///
    /// # Safety
    /// The list is the caller's, as `push` has it.
    unsafe fn grow(&mut self) {
        // SAFETY: this function's contract; the allocator moves what is in the block.
        unsafe {
            let (begin, used) = (read(self.native.begin()), read(self.native.end()) - read(self.native.begin()));
            let room = (2 * used).max(8 * size_of::<T>() as u32);
            let allocator = self.native.allocator().expect("questions: a list with its allocator");
            let block = raw::engine_reallocate(Some(allocator), begin as usize as *mut c_void, room, core::ptr::null(),
                                               core::ptr::null(), core::ptr::null(), 0) as u32;
            assert!(block != 0, "questions: no memory for a list of {room} bytes");
            self.native.begin().write(block);
            self.native.end().write(block + used);
            self.native.room_end().write(block + room);
        }
    }
}

/// What the physics world answers a question of ours with, one after the other. Their room is the game's, and goes back.
pub(super) struct Answers<'t, T: Answer> {
    room: raw::FilledListStorage,
    next: usize,
    _call: PhantomData<(&'t Thread, T)>,
}

pub(super) trait Answer: Copy {
    /// The name of the game's function that frees a list of such.
    const FREED_BY: u32;
}

impl Answer for RayHit {
    const FREED_BY: u32 = raw::image::HITS_DEALLOCATE;
}

impl Answer for Found {
    const FREED_BY: u32 = raw::image::FOUND_DEALLOCATE;
}

/// The line of the game's file that frees one.
const FREE_LINE: u32 = 0x67;

impl<'t, T: Answer> Answers<'t, T> {
    fn none(_: &'t Thread) -> Self {
        let mut room = raw::FilledListStorage::zeroed();
        // SAFETY: the room is ours, and the allocator the game's own.
        unsafe { room.handle().set_allocator(Some(raw::image::mt_allocator())) };
        Answers { room, next: 0, _call: PhantomData }
    }
}

impl<'t> Answers<'t, RayHit> {
    /// All that a straight way meets, the nearest first.
    ///
    /// # Safety
    /// The world is alive, and stays so while they are read.
    pub unsafe fn along(
        thread: &'t Thread, world: raw::BulletPhysicsWorld, from: Vec3, direction: Vec3, length: f32, group: u32, mask: u32,
    ) -> Self {
        let mut answers = Self::none(thread);
        let hits = Some(answers.room.handle());
        // SAFETY: the caller's; the world fills our list, and only reads the rest.
        unsafe { raw::engine_ray_query_of(Some(world), from.as_ptr(), direction.as_ptr(), length, hits, group, mask) };
        answers
    }
}

impl<'t> Answers<'t, Found> {
    /// The players' bodies that a ball reaches.
    ///
    /// # Safety
    /// As `along`'s.
    pub unsafe fn within(thread: &'t Thread, world: raw::BulletPhysicsWorld, centre: Vec3, radius: f32) -> Self {
        let mut answers = Self::none(thread);
        let found = Some(answers.room.handle());
        // SAFETY: as in `along`.
        unsafe { raw::engine_object_query_of(Some(world), centre.as_ptr(), radius, PLAYERS_GROUP, PLAYERS_MASK, found) };
        answers
    }
}

/// What a blast asks for its players by.
const PLAYERS_GROUP: u32 = 0x10;
const PLAYERS_MASK: u32 = 0x40;

impl<T: Answer> Iterator for Answers<'_, T> {
    type Item = T;

    fn next(&mut self) -> Option<T> {
        let mut all = FilledList::<T> { native: self.room.handle(), _call: PhantomData };
        let next = all.as_mut_slice().get(self.next).copied()?;
        self.next += 1;
        Some(next)
    }
}

impl<T: Answer> Drop for Answers<'_, T> {
    fn drop(&mut self) {
        let list = self.room.handle();
        // SAFETY: the list is ours, and its room, if it has one, its allocator's.
        unsafe {
            let begin = read(list.begin());
            if begin != 0 {
                let file = raw::image::STD_ALLOCATOR_FILE as usize as *const u8;
                raw::engine_mt_free(list.allocator(), begin as usize as *mut c_void, T::FREED_BY as usize as *const u8, file, FREE_LINE);
            }
        }
    }
}

impl HeldShape<'_> {
    pub fn read(&self) -> Shape<'_> {
        // SAFETY: the shape the game handed the call, alive while it runs, and its Bullet shape, made with it.
        unsafe { Shape::of(self.raw().bullet().expect("questions: a shape with its Bullet shape")) }
    }
}

/// A sensor asked whether an object is in it, at `physics.sensor_touched` in ghost_object_contact_test 0x357C20.
pub struct SensorQuestion<'t> {
    pub sensor: QueriedObject<'t>,
    pub other: QueriedObject<'t>,
    frame: raw::SensorQuestionFrame,
}

impl<'t> SensorQuestion<'t> {
    pub fn at(ctx: &'t Context<'_>) -> SensorQuestion<'t> {
        use raw::site::physics_sensor_touched as site;
        // SAFETY: the context is this site's: the sensor, the other's Bullet object, just asked for, and the function's
        // own frame, all alive until it returns.
        unsafe {
            let sensor = site::ghost(ctx).and_then(|ghost| ghost.object()).expect("questions: a sensor in a world");
            SensorQuestion {
                sensor: QueriedObject::of(sensor),
                other: QueriedObject::of(site::other(ctx).expect("questions: an object that a sensor met")),
                frame: site::frame(ctx).expect("questions: the question's frame"),
            }
        }
    }

    pub fn answer(self, touched: bool) {
        // SAFETY: the function's own local, which it returns.
        unsafe { self.frame.touched().write(u8::from(touched)) }
    }
}
