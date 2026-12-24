//! The character controller of a player or a bot (a bullet_character_controller), for patch 473 (walk_step): its body as
//! crates/physics steps it, read once when the physics world asks for a step (updateAction 0x7B730) and put back once;
//! and where a step of the world ends, for patch 168 (tick_parts). Every game runs every controller's step in its
//! simulation, so what is decided there is decided alike everywhere. Bullet's frame (z negated).

use engine_math::Vec3;
use physics::controller::{Controller, Landing, StepNotes};
use physics::motion::through_quaternion;

use super::closest_points::transform;
use super::context::Context;
use super::hook::{Handle, Thread};
use super::shapes::Candidate;
use super::world::{floats, read, write_floats};
use crate::raw::{self, site};

/// The controller a step is asked of.
pub struct SteppedController<'t> {
    native: raw::BulletCharacterController,
    thread: &'t Thread,
}

impl<'t> Handle<'t> for SteppedController<'t> {
    type Raw = raw::BulletCharacterController;
    unsafe fn from_raw(thread: &'t Thread, native: Option<Self::Raw>) -> Option<Self> {
        Some(SteppedController { native: native?, thread })
    }
}

impl<'t> SteppedController<'t> {
    pub(super) fn raw(&self) -> raw::BulletCharacterController {
        self.native
    }

    pub fn thread(&self) -> &'t Thread {
        self.thread
    }

    /// Its body, before the step.
    pub fn body(&self) -> Controller {
        let c = self.native;
        // SAFETY: the controller whose step the physics world asks for, alive while it runs, on the match's thread; its
        // own floats and bytes.
        unsafe {
            let vector = |at| Vec3::from_array(floats(at));
            let pair = |at| floats::<2>(at).into();
            let [radius, half_height] = floats(c.dims());
            let origin = vector(c.position());
            Controller {
                origin,
                pos: origin,
                velocity: vector(c.velocity()),
                contact_normal: vector(c.support_normal()),
                walk: vector(c.walk()),
                slide: vector(c.ceiling_slide()),
                dims: (radius, half_height),
                crouched: read(c.crouched()) != 0,
                standing: pair(c.standing()),
                crouching: pair(c.crouching()),
                tick: read(c.tick()),
                gravity: read(c.gravity()),
                jumping: read(c.jumping()) != 0,
                input_crouch: read(c.input_crouch()) != 0,
                want_crouch: read(c.effective_crouch()) != 0,
                can_stand: read(c.can_stand()) != 0,
                colliding_with_player: read(c.meets_player()) != 0,
                ceiling_normal: vector(c.ceiling_normal()),
                air_control: vector(c.air_control()),
            }
        }
    }

    pub fn sprints(&self) -> bool {
        // SAFETY: as in `body`.
        unsafe { read(self.native.sprints()) != 0 }
    }

    /// Whether what was found is this controller's own object.
    pub fn owns(&self, found: &Candidate<'_>) -> bool {
        // SAFETY: as in `body`: the object is the controller's own member, its address alone is taken.
        found.object().raw().address() == unsafe { self.native.object() }.address()
    }

    /// How fast a landing has to be for the controller's owner to be told of it; none when nobody asked.
    pub fn landings_over(&self) -> Option<f32> {
        // SAFETY: as in `body`. The delegate's first word is 0 while it is empty (0x7EA38).
        unsafe { (read(self.native.landing()) != 0).then(|| read(self.native.landing_least())) }
    }

    /// Puts the body back as its step left it, and tells the owner of `told`.
    ///
    /// The order is the executable's: the owner hears of a landing (0x7EA67 in step_down) while the body still stands
    /// where the step began and nothing is rounded yet.
    pub fn finish(&mut self, before: &Controller, body: &Controller, notes: &StepNotes, told: Option<Landing>) {
        let c = self.native;
        // SAFETY: as in `body`; the step is this controller's writer until it ends. The engine's function is given its own
        // delegate, which `landings_over` found set.
        unsafe {
            write_floats(c.last_position(), notes.start.to_array());
            write_floats(c.working_position(), body.pos.to_array());
            write_floats(c.velocity(), body.velocity.to_array());
            write_floats(c.ceiling_slide(), body.slide.to_array());
            write_floats(c.ceiling_normal(), body.ceiling_normal.to_array());
            c.crouched().write(u8::from(body.crouched));
            c.can_stand().write(u8::from(body.can_stand));
            // Another stance is another capsule (0x7F23A, 0x7F24B). The original also cuts it for a step and makes it
            // whole again (0x7CA5D, 0x7E7DB): nothing reads it between the two.
            if body.crouched != before.crouched {
                let size = if body.crouched { c.crouching() } else { c.standing() };
                set_capsule(c, floats(size));
                // and the facing goes through a quaternion and back (0x7F2D6)
                let facing = c.object().transform();
                let [x, y, z] = through_quaternion(&transform(facing).basis).map(|[x, y, z]| [x, y, z, 0.0]);
                write_floats(facing.basis().add(0), x);
                write_floats(facing.basis().add(4), y);
                write_floats(facing.basis().add(8), z);
            }
            if let Some(landing) = told {
                write_floats(c.position(), notes.start.to_array());
                write_floats(c.support_normal(), landing.normal.to_array());
                raw::engine_call_landing(c.landing().cast(), landing.speed);
            }
            write_floats(c.support_normal(), body.contact_normal.to_array());
            write_floats(c.position(), body.origin.to_array());
            // What the logic asks of a step is asked of one (0x7B7BA).
            write_floats(c.walk(), [0.0; 4]);
            write_floats(c.air_control(), [0.0; 4]);
        }
    }
}

/// A walker's capsule becomes the one of these sizes.
pub fn size(ctx: &mut Context<'_>) {
    // SAFETY: at the function's start ESI is the controller, a live one on the match's thread, and EAX one of its two
    // pairs of sizes.
    unsafe {
        let controller = site::physics_size_walker::controller(ctx).expect("controller: whose capsule");
        let sizes = site::physics_size_walker::sizes(ctx).expect("controller: a capsule's sizes");
        set_capsule(controller, [read(sizes.diameter()), read(sizes.height())]);
    }
}

/// Of a diameter and a height as the game keeps them: the radius and half of the straight part.
///
/// # Safety
/// `c` is a live controller, and nobody else writes it now.
unsafe fn set_capsule(c: raw::BulletCharacterController, [diameter, height]: [f32; 2]) {
    let (radius, half) = (diameter * 0.5, (height - diameter) * 0.5);
    // SAFETY: the controller's own members: its capsule lives as long as its object, which has it as its shape.
    unsafe {
        write_floats(c.dims(), [radius, half, radius, 0.0]);
        c.object().set_shape(Some(c.capsule()));
        c.object().set_root_shape(Some(c.capsule()));
    }
}

/// Where a step of the world ends: on a tick's boundary or inside the tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepEnd {
    Tick,
    Part,
}

/// A player's speed being stored after its controller's step
/// (`player.speed_measured`, base_player::assign_physics_transform 0x2D93A0).
pub struct SpeedMeasure;

impl SpeedMeasure {
    /// The end of the step the speed is of. The world tells every tick
    /// delegate whether its step ends a tick (atomic_tick 0x2D1E32).
    pub fn at(ctx: &Context<'_>) -> StepEnd {
        use raw::site::player_speed_measured as site;
        // SAFETY: the context is this site's: EBP is
        // assign_physics_transform's frame, alive while it runs.
        let ends_tick = unsafe { site::frame(ctx).map(|frame| frame.ends_tick().read_unaligned()) };
        match ends_tick {
            Some(0) => StepEnd::Part,
            _ => StepEnd::Tick,
        }
    }
}
