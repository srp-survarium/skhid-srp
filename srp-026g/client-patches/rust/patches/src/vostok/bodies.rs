//! What stands, moves or senses in the physics world, as the game's constructors make it, for patch 477 (world_things): a
//! btCollisionObject's, a btRigidBody's and a btPairCachingGhostObject's numbers, those the game's own code or ours reads.

use physics::body::{inverse_inertia_there, inverse_mass, pushed};
use physics::motion::Motion;
use physics::pair_detector::Vec3;

use super::closest_points::transform;
use super::context::{Context, Reg};
use super::physics_world::write_rows;
use super::shapes::{QueriedObject, QueriedShape};
use super::world::{floats, read, write_floats};
use crate::raw::{self, site};

// m_internalType
const OBJECT: u32 = 1;
const RIGID_BODY: u32 = 2;
const GHOST: u32 = 4;
/// CF_STATIC_OBJECT
const STATIC: u32 = 1;
/// ACTIVE_TAG
const ACTIVE: u32 = 1;

const ONES: [f32; 4] = [1.0, 1.0, 1.0, 0.0];

/// How hard the shape of a new body is to turn, for create_dynamic_rigid_body.
pub fn weigh(ctx: &mut Context<'_>) {
    use site::physics_weigh_shape as at;
    // SAFETY: at this site ESP and EBP are the function's frame and its arguments, the shape among them.
    unsafe {
        let frame = at::frame(ctx).expect("bodies: a frame");
        let shape = at::arguments(ctx).and_then(|arguments| arguments.shape()).and_then(|shape| shape.bullet());
        let shape = QueriedShape::of(shape.expect("bodies: a body's shape"));
        write_floats(frame.inertia(), shape.inertia(read(frame.mass())));
    }
}

/// # Safety
/// `object` is memory the game made for an object, which nobody reads yet.
unsafe fn make(object: raw::BtCollisionObject, kind: u32) {
    // SAFETY: this function's contract.
    unsafe {
        let memory = object.address() as usize as *mut raw::BtCollisionObjectStorage;
        memory.write(raw::BtCollisionObjectStorage::zeroed());
        write_rows(object.transform().basis(), [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
        write_floats(object.stretch(), ONES);
        object.contact_reach().write(1e18);
        object.flags().write(STATIC);
        object.island().write(-1);
        object.companion().write(-1);
        object.activation().write(ACTIVE);
        object.friction().write(0.5);
        object.kind().write(kind);
        object.hit_at().write(1.0);
    }
}

/// An object, before it is anything more.
pub fn make_object(ctx: &mut Context<'_>) {
    // SAFETY: at the constructor's start EAX is its memory.
    unsafe { make(site::physics_make_object::object(ctx).expect("bodies: an object's memory"), OBJECT) }
}

/// Makes an object the body its plan says.
pub fn make_body(ctx: &mut Context<'_>) {
    use site::physics_make_body as at;
    // SAFETY: at setupRigidBody's start ESI is the body, an object as `make_object` made it with memory for a body's
    // numbers after it, and EDI its plan. Nobody reads it yet.
    unsafe {
        let (body, plan) = (at::body(ctx).expect("bodies: a body"), at::plan(ctx).expect("bodies: a body's plan"));
        assert!(read(plan.mover()) == 0, "bodies: a body moved by the game");
        let object = body.object();
        let own = object.address() + size_of::<raw::BtCollisionObjectStorage>() as u32;
        const OWN: usize = size_of::<raw::BtRigidBodyStorage>() - size_of::<raw::BtCollisionObjectStorage>();
        (own as usize as *mut [u8; OWN]).write([0; OWN]);

        object.kind().write(RIGID_BODY);
        for at in [object.transform(), object.drawn()] {
            write_floats(at.basis(), floats::<16>(plan.place().basis()));
        }
        object.set_shape(plan.shape());
        object.set_root_shape(plan.shape());
        object.friction().write(read(plan.friction()));
        object.bounce().write(read(plan.bounce()));

        let mass = read(plan.mass());
        object.flags().write(if mass == 0.0 { read(object.flags()) | STATIC } else { read(object.flags()) & !STATIC });
        let easy = inverse_mass(mass);
        body.inverse_mass().write(easy);
        write_floats(body.inverse_mass_ways(), [easy, easy, easy, 0.0]);
        write_floats(body.inverse_inertia(), floats::<3>(plan.inertia()).map(inverse_mass));
        write_floats(body.ways(), ONES);
        write_floats(body.turns(), ONES);
        write_floats(body.drag(), floats::<2>(plan.drag()).map(|part| part.clamp(0.0, 1.0)));
        body.extra_drag().write(read(plan.extra_drag()));
        write_floats(body.extra_drags(), floats::<4>(plan.extra_drags()));
        body.slow_linear().write(read(plan.slow_linear()));
        body.slow_angular().write(read(plan.slow_angular()));
        turn(body);
    }
}

/// What it takes to turn a body about the world's axes, from how it stands now.
///
/// # Safety
/// `body` is the game's, alive, and nobody else reads or changes it meanwhile.
unsafe fn turn(body: raw::BtRigidBody) {
    // SAFETY: this function's contract.
    unsafe {
        let basis = transform(body.object().transform()).basis;
        write_rows(body.inverse_inertia_there(), inverse_inertia_there(&basis, floats(body.inverse_inertia())));
    }
}

/// The game put a body at a place.
pub fn turned(ctx: &mut Context<'_>) {
    // SAFETY: at updateInertiaTensor's start EAX is the body, the logic thread's.
    unsafe { turn(site::physics_body_turned::body(ctx).expect("bodies: a body")) }
}

/// The game sets how fast a body turns.
pub fn spin(ctx: &mut Context<'_>) {
    use site::physics_spin_body as at;
    // SAFETY: at setAngularVelocity's start ESI is the speed, a float4, and EDI the body.
    unsafe {
        let speed: [f32; 4] = floats(at::speed(ctx).expect("bodies: a speed").parts());
        write_floats(at::body(ctx).expect("bodies: a body").angular(), speed);
    }
}

/// The game pushes a body at a place.
pub fn push(ctx: &mut Context<'_>) {
    use site::physics_push_body as at;
    // SAFETY: at applyImpulse's start ECX is the push, ESI where it is from the body's middle and EDX the body.
    unsafe {
        let body = at::body(ctx).expect("bodies: a body");
        let push: Vec3 = floats(at::push(ctx).expect("bodies: a push").parts());
        let lever: Vec3 = floats(at::lever(ctx).expect("bodies: where it is pushed").parts());
        let motion = Motion { linear: floats(body.linear()), angular: floats(body.angular()) };
        let rows: [f32; 11] = floats(body.inverse_inertia_there());
        let easy = [0, 4, 8].map(|row| [rows[row], rows[row + 1], rows[row + 2]]);
        let after = pushed(&motion, read(body.inverse_mass()), &easy, push, lever);
        write_floats(body.linear(), after.linear);
        write_floats(body.angular(), after.angular);
    }
}

pub fn make_sensor(ctx: &mut Context<'_>) {
    // SAFETY: at the constructor's start ESI is its memory; it gives it back in EAX. Its list is lent when it is asked
    // (vostok::contents), and empty until then.
    unsafe {
        let ghost = site::physics_make_sensor::sensor(ctx).expect("bodies: a sensor's memory");
        sensor(ghost);
        ctx.set_reg(Reg::Eax, ghost.object().address());
    }
}

/// # Safety
/// `ghost` is memory the game made for a sensor, or for a walker with one in it, which nobody reads yet.
pub(super) unsafe fn sensor(ghost: raw::BtGhost) {
    // SAFETY: this function's contract.
    unsafe {
        make(ghost.object(), GHOST);
        ghost.object().methods().write(raw::image::SENSOR_METHODS);
        ghost.found_count().write(0);
        ghost.found_room().write(0);
        ghost.set_found(core::ptr::null_mut());
        ghost.found_owned().write(0);
    }
}

/// A body's or a sensor's end: it holds nothing but itself, whose memory goes when the game says so.
pub fn end(object: &mut QueriedObject<'_>, flags: u32) {
    if flags & 1 != 0 {
        // SAFETY: an object the game deletes, whose memory its physics allocator gave (0x357242, 0x71550).
        unsafe { raw::engine_free_physics(object.raw().address() as usize as *mut core::ffi::c_void) }
    }
}
