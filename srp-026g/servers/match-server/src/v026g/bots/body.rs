//! Where a bot's body is now, though the server sees it only in the worlds
//! it is given: one every few seconds, of a tick a quarter of a second or
//! more behind the clock (`Game` asks two clients for one every
//! `refresh`, sooner while a bot needs one).
//!
//! The server knows every input the bot's body got, at its tick: it made
//! them. So from the last world that shows the body (a [`Fix`]) the body
//! is moved on tick by tick with those inputs by the movement model
//! ([`super::kin`]), kept on the walk grid where the map is known (a wall
//! stops it, a slope lifts it). A new world puts it back where the game
//! has it, and the inputs since are played again from there. How far the
//! model was off is kept ([`BodyTrack::last_error`]) for the logs and the
//! tuning.
//!
//! What the model does not know: other bodies in the way, being hit
//! (`stopping speed`), slides off steep ground, a jump's arc. Each is put
//! right by the next world. A jump it reckons only as the grid has it:
//! pressed, the body is up a jump link it walks into within
//! [`JUMP_AIR_MS`] ([`jumped_to`]), as a player who jumped takes himself to
//! be up the ledge until he sees he is not; a jump that did not get it up
//! is put right by the next world as the rest.
//!
//! The pitch is the base pitch (`m_look_pitch`), which a world saves; the
//! view is that plus the weapon's kick ([`super::recoil`]: PROVEN,
//! 0x2E0F60). For a bot the kick is the bot's own prediction, kept with
//! each tick, and its turns as decided already carry the part of a
//! downward turn the kick took (0x2E0FB0), so the base pitch is the
//! world's. A human's kick is not known: 0.

mod advance;
mod calm;
mod carried;
mod counters;
mod kept;
mod pairs;
mod press;
mod slide;
mod stop;
mod track;

use std::sync::Arc;

use mapdata::{NodeId, RayTree, Vec3, WalkGrid};
use mapdata::controller::tick::Saved;
use mission_rule::CalmPace;

use super::kin::{Blend, TICK_S, wrap};
use super::pitch::Pitch;
use crate::v026g::drive::key;
pub(super) use calm::Calm;
use kept::Jump;

#[cfg(test)]
pub(super) use advance::CLIENT_BLOCKED_M;
pub(crate) use carried::Carried;
pub(crate) use kept::{Creep, KeptBody};
pub(crate) use pairs::{Enemy, EnemyFeet, PAIR_APART_M};
pub(super) use press::{
    AfterLanding, LinkLearned, PressMatch, PressOutcome, PressPlan, PressWorld, WalkIn, press_chain, press_forecast,
    press_tap,
};
#[cfg(test)]
pub(super) use slide::{slide, slide_supported, slide_supported_with};
pub(super) use slide::SUPPORT_M;
#[cfg(test)]
pub(super) use stop::stays_up;
pub(super) use stop::{Stop, StopStep0, stop_path};
pub(super) use track::{AliveSpeed, BodyTrack, HeldRun, Interval, JUMP_AIR_MS, StillKept};
#[cfg(test)]
pub(super) use advance::{STEP_UP_RISE_M, jumped_to};
#[cfg(test)]
pub(super) use counters::counts;
#[cfg(test)]
pub(super) use kept::{FlownJump, KEPT_SAME_M};
#[cfg(test)]
pub(super) use press::{PressLearned, TAP_STOP_TICKS};
#[cfg(test)]
pub(super) use slide::{Bridges, slide_capped};
pub(super) use advance::client_fall_tick;
pub(super) use counters::{
    carrier_levels, creep_steps, flown_jumps, kept_clock, kept_edges, lip_fixpoint, margin_walk_offs,
};
pub(super) use press::PRESS_FLIGHT_STEPS;
pub(super) use stop::clear_rests;
#[cfg(test)]
pub(super) use counters::{client_steps, open_walks, walker_holds};
#[cfg(test)]
pub(super) use kept::{FlownStep, KeptOff, crouch_input, kept_off_ground, kept_step};
#[cfg(test)]
pub(super) use stop::{client_rest_at, rest_cache_len};
pub(super) use press::is_up;
#[cfg(test)]
pub(super) use advance::CLIENT;
#[cfg(test)]
pub(super) use stop::PLANNED_LANDING_M;

/// A world's word on the bot's body.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Fix {
    /// The world's tick.
    pub(crate) time: u32,
    pub(crate) alive: bool,
    /// When this body was spawned: another value is another life.
    pub(crate) inserted: u32,
    /// The feet, map frame (alive only).
    pub(crate) feet: Option<Vec3>,
    /// The game's yaw: never wrapped.
    pub(crate) yaw: f32,
    pub(crate) pitch: f32,
    /// The keys the world has the body hold (`actions_mask`).
    pub(crate) keys: u32,
    /// `m_linear_horizontal_speed`, if it was read.
    pub(crate) speed: Option<f32>,
    /// [A318] The body's speed down, m/s (the world's `fall_and_slide_velocity` y, negated: the controller's own velocity), if it
    /// was read.
    pub(crate) fall: Option<f32>,
    /// The world's controller block (`serialize` 0x7F7F0), if it was read: the kept controller ([`KeptBody`]) starts from
    /// it at this world, crouched where the client is crouched ([`WalkGrid::kept_controller_saved`]).
    pub(crate) controller: Option<Saved>,
    /// [Gap 5] The body's sprint and aim gates as the world saves them ([`super::sprint_gates::WorldGates`]), if its controller
    /// block was read: every body's, a human's too.
    pub(crate) gates: Option<super::sprint_gates::WorldGates>,
    /// [Gap 10] The body's jump as the world's animation selector saves it ([`super::jump_arc::WorldJump`]), if the held
    /// object's selector was read: every body's, a human's too.
    pub(crate) jump: Option<super::jump_arc::WorldJump>,
    /// What this world has the body carry: a battery (its place block's `m_carried_item`), or the artefact (the mode's rule); if read.
    pub(crate) carried: Option<Carried>,
}

/// The body as the bot reckons it at a tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Estimate {
    pub(super) time: u32,
    pub(super) feet: Vec3,
    /// The ground velocity, map frame.
    pub(super) velocity: [f32; 2],
    /// The velocity's blend, in the body's frame (`kin::Blend`).
    pub(super) blend: Blend,
    /// In `(-π, π]`.
    pub(super) yaw: f32,
    /// The base pitch (the world's), in the game's unit ([`Pitch`]).
    pub(super) pitch: f32,
    /// The weapon's kick over it after the tick (a bot's own prediction).
    pub(super) kick: f32,
    /// The keys held: they move the body from the next tick on (a world
    /// does not show its own tick's keys yet, `kin`).
    pub(super) keys: u32,
    /// The grid floor it stands on, where the map is known.
    pub(super) node: Option<NodeId>,
    /// Until when (ms) a jump pressed keeps it in the air: walking into a
    /// floor its floor jumps to, it gets up on it ([`JUMP_AIR_MS`]); 0 on
    /// the ground.
    pub(super) air_until: u32,
    /// The highest rise (m) the jump in the air can make ([`Kinematics::jump_snap`]; infinite: any).
    pub(super) air_cap: f32,
    /// [A318] The client's jump under way: the clip's arc, or [A388 step 3] the client's own flight
    /// ([`Jump`]), moves the body until it lands; none on the ground.
    pub(super) arc: Option<Jump>,
    /// [A318] In the air over its floor after a drop (the client's fall, [`client_fall_tick`]): `feet.y` is the falling height, `node` the floor it
    /// comes down on.
    pub(super) fall: Fall,
    /// [A318] The keys and yaw (after its turn) of the input before [`Self::keys`]'s, which move the
    /// body over the next step; `None` where the input before is not known (then [`Self::keys`] and
    /// [`Self::yaw`]).
    pub(super) step: Option<(u32, f32)>,
    /// [A318] What the grid's slide alone would have added over the last advance's steps where the kept controller took the
    /// client's walk tick instead (zero where none did): the stuck watch's meaning of the keys stays the grid's ([`BodyTrack::last_meant`]).
    pub(super) grid_extra: GridExtra,
    /// [A364 P9] The controller kept across the reckoned steps; none without the grid's walker, before the first
    /// ground step and where the feet were placed otherwise since.
    pub(super) kept: Option<KeptBody>,
    /// [F42] The crouch selector's state after [`Self::keys`]'s input ([`Creep`]), and after the input the next step moves by
    /// ([`Self::step`]'s; [`Self::creep`] with [`StepInput::Same`]).
    pub(super) creep: Creep,
    pub(super) step_creep: Creep,
    /// [landing walk] A flown jump just landed, its travel (m/s, straight ahead): the next step still walks at it whatever its
    /// input (the client's landing substate, in the jump state still: recorded, the first ground step after 17 of 17 short
    /// landings moves within 0.06 m/s of the landing step, with forward held or let go), and the walk blends from it after.
    pub(super) landing_walk: Option<f32>,
    /// [body physics S3] The client's body: its kept controller owns the feet, and its tick (the client's
    /// walk blend, the controller's step, a forward jump's flight) moves the reckoning and the stop forecasts that step as it does
    /// ([`client_advance`]). While it is set, [`Self::feet`], [`Self::velocity`], [`Self::node`] (named by `locate` only),
    /// [`Self::fall`] and [`Self::kept`] are read off it; [`Self::arc`] holds only a side or back jump's clip, during which it is
    /// none. None without the grid's client walker, before the first world and for the press forecast's copies (S4).
    pub(super) client: Option<client_body::ClientBody>,
    /// [body physics S3] A forward press the client's body takes after its next step (the keys of the input that pressed it): its
    /// input stream runs one input behind the estimate's ticks, as a world shows the body ([`client_steps`]).
    pub(super) client_due: Option<ClientPress>,
    /// Whether he goes calmly, and his walk while he does.
    pub(super) calm: Calm,
}

/// [body physics S4] A forward press the client's body takes after its next step ([`Estimate::client_due`]): the pressing input's
/// keys, and for a sprint jump the leg and the first air frame it flies (the client's own pick: the reckoning flies the left leg at
/// 6.57, 13 of the 16 traced; the press forecast flies all six, `mapdata::controller::jump::sprint_variants`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ClientPress {
    keys: u32,
    leg: mapdata::controller::jump::Leg,
    first_air_frame: f32,
}

impl ClientPress {
    /// The press of `keys` as the reckoning flies it.
    fn of(keys: u32) -> Self {
        Self { keys, leg: mapdata::controller::jump::Leg::Left, first_air_frame: mapdata::controller::jump::SPRINT_FIRST_AIR_FRAMES[0] }
    }
}

impl Estimate {
    /// [lip fixpoint] Whether `other` is this body bit for bit, its time aside, with no jump under way in either (no arc, no
    /// press due: no fixpoint there) and a client body on the ground where there is one. Every field is named (no `..`): a
    /// field added later must be added here.
    fn same_bits_but_time(&self, other: &Self) -> bool {
        let Estimate {
            time: _,
            feet,
            velocity,
            blend,
            yaw,
            pitch,
            kick,
            keys,
            node,
            air_until,
            air_cap,
            arc,
            fall,
            step,
            grid_extra,
            kept,
            creep,
            step_creep,
            landing_walk,
            client,
            client_due,
            calm,
        } = self;
        let f = |a: f32, b: f32| a.to_bits() == b.to_bits();
        let GridExtra { way_m, net, up_m } = grid_extra;
        arc.is_none()
            && other.arc.is_none()
            && client_due.is_none()
            && other.client_due.is_none()
            && feet.same_bits(&other.feet)
            && f(velocity[0], other.velocity[0])
            && f(velocity[1], other.velocity[1])
            && blend.same_bits(&other.blend)
            && f(*yaw, other.yaw)
            && f(*pitch, other.pitch)
            && f(*kick, other.kick)
            && *keys == other.keys
            && *node == other.node
            && *air_until == other.air_until
            && f(*air_cap, other.air_cap)
            && match (fall, other.fall) {
                (Fall::Ground, Fall::Ground) => true,
                (Fall::Falling { speed: a }, Fall::Falling { speed: b }) => f(*a, b),
                _ => false,
            }
            && match (step, other.step) {
                (None, None) => true,
                (Some((k, y)), Some((k2, y2))) => *k == k2 && f(*y, y2),
                _ => false,
            }
            && f(*way_m, other.grid_extra.way_m)
            && net.same_bits(&other.grid_extra.net)
            && f(*up_m, other.grid_extra.up_m)
            && match (kept, other.kept) {
                (None, None) => true,
                (Some(a), Some(b)) => a.same_bits(&b),
                _ => false,
            }
            && *creep == other.creep
            && *step_creep == other.step_creep
            && *calm == other.calm
            && match (landing_walk, other.landing_walk) {
                (None, None) => true,
                (Some(a), Some(b)) => f(*a, b),
                _ => false,
            }
            && match (client, other.client) {
                (None, None) => true,
                (Some(a), Some(b)) => a.same_bits_on_ground(&b),
                _ => false,
            }
    }

    /// [body physics S3] Whether the body is in a jump: a clip under way, or the client's body flying a forward jump.
    pub(super) fn in_jump(&self) -> bool {
        self.arc.is_some() || self.client.is_some_and(|c| c.flying()) || self.client_due.is_some()
    }
}

/// [A318] The grid's own step less the client tick's, for one reckoned step: its flat length (m, may be negative) and its flat net.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct GridExtra {
    way_m: f32,
    net: Vec3,
    /// The share of [`Self::way_m`] on steps the grid had rising (a step it walks up, more than [`STEP_UP_RISE_M`]): what the
    /// hop reads (a body caught on a step), not a wall's slide.
    up_m: f32,
}

impl Estimate {
    /// [A318] The keys and yaw the next step moves by (the previous input, else the current).
    fn step_by(&self) -> (u32, f32) {
        self.step.unwrap_or((self.keys, self.yaw))
    }
}

/// [A318] Whether the reckoned body is on its floor or coming down onto it ([`fall_step`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Fall {
    #[default]
    Ground,
    /// Falling at `speed` m/s (down), the client's `step_down` velocity.
    Falling { speed: f32 },
}

/// Who plays the body on: the reckoning ([`BodyTrack`]), the lip guard's stop forecast ([`stays_up`]), which keeps the floor
/// below at once (no fall of its own) whatever the reckoning does, or [press forecast] the press forecast ([`press_forecast`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    Reckoning,
    Forecast,
    /// [press forecast] The reckoning's own steps (its kept controller on the ground, the client's flight for a forward press, the
    /// client's fall), on its own clock ([`kept_clock::Of::Press`]) and with none of the reckoning's counters: what the body does
    /// with these keys is what the reckoning will say it did.
    Press,
}

impl Role {
    /// [press forecast] Whether it steps the body as the reckoning does ([`Self::Press`] too).
    fn steps_as_reckoning(self) -> bool {
        matches!(self, Self::Reckoning | Self::Press)
    }

    /// Its kept controller's clock ([`kept_clock`]).
    fn clock(self) -> kept_clock::Of {
        match self {
            Self::Reckoning => kept_clock::Of::Reckoning,
            Self::Forecast => kept_clock::Of::Forecast,
            Self::Press => kept_clock::Of::Press,
        }
    }
}

impl Estimate {
    /// This body on the floor it comes down on, if it is falling ([`Fall`]): what the stop forecast plays on from.
    fn landed(mut self, grid: &WalkGrid) -> Self {
        // [body physics S3] The client's body is played on as it is: its controller falls and lands by its own steps.
        if self.client.is_some() {
            return self;
        }
        if let (Fall::Falling { .. }, Some(node)) = (self.fall, self.node) {
            self.feet.y = grid.position(node).y;
        }
        self.fall = Fall::Ground;
        self
    }

    /// The view's pitch as the game has it: the base pitch and the kick (0x2E0F60).
    fn view(&self) -> Pitch {
        Pitch::view(self.pitch, self.kick)
    }

    /// The elevation the view looks along, radians: the geometry's pitch ([`Pitch::elevation`]).
    pub(super) fn view_pitch(&self) -> f32 {
        self.view().elevation()
    }
}

/// How far off its reckoned place the body may be (m): the median of the bench is 0.17, the 90th percentile 0.33.
pub(super) const RECKONING_M: f32 = 0.3;
/// [fix-lip] The worlds whose reckoning error sets the lip guard's margin ([`MeasuredError`]).
const MARGIN_WORLDS: usize = 3;

/// [fix-lip] The reckoning's own error, measured at the bot's last worlds (the flat distance from the reckoned feet to the world's):
/// the lip guard's stop forecast's margin ([`Stop::margin`]). The fixed [`RECKONING_M`] braked bodies the game stops on the floor:
/// in the spot suite (887697d4a) 26 lip-guard brakes came from the margin point alone, 0.47 m (median) ahead of the feet over the
/// gap, while the reckoning was 0.05 m (median) off the stand-in's feet and the game's body glided 0.0-0.31 m and stopped up.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct MeasuredError {
    /// The last worlds' errors, newest first; none until that many worlds of this life were measured.
    worlds: [Option<f32>; MARGIN_WORLDS],
}

impl MeasuredError {
    /// A world of this life: its reckoning error (m, flat).
    pub(super) fn world(&mut self, flat_m: f32) {
        self.worlds.rotate_right(1);
        self.worlds[0] = Some(flat_m);
    }

    /// A new life: nothing measured yet.
    pub(super) fn new_life(&mut self) {
        *self = Self::default();
    }

    /// The margin (m) for a body moving at `speed` m/s: the largest error of the last [`MARGIN_WORLDS`] worlds, and at least one
    /// step's travel at that speed, at most [`RECKONING_M`]; [`RECKONING_M`] until that many worlds were measured.
    /// [body physics S3] The step's floor: the client body's reckoning is exact at most worlds (p50 0 cm) and one step off at about a
    /// fifth (the S3 gate's cells: 288 of 1,538 moving worlds), so three exact worlds in a row (about half the time) left the guard no
    /// margin at all. Bodies sprinting onto level_04's rim at (68.5, 10.5, 67.5) were swapped at margin 0.00 and went over into a
    /// pocket they never left, while the lattice's errors gave it 0.11-0.30 m there and no body went over.
    pub(super) fn margin_m(&self, speed: f32) -> f32 {
        self.worlds
            .iter()
            .try_fold(0.0f32, |most, error| error.map(|e| most.max(e)))
            .map_or(RECKONING_M, |most| most.max(speed * TICK_S).min(RECKONING_M))
    }
}

/// The keys that move the body on the ground.
const MOVE_KEYS: u32 = key::FORWARD | key::BACK | key::LEFT | key::RIGHT | key::SPRINT;

impl Estimate {
    /// Whether he is told to be calm ([`BodyTrack::tell_calm`]).
    pub(super) fn is_calm(&self) -> bool {
        self.calm_pace().is_some()
    }

    /// How he is told to go while he is calm; none: he is not.
    pub(super) fn calm_pace(&self) -> Option<CalmPace> {
        self.calm.told()
    }

    /// His calm walk, if he goes by it now.
    pub(super) fn calm_gait(&self) -> Option<calm_walk::Gait> {
        self.calm.gait()
    }

    /// Whether a man who goes calmly has to let the forward key go now, for a point so many metres
    /// straight ahead: he comes to stand up to a step beside it, if it is as far as he needs to stop
    /// ([`calm_walk::Gait::lets_go`]). None for one who does not go calmly.
    pub(super) fn lets_go(&self, ahead: f32) -> Option<bool> {
        self.calm.lets_go(ahead)
    }

    /// The body as the view has it now (`me`), on the floor `node`, its velocity already blended in: what
    /// [`stays_up`] plays forward from.
    pub(super) fn of_view(me: &super::view::PlaceView, node: Option<NodeId>) -> Self {
        let [fx, fz] = super::kin::forward(me.yaw);
        let local = [
            me.velocity[0] * fx + me.velocity[1] * fz,
            -me.velocity[0] * fz + me.velocity[1] * fx,
        ];
        Self {
            time: me.known_at,
            feet: me.feet,
            velocity: me.velocity,
            blend: Blend::at(local),
            yaw: wrap(me.yaw),
            pitch: me.pitch,
            kick: 0.0,
            keys: me.keys,
            node,
            air_until: 0,
            air_cap: f32::INFINITY,
            arc: None,
            fall: Fall::Ground,
            step: None,
            grid_extra: GridExtra::default(),
            kept: None,
            // [F42] A forecast from a view does not know the crouch selector's state: moved as before.
            creep: Creep::Unknown,
            step_creep: Creep::Unknown,
            landing_walk: None,
            client: None,
            client_due: None,
            calm: Calm::default(),
        }
    }

    /// TEST ONLY: a body standing at `feet` facing `yaw`, no keys, on no known floor.
    #[cfg(test)]
    pub(super) fn at_rest(feet: Vec3, yaw: f32) -> Self {
        Self {
            time: 0,
            feet,
            velocity: [0.0, 0.0],
            blend: Blend::at([0.0, 0.0]),
            yaw: wrap(yaw),
            pitch: 0.0,
            kick: 0.0,
            keys: 0,
            node: None,
            air_until: 0,
            air_cap: f32::INFINITY,
            arc: None,
            fall: Fall::Ground,
            step: None,
            grid_extra: GridExtra::default(),
            kept: None,
            creep: Creep::Unknown,
            step_creep: Creep::Unknown,
            landing_walk: None,
            client: None,
            client_due: None,
            calm: Calm::default(),
        }
    }
}

/// A decided tick: the keys held, the turn made to the base pitch, and the
/// kick after it.
#[derive(Clone, Copy, Debug)]
struct Tick {
    time: u32,
    keys: u32,
    turn: (f32, f32),
    kick: f32,
    /// [A318] Whether a jump pressed in this tick goes ([`JumpGate`]).
    jump: JumpGate,
    /// [A388 (e) gap 16] Both legs hold `leg_damage` at this tick (`damage_model` +388h == 2, [`LegGate::Stand`]): the client's logic
    /// asks for the crouch whatever the key (0x2FBDF0 / 0x2FBE50, `CrouchInput::Tested`'s `legs_broken`). Set by
    /// [`BodyTrack::as_taken`] from the legs a world showed; false for a tick as decided.
    legs_broken: bool,
}

/// [A318] The map's walls for a jump in the air ([`BodyTrack::set_walls`]): its walker mesh's rays, shared.
#[derive(Clone)]
struct Walls(Arc<RayTree>);

impl std::fmt::Debug for Walls {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Walls")
    }
}

/// [A318] Rays on `world`'s walker mesh (what the walking body bumps into; a map without walker triangles: its sight tree), as
/// the bench's stand-in casts its walls: the jump arc's walls. Built from the map's triangles (once a match: the view keeps it).
pub(super) fn walker_walls(world: &mapdata::World) -> Arc<RayTree> {
    let walker = world.map.walker_triangles();
    if walker.is_empty() {
        world.sight.clone()
    } else {
        Arc::new(RayTree::build(&walker))
    }
}

/// [A318] The client's jump gate for a press, past what the reckoned body itself knows (standing, uncrouched, no jump under
/// way): `player_logic_jump_state` starts only with the bar at the jump's cost and not low (`player_stamina`, 0x2FC230) and legs
/// that may jump (`motor::Hurt::may_jump`); it has no held-item test (0x2FC230..0x2FC293, PROVEN: a carrier jumps, 668 of 56,753
/// carrying rows in a jump, exactness 2026-11-12T16:20Z; only the sprint's `can_sprint` refuses a carrier). A bot's is its own
/// reckoning's ([`super::stamina::Reckoning::may_jump`]); a human's is not known: open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum JumpGate {
    #[default]
    Open,
    Shut,
}

impl JumpGate {
    fn of(may: bool) -> Self {
        if may { Self::Open } else { Self::Shut }
    }
}

/// A floor this far from the feet is not the body's.
const LOCATE_M: f32 = 1.5;

#[cfg(test)]
pub(super) mod tests;
