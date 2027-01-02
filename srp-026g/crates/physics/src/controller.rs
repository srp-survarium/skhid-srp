//! The walking body: `vostok::physics::bullet_character_controller`, a capsule the game moves itself, a step at a time.
//!
//! `player_step` 0x7BDA0's walk branch: the capsule is cut from below by the step (`step_up` 0x7C900), swept along the tick's
//! move and slid along what it meets (`step_forward` 0x7D590 / `step_forward_impl` 0x7D2A0, the wall slide 0x7AC50), then swept
//! down onto the ground (`step_down` 0x7E1B0 with `step_down_sweep_test_impl` 0x7EA80), where ground steeper than the limit
//! that lifted the feet is refused unless one of the two slides takes the body (0x7D9C0, 0x7DA50). The origin then moves by
//! the step's share of the tick. The air branch (a body in a jump, `step_jump_up` / `forward` / `down`) and the low-ceiling
//! slide 0x7DF20 are here too.
//!
//! The step holds no world: it asks one ([`World`]) for the closest contact of a sweep. The game's asks the physics
//! world's own objects, the bots' the map file's (`mapdata`), so both walk by one code.
//!
//! Float operations keep the executable's order; its x87 square roots are taken in f32 (its control word is 0x007F, 24-bit
//! precision). The crouch flags are the executable's four (`docs/notes/exactness_rig.md` section 3a).

// The exe's comparisons are ported as written: `!(a > b)` and `a > b` differ on NaN, as `comiss` branches do.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

mod step;
mod world;

use engine_math::Vec3;

pub use world::{
    CAPSULE_MARGIN_M, Footing, Frame, GroundContacts, Hit, Landed, Shape, SmallRound, Surface, Sweep, Taken, WalkerBehaviour, World,
};

const UP: Vec3 = Vec3::Y;
/// `length² too small` (0x9CBA48).
const TINY: f32 = 1e-5;

/// The walk's console variables (`cc_...`), as the game has them when a step is asked. The game sets them once, from its
/// `startup.cfg` as it starts (the values in the executable are only what stands there before; several differ, and the two
/// slope cosines are 0 until set), and the original's step read each from its own word where it used it. So nothing here
/// says what they are: whoever runs a step reads them where its game keeps them and hands them in.
#[derive(Clone, Copy, Debug)]
pub struct Settings {
    pub step_height: f32,
    pub max_slope_cos: f32,
    pub idle_max_slope_cos: f32,
    pub on_ground_max_vertical_speed: f32,
    pub additional_down_speed: f32,
    pub min_walk_speed: f32,
    pub wall_slide: bool,
    pub wall_slide_bouncing_factor: f32,
    pub wall_full_slide_dot: f32,
    pub move_step_margin: f32,
    pub stand_move_complex_test: bool,
    pub crouch_move_complex_test: bool,
    pub prevent_slope_acceleration: bool,
    pub impassable_slope_side_slide: bool,
    pub impassable_slope_down_slide: bool,
    pub impassable_slope_down_slide_offset: f32,
    pub slope_slide_bouncing_factor: f32,
    pub slide_coefficient: f32,
    pub already_sliding_on_slope_dp: f32,
    pub ground_normal_via_ray_offset: f32,
    pub max_vertical_speed_to_can_jump: f32,
    pub low_ceiling_slide: bool,
    pub low_ceiling_slide_bouncing_factor: f32,
    /// How the move sweep's callback finds a wall's normal when the move meets it nearly head-on (`cc_wall_normal_via_ray`
    /// and, with it on, `cc_wall_normal_via_ray_offset`).
    pub wall_normal: WallNormal,
    /// `cc_round_shapes_max_radius` (0xA7AB04): a sphere, a capsule or a cylinder under this radius is a small round one
    /// to the down sweep's second look at steep ground ([`SmallRound::of`], 0x8487F).
    pub round_shapes_max_radius: f32,
    /// `cc_blocking_ceiling_normal_max_dot` (0xA7AB28): a crouched body that may not stand is pushed from under a
    /// ceiling whose normal is less than this along straight down (0x7BB5E, 0x7BD80, 0x7E8FA).
    pub blocking_ceiling_normal_max_dot: f32,
    /// `cc_blocking_ceiling_slide_acceleration` (0xA7AB2C): the push a tick adds, times the horizontal part of the
    /// ceiling's normal (0x7BBAC).
    pub blocking_ceiling_slide_acceleration: f32,
    /// `cc_blocking_ceiling_slide_slowdown` (0xA7AB30): what a tick without a push takes off the slide's speed (0x7E9E5).
    pub blocking_ceiling_slide_slowdown: f32,
}

/// The move sweep's wall normal for a nearly head-on hit (over `wall_full_slide_dot`), callback 0x895F0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WallNormal {
    /// `cc_wall_normal_via_ray` off (0x897F3 with the byte 0): the contact's own normal, made horizontal, as for a hit
    /// that is not head-on.
    Contact,
    /// `cc_wall_normal_via_ray` on: the exe's 0x89B80 with `ray_pick` 0x898C0 (dis/notes-raynormal.md, read instruction
    /// by instruction; A325 P1: walk wall-slide divergences from the exe over 5 mm 11 -> 5 of 235 sampled ticks): rays along
    /// the move beside the hit point, `offset` to a side (`cc_wall_normal_via_ray_offset`, 0xA7AAF8), the less head-on
    /// horizontal normal of the faces they meet.
    Rays { offset: f32 },
    /// No setting of the game's: the face's own normal, made horizontal, toward the body. The port's first stand-in
    /// (A313), which the bots' maps were built with; theirs until the nav gate.
    FaceMadeHorizontal,
}

/// Every field of a [`Settings`] by its bits ([`Settings::bits`]).
pub type SettingsBits = [u32; 29];

impl Settings {
    /// [builder cuts] Every field's bits, for a cache of answers played under these settings (`motion::flights`' run-ups): two
    /// settings with the same bits play the same. Each field is named (no `..`), so a new field does not build until it is here.
    pub fn bits(&self) -> SettingsBits {
        let Settings {
            step_height,
            max_slope_cos,
            idle_max_slope_cos,
            on_ground_max_vertical_speed,
            additional_down_speed,
            min_walk_speed,
            wall_slide,
            wall_slide_bouncing_factor,
            wall_full_slide_dot,
            move_step_margin,
            stand_move_complex_test,
            crouch_move_complex_test,
            prevent_slope_acceleration,
            impassable_slope_side_slide,
            impassable_slope_down_slide,
            impassable_slope_down_slide_offset,
            slope_slide_bouncing_factor,
            slide_coefficient,
            already_sliding_on_slope_dp,
            ground_normal_via_ray_offset,
            max_vertical_speed_to_can_jump,
            low_ceiling_slide,
            low_ceiling_slide_bouncing_factor,
            wall_normal,
            round_shapes_max_radius,
            blocking_ceiling_normal_max_dot,
            blocking_ceiling_slide_acceleration,
            blocking_ceiling_slide_slowdown,
        } = *self;
        let b = u32::from;
        let (wall_normal, wall_ray_offset) = match wall_normal {
            WallNormal::FaceMadeHorizontal => (0, 0),
            WallNormal::Rays { offset } => (1, offset.to_bits()),
            WallNormal::Contact => (2, 0),
        };
        [
            step_height.to_bits(),
            max_slope_cos.to_bits(),
            idle_max_slope_cos.to_bits(),
            on_ground_max_vertical_speed.to_bits(),
            additional_down_speed.to_bits(),
            min_walk_speed.to_bits(),
            b(wall_slide),
            wall_slide_bouncing_factor.to_bits(),
            wall_full_slide_dot.to_bits(),
            move_step_margin.to_bits(),
            b(stand_move_complex_test),
            b(crouch_move_complex_test),
            b(prevent_slope_acceleration),
            b(impassable_slope_side_slide),
            b(impassable_slope_down_slide),
            impassable_slope_down_slide_offset.to_bits(),
            slope_slide_bouncing_factor.to_bits(),
            slide_coefficient.to_bits(),
            already_sliding_on_slope_dp.to_bits(),
            ground_normal_via_ray_offset.to_bits(),
            max_vertical_speed_to_can_jump.to_bits(),
            b(low_ceiling_slide),
            low_ceiling_slide_bouncing_factor.to_bits(),
            wall_normal,
            wall_ray_offset,
            round_shapes_max_radius.to_bits(),
            blocking_ceiling_normal_max_dot.to_bits(),
            blocking_ceiling_slide_acceleration.to_bits(),
            blocking_ceiling_slide_slowdown.to_bits(),
        ]
    }
}

/// The controller's gravity, m/s² (+0x2C708, the value [`Controller`]'s constructor sets).
pub const GRAVITY_MS2: f32 = 9.8;

/// One body's controller state (the fields of `bullet_character_controller` the walk tick reads and writes).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Controller {
    /// The collision object's origin (+0xB0): the capsule's centre between steps.
    pub origin: Vec3,
    /// The working position (+0x40): the capsule's centre during a step.
    pub pos: Vec3,
    /// +0x2C770.
    pub velocity: Vec3,
    /// +0x2C710: the ground normal of the last landing.
    pub contact_normal: Vec3,
    /// +0x20: the walk vector the game set for this update (a displacement over `dt`).
    pub walk: Vec3,
    /// +0x2C730: the ceiling-slide velocity.
    pub slide: Vec3,
    /// (radius, half height of the straight part) now (+0x1D0).
    pub dims: (f32, f32),
    pub crouched: bool,
    /// (diameter, height) standing (+0x60) and crouched (+0x68).
    pub standing: (f32, f32),
    pub crouching: (f32, f32),
    /// +0x2C704, +0x2C708.
    pub tick: f32,
    pub gravity: f32,
    /// +0x2C70C: in a jump (the game's `base_player::jump` sets it, `end_jump` clears it): the air branch moves the body.
    pub jumping: bool,
    /// +0x200 `m_input_is_in_crouch`: the crouch key as the game's input has it (`base_player::apply_new_input` 0x2D86E0
    /// writes it before the step). While it is held the step's tail makes no stand test and no ceiling push, and a body at
    /// rest skips its step only when the capsule agrees with the key. Set it with [`Controller::crouch_key`].
    pub input_crouch: bool,
    /// +0x201 `m_logic_is_in_crouch`: the game's logic asks for a crouch (player_step crouches, or stands when it may).
    pub want_crouch: bool,
    /// +0x202 `m_can_stand`: a crouched body may stand (the tail's stand test, made only with the key released).
    pub can_stand: bool,
    /// +0x205 `m_colliding_with_player`: the world found the body overlapping an enemy's (`bullet_physics_world::tick`
    /// 0x75811 / 0x75848, which also zeroes both velocities and sets both transforms). Nothing clears it but the
    /// controller's own `initialize`; a body with it set never skips its step (0x7C892). The world's write: a caller
    /// that knows of such a meeting sets it.
    pub colliding_with_player: bool,
    /// +0x2C720: the ceiling normal of the last stand test.
    pub ceiling_normal: Vec3,
    /// +0x30: the air control vector the game sets in a jump (a speed, m/s).
    pub air_control: Vec3,
}

impl Controller {
    /// [lip fixpoint] Whether `other` is this controller bit for bit (every float by its bits: -0.0 is not 0.0). Every field is
    /// named (no `..`): a field added later must be added here.
    pub fn same_bits(&self, other: &Self) -> bool {
        let Controller {
            origin,
            pos,
            velocity,
            contact_normal,
            walk,
            slide,
            dims,
            crouched,
            standing,
            crouching,
            tick,
            gravity,
            jumping,
            input_crouch,
            want_crouch,
            can_stand,
            colliding_with_player,
            ceiling_normal,
            air_control,
        } = self;
        let f = |a: f32, b: f32| a.to_bits() == b.to_bits();
        let pair = |a: (f32, f32), b: (f32, f32)| f(a.0, b.0) && f(a.1, b.1);
        origin.same_bits(&other.origin)
            && pos.same_bits(&other.pos)
            && velocity.same_bits(&other.velocity)
            && contact_normal.same_bits(&other.contact_normal)
            && walk.same_bits(&other.walk)
            && slide.same_bits(&other.slide)
            && pair(*dims, other.dims)
            && *crouched == other.crouched
            && pair(*standing, other.standing)
            && pair(*crouching, other.crouching)
            && f(*tick, other.tick)
            && f(*gravity, other.gravity)
            && *jumping == other.jumping
            && *input_crouch == other.input_crouch
            && *want_crouch == other.want_crouch
            && *can_stand == other.can_stand
            && *colliding_with_player == other.colliding_with_player
            && ceiling_normal.same_bits(&other.ceiling_normal)
            && air_control.same_bits(&other.air_control)
    }
}

/// A controller as a world saves it (`serialize` 0x7F7F0, 67 bytes) with the player's feet, in the map's frame:
/// [`Controller::deserialized`]. The block's sprint flag (+204h) is not here: the port takes it each tick ([`TickInput::sprinting`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Saved {
    /// The player's feet (its transform, +40Ch), which `set_transform` 0x7F6D0 puts the capsule on.
    pub feet: Vec3,
    /// +2C70Ch `m_jumping`.
    pub jumping: bool,
    /// +200h `m_input_is_in_crouch`.
    pub input_crouch: bool,
    /// +201h `m_logic_is_in_crouch`.
    pub logic_crouch: bool,
    /// +203h `m_capsule_is_in_crouch`.
    pub capsule_crouch: bool,
    /// +202h `m_can_stand`.
    pub can_stand: bool,
    /// +205h `m_colliding_with_player`.
    pub colliding_with_player: bool,
    /// +2C770h `m_fall_and_slide_velocity`.
    pub velocity: Vec3,
    /// +2C710h `m_supporting_surface_normal`.
    pub support_normal: Vec3,
    /// +2C720h `m_blocking_ceiling_normal`.
    pub ceiling_normal: Vec3,
    /// +2C730h `m_blocking_ceiling_slide_velocity`.
    pub ceiling_slide: Vec3,
}

/// What the game's logic does with the crouch between two steps: the key (bit 8 of the input's actions, either of
/// the client's `crouch` and `crouch_toggle` keys), and whether the held item's animation selector tests its crouch
/// transitions this frame (PROVEN, `docs/notes/crouch_logic.md`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrouchInput {
    /// Every stand and crouch state tests the crouch first of all (to crouch 0x2FBDF0 / 0x2FBE50, back 0x2FBEA0 /
    /// 0x2FBF00): the body asks for the crouch with the key held, with both legs broken (the damage model's +388h == 2,
    /// whatever the keys) or with no room to stand, and gives it up only with none of the three.
    Tested { key: bool, legs_broken: bool },
    /// The selector is in a state it does not leave for a crouch: the jump state until its landing is done
    /// (`is_ready_for_transition` 0x337330), or the sprint state with a melee under way (0x336A90). The key is written
    /// all the same; the wish stays as it is.
    Held { key: bool },
}

/// What the game's logic hands a body's controller before a step, for a body kept across ticks ([`Controller::tick`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TickInput {
    /// +0x20: the walk vector, the body's root motion over this step (a displacement, m).
    pub walk: Vec3,
    /// +0x30: the air control of a jump (a speed, m/s).
    pub air_control: Vec3,
    /// The crouch key and what the logic's state does with it ([`Controller::crouch`]).
    pub crouch: CrouchInput,
    /// +0x204: the body sprints. `step_forward_impl` then takes the simple move test whatever the console says
    /// (0x7D33D: `cmp byte [+204h], 0; jnz` past the complex test 0x85A90); the impassable slope's side slide does not
    /// read the byte ([`MoveTest`]).
    pub sprinting: bool,
}

/// The move sweep a step runs: the complex test 0x85A90 (a cylinder, then the top check) or the simple one 0x86490 (the
/// capsule). The console picks it per stance (`cc_stand_move_complex_test` [0xA72106], `cc_crouch_move_complex_test`
/// [0x1F1D335], by +203h). `step_forward_impl` 0x7D2A0 takes the simple test while the body sprints (0x7D33D: +204h
/// first); `slide_in_impassable_case_impl` 0x7D660 takes the console's choice whatever the sprint (0x7D864..0x7D88A: +203h
/// and the two cvars only).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveTest {
    Simple,
    Complex,
}

/// [item 2] Where `step_down` 0x7E1B0 stopped a falling body on ground it hit: each is a landing, the downward speed at the
/// tick's start kept for the landing's callback (`[esp+14h]`, read at 0x7E75C onward; `docs/notes/fall_damage.md` "steep
/// slopes", PROVEN). A hit that only slides the body on (`update_slide_velocity` 0x7FEA0) is none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LandingGround {
    /// Ground a body stands on (0x7E4BD..0x7E51A, the speed at 0x7E4F9): the body stops.
    Walkable,
    /// Ground too steep to stand on, met head-on enough: `-(n . v^) >= already_sliding_on_slope_dp` (0x7E527..0x7E6D1, the
    /// speed at 0x7E660). The velocity keeps its part along the face and the body slides on.
    Steep,
    /// Ground too steep that the feet rose onto and no side or down slide took the body (0x7E408..0x7E4F2, the speed at
    /// 0x7E4F9): the body is set back and stopped.
    Stopped,
}

/// A fall that ended on ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Landing {
    pub on: LandingGround,
    /// How fast the body came down at the step's start, m/s: a fall's damage is reckoned from it.
    pub speed: f32,
    /// The normal of what it stands on as its owner is told: the step's, before its end rounds it to millimetres.
    pub normal: Vec3,
}

impl Landing {
    /// Whether the body's owner is told, who asked for landings over `least` (0x7EA32..0x7EA67): never one so slow that
    /// the body counted as standing.
    pub fn is_told(&self, s: &Settings, least: f32) -> bool {
        !(s.on_ground_max_vertical_speed > self.speed.abs()) && self.speed > least
    }
}

/// What one step did, for the reader.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StepNotes {
    /// Where the body was as the step began, in the stance it then took (+50h `m_last_pos`).
    pub start: Vec3,
    /// The step moved nothing: a body at rest.
    pub skipped: bool,
    /// The ground the step's fall stopped on, if it was a landing.
    pub landing: Option<Landing>,
    pub airborne: bool,
    pub refused: bool,
    /// Refused because the body could not straighten under something.
    pub ceiling: bool,
    pub side_slide: bool,
    pub down_slide: bool,
}

/// Whether two bodies are in each other as the world's tick asks (`characters_overlap` 0x75340): two short upright
/// segments about their feet nearer than two radii. The capsule it is asked with (0x75670) has a radius of 0.38 m and
/// half a straight part of 0.26 m, the first taken off the second.
pub fn in_each_other(feet: Vec3, other: Vec3) -> bool {
    const RADIUS: f32 = 0.38;
    const HALF: f32 = RADIUS - 0.26;
    let apart = other - feet;
    let over = (apart.y.abs() - 2.0 * HALF).max(0.0);
    (apart.x * apart.x + apart.z * apart.z) + over * over < (2.0 * RADIUS) * (2.0 * RADIUS)
}

fn dims_of((w, h): (f32, f32)) -> (f32, f32) {
    (w * 0.5, (h - w) * 0.5)
}

fn len2(v: Vec3) -> f32 {
    (v.y * v.y + v.z * v.z) + v.x * v.x
}

impl Controller {
    /// A walker as the game makes it (0x7B150) and starts it anew (`initialize` 0x7F310): of these sizes (each a width and a
    /// height), standing with its feet at `feet`, still, with no ground found and no ceiling: both normals point down.
    pub fn made(standing: (f32, f32), crouching: (f32, f32), gravity: f32, feet: Vec3) -> Self {
        let mut body = Self {
            origin: Vec3::ZERO,
            pos: Vec3::ZERO,
            velocity: Vec3::ZERO,
            contact_normal: -UP,
            walk: Vec3::ZERO,
            slide: Vec3::ZERO,
            dims: dims_of(standing),
            crouched: false,
            standing,
            crouching,
            tick: 0.05,
            gravity,
            jumping: false,
            input_crouch: false,
            want_crouch: false,
            can_stand: true,
            colliding_with_player: false,
            ceiling_normal: -UP,
            air_control: Vec3::ZERO,
        };
        body.stand_at(feet);
        body
    }

    /// A standing body whose feet are at `feet`, on ground, with the 0.26g player's capsule (0.76 m wide, 1.8 m tall; crouched
    /// 1.1 m).
    pub fn standing_at(feet: Vec3) -> Self {
        Self { contact_normal: UP, ..Self::made((0.76, 1.8), (0.76, 1.1), GRAVITY_MS2, feet) }
    }

    /// Puts its feet there (`set_transform` 0x7F6D0).
    pub fn stand_at(&mut self, feet: Vec3) {
        self.origin = feet + UP * self.d();
        self.pos = self.origin;
    }

    /// `deserialize` 0x7FB10 and its caller's `set_transform` 0x7F6D0 (base_player's deserialize 0x2DB901..0x2DB934; read whole by
    /// exactness 2026-11-13, `rig/dis/deser-7FB10.txt`): what a world saved of it, then its feet where the player's are. Nothing else
    /// is reset (dt, gravity, the walk and air-control vectors keep the constructor's); the working position is the origin, as
    /// `player_step` sets it at its start.
    pub fn deserialized(saved: &Saved) -> Self {
        let mut body = Self::standing_at(Vec3::ZERO);
        body.restore(saved);
        body.stand_at(saved.feet);
        body
    }

    /// `deserialize` 0x7FB10: the block's six flags (+2C70Ch, +200h, +201h, +203h, +202h, +205h) and four vectors (+2C770h, +2C710h,
    /// +2C720h, +2C730h, each zero component +0), the capsule's dims by +203h (`setup_shape_dim` 0x7F100, not
    /// `setup_crouch_state`). It stays where it is until it is put on its player's feet.
    pub fn restore(&mut self, saved: &Saved) {
        let plus_zero = |v: Vec3| Vec3::new(v.x + 0.0, v.y + 0.0, v.z + 0.0);
        self.crouched = saved.capsule_crouch;
        self.dims = dims_of(if self.crouched { self.crouching } else { self.standing });
        self.jumping = saved.jumping;
        self.input_crouch = saved.input_crouch;
        self.want_crouch = saved.logic_crouch;
        self.can_stand = saved.can_stand;
        self.colliding_with_player = saved.colliding_with_player;
        self.velocity = plus_zero(saved.velocity);
        self.contact_normal = plus_zero(saved.support_normal);
        self.ceiling_normal = plus_zero(saved.ceiling_normal);
        self.slide = plus_zero(saved.ceiling_slide);
    }

    /// The feet (the capsule's bottom) at the origin.
    pub fn feet(&self) -> Vec3 {
        self.origin - UP * (self.dims.0 + self.dims.1)
    }

    fn d(&self) -> f32 {
        self.dims.0 + self.dims.1
    }

    /// What the game's logic does with the crouch key between two steps (PROVEN: read in the exe, and counted on 27,790
    /// traced steps of the game's own bodies with 113 presses and 112 releases, `docs/notes/exactness_rig.md`):
    /// `base_player::apply_new_input` 0x2D86E0 writes the key into +0x200; `player_logic_crouch_state` asks for the crouch
    /// (0x337810: +0x201 = 1) and gives it up only once the body may stand (0x337830: +0x201 = 0 when +0x202 is set). The
    /// stand test is made by a step with the key released, so a body stands on the SECOND step after the release, 50 ms
    /// after the key, and stays down under a ceiling.
    ///
    /// Call it before every step with the key's state: [`Self::crouch`] for a body whose legs are whole and whose
    /// selector tests the crouch (not in a jump, no melee in a sprint).
    pub fn crouch_key(&mut self, held: bool) {
        self.crouch(CrouchInput::Tested { key: held, legs_broken: false });
    }

    /// What the game's logic does with the crouch between two steps ([`CrouchInput`]; counted on 220,994 traced steps:
    /// every step whose key and wish differ is one of these rules, `docs/notes/crouch_logic.md`). The key goes into
    /// +0x200 on every input (0x2D89EE). Where the selector tests the crouch, the wish (+0x201) is the crouch states'
    /// to set and to give up: set with the key, both legs broken or no room to stand; given up with none of them
    /// (`finalize` 0x337830 clears it only when +0x202 is set, and the states are left only then).
    pub fn crouch(&mut self, input: CrouchInput) {
        match input {
            CrouchInput::Tested { key, legs_broken } => {
                self.input_crouch = key;
                self.want_crouch = key || legs_broken || !self.can_stand;
            }
            CrouchInput::Held { key } => self.input_crouch = key,
        }
    }

    /// `base_player::jump` 0x2D7920, what it writes to the controller (the take-off, called by the jump clip's event
    /// 0x3434A0): the crouch wish given up when the body may stand (0x2D793E), and jump mode (+0x2C70C).
    pub fn jump(&mut self) {
        if self.can_stand {
            self.want_crouch = false;
        }
        self.jumping = true;
    }

    /// `end_jump` 0x7F050: out of jump mode, keeping only a downward vertical speed.
    pub fn end_jump(&mut self) {
        self.jumping = false;
        let v = self.velocity;
        let mut vv = (v.y * UP.y + v.z * UP.z) + v.x * UP.x;
        if !(0.0 > vv) {
            vv = 0.0;
        }
        self.velocity = UP * vv;
    }

    /// `on_ground` 0x7EF90 (the game's "can jump"): standing, under 4 m/s vertical, on a walkable contact.
    pub fn on_ground(&self, s: &Settings) -> bool {
        if self.crouched {
            return false;
        }
        self.on_ground_stance(s)
    }

    /// Under 4 m/s vertical on a walkable contact, in either standing or crouched stance (unlike [`Self::on_ground`],
    /// which is `can_jump` 0x7EF90 and always returns `false` while crouched).
    pub fn on_ground_stance(&self, s: &Settings) -> bool {
        let v = self.velocity;
        let vv = (v.y * UP.y + v.z * UP.z) + v.x * UP.x;
        if !(s.max_vertical_speed_to_can_jump > vv.abs()) {
            return false;
        }
        let n = self.contact_normal;
        let d = (n.y * UP.y + n.z * UP.z) + n.x * UP.x;
        !(s.max_slope_cos > d)
    }
}
