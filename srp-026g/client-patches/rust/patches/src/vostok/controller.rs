//! The character controller of a player or a bot (a bullet_character_controller), for patch 473 (walk_step): its body as
//! crates/physics steps it, read once when the physics world asks for a step (updateAction 0x7B730) and put back once;
//! and where a step of the world ends, for patch 168 (tick_parts). What the game does with it between its steps is in
//! `vostok::walker`. Every game runs every controller's step in its simulation, so what is decided there is decided alike
//! everywhere. Bullet's frame (z negated).

use core::marker::PhantomData;

use engine_math::Vec3;
use physics::controller::{Controller, Landing, Settings, StepNotes, WallNormal};
use physics::motion::through_quaternion;
use physics::pair_detector::Transform;

use super::closest_points::transform;
use super::context::Context;
use super::hook::{Handle, Thread};
use super::physics_world::write_rows;
use super::shapes::{Candidate, QueriedObject, QueriedWorld};
use super::world::{floats, read, write_floats};
use crate::raw;

/// The game's settings of a walk as they stand: its `cc_` console variables, each from the word the original's controller
/// read where it used it (`fields_026g.tsv`, `walk_settings` and the rows after it). Only the game's start writes them:
/// the static initializers, then `startup.cfg`'s commands (game::on_configs_loaded 0x1EA210). The console and `user.cfg`
/// cannot: console_commands::execute takes a variable of kind 1 from `startup.cfg` alone (0xEBAA7).
///
/// So they are read once where a physics world is made (`contents.rs`, `make`), which is after those commands for both
/// worlds the game makes (the lobby's, whose menu on_configs_loaded's own chain of callbacks makes, and a match's), and a
/// step is handed the world's ([`QueriedWorld::walk_settings`]): the same values as the original's read at each use,
/// without the reads. A walker that is in no world is asked nothing but whether it stands, and reads them then.
pub(in crate::vostok) fn settings() -> Settings {
    let numbers = raw::image::walk_settings();
    let switches = raw::image::walk_switches();
    let zeroed = raw::image::walk_zeroed();
    let slopes = raw::image::walk_slopes();
    let wall_bounce = raw::image::walk_wall_bounce();
    // SAFETY: floats and bytes of the exe's own data, which nothing writes after the game's start.
    unsafe {
        let on = |switch: *mut u8| read(switch) != 0;
        Settings {
            step_height: read(numbers.step_height()),
            max_slope_cos: read(slopes.max_slope_cos()),
            idle_max_slope_cos: read(slopes.idle_max_slope_cos()),
            on_ground_max_vertical_speed: read(numbers.on_ground_max_vertical_speed()),
            additional_down_speed: read(numbers.additional_down_speed()),
            min_walk_speed: read(numbers.min_walk_speed()),
            wall_slide: on(switches.wall_slide()),
            wall_slide_bouncing_factor: read(wall_bounce.factor()),
            wall_full_slide_dot: read(numbers.wall_full_slide_dot()),
            move_step_margin: read(numbers.move_step_margin()),
            stand_move_complex_test: on(switches.stand_move_complex_test()),
            crouch_move_complex_test: on(zeroed.crouch_move_complex_test()),
            prevent_slope_acceleration: on(switches.prevent_slope_acceleration()),
            impassable_slope_side_slide: on(switches.impassable_slope_side_slide()),
            impassable_slope_down_slide: on(switches.impassable_slope_down_slide()),
            impassable_slope_down_slide_offset: read(zeroed.impassable_slope_down_slide_offset()),
            slope_slide_bouncing_factor: read(numbers.slope_slide_bouncing_factor()),
            slide_coefficient: read(numbers.slide_coefficient()),
            already_sliding_on_slope_dp: read(numbers.already_sliding_on_slope_dp()),
            ground_normal_via_ray_offset: read(numbers.ground_normal_via_ray_offset()),
            max_vertical_speed_to_can_jump: read(numbers.max_vertical_speed_to_can_jump()),
            low_ceiling_slide: on(switches.low_ceiling_slide()),
            low_ceiling_slide_bouncing_factor: read(numbers.low_ceiling_slide_bouncing_factor()),
            wall_normal: if on(switches.wall_normal_via_ray()) {
                WallNormal::Rays { offset: read(numbers.wall_normal_via_ray_offset()) }
            } else {
                WallNormal::Contact
            },
            round_shapes_max_radius: read(numbers.round_shapes_max_radius()),
            blocking_ceiling_normal_max_dot: read(numbers.blocking_ceiling_normal_max_dot()),
            blocking_ceiling_slide_acceleration: read(numbers.blocking_ceiling_slide_acceleration()),
            blocking_ceiling_slide_slowdown: read(numbers.blocking_ceiling_slide_slowdown()),
        }
    }
}

/// A live controller's memory. The match's thread alone reads and writes it.
#[derive(Clone, Copy)]
pub(super) struct Kept<'t> {
    native: raw::BulletCharacterController,
    _call: PhantomData<&'t Thread>,
}

impl Kept<'_> {
    /// # Safety
    /// `native` is a controller the game made, alive while the call runs, on the match's thread.
    pub(super) unsafe fn of(native: raw::BulletCharacterController) -> Self {
        Kept { native, _call: PhantomData }
    }

    pub(super) fn raw(&self) -> raw::BulletCharacterController {
        self.native
    }

    pub(super) fn body(&self) -> Controller {
        let c = self.native;
        // SAFETY: a live controller's own floats and bytes (`of`).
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

    /// Makes it this body, with the capsule of its stance. Where it is stays as it was: `put_at`.
    pub(super) fn become_body(&self, body: &Controller) {
        let c = self.native;
        // SAFETY: as in `body`; nobody else reads or writes it now.
        unsafe {
            write_floats(c.velocity(), body.velocity.to_array());
            write_floats(c.support_normal(), body.contact_normal.to_array());
            write_floats(c.walk(), body.walk.to_array());
            write_floats(c.air_control(), body.air_control.to_array());
            write_floats(c.ceiling_normal(), body.ceiling_normal.to_array());
            write_floats(c.ceiling_slide(), body.slide.to_array());
            c.crouched().write(u8::from(body.crouched));
            c.jumping().write(u8::from(body.jumping));
            c.input_crouch().write(u8::from(body.input_crouch));
            c.effective_crouch().write(u8::from(body.want_crouch));
            c.can_stand().write(u8::from(body.can_stand));
            c.meets_player().write(u8::from(body.colliding_with_player));
        }
        self.take_capsule(body.dims);
    }

    fn take_capsule(&self, (radius, half): (f32, f32)) {
        let c = self.native;
        // SAFETY: as in `become_body`. The capsule lives as long as its object, which has it as its shape.
        unsafe {
            write_floats(c.dims(), [radius, half, radius, 0.0]);
            c.object().set_shape(Some(c.capsule()));
            c.object().set_root_shape(Some(c.capsule()));
        }
    }

    /// How it stands: its feet, and how it faces.
    pub(super) fn place(&self) -> Transform {
        // SAFETY: as in `body`.
        let place = unsafe { transform(self.native.object().transform()) };
        Transform { origin: self.body().feet().to_array(), ..place }
    }

    /// Puts it with its feet at a place, as that faces, which goes through a quaternion (0x7F763). In a world, the box
    /// around it goes with it.
    pub(super) fn put_at(&self, place: &Transform) {
        let mut body = self.body();
        body.stand_at(Vec3::from_array(place.origin));
        // SAFETY: as in `become_body`; the world it is in is alive as long as it is in it.
        unsafe {
            let object = self.native.object();
            write_rows(object.transform().basis(), through_quaternion(&place.basis));
            write_floats(self.native.position(), body.origin.to_array());
            if let Some(world) = self.native.world() {
                QueriedWorld::of(world).moved(&QueriedObject::of(object));
            }
        }
    }
}

/// The controller a step is asked of.
pub struct SteppedController<'t> {
    kept: Kept<'t>,
    thread: &'t Thread,
}

impl<'t> Handle<'t> for SteppedController<'t> {
    type Raw = raw::BulletCharacterController;
    unsafe fn from_raw(thread: &'t Thread, native: Option<Self::Raw>) -> Option<Self> {
        // SAFETY: the controller whose step the physics world asks for, alive while it runs, on the match's thread.
        native.map(|native| SteppedController { kept: unsafe { Kept::of(native) }, thread })
    }
}

impl<'t> SteppedController<'t> {
    pub(super) fn raw(&self) -> raw::BulletCharacterController {
        self.kept.raw()
    }

    pub fn thread(&self) -> &'t Thread {
        self.thread
    }

    /// Its body, before the step.
    pub fn body(&self) -> Controller {
        self.kept.body()
    }

    pub fn sprints(&self) -> bool {
        // SAFETY: as in `body`.
        unsafe { read(self.raw().sprints()) != 0 }
    }

    /// Whether what was found is this controller's own object.
    pub fn owns(&self, found: &Candidate<'_>) -> bool {
        // SAFETY: as in `body`: the object is the controller's own member, its address alone is taken.
        found.object().raw().address() == unsafe { self.raw().object() }.address()
    }

    /// How fast a landing has to be for the controller's owner to be told of it; none when nobody asked.
    pub fn landings_over(&self) -> Option<f32> {
        // SAFETY: as in `body`. The delegate's first word is 0 while it is empty (0x7EA38).
        unsafe { (read(self.raw().landing()) != 0).then(|| read(self.raw().landing_least())) }
    }

    /// Puts the body back as its step left it, and tells the owner of `told`.
    ///
    /// The order is the executable's: the owner hears of a landing (0x7EA67 in step_down) while the body still stands
    /// where the step began and nothing is rounded yet.
    pub fn finish(&mut self, before: &Controller, body: &Controller, notes: &StepNotes, told: Option<Landing>) {
        let c = self.raw();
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
                self.kept.take_capsule(body.dims);
                // and the facing goes through a quaternion and back (0x7F2D6)
                let facing = c.object().transform();
                write_rows(facing.basis(), through_quaternion(&transform(facing).basis));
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
