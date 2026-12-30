//! The controller of a player or a bot between its steps, for patch 478 (walker): the game makes one for each, puts it in
//! the physics world while they live, puts it where they are, asks it where it is and whether it stands on ground, and
//! saves and loads it with the world.

use engine_math::Vec3;
use physics::controller::{Controller, Saved};
use physics::pair_detector::Transform;
use physics::primitive::Primitive;

use super::artefact_hunt::RuleReader;
use super::bodies;
use super::closest_points::transform;
use super::context::{Context, Reg};
use super::controller::{Kept, SETTINGS};
use super::hook::Thread;
use super::making;
use super::parse::Reader;
use super::physics_world::write_rows;
use super::shapes::{QueriedObject, QueriedWorld};
use super::world::{floats, read, write_floats};
use crate::raw::{self, site};

/// What a controller is in its world, and what it meets there (0x7B4B7, 0x7B4C3).
const GROUP: u16 = 0x824;
const MEETS: u16 = 0x3;
/// CF_CHARACTER_OBJECT
const CHARACTER: u32 = 0x10;
/// What lands on a body slides on it hardly at all (0xA710D0).
const FRICTION: f32 = 100.0;

/// A controller the game makes for a player or a bot, in its memory.
pub fn make(ctx: &mut Context<'_>) {
    use site::walker_make as at;
    // SAFETY: at the constructor's start its arguments are on the stack: the memory, which nobody reads yet, and the two
    // sizes of the player's config. What only the original read of it is left as it is.
    unsafe {
        let told = at::arguments(ctx).expect("walker: the constructor's arguments");
        let c = told.controller().expect("walker: a controller's memory");
        c.methods().write(raw::image::WALKER_METHODS);
        c.object_methods().write(raw::image::WALKER_OBJECT_METHODS);
        let allocator = raw::image::physics_allocator().allocator().expect("walker: the physics allocator");
        raw::engine_make_loose_ptr(Some(c.holder()), Some(allocator));
        c.holder().set_allocator(Some(allocator));
        c.owner().write(read(told.owner()));
        c.set_world(None);
        // A hit returns c.user() at +4. The spotter calls its get_collision_group (0x7AB10), which reads the
        // controller itself, even though the world also keeps the group on the broadphase proxy.
        c.collision_group().write(GROUP);
        c.collision_mask().write(MEETS);
        c.side().write(read(told.side()));
        c.sprints().write(0);
        c.landing().write(0);
        c.landing_least().write(0.0);
        write_floats(c.last_position(), [0.0; 4]);

        let sizes = |of: Option<raw::CapsuleSizes>| {
            let of = of.expect("walker: a stance's sizes");
            (read(of.diameter()), read(of.height()))
        };
        let body = Controller::made(sizes(told.standing()), sizes(told.crouching()), read(told.gravity()), Vec3::ZERO);
        write_floats(c.standing(), body.standing.into());
        write_floats(c.crouching(), body.crouching.into());
        c.tick().write(body.tick);
        c.gravity().write(body.gravity);

        bodies::sensor(c.object().ghost());
        c.object().flags().write(CHARACTER);
        c.object().friction().write(FRICTION);
        c.object().set_user(Some(c.user()));
        let (radius, half) = body.dims;
        making::make(c.capsule().convex(), &Primitive::capsule(radius, half * 2.0));
        Kept::of(c).become_body(&body);
        ctx.set_reg(Reg::Eax, c.address());
    }
}

/// The player it is of starts anew: it stands at a place, still.
pub fn start(ctx: &mut Context<'_>) {
    use site::walker_start as at;
    // SAFETY: at initialize's start EAX is the controller and the place, a transform, on the stack.
    unsafe {
        let place = transform(at::arguments(ctx).and_then(|told| told.place()).expect("walker: where it starts"));
        start_at(at::controller(ctx).expect("walker: whose start"), &place);
    }
}

/// It stands at a place, still.
///
/// # Safety
/// `c` is a live player's, on the thread that ticks them.
pub(super) unsafe fn start_at(c: raw::BulletCharacterController, place: &Transform) {
    // SAFETY: the caller's.
    unsafe {
        let kept = Kept::of(c);
        let Controller { standing, crouching, gravity, .. } = kept.body();
        kept.become_body(&Controller::made(standing, crouching, gravity, Vec3::from_array(place.origin)));
        kept.put_at(place);
        c.sprints().write(0);
        write_floats(c.last_position(), floats::<4>(c.position()));
    }
}

/// It joins a world.
pub fn join(ctx: &mut Context<'_>) {
    // SAFETY: at insert's start both are on the stack: a controller that is in no world, and a world.
    unsafe {
        let told = site::walker_join::arguments(ctx).expect("walker: the arguments of a join");
        enter(told.controller().expect("walker: who joins"), told.world().expect("walker: a world"));
    }
}

/// It comes into a world.
///
/// # Safety
/// `c` is a live player's that is in no world, on the thread that changes this one.
pub(super) unsafe fn enter(c: raw::BulletCharacterController, world: raw::BtCollisionWorld) {
    // SAFETY: the caller's.
    unsafe {
        c.set_world(Some(world));
        let mut world = QueriedWorld::of(world);
        world.put_in(&QueriedObject::of(c.object()), read(c.collision_group()), read(c.collision_mask()));
        world.put_in_walker(&Kept::of(c));
    }
}

/// It leaves its world.
pub fn leave(ctx: &mut Context<'_>) {
    // SAFETY: at remove's start ESI is a controller that is in a world.
    unsafe { go(site::walker_leave::controller(ctx).expect("walker: who leaves")) }
}

/// It goes out of the world that it is in.
///
/// # Safety
/// `c` is a live player's that is in one, on the thread that changes it.
pub(super) unsafe fn go(c: raw::BulletCharacterController) {
    // SAFETY: the caller's.
    unsafe {
        let mut world = QueriedWorld::of(c.world().expect("walker: the world it leaves"));
        world.take_out_walker(&Kept::of(c));
        world.take_out(&QueriedObject::of(c.object()));
        c.set_world(None);
    }
}

/// Where its feet are and how it faces.
pub fn place(ctx: &mut Context<'_>) {
    use site::walker_place as at;
    // SAFETY: at get_transform's start ESI is the controller and ECX the transform it answers in, which goes back in EAX.
    unsafe {
        let place = Kept::of(at::controller(ctx).expect("walker: whose place")).place();
        let answer = at::answer(ctx).expect("walker: where to say it");
        write_floats(answer.basis(), [0.0; 16]);
        write_rows(answer.basis(), place.basis);
        write_floats(answer.basis().add(12), place.origin);
        ctx.set_reg(Reg::Eax, answer.address());
    }
}

/// It is put with its feet at a place.
pub fn put(ctx: &mut Context<'_>) {
    use site::walker_put as at;
    // SAFETY: at set_transform's start EAX is the place and the controller is on the stack.
    unsafe {
        let c = at::arguments(ctx).and_then(|told| told.controller()).expect("walker: who is put somewhere");
        Kept::of(c).put_at(&transform(at::place(ctx).expect("walker: where it is put")));
    }
}

/// The same, for a player who is loaded.
///
/// # Safety
/// `c` is a live player's, on the thread that changes the physics world.
pub(super) unsafe fn put_at(c: raw::BulletCharacterController, place: &Transform) {
    // SAFETY: the caller's.
    unsafe { Kept::of(c) }.put_at(place);
}

/// Whether it may jump.
///
/// # Safety
/// As [`land`].
pub(super) unsafe fn is_on_ground(controller: raw::BulletCharacterController) -> bool {
    // SAFETY: the caller's.
    unsafe { Kept::of(controller) }.body().on_ground(&SETTINGS)
}

/// Who jumped has landed, or is dead.
///
/// # Safety
/// `controller` is a live player's, on the thread that ticks them.
pub(super) unsafe fn land(controller: raw::BulletCharacterController) {
    // SAFETY: the caller's.
    let c = unsafe { Kept::of(controller) };
    let mut body = c.body();
    body.end_jump();
    c.become_body(&body);
}

/// Bullet's frame and the map's are each other's mirror.
fn mirrored(v: Vec3) -> Vec3 {
    Vec3::new(v.x, v.y, -v.z)
}

/// Saves it: 67 bytes, by the game's writers, which name each for the dump of a world that is not the others'.
pub fn save(ctx: &mut Context<'_>) {
    use site::walker_save as at;
    // SAFETY: at serialize's start ESI is the controller and EDI the writer.
    unsafe { write(at::controller(ctx).expect("walker: who is saved"), at::writer(ctx)) }
}

/// What a world has of it.
///
/// # Safety
/// `c` is a live player's, on the thread that ticks them, and the writer the world's.
pub(super) unsafe fn write(c: raw::BulletCharacterController, writer: Option<raw::BufferWriter>) {
    // SAFETY: the caller's. A writer copies its value, a local, before it returns; the names are terminated statics.
    unsafe {
        let body = Kept::of(c).body();
        let (file, function) = (c"walker.rs".as_ptr().cast(), c"walker::save".as_ptr().cast());
        let number = |name: &core::ffi::CStr, value: f32| {
            raw::engine_write_f32((&raw const value).cast(), writer, file, 0, function, name.as_ptr().cast());
        };
        let flag = |name: &core::ffi::CStr, value: bool| {
            raw::engine_write_bool((&raw const value).cast(), writer, file, 0, function, name.as_ptr().cast());
        };
        // a zero has no sign
        let vector = |name: &core::ffi::CStr, value: Vec3| {
            let value = mirrored(value).to_array().map(|part| part + 0.0);
            raw::engine_write_float3(value.as_ptr().cast(), writer, file, 0, function, name.as_ptr().cast());
        };
        let [x, y, z] = floats(c.last_position());
        number(c"m_last_pos.getX()", x);
        number(c"m_last_pos.getY()", y);
        number(c"m_last_pos.getZ()", z);
        flag(c"m_jumping", body.jumping);
        flag(c"m_input_is_in_crouch", body.input_crouch);
        flag(c"m_logic_is_in_crouch", body.want_crouch);
        flag(c"m_capsule_is_in_crouch", body.crouched);
        flag(c"m_can_stand", body.can_stand);
        flag(c"m_colliding_with_player", body.colliding_with_player);
        vector(c"m_fall_and_slide_velocity", body.velocity);
        vector(c"m_supporting_surface_normal", body.contact_normal);
        vector(c"m_blocking_ceiling_normal", body.ceiling_normal);
        vector(c"m_blocking_ceiling_slide_velocity", body.slide);
        flag(c"m_is_sprinting", read(c.sprints()) != 0);
    }
}

/// What `save` wrote.
struct Block {
    last_position: [f32; 3],
    saved: Saved,
    sprints: bool,
}

impl Block {
    fn read(r: &mut Reader<'_>, feet: Vec3) -> Option<Block> {
        let vector = |r: &mut Reader<'_>| Some(Vec3::new(r.f32()?, r.f32()?, r.f32()?));
        let flag = |r: &mut Reader<'_>| Some(r.u8()? != 0);
        Some(Block {
            last_position: vector(r)?.to_array(),
            saved: Saved {
                feet,
                jumping: flag(r)?,
                input_crouch: flag(r)?,
                logic_crouch: flag(r)?,
                capsule_crouch: flag(r)?,
                can_stand: flag(r)?,
                colliding_with_player: flag(r)?,
                velocity: mirrored(vector(r)?),
                support_normal: mirrored(vector(r)?),
                ceiling_normal: mirrored(vector(r)?),
                ceiling_slide: mirrored(vector(r)?),
            },
            sprints: flag(r)?,
        })
    }
}

/// Loads it. The player puts it on their feet next.
pub fn load(ctx: &mut Context<'_>) {
    use site::walker_load as at;
    // SAFETY: at deserialize's start EAX is the controller and ECX the world's reader.
    unsafe { take(at::controller(ctx).expect("walker: who is loaded"), ctx.thread(), at::reader(ctx)) }
}

/// It is as a world has it, but for where it stands.
///
/// # Safety
/// `c` is a live player's, on the thread that ticks them, and the reader the world's.
pub(super) unsafe fn take(c: raw::BulletCharacterController, thread: &Thread, reader: Option<raw::BufferReader>) {
    // SAFETY: the caller's.
    unsafe {
        let kept = Kept::of(c);
        let mut body = kept.body();
        let block = RuleReader::from_raw(thread, reader).parse(|rest| Block::read(rest, body.feet()));
        let block = block.expect("walker: a world that ends in a walker");
        body.restore(&block.saved);
        kept.become_body(&body);
        write_floats(c.last_position(), block.last_position);
        c.sprints().write(u8::from(block.sprints));
    }
}
