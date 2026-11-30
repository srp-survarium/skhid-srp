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

use std::collections::VecDeque;
use std::sync::Arc;

use mapdata::controller::tick::{Controller, CrouchInput, Saved, TickInput};
use mapdata::{LinkKind, NodeId, RayTree, Vec3, WalkGrid};
use survarium::v026g::match_msgs::TICK_MS;

use super::jump_arc::{ArcStep, JumpArc};
use super::kin::{Blend, Edge, JumpFlight, StepInput, FIX_ABOVE_M, FixBlend, FixFloor, LEVEL_REACH, LEVEL_SNAP, LevelRead, LevelSource, WallSlide, JumpSnap, Kinematics, TICK_S, WalkOffLanding, to_world, wrap};
use super::kin::{AimGates, SpeedBonuses, SpeedTerms, SprintGates};
use super::legs::{LegDamage, LegGate};
use super::sprint_gates::{OwnGates, Stagger};
use super::pitch::{Pitch, PitchScale};
use crate::v026g::drive::key;

/// A world's word on the bot's body.
#[derive(Clone, Debug, PartialEq)]
pub struct Fix {
    /// The world's tick.
    pub time: u32,
    pub alive: bool,
    /// When this body was spawned: another value is another life.
    pub inserted: u32,
    /// The feet, map frame (alive only).
    pub feet: Option<Vec3>,
    /// The game's yaw: never wrapped.
    pub yaw: f32,
    pub pitch: f32,
    /// The keys the world has the body hold (`actions_mask`).
    pub keys: u32,
    /// `m_linear_horizontal_speed`, if it was read.
    pub speed: Option<f32>,
    /// [A318] The body's speed down, m/s (the world's `fall_and_slide_velocity` y, negated: the controller's own velocity), if it
    /// was read.
    pub fall: Option<f32>,
    /// The world's controller block (`serialize` 0x7F7F0), if it was read: the kept controller ([`KeptBody`]) starts from
    /// it at this world, crouched where the client is crouched ([`WalkGrid::kept_controller_saved`]).
    pub controller: Option<Saved>,
    /// [Gap 5] The body's sprint and aim gates as the world saves them ([`super::sprint_gates::WorldGates`]), if its controller
    /// block was read: every body's, a human's too.
    pub gates: Option<super::sprint_gates::WorldGates>,
    /// [Gap 10] The body's jump as the world's animation selector saves it ([`super::jump_arc::WorldJump`]), if the held
    /// object's selector was read: every body's, a human's too.
    pub jump: Option<super::jump_arc::WorldJump>,
}

/// The body as the bot reckons it at a tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Estimate {
    pub time: u32,
    pub feet: Vec3,
    /// The ground velocity, map frame.
    pub velocity: [f32; 2],
    /// The velocity's blend, in the body's frame (`kin::Blend`).
    pub blend: Blend,
    /// In `(-π, π]`.
    pub yaw: f32,
    /// The base pitch (the world's), in the game's unit ([`Pitch`]).
    pub pitch: f32,
    /// The weapon's kick over it after the tick (a bot's own prediction).
    pub kick: f32,
    /// The keys held: they move the body from the next tick on (a world
    /// does not show its own tick's keys yet, `kin`).
    pub keys: u32,
    /// The grid floor it stands on, where the map is known.
    pub node: Option<NodeId>,
    /// Until when (ms) a jump pressed keeps it in the air: walking into a
    /// floor its floor jumps to, it gets up on it ([`JUMP_AIR_MS`]); 0 on
    /// the ground.
    pub air_until: u32,
    /// The highest rise (m) the jump in the air can make ([`Kinematics::jump_snap`]; infinite: any).
    pub air_cap: f32,
    /// [A318] The client's jump under way ([`Kinematics::jump_arc`]): the clip's arc, or [A388 step 3] the client's own flight
    /// ([`Jump`]), moves the body until it lands; none on the ground and with the switch off.
    pub arc: Option<Jump>,
    /// How the pitch unit relates to the elevation ([`Kinematics::pitch_scale`]).
    pub scale: PitchScale,
    /// [A318] In the air over its floor after a drop (the client's fall, [`client_fall_tick`]): `feet.y` is the falling height, `node` the floor it
    /// comes down on.
    pub fall: Fall,
    /// [A318] With [`StepInput::Previous`]: the keys and yaw (after its turn) of the input before [`Self::keys`]'s, which move the
    /// body over the next step; `None` with [`StepInput::Same`], or where the input before is not known (then [`Self::keys`] and
    /// [`Self::yaw`]).
    pub step: Option<(u32, f32)>,
    /// [A318] What the grid's slide alone would have added over the last advance's steps where the kept controller took the
    /// client's walk tick instead (zero where none did): the stuck watch's meaning of the keys stays the grid's ([`BodyTrack::last_meant`]).
    pub grid_extra: GridExtra,
    /// [A364 P9] The controller kept across the reckoned steps; none without the grid's walker, before the first
    /// ground step and where the feet were placed otherwise since.
    pub kept: Option<KeptBody>,
    /// [F42] The crouch selector's state after [`Self::keys`]'s input ([`Creep`]), and after the input the next step moves by
    /// ([`Self::step`]'s; [`Self::creep`] with [`StepInput::Same`]).
    pub creep: Creep,
    pub step_creep: Creep,
    /// [landing walk] A flown jump just landed, its travel (m/s, straight ahead): the next step still walks at it whatever its
    /// input (the client's landing substate, in the jump state still: recorded, the first ground step after 17 of 17 short
    /// landings moves within 0.06 m/s of the landing step, with forward held or let go), and the walk blends from it after.
    pub landing_walk: Option<f32>,
    /// [body physics S3] The client's body: its kept controller owns the feet, and its tick (the client's
    /// walk blend, the controller's step, a forward jump's flight) moves the reckoning and the stop forecasts that step as it does
    /// ([`client_advance`]). While it is set, [`Self::feet`], [`Self::velocity`], [`Self::node`] (named by `locate` only),
    /// [`Self::fall`] and [`Self::kept`] are read off it; [`Self::arc`] holds only a side or back jump's clip, during which it is
    /// none. None without the grid's client walker, before the first world and for the press forecast's copies (S4).
    pub client: Option<client_body::ClientBody>,
    /// [body physics S3] A forward press the client's body takes after its next step (the keys of the input that pressed it): its
    /// input stream runs one input behind the estimate's ticks, as a world shows the body ([`client_steps`]).
    pub client_due: Option<ClientPress>,
}

/// [body physics S4] A forward press the client's body takes after its next step ([`Estimate::client_due`]): the pressing input's
/// keys, and for a sprint jump the leg and the first air frame it flies (the client's own pick: the reckoning flies the left leg at
/// 6.57, 13 of the 16 traced; the press forecast flies all six, `mapdata::controller::jump::sprint_variants`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClientPress {
    pub keys: u32,
    pub leg: mapdata::controller::jump::Leg,
    pub first_air_frame: f32,
}

impl ClientPress {
    /// The press of `keys` as the reckoning flies it.
    pub fn of(keys: u32) -> Self {
        Self { keys, leg: mapdata::controller::jump::Leg::Left, first_air_frame: mapdata::controller::jump::SPRINT_FIRST_AIR_FRAMES[0] }
    }
}

impl Estimate {
    /// [lip fixpoint] Whether `other` is this body bit for bit, its time aside, with no jump under way in either (no arc, no
    /// press due: no fixpoint there) and a client body on the ground where there is one. Every field is named (no `..`): a
    /// field added later must be added here.
    pub fn same_bits_but_time(&self, other: &Self) -> bool {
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
            scale,
            fall,
            step,
            grid_extra,
            kept,
            creep,
            step_creep,
            landing_walk,
            client,
            client_due,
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
            && *scale == other.scale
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
    pub fn in_jump(&self) -> bool {
        self.arc.is_some() || self.client.is_some_and(|c| c.flying()) || self.client_due.is_some()
    }
}

/// [A364 P9] A body's controller kept across ticks and the feet it last gave the reckoning.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeptBody {
    controller: Controller,
    feet: Vec3,
    /// [A388] Its last step left the ground ([`KeptStep::airborne`]); false for a controller just set.
    airborne: bool,
}

impl KeptBody {
    /// [lip fixpoint] Whether `other` is this kept body bit for bit. Every field is named (no `..`).
    pub fn same_bits(&self, other: &Self) -> bool {
        let KeptBody { controller, feet, airborne } = self;
        controller.same_bits(&other.controller) && feet.same_bits(&other.feet) && *airborne == other.airborne
    }

    /// [A388] Whether its last step left the ground: the kept controller's verdict at the reckoned feet (the log's).
    pub fn airborne(&self) -> bool {
        self.airborne
    }

    /// [stand-in fidelity] The kept controller's own feet height, m: the height its steps leave to the grid ([`KeptStep::to`]).
    /// Tests only: the bench's stand-in body follows a climb the client's controller makes (a sprinting body up an edge to
    /// `jump::SPRINT_CLIMB_MAX_M`, over two steps) where the lattice's walk is held at the face, and falls by it.
    #[cfg(test)]
    pub(crate) fn height(&self) -> f32 {
        self.controller.feet().y
    }
}

/// [A364 P9] Feet this far (flat, m) from where the kept controller left them were placed by something else (a world's fix, a jump,
/// a fall, the grid stopping short): the controller is set anew there.
pub const KEPT_SAME_M: f32 = 0.05;

/// [A364 P9] One ground step of a kept controller ([`kept_step`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct KeptStep {
    /// Where its feet end, flat (the grid gives the height while it is on the ground).
    pub to: Vec3,
    /// [A388 step 2] The step left the ground: the client's `step_down` (0x7E1B0, port `controller::tick`) found no ground within the
    /// step under the capsule and it is airborne ([`mapdata::controller::tick::StepNotes::airborne`]).
    pub airborne: bool,
}

/// [A364 P9] One reckoned ground step of the kept controller from `feet`, asked to move `by` (flat): where its
/// feet end and whether it left the ground ([`KeptStep`]). None without the grid's walker. `clock`: whose step it is, for the CPU
/// line ([`kept_clock`]; the time counts a controller made anew here too).
pub(crate) fn kept_step(
    grid: &WalkGrid,
    kept: &mut Option<KeptBody>,
    feet: Vec3,
    by: Vec3,
    crouch: CrouchInput,
    sprinting: bool,
    clock: kept_clock::Of,
) -> Option<KeptStep> {
    let timer = kept_clock::Timer::start();
    let mut body = match kept.take() {
        Some(body) if body.feet.distance_xz(feet) <= KEPT_SAME_M => body,
        _ => {
            let controller = grid.kept_controller_at(feet)?;
            kept_clock::anew(clock);
            KeptBody { controller, feet, airborne: false }
        }
    };
    let input = TickInput {
        walk: Vec3::new(by.x, 0.0, by.z),
        air_control: Vec3::ZERO,
        crouch,
        sprinting,
    };
    let start = body.controller.feet();
    let notes = grid.kept_tick(&mut body.controller, input)?;
    // The wall time is the bench's own count too (`client_steps`).
    #[cfg_attr(not(test), allow(unused_variables))]
    let ns = timer.stop(clock);
    if crouch == (CrouchInput::Tested { key: false, legs_broken: true }) && clock == kept_clock::Of::Reckoning {
        kept_clock::legs_crouched();
    }
    #[cfg(test)]
    client_steps::kept(ns);
    // The controller's own move, from the reckoned feet: a controller set anew stands where the walk start placed it (out of the
    // faces it overlapped), which is no move of the body.
    let end = body.controller.feet();
    let to = Vec3::new(feet.x + end.x - start.x, feet.y, feet.z + end.z - start.z);
    body.feet = to;
    body.airborne = notes.airborne;
    *kept = Some(body);
    Some(KeptStep { to, airborne: notes.airborne })
}

/// [A388 (e) gap 16] The crouch a kept controller's step is handed (`CrouchInput::Tested`): the crouch key as `input_crouch`, and both
/// legs broken (the damage model's +388h == 2, from the world's leg wounds: [`LegGate::Stand`]), for which the client's logic asks
/// for the crouch whatever the key (0x2FBDF0 / 0x2FBE50).
pub(crate) fn crouch_input(keys: u32, legs_broken: bool) -> CrouchInput {
    CrouchInput::Tested { key: keys & key::CROUCH != 0, legs_broken }
}

/// [A388 (e) gap 18] What a body holds in its hands, for its speed level: its kit's own (a gun's term, or none, read from the
/// worlds against the kit's values), or a battery (the gun's term unlinked: `deactivate` 0x2E2DB0 removes the gun's node, 0x2E2E9F,
/// when `tick_active_object` 0x2D7650 switches to the carried battery; exactness notes-reckoning-inputs §2, PROVEN).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Hands {
    #[default]
    Kit,
    Battery,
}

/// [A388 (e) gap 18] The worlds whose speed level a carrier's computed level gave, on this server (the match-end line).
pub(crate) mod carrier_levels {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

    static COUNT: AtomicU64 = AtomicU64::new(0);

    pub(crate) fn count() {
        COUNT.fetch_add(1, Relaxed);
    }

    /// The count since the last call, and zero again.
    pub(crate) fn take() -> u64 {
        COUNT.swap(0, Relaxed)
    }
}

/// [A388 step 2] Where a ground step whose kept controller left the ground ([`KeptStep::airborne`]) goes: the floor it falls onto,
/// the highest under the controller's feet `to` lower than a step under the top `top` and open above it ([`under_edge`]), and the
/// feet at `to` on it. None when no such floor is there (the body is held as the grid's edge has it until a world shows it), and
/// none while the client's walker still has ground within a step under `to` ([`WalkGrid::walker_ground_below`], A366's test): a
/// slow body's `step_down` looks only 0.05 m under its feet, so the exe finds no ground on most ticks down a ramp steeper than about
/// 16 degrees walking and on every stair or kerb (exe review of A388, 2026-11-15: a 25 degree slope at 3.5 m/s, no ground on 7
/// ticks of 8), while the body goes on down it. At a ledge the capsule's axis is already 0.18-0.25 m past the rim on its first
/// no-ground tick, with no walker ground under it: the walk-off comes on that same tick. [Phase 2] A grid without the client's walker
/// ([`WalkGrid::has_client_walker`]) cannot make the walker-ground test: [`KeptOff::NoWalker`], not a walk-off.
pub(crate) fn kept_off_ground(grid: &WalkGrid, to: Vec3, top: f32) -> KeptOff {
    let step = grid.body().step;
    if !grid.has_client_walker() {
        KeptOff::NoWalker
    } else if grid.walker_ground_below(to, top + WALKER_GROUND_OVER_M, WALKER_GROUND_OVER_M + step).is_some() {
        KeptOff::WalkerGround
    } else {
        match under_edge(grid, to, top, top - step) {
            Some(down) => KeptOff::Left(down, Vec3::new(to.x, grid.position(down).y, to.z)),
            None => KeptOff::NoFloor,
        }
    }
}

/// [lip client rest] The stop's start height over which the client's body is put at a margin point ([`client_rest_at`]), m: the exe
/// rig's put (body-physics' lipray-v1 and the rest test: the port's body at rest equals the exe's to the millimetre on 13 of 13).
const REST_PUT_OVER_M: f32 = 0.05;

/// [lip client rest] Where the client's own body comes to rest put at `at`'s place at the height `top` + [`REST_PUT_OVER_M`]
/// (`ClientBody::at_rest_or_wedged` on the grid's walker: its capsule, the client's ground rule); none when it does not come to rest (it falls
/// on, or is held still off the ground) or the grid keeps no client walker. Where the walker-ground ray down the body's axis finds no ground, this says whether the
/// body stands there all the same: on a rim past which the axis looks into the gap, on a face too steep for the ray's normal test
/// with ground about it, or on ground over the ray's start (exe-checked, 13 points, 2026-11-26).
///
/// [lip client rest cache] The rest is made at the point snapped to [`REST_SNAP_M`] (its place and `top`), on a hit and on a miss alike,
/// so the answer depends only on the snapped key: the cache ([`REST_CACHE`]) only keeps the answer for the next ask of that key. A rest
/// depends on the grid's shapes alone, so a grid's answers stay valid for as long as it lives.
pub(crate) fn client_rest_at(grid: &WalkGrid, at: Vec3, top: f32) -> Option<Vec3> {
    if !grid.has_client_walker() {
        return None;
    }
    let snap = |v: f32| (v / REST_SNAP_M).round() as i32;
    let ends = |n: usize| grid.position(n as NodeId).to_array().map(f32::to_bits);
    let id = (std::ptr::from_ref(grid) as usize, grid.len(), ends(0), ends(grid.len().saturating_sub(1)));
    let key = (id, snap(at.x), snap(at.z), snap(top));
    if let Some(rest) = REST_CACHE.with_borrow(|c| c.get(&key).copied()) {
        margin_walk_offs::rest_hit();
        return rest;
    }
    let back = |k: i32| k as f32 * REST_SNAP_M;
    let feet = Vec3::new(back(key.1), back(key.3) + REST_PUT_OVER_M - client_body::PUT_OVER_M, back(key.2));
    let started = std::time::Instant::now();
    let end = client_body::ClientBody::at_rest_or_wedged(&super::client_walker::GridWalker(grid), feet, 0.0);
    if end == client_body::RestEnd::Held {
        margin_walk_offs::rest_held();
    }
    let rest = end.body().map(|b| b.feet());
    margin_walk_offs::rest_made(started.elapsed());
    REST_CACHE.with_borrow_mut(|c| {
        if c.len() >= REST_CACHE_MAX {
            c.clear();
        }
        c.insert(key, rest);
    });
    rest
}

/// [lip client rest cache] The lattice the rest points are snapped to, m: a point moves 3.5 cm at most, against the margin's 0.3 m.
const REST_SNAP_M: f32 = 0.05;

/// [lip client rest cache] At most this many answers a thread; then the cache starts again (the answers are the same either way).
const REST_CACHE_MAX: usize = 1 << 18;

thread_local! {
    /// [lip client rest cache] The rests made on this thread, by the grid (its address, floors, and its first and last floors' places,
    /// bit for bit: another grid at a freed one's address does not match) and the snapped x, z and top. [`clear_rests`] empties it
    /// when a match's bots are made.
    #[allow(clippy::type_complexity)]
    static REST_CACHE: std::cell::RefCell<std::collections::HashMap<((usize, usize, [u32; 3], [u32; 3]), i32, i32, i32), Option<Vec3>>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

/// [lip client rest cache] Empties this thread's cache of rests ([`client_rest_at`]) and frees its buffer,
/// returning how many entries were held. Called when the thread's last match with bots ends (`SearchMemory::drop`).
pub(crate) fn clear_rests() -> usize {
    REST_CACHE.with_borrow_mut(|c| std::mem::take(c).len())
}

#[cfg(test)]
pub(crate) fn rest_cache_len() -> usize {
    REST_CACHE.with_borrow(std::collections::HashMap::len)
}

/// [A388 step 2] What a ground step whose kept controller left the ground does ([`kept_off_ground`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum KeptOff {
    /// It leaves its floor for this one, the feet there.
    Left(NodeId, Vec3),
    /// The client's walker still has ground within a step under the feet (a ramp, a stair): it stays on the grid's floors.
    WalkerGround,
    /// No floor under the feet to come down on: held as the grid's edge has it.
    NoFloor,
    /// The grid keeps no client walker ([`WalkGrid::with_client_walker`]): whether the client's body has ground under the feet is
    /// not known, so it stays on the grid's floors. A kept controller needs the walker, so the reckoning's steps never meet this;
    /// the lip guard's margin point can (a grid built without it).
    NoWalker,
}

/// [A318] The grid's own step less the client tick's, for one reckoned step: its flat length (m, may be negative) and its flat net.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GridExtra {
    pub way_m: f32,
    pub net: Vec3,
    /// The share of [`Self::way_m`] on steps the grid had rising (a step it walks up, more than [`STEP_UP_RISE_M`]): what the
    /// hop reads (a body caught on a step), not a wall's slide.
    pub up_m: f32,
}

impl Estimate {
    /// [A318] The keys and yaw the next step moves by ([`StepInput`]).
    fn step_by(&self, kin: &Kinematics) -> (u32, f32) {
        match (kin.step_input, self.step) {
            (StepInput::Previous, Some(step)) => step,
            _ => (self.keys, self.yaw),
        }
    }
}

/// [F42] The client's crouch selector state of a body with both legs broken, which decides whether its crouched move keys move it
/// (the selector's machine, `weapon_user_animations_selector` 0x2FAB70; the world saves it, `SelectorState`).
///
/// The client (PROVEN, the exe review and exactness, 2026-11-15): with both legs broken (`damage_model` +388h == 2) the crouch run
/// state's way out, `crouch_on_site` 0x2FBDF0, is true at once (0x2FBE05), and the crouch on-site state's, `crouch_run` 0x2FBE50, is
/// true with the crouch key and a move (forward xor back, or left xor right). Both states are ready at once (0x372420) and the
/// machine 0x38CA20 takes one transition a selector tick, so each selector tick flips run <-> on site. The selector ticks only on a
/// +33Eh event (`tick_animations` 0x2D8EE0; its own released-crouch test is skipped with +388h == 2, 0x2D8F00): any change of the
/// input's actions word, every bit (`apply_new_input` 0x2D8995 / 0x2D899D), the stagger's value moving (a hit, and its end 500 ms
/// later, `update_stagger` 0x2DBCD0), and events the reckoning does not see (a leg's movement value stepping with its health
/// 0x32AA85, the carried weight 0x2DAABA, the gun's aim transition arriving 0x2E0A59 and its ammo or selection 0x2E0B6E, a one-shot
/// clip's end 0x296BF0, an item change, death, the stamina tick's return 0x2D8FDC); no clock, and a looping crouch clip's interval
/// end is none (the crouch states subscribe no callback, 0x391C40). The forced crouch puts the body on site; the first event with
/// the crouch key and a move takes it to the run. The run state walks at the crouch walk, the on-site state stands; the change is the
/// movement's 0.3 s blend, nested ([`super::kin::Mixer::Layers`]). (Agreed by exactness and the exe review, 2026-11-15.)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Creep {
    /// Not known (no world said since the reckoning lost it): moved as before, at the crouch walk.
    #[default]
    Unknown,
    /// The legs are not both broken: the keys move the body as always.
    Free,
    /// `player_logic_crouch_on_site_state`: the move keys do not move the body.
    OnSite,
    /// `player_logic_crouch_walk_state`: the move keys walk it.
    Run,
}

impl Creep {
    /// The world's selector state.
    pub fn of_selector(state: srp_validate::world::SelectorState) -> Self {
        match state {
            srp_validate::world::SelectorState::CrouchOnSite => Self::OnSite,
            srp_validate::world::SelectorState::CrouchWalk => Self::Run,
            _ => Self::Unknown,
        }
    }

    /// The state after the input `keys` with a selector `event` (a +33Eh event) or none: unbroken legs are [`Self::Free`]; the legs
    /// breaking put the body on site (the forced crouch); then each event flips run -> on site, and on site -> run when
    /// `crouch_run`'s test passes (the crouch key and a move; its "no room to stand" alternative is not reckoned).
    fn next(self, keys: u32, event: bool, legs_broken: bool) -> Self {
        if !legs_broken {
            return Self::Free;
        }
        match (self, event) {
            (Self::Free, _) => Self::OnSite,
            (state, false) => state,
            (Self::Run, true) => Self::OnSite,
            (Self::OnSite, true) if keys & key::CROUCH != 0 && crouch_moves(keys) => Self::Run,
            (state, true) => state,
        }
    }

    /// The velocity a step under this state takes as its target: none on site, the keys' own otherwise.
    fn target(self, keys_target: super::kin::Local) -> super::kin::Local {
        if self == Self::OnSite { [0.0, 0.0] } else { keys_target }
    }
}

/// [F42] How far the stagger's value moves to be a selector event: `update_stagger`'s threshold [0x9CBA48] (PROVEN, the review of
/// #1960).
const STAGGER_EVENT: f32 = 1e-5;

/// [F42] The client's move test of `crouch_run` 0x2FBE50 (0x2FBE78..0x2FBE89): forward xor back, or left xor right.
pub(crate) fn crouch_moves(keys: u32) -> bool {
    let along = (keys & key::FORWARD != 0) != (keys & key::BACK != 0);
    let side = (keys & key::LEFT != 0) != (keys & key::RIGHT != 0);
    along || side
}

/// [F42] The reckoned steps of bodies with both legs broken by their [`Creep`] state, on this server (the match-end line). Decides
/// nothing.
pub(crate) mod creep_steps {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

    static ON_SITE: AtomicU64 = AtomicU64::new(0);
    static RUN: AtomicU64 = AtomicU64::new(0);
    static UNKNOWN: AtomicU64 = AtomicU64::new(0);
    static WORLDS: AtomicU64 = AtomicU64::new(0);
    static STAGGER: AtomicU64 = AtomicU64::new(0);
    static AGREED: AtomicU64 = AtomicU64::new(0);
    static MISSED_RUN: AtomicU64 = AtomicU64::new(0);
    static MISSED_ON_SITE: AtomicU64 = AtomicU64::new(0);
    static NOT_RECKONED: AtomicU64 = AtomicU64::new(0);

    /// A stagger event the reckoning saw (its value moved, [`super::BodyTrack`]'s `stagger_edge`), any body's.
    pub(crate) fn stagger() {
        STAGGER.fetch_add(1, Relaxed);
    }

    pub(crate) fn step(state: super::Creep) {
        match state {
            super::Creep::OnSite => &ON_SITE,
            super::Creep::Run => &RUN,
            // The step the legs break on still moves by the state before (free): counted with the not known.
            super::Creep::Unknown | super::Creep::Free => &UNKNOWN,
        }
        .fetch_add(1, Relaxed);
    }

    /// A world that said the state of a body with both legs broken.
    pub(crate) fn world() {
        WORLDS.fetch_add(1, Relaxed);
    }

    /// A world's state (`said`, on site or run) against the reckoned state at its tick (`reckoned`, none when the trail has no
    /// tick there): the same; a run the reckoning had on site, an on-site state it had running (each an event it did not see);
    /// or not reckoned (no tick, or the state not known).
    pub(crate) fn said(reckoned: Option<super::Creep>, said: super::Creep) {
        match Against::of(reckoned, said) {
            Against::Agreed => &AGREED,
            Against::MissedRun => &MISSED_RUN,
            Against::MissedOnSite => &MISSED_ON_SITE,
            Against::NotReckoned => &NOT_RECKONED,
        }
        .fetch_add(1, Relaxed);
    }

    /// A world's state against the reckoned one at its tick ([`said`]).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(crate) enum Against {
        Agreed,
        /// The world has the run, the reckoning had the body on site.
        MissedRun,
        /// The world has it on site, the reckoning had the run.
        MissedOnSite,
        /// No reckoned tick there, or its state not known (or the legs not broken in the reckoning yet).
        NotReckoned,
    }

    impl Against {
        pub(crate) fn of(reckoned: Option<super::Creep>, said: super::Creep) -> Self {
            use super::Creep::{OnSite, Run};
            match (reckoned, said) {
                (Some(OnSite), OnSite) | (Some(Run), Run) => Self::Agreed,
                (Some(OnSite), Run) => Self::MissedRun,
                (Some(Run), OnSite) => Self::MissedOnSite,
                _ => Self::NotReckoned,
            }
        }
    }

    /// The worlds' states against the reckoned ones ([`said`]) since the last call, and zero again.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub(crate) struct Said {
        pub(crate) agreed: u64,
        pub(crate) missed_run: u64,
        pub(crate) missed_on_site: u64,
        pub(crate) not_reckoned: u64,
    }

    /// (on site, run, unknown, worlds, stagger events, the worlds against the reckoning) since the last call, and zero again.
    pub(crate) fn take() -> (u64, u64, u64, u64, u64, Said) {
        let said = Said {
            agreed: AGREED.swap(0, Relaxed),
            missed_run: MISSED_RUN.swap(0, Relaxed),
            missed_on_site: MISSED_ON_SITE.swap(0, Relaxed),
            not_reckoned: NOT_RECKONED.swap(0, Relaxed),
        };
        (ON_SITE.swap(0, Relaxed), RUN.swap(0, Relaxed), UNKNOWN.swap(0, Relaxed), WORLDS.swap(0, Relaxed), STAGGER.swap(0, Relaxed), said)
    }
}

/// [A388 step 2b] The lip guard's stop forecasts that the margin point's walker-ground test alone called off ([`stays_up`]), and
/// [phase 2] the margin points whose grid had no client walker to test ([`KeptOff::NoWalker`]), on this server (the match-end line).
/// Decides nothing itself.
pub(crate) mod margin_walk_offs {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

    static ONLY: AtomicU64 = AtomicU64::new(0);
    static NO_WALKER: AtomicU64 = AtomicU64::new(0);
    static REFUSED: AtomicU64 = AtomicU64::new(0);
    static RESTS: AtomicU64 = AtomicU64::new(0);
    static REST_NS: AtomicU64 = AtomicU64::new(0);
    static REST_MAX_NS: AtomicU64 = AtomicU64::new(0);

    static REST_HITS: AtomicU64 = AtomicU64::new(0);

    /// [lip client rest cache] A rest answered from the cache ([`super::client_rest_at`]).
    pub(crate) fn rest_hit() {
        REST_HITS.fetch_add(1, Relaxed);
    }

    /// The rests answered from the cache since the last call, and zero again.
    pub(crate) fn take_rest_hits() -> u64 {
        REST_HITS.swap(0, Relaxed)
    }

    /// [lip client rest] One client body put at rest at a margin point ([`super::client_rest_at`]) and its wall time.
    pub(crate) fn rest_made(took: std::time::Duration) {
        let ns = u64::try_from(took.as_nanos()).unwrap_or(u64::MAX);
        RESTS.fetch_add(1, Relaxed);
        REST_NS.fetch_add(ns, Relaxed);
        REST_MAX_NS.fetch_max(ns, Relaxed);
    }

    /// (rests made, their µs in all, the longest's µs) since the last call, and zero again.
    pub(crate) fn take_rests() -> (u64, f64, f64) {
        (RESTS.swap(0, Relaxed), REST_NS.swap(0, Relaxed) as f64 / 1e3, REST_MAX_NS.swap(0, Relaxed) as f64 / 1e3)
    }

    /// [lip client rest] The rests made that ended early, the body held still off the ground (`ClientBody::at_rest_or_wedged`).
    static REST_HELD: AtomicU64 = AtomicU64::new(0);

    pub(crate) fn rest_held() {
        REST_HELD.fetch_add(1, Relaxed);
    }

    /// [`rest_held`]'s count since the last call, and zero again.
    pub(crate) fn take_rest_held() -> u64 {
        REST_HELD.swap(0, Relaxed)
    }

    /// A forecast called off at its margin; `only`: by the walker-ground test alone.
    pub(crate) fn count(only: bool) {
        if only {
            ONLY.fetch_add(1, Relaxed);
        }
    }

    /// A margin point the walker-ground test could not be made at (no walker).
    pub(crate) fn no_walker() {
        NO_WALKER.fetch_add(1, Relaxed);
    }

    /// [lip client rest] A walk-off the walker-ground test called that the client's body at rest refused ([`super::client_rest_at`]).
    pub(crate) fn refused() {
        REFUSED.fetch_add(1, Relaxed);
    }

    /// (called off by the test alone, not tested for no walker, refused by the client's rest) since the last call, and zero again.
    pub(crate) fn take() -> (u64, u64, u64) {
        (ONLY.swap(0, Relaxed), NO_WALKER.swap(0, Relaxed), REFUSED.swap(0, Relaxed))
    }
}

/// [A318] Whether the reckoned body is on its floor or coming down onto it ([`fall_step`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Fall {
    #[default]
    Ground,
    /// Falling at `speed` m/s (down), the client's `step_down` velocity.
    Falling { speed: f32 },
}

/// [A318] `fall_params.gravity`, m/s^2 (PROVEN, `docs/notes/fall_damage.md`; `step_down` 0x7E1B0's g).
const GRAVITY: f32 = 9.8;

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
    pub fn view(&self) -> Pitch {
        Pitch::view(self.pitch, self.kick)
    }

    /// The elevation the view looks along, radians: the geometry's pitch ([`Pitch::elevation`]).
    pub fn view_pitch(&self) -> f32 {
        self.view().elevation(self.scale)
    }
}

/// How far off its reckoned place the body may be (m): the median of the bench is 0.17, the 90th percentile 0.33.
pub const RECKONING_M: f32 = 0.3;
/// [fix-lip] The worlds whose reckoning error sets the lip guard's margin ([`MeasuredError`]).
pub const MARGIN_WORLDS: usize = 3;

/// [fix-lip] The reckoning's own error, measured at the bot's last worlds (the flat distance from the reckoned feet to the world's):
/// the lip guard's stop forecast's margin ([`Stop::margin`]). The fixed [`RECKONING_M`] braked bodies the game stops on the floor:
/// in the spot suite (887697d4a) 26 lip-guard brakes came from the margin point alone, 0.47 m (median) ahead of the feet over the
/// gap, while the reckoning was 0.05 m (median) off the stand-in's feet and the game's body glided 0.0-0.31 m and stopped up.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MeasuredError {
    /// The last worlds' errors, newest first; none until that many worlds of this life were measured.
    worlds: [Option<f32>; MARGIN_WORLDS],
}

impl MeasuredError {
    /// A world of this life: its reckoning error (m, flat).
    pub fn world(&mut self, flat_m: f32) {
        self.worlds.rotate_right(1);
        self.worlds[0] = Some(flat_m);
    }

    /// A new life: nothing measured yet.
    pub fn new_life(&mut self) {
        *self = Self::default();
    }

    /// The margin (m) for a body moving at `speed` m/s: the largest error of the last [`MARGIN_WORLDS`] worlds, and at least one
    /// step's travel at that speed, at most [`RECKONING_M`]; [`RECKONING_M`] until that many worlds were measured.
    /// [body physics S3] The step's floor: the client body's reckoning is exact at most worlds (p50 0 cm) and one step off at about a
    /// fifth (the S3 gate's cells: 288 of 1,538 moving worlds), so three exact worlds in a row (about half the time) left the guard no
    /// margin at all. Bodies sprinting onto level_04's rim at (68.5, 10.5, 67.5) were swapped at margin 0.00 and went over into a
    /// pocket they never left, while the lattice's errors gave it 0.11-0.30 m there and no body went over.
    pub fn margin_m(&self, speed: f32) -> f32 {
        self.worlds
            .iter()
            .try_fold(0.0f32, |most, error| error.map(|e| most.max(e)))
            .map_or(RECKONING_M, |most| most.max(speed * TICK_S).min(RECKONING_M))
    }
}

/// A fall within this of a landing of the route's own drops (m) is planned.
pub(super) const PLANNED_LANDING_M: f32 = 1.0;

/// The keys that move the body on the ground.
const MOVE_KEYS: u32 = key::FORWARD | key::BACK | key::LEFT | key::RIGHT | key::SPRINT;

/// [A318] The keys that set the desired speed ([`Kinematics::target_local`]): a [`LevelRead::Settled`] read needs them unchanged.
const LEVEL_KEYS: u32 = MOVE_KEYS | key::CROUCH | key::AIM | key::FIRE;

impl Estimate {
    /// The body as the view has it now (`me`), on the floor `node`, its velocity already blended in: what
    /// [`stays_up`] plays forward from.
    pub fn of_view(me: &super::view::PlaceView, node: Option<NodeId>) -> Self {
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
            scale: PitchScale::Radian,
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
        }
    }

    /// TEST ONLY: a body standing at `feet` facing `yaw`, no keys, on no known floor.
    #[cfg(test)]
    pub(crate) fn at_rest(feet: Vec3, yaw: f32) -> Self {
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
            scale: PitchScale::Radian,
            fall: Fall::Ground,
            step: None,
            grid_extra: GridExtra::default(),
            kept: None,
            creep: Creep::Unknown,
            step_creep: Creep::Unknown,
            landing_walk: None,
            client: None,
            client_due: None,
        }
    }
}

/// What the stop check [`stays_up`] plays the body over: its movement model and speed level, the grid, the
/// landings of the route's own drops, and the ticks the keys count held.
#[derive(Clone, Copy)]
pub struct Stop<'a> {
    pub kin: &'a Kinematics,
    pub level: f32,
    pub grid: &'a WalkGrid,
    pub planned: &'a [Vec3],
    pub hold: u32,
    /// How far on along its way the same stop must not fall either (m): [`RECKONING_M`], or the lip guard's measured
    /// [`MeasuredError::margin_m`].
    pub margin: f32,
}

/// Whether the body `at` that holds `keys` for the next tick (turning `turn` radians) and then lets go keeps up: no
/// step of its slide, over the blend to a stop, goes down a ledge of a lip's height ([`mapdata::grid::LIP_DROP_M`]) off
/// the floor it stands on. A body does not stop at once (the blend of [`Kinematics::blend_ticks`]): a key
/// pressed at a rim carries it a stride on, so the check plays the stop, not the step.
pub fn stays_up(at: &Estimate, keys: u32, turn: f32, stop: &Stop) -> bool {
    let up = stays_up_with(at, keys, turn, stop, Fixpoint::Ends);
    // [lip fixpoint] TEST ONLY with `SRP_BENCH_LIP_DUAL`: the same forecast played whole, the answers compared.
    #[cfg(test)]
    if super::tests::bench_settings().flag("SRP_BENCH_LIP_DUAL") {
        lip_fixpoint::dual(up == stays_up_with(at, keys, turn, stop, Fixpoint::PlayedOn));
    }
    up
}

/// [lip fixpoint] Whether [`stays_up`] ends at its body's fixpoint, or plays every step (the dual run's).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Fixpoint {
    Ends,
    #[cfg_attr(not(test), allow(dead_code))]
    PlayedOn,
}

/// [lip fixpoint] The steps [`stays_up`] skipped at its body's fixpoint, and TEST ONLY its dual run's answers, the same and
/// not (`SRP_BENCH_LIP_DUAL`).
pub(crate) mod lip_fixpoint {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

    static ENDED: AtomicU64 = AtomicU64::new(0);
    static SKIPPED: AtomicU64 = AtomicU64::new(0);
    #[cfg(test)]
    static SAME: AtomicU64 = AtomicU64::new(0);
    #[cfg(test)]
    static DIFFER: AtomicU64 = AtomicU64::new(0);

    pub(super) fn ended(skipped: u32) {
        ENDED.fetch_add(1, Relaxed);
        SKIPPED.fetch_add(u64::from(skipped), Relaxed);
    }

    #[cfg(test)]
    pub(super) fn dual(same: bool) {
        if same { &SAME } else { &DIFFER }.fetch_add(1, Relaxed);
    }

    /// (forecasts ended at a fixpoint, steps skipped) since the last take, and zero again.
    pub(crate) fn take() -> (u64, u64) {
        (ENDED.swap(0, Relaxed), SKIPPED.swap(0, Relaxed))
    }

    /// TEST ONLY: the dual run's (same, differ) since the last take, and zero again.
    #[cfg(test)]
    pub(crate) fn take_dual() -> (u64, u64) {
        (SAME.swap(0, Relaxed), DIFFER.swap(0, Relaxed))
    }
}

/// One body after step `k = 0` of a stop forecast ([`stays_up`]): `ClientBody::tick` (and the lattice's
/// `StepInput::Previous`) is one input behind the estimate's ticks, so step `k = 0`'s body move and
/// fall/margin checks depend only on the body's current state `(at.keys, at.yaw, ...)` and not on the
/// tick's candidate `(keys, turn)`. Hoisting `k = 0` once per body avoids repeating it across all
/// candidate key sets and lets callers fail-fast when `k = 0` already falls.
pub struct StopStep0 {
    before: Estimate,
    /// `None` when step `k = 0` already failed the fall or margin check (every `(keys, turn)` fails).
    stepped: Option<Estimate>,
    started: Vec3,
    top: f32,
    steps: u32,
    client_walker: bool,
}

impl StopStep0 {
    /// Plays step `k = 0` of `at`'s stop forecast once under `stop`.
    pub fn of(at: &Estimate, stop: &Stop) -> Self {
        let _sweep_memo = mapdata::controller::sweep_memo::On::new();
        let Stop { kin, level, grid, planned, hold, margin: margin_m } = *stop;
        let before = at.landed(grid);
        let top = before.feet.y;
        let steps = kin.blend_ticks + hold + 2;
        if steps == 0 {
            return Self { before, stepped: Some(before), started: before.feet, top, steps, client_walker: false };
        }
        let (mut stepped, started, client_walker) = advance_move(before, 1, false, kin, level, SpeedBonuses::default(), Some(grid), None, Role::Forecast);
        let ok = stays_up_step_ok(&mut stepped, top, kin, grid, planned, margin_m);
        Self { before, stepped: ok.then_some(stepped), started, top, steps, client_walker }
    }

    /// Whether step `k = 0` already failed: every candidate `(keys, turn)` returns `false`.
    pub fn failed(&self) -> bool {
        self.stepped.is_none()
    }

    /// Continues the stop forecast from the hoisted `k = 0` step for candidate `(keys, turn)`.
    pub fn stays_up(&self, keys: u32, turn: f32, stop: &Stop) -> bool {
        let up = self.stays_up_with(keys, turn, stop, Fixpoint::Ends);
        #[cfg(test)]
        if super::tests::bench_settings().flag("SRP_BENCH_LIP_DUAL") {
            lip_fixpoint::dual(up == self.stays_up_with(keys, turn, stop, Fixpoint::PlayedOn));
        }
        up
    }

    fn stays_up_with(&self, keys: u32, turn: f32, stop: &Stop, fixpoint: Fixpoint) -> bool {
        let Some(stepped) = self.stepped else {
            return false;
        };
        if self.steps == 0 {
            return true;
        }
        let _sweep_memo = mapdata::controller::sweep_memo::On::new();
        let Stop { kin, level, grid, planned, hold, margin: margin_m } = *stop;
        let (held0, turn0) = if hold > 0 { (keys, turn) } else { (keys & !MOVE_KEYS, 0.0) };
        let tick0 = Tick {
            time: self.before.time + TICK_MS,
            keys: held0,
            turn: (turn0, 0.0),
            kick: 0.0,
            jump: JumpGate::Open,
            legs_broken: false,
        };
        let mut at = advance_finish(stepped, tick0, 1, kin, level, Some(grid), Role::Forecast, false, self.started, self.client_walker);
        if fixpoint == Fixpoint::Ends && hold == 0 && self.before.same_bits_but_time(&at) {
            lip_fixpoint::ended(self.steps - 1);
            return true;
        }
        for k in 1..self.steps {
            let (held, turn) = if k < hold { (keys, 0.0) } else { (keys & !MOVE_KEYS, 0.0) };
            let before = at;
            at = advance(
                at,
                Tick { time: at.time + TICK_MS, keys: held, turn: (turn, 0.0), kick: 0.0, jump: JumpGate::Open, legs_broken: false },
                kin,
                level,
                Some(grid),
                None,
                Role::Forecast,
                false,
            );
            let settled = fixpoint == Fixpoint::Ends && k >= hold && before.same_bits_but_time(&at);
            if !stays_up_step_ok(&mut at, self.top, kin, grid, planned, margin_m) {
                return false;
            }
            if settled {
                lip_fixpoint::ended(self.steps - k - 1);
                return true;
            }
        }
        true
    }
}

/// Checks one step of [`stays_up_with`] / [`StopStep0`]: the feet fall check and, when moving with
/// a positive margin, the margin slide and walker-ground checks. Short-circuits `falls(margin) || over_open`
/// and checks the 4x4 grid `under_edge` before casting a `walker_ground_below` BVH ray.
fn stays_up_step_ok(at: &mut Estimate, top: f32, kin: &Kinematics, grid: &WalkGrid, planned: &[Vec3], margin_m: f32) -> bool {
    // A fall that lands where the route drops is the route's.
    let falls = |feet: Vec3| top - feet.y >= mapdata::grid::LIP_DROP_M && !planned.iter().any(|landing| landing.distance_xz(feet) <= PLANNED_LANDING_M);
    if falls(at.feet) {
        return false;
    }
    // The body is not exactly where it is reckoned (a world's lateness, a ping's jitter): the same stop
    // from [`Stop::margin`] further on along its way must not fall either (at the body's own edge, [`slide_edge`]).
    let speed = at.velocity[0].hypot(at.velocity[1]);
    if speed > 0.3 && margin_m > 0.0 {
        if at.client.is_some() {
            at.node = grid.locate(at.feet, LOCATE_M).or(at.node);
        }
        if let Some(node) = at.node {
            let to = Vec3::new(
                at.feet.x + at.velocity[0] / speed * margin_m,
                at.feet.y,
                at.feet.z + at.velocity[1] / speed * margin_m,
            );
            let (margin_node, margin, _) = slide_edge(kin, grid, node, at.feet, to, WalkOffs::Landings);
            // [`Edge::ClientWalksOff`]: the lattice holds the margin at an open side as at a wall; there it goes over.
            let over_open = kin.edge == Edge::ClientWalksOff
                && margin.distance_xz(to) > 1e-3
                && grid.open_toward(margin_node, to.x - margin.x, to.z - margin.z) == Some(true);
            if falls(margin) || over_open {
                margin_walk_offs::count(false);
                return false;
            }
            // [A388 step 2b, the exe review of #1892] At a ledge the grid holds the margin point up to 0.435 m past a floor's centre
            // while the client's body leaves 0.18-0.25 m past the rim: the margin point is off its floor where the client's walker
            // has no ground within a step under it and a floor lies below (the same two tests as a reckoned step's,
            // [`kept_off_ground`]): at most 0.25 m early, the safe side.
            // Check the cheap 4x4 grid lookup `under_edge` and `falls(landing)` BEFORE the BVH raycast
            // `walker_ground_below`: bit-exact, skips ~80-90% of BVH raycasts on non-edge margin points.
            let walks_off = if !grid.has_client_walker() {
                margin_walk_offs::no_walker();
                false
            } else {
                let step = grid.body().step;
                let margin_top = Vec3::new(margin.x, top, margin.z);
                match under_edge(grid, margin_top, top, top - step) {
                    Some(down) => {
                        let landing = Vec3::new(margin.x, grid.position(down).y, margin.z);
                        falls(landing)
                            && grid.walker_ground_below(margin_top, top + WALKER_GROUND_OVER_M, WALKER_GROUND_OVER_M + step).is_none()
                            // [lip client rest] The axis ray's walk-off stands only where the client's own body at rest there
                            // comes down a lip's height too (or does not come to rest): its capsule stands on ground the ray misses.
                            && match client_rest_at(grid, margin, top) {
                                Some(rest) => {
                                    let off = falls(rest);
                                    if !off {
                                        margin_walk_offs::refused();
                                    }
                                    off
                                }
                                None => true,
                            }
                    }
                    None => false,
                }
            };
            if walks_off {
                margin_walk_offs::count(true);
                return false;
            }
        }
    }
    true
}

fn stays_up_with(at: &Estimate, keys: u32, turn: f32, stop: &Stop, fixpoint: Fixpoint) -> bool {
    // [bot CPU] The forecast's walk ticks remember their sweeps (`mapdata::controller::sweep_memo`, exact: each key holds every
    // bit its callback reads): a lip guard's bodies stand where the last poll's stood, and their sweeps come again bit for bit.
    let _sweep_memo = mapdata::controller::sweep_memo::On::new();
    let Stop { kin, level, grid, planned, hold, margin: margin_m } = *stop;
    let mut at = at.landed(grid);
    let top = at.feet.y;
    let steps = kin.blend_ticks + hold + 2;
    for k in 0..steps {
        // The keys count a tick more than the model's one-tick lag (the game may take them at once).
        let (held, turn) = if k < hold { (keys, if k == 0 { turn } else { 0.0 }) } else { (keys & !MOVE_KEYS, 0.0) };
        let before = at;
        at = advance(at, Tick { time: at.time + TICK_MS, keys: held, turn: (turn, 0.0), kick: 0.0, jump: JumpGate::Open, legs_broken: false }, kin, level, Some(grid), None, Role::Forecast, false);
        // [lip fixpoint] A step with the keys let go (the inputs every later step takes too: `held` and no turn) that left the
        // body bit for bit as it was (its time aside, which `advance` reads only to count one step) is the body's fixpoint:
        // every later step gives it again, and the checks below, which read the body alone, give what they give now.
        let settled = fixpoint == Fixpoint::Ends && k >= hold && before.same_bits_but_time(&at);
        if !stays_up_step_ok(&mut at, top, kin, grid, planned, margin_m) {
            return false;
        }
        // [lip fixpoint] This step's checks passed at the fixpoint: so would every later step's.
        if settled {
            lip_fixpoint::ended(steps - k - 1);
            return true;
        }
    }
    true
}

/// [#2081] The feet of [`stays_up`]'s stop forecast, tick by tick from the body `at` (landed on its floor): `keys` held for
/// `stop.hold` ticks (turning `turn` radians the first), then let go, over the blend to a stop. The same steps as `stays_up` takes
/// (its fall and margin tests aside): the own-trap guard (`traps::own_trap_guard`) reads where they lead.
pub fn stop_path(at: &Estimate, keys: u32, turn: f32, stop: &Stop) -> Vec<Vec3> {
    let _sweep_memo = mapdata::controller::sweep_memo::On::new();
    let Stop { kin, level, grid, hold, .. } = *stop;
    let mut at = at.landed(grid);
    let steps = kin.blend_ticks + hold + 2;
    let mut path = Vec::with_capacity(steps as usize + 1);
    path.push(at.feet);
    for k in 0..steps {
        let (held, turn) = if k < hold { (keys, if k == 0 { turn } else { 0.0 }) } else { (keys & !MOVE_KEYS, 0.0) };
        let before = at;
        at = advance(at, Tick { time: at.time + TICK_MS, keys: held, turn: (turn, 0.0), kick: 0.0, jump: JumpGate::Open, legs_broken: false }, kin, level, Some(grid), None, Role::Forecast, false);
        path.push(at.feet);
        // [lip fixpoint] Once the body settles after release (bit-identical apart from time), every later tick stays at the same feet.
        if k >= hold && before.same_bits_but_time(&at) {
            path.resize(steps as usize + 1, at.feet);
            break;
        }
    }
    path
}

/// [press forecast] What the press forecast plays the body over: its movement model, its speed level and the grid (its client walker
/// gives the kept controller and the client's flight).
#[derive(Clone, Copy)]
pub struct PressWorld<'a> {
    pub kin: &'a Kinematics,
    pub level: f32,
    pub grid: &'a WalkGrid,
}

/// [press forecast] What the keys do after a forecast flight's landing step ([`press_forecast`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AfterLanding {
    /// Let go: the landing is held (the motor's `Ahead::let_go`).
    Hold,
    /// The walk keys stay held: the route walks on along the top.
    WalkOn,
}

/// [press forecast] A press to forecast from a body: the walk keys `walk` held on the ground (constant, no turn) for `press_in`
/// ticks, then held with the jump key on the next; forward through the flight (the bots' air key, `jump::Keys::BOT`); after the
/// landing step [`AfterLanding`]. The link from `take_off` to `landing` says where "up" is (`motor::is_up`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PressPlan {
    pub walk: u32,
    pub press_in: u32,
    pub take_off: Vec3,
    pub landing: Vec3,
    pub after: AfterLanding,
}

/// [press forecast] What a forecast press does ([`press_forecast`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PressOutcome {
    /// Up on the link's landing (`motor::is_up`), on the ground on every stay step: where it rests.
    Lands { rest: Vec3 },
    /// Down on the ground, not up, short of the landing along the link.
    Short { rest: Vec3 },
    /// Down on the ground, not up, at or past the landing along the link.
    Over { rest: Vec3 },
    /// Still in the jump, or falling, at the forecast's end.
    NotDown { at: Vec3 },
    /// The press starts no flight of the client's (a side or back key, a crouched capsule, a body in the air, no client walker,
    /// the clip's jump configured): no forecast.
    NoFlight,
}

/// [press forecast] The match's forecasts of one poll: one chain or one flight ([`press_chain`], [`press_forecast`]) a poll for all
/// its bots, so the worst poll pays for one (design §5.4). The poll is set before each bot's drive ([`Self::begin`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PressToken {
    /// The poll now (the match clock's ms).
    poll: u32,
    /// The poll the last forecast was taken in.
    taken: Option<u32>,
}

impl PressToken {
    /// The poll of the match clock `poll` is under way.
    pub fn begin(&mut self, poll: u32) {
        self.poll = poll;
    }

    /// Takes this poll's forecast: false when one was taken in it already.
    pub fn take(&mut self) -> bool {
        if self.taken == Some(self.poll) {
            return false;
        }
        self.taken = Some(self.poll);
        true
    }
}

/// [press forecast] What a match has learned of a pressed link at a walk cap (`motor::PressFlyer::learned`, design §9.5).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LinkLearned {
    pub walk_in: WalkIn,
    /// [press forecast, sprint pass] What a sprint walk-in found: with no run, later tries walk in at the cap.
    pub sprint_in: WalkIn,
    /// The lead (m before the take-off along the press's line) of the last press from rest that got up: rested at first.
    pub rest_lead: Option<f32>,
}

/// [press forecast] What a walk-in (at the cap, or at a sprint) found at a link ([`LinkLearned`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WalkIn {
    #[default]
    Unknown,
    /// Every candidate flown and no run of landing ticks: later tries go straight to the rest ask.
    NoRun,
}

/// [press forecast] The match's learned links ([`LinkLearned`]), keyed by the link's ends and the walk cap (cm, cm/s).
#[derive(Clone, Debug, Default)]
pub struct PressLearned(std::collections::HashMap<([i32; 3], [i32; 3], i32), LinkLearned>);

impl PressLearned {
    fn key(take_off: Vec3, landing: Vec3, cap: f32) -> ([i32; 3], [i32; 3], i32) {
        let cm = |v: f32| (v * 100.0).round() as i32;
        ([cm(take_off.x), cm(take_off.y), cm(take_off.z)], [cm(landing.x), cm(landing.y), cm(landing.z)], cm(cap))
    }

    pub fn get(&self, take_off: Vec3, landing: Vec3, cap: f32) -> LinkLearned {
        self.0.get(&Self::key(take_off, landing, cap)).copied().unwrap_or_default()
    }

    pub fn learn(&mut self, take_off: Vec3, landing: Vec3, cap: f32, learn: &mut dyn FnMut(&mut LinkLearned)) {
        learn(self.0.entry(Self::key(take_off, landing, cap)).or_default());
    }
}

/// [press forecast] The match's press forecast state: the poll's one forecast and the links learned.
#[derive(Clone, Debug, Default)]
pub struct PressMatch {
    pub token: PressToken,
    pub learned: PressLearned,
}

/// [press forecast] The steps a flight that ended in the air is followed down by its controller at most ([`press_forecast`]): 1 s,
/// a fall of 4.9 m from rest at the client's gravity (0.49 m/s a step).
const PRESS_FALL_STEPS: u32 = 20;

/// [press forecast] The steps of the client's flight a forecast plays at most: the sprint jump's landing step (n = 18,
/// `SPRINT_LANDING_N`, `mapdata/controller/jump.rs`; the short jump's is 16) and the step it starts on.
pub(crate) const PRESS_FLIGHT_STEPS: u32 = 19;

/// [press forecast] The body `at` playing `keys` (constant, no turn) for `ticks` ticks, by the reckoning's own steps ([`Role::Press`]):
/// each tick's state, `at` first. The ground chain a press's candidates are flown from.
pub fn press_chain(at: &Estimate, keys: u32, ticks: u32, world: &PressWorld) -> Vec<Estimate> {
    let PressWorld { kin, level, grid } = *world;
    let mut out = Vec::with_capacity(ticks as usize + 1);
    // [body physics S4] The reckoning's own body, the client's where it has one ([`client_walks`]).
    let mut at = *at;
    out.push(at);
    for _ in 0..ticks {
        at = advance(at, Tick { time: at.time + TICK_MS, keys, turn: (0.0, 0.0), kick: 0.0, jump: JumpGate::Open, legs_broken: false }, kin, level, Some(grid), None, Role::Press, false);
        out.push(at);
    }
    out
}

/// [take-off rest] The most ticks a tap's let-go is followed to its rest ([`press_tap`]): 0.8 s, past the walk's 6-step blend.
pub const TAP_STOP_TICKS: u32 = 16;

/// [take-off rest] The body `at` holding `keys` (no turn) for `held` ticks, then no key until it is at rest (its speed under
/// `press_plan::SAME_VELOCITY_MS`, or [`TAP_STOP_TICKS`] ticks), by the reckoning's own steps ([`press_chain`]): where a tap from
/// rest leaves it (`motor::Sizing`).
pub fn press_tap(at: &Estimate, keys: u32, held: u32, world: &PressWorld) -> Estimate {
    let end = *press_chain(at, keys, held, world).last().expect("the chain holds its start");
    let stop = press_chain(&end, 0, TAP_STOP_TICKS, world);
    stop.iter()
        .skip(1)
        .find(|e| e.velocity[0].hypot(e.velocity[1]) < super::press_plan::SAME_VELOCITY_MS)
        .copied()
        .unwrap_or_else(|| *stop.last().expect("the chain holds its start"))
}

/// [press forecast] What the press `plan` does from the body `at`, played by the reckoning's own steps ([`Role::Press`]): the
/// ground chain to the press ([`press_chain`]), the press tick's ground step (the client's one-input lag), the client's own flight
/// to its landing step, then [`mapdata::controller::jump::STAY_STEPS`] steps on the ground (the builder's "lands and stays",
/// `landing_and_rest`). At most `press_in` + 1 + [`PRESS_FLIGHT_STEPS`] + 7 controller steps. The jump gate (stamina, legs, a hit's
/// hold) is the caller's: the forecast presses as if it were open.
pub fn press_forecast(at: &Estimate, plan: &PressPlan, world: &PressWorld) -> PressOutcome {
    let PressWorld { kin, level, grid } = *world;
    let walk = plan.walk & !key::JUMP;
    let mut at = *press_chain(at, walk, plan.press_in, world).last().expect("the chain holds its start");
    let tick = |at: &Estimate, keys: u32| Tick { time: at.time + TICK_MS, keys, turn: (0.0, 0.0), kick: 0.0, jump: JumpGate::Open, legs_broken: false };
    at = advance(at, tick(&at, walk | key::JUMP), kin, level, Some(grid), None, Role::Press, false);
    // [body physics S4] The client's body: the press waits for its next step ([`ClientPress`]); a sprint press is flown at each of
    // the client's six variants, and lands only when every one lands (as below).
    if at.client.is_some() {
        let Some(press) = at.client_due else {
            return PressOutcome::NoFlight;
        };
        if !client_body::sprints(press.keys) {
            return fly_pressed(at, plan, world);
        }
        let mut landed = None;
        for (leg, first_air_frame) in mapdata::controller::jump::sprint_variants() {
            match fly_pressed(Estimate { client_due: Some(ClientPress { leg, first_air_frame, ..press }), ..at }, plan, world) {
                PressOutcome::Lands { rest } => {
                    landed.get_or_insert(rest);
                }
                missed => return missed,
            }
        }
        return PressOutcome::Lands { rest: landed.expect("six variants flown") };
    }
    let Some(Jump::Flown(flown)) = at.arc else {
        return PressOutcome::NoFlight;
    };
    // [press forecast, sprint pass] The client picks a sprint jump's leg and its prepare's phase, not the bot (A385,
    // `jump::sprint_variants`): the press lands only when every variant lands, as the builder flies a sprint press. The first
    // variant that does not land is the outcome.
    if flown.sprints() {
        let mut landed = None;
        for (leg, frame) in mapdata::controller::jump::sprint_variants() {
            let variant = flown.sprint_variant(leg, frame).expect("a sprint jump not yet in the air");
            match fly_pressed(Estimate { arc: Some(Jump::Flown(variant)), ..at }, plan, world) {
                PressOutcome::Lands { rest } => {
                    landed.get_or_insert(rest);
                }
                missed => return missed,
            }
        }
        return PressOutcome::Lands { rest: landed.expect("six variants flown") };
    }
    fly_pressed(at, plan, world)
}

/// [press forecast] [`press_forecast`] from the press tick on: the body `at` in the client's flight, played to its landing step and
/// the stay steps after it.
fn fly_pressed(mut at: Estimate, plan: &PressPlan, world: &PressWorld) -> PressOutcome {
    let PressWorld { kin, level, grid } = *world;
    let walk = plan.walk & !key::JUMP;
    let tick = |at: &Estimate, keys: u32| Tick { time: at.time + TICK_MS, keys, turn: (0.0, 0.0), kick: 0.0, jump: JumpGate::Open, legs_broken: false };
    let air = walk & key::FORWARD;
    let stay = match plan.after {
        AfterLanding::Hold => 0,
        AfterLanding::WalkOn => walk,
    };
    let mut steps = 0;
    while at.in_jump() && steps < PRESS_FLIGHT_STEPS {
        at = advance(at, tick(&at, air), kin, level, Some(grid), None, Role::Press, false);
        steps += 1;
    }
    if at.in_jump() {
        return PressOutcome::NotDown { at: at.feet };
    }
    // [landing walk] The keys after the landing are the landing tick's own input, as the builder's scoring flights let go at the
    // landing (`jump::STAY_KEYS`, exe-checked): a tick's input moves the step two ticks on, so the landing tick's air keys would
    // push the walk on toward the cap for a step after the landing's own (the gate bench's level_03 rim: 0.12 m further onto the
    // top, which the let-go client slid back off). The landing tick's step was the flight's, whatever its input.
    at.keys = stay;
    // [body physics S4] The client's body falls on by its own steps, no key, until it is down.
    if at.client.is_some() {
        let mut steps = 0;
        while at.fall != Fall::Ground && steps < PRESS_FALL_STEPS {
            at = advance(at, tick(&at, 0), kin, level, Some(grid), None, Role::Press, false);
            steps += 1;
        }
        if at.fall != Fall::Ground {
            return PressOutcome::NotDown { at: at.feet };
        }
        at.keys = stay;
    }
    // [body physics S4] Where the client's body came down: a press lands only if it is up there too. The stay steps hold the walk
    // keys on a route that walks on (`AfterLanding::WalkOn`), and a body down short on a lower step walks up onto the landing in
    // them, where the motor, seeing it short at the touchdown, does not walk on (the S4a gate: level_05's two-step riser, down at
    // 7.22 under the 7.90 landing, walked up by the stay steps; the exe's own verdict is a touchdown on the landing's floor).
    let touchdown = at.client.map(|_| at.feet);
    // A flight that ended in the air (falling on): its controller falls on, no key, until it is on the ground, and the rest is
    // played from there. The grid's floor under the feet is not the client's where its controller has no ground (the suite's
    // S417: a gap's grid floor past its real edge, the exe fell 5.5 m; S109: a step's face, back to the start floor).
    if let (Fall::Falling { .. }, Some(mut kept)) = (at.fall, at.kept) {
        let start = kept.controller.feet();
        let input = TickInput { walk: Vec3::ZERO, air_control: Vec3::ZERO, crouch: crouch_input(0, false), sprinting: false };
        let mut down = false;
        for _ in 0..PRESS_FALL_STEPS {
            let timer = kept_clock::Timer::start();
            let notes = grid.kept_tick(&mut kept.controller, input);
            timer.stop(kept_clock::Of::Press);
            let Some(notes) = notes else {
                return PressOutcome::NoFlight;
            };
            if !notes.airborne {
                down = true;
                break;
            }
        }
        let feet = at.feet + (kept.controller.feet() - start);
        if !down {
            return PressOutcome::NotDown { at: feet };
        }
        kept.feet = feet;
        kept.airborne = false;
        at.feet = feet;
        at.node = grid.locate(feet, LOCATE_M).or(at.node);
        at.fall = Fall::Ground;
        at.velocity = [0.0, 0.0];
        at.kept = Some(kept);
    }
    let mut grounded = true;
    for _ in 0..mapdata::controller::jump::STAY_STEPS {
        at = advance(at, tick(&at, stay), kin, level, Some(grid), None, Role::Press, false);
        grounded &= at.fall == Fall::Ground && !at.in_jump();
    }
    if at.fall != Fall::Ground || at.in_jump() {
        return PressOutcome::NotDown { at: at.feet };
    }
    // [landing walk] The rest's height is the kept controller's, the client's own: the reckoned feet stay on the grid's floor, which a
    // body sliding back off a sloped rim has left (the gate bench's level_03 rim: the grid's 1.84 against the exe's 1.66 and falling).
    let rest = match (at.client, at.kept) {
        // [body physics S4] The client's body's feet are its controller's.
        (Some(_), _) => at.feet,
        (None, Some(kept)) => Vec3::new(at.feet.x, kept.controller.feet().y, at.feet.z),
        (None, None) => at.feet,
    };
    let touched_up = touchdown.is_none_or(|feet| super::motor::is_up(feet, plan.take_off, plan.landing));
    if grounded && touched_up && super::motor::is_up(rest, plan.take_off, plan.landing) {
        return PressOutcome::Lands { rest };
    }
    let (dx, dz) = (plan.landing.x - plan.take_off.x, plan.landing.z - plan.take_off.z);
    let along = |p: Vec3| (p.x - plan.take_off.x) * dx + (p.z - plan.take_off.z) * dz;
    if along(rest) < along(plan.landing) { PressOutcome::Short { rest } } else { PressOutcome::Over { rest } }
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
pub fn walker_walls(world: &mapdata::World) -> Arc<RayTree> {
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
pub enum JumpGate {
    #[default]
    Open,
    Shut,
}

impl JumpGate {
    pub fn of(may: bool) -> Self {
        if may { Self::Open } else { Self::Shut }
    }
}

/// Ticks kept to be played again from a world: worlds come at most a few
/// seconds behind (a world older than this has no use).
const KEPT_MS: u32 = 20_000;
/// A floor this far from the feet is not the body's.
const LOCATE_M: f32 = 1.5;

/// [A388 step 3] A jump in the reckoning: the clip's arc ([`JumpArc`]) or the client's own flight ([`FlownJump`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Jump {
    Clip(JumpArc),
    Flown(FlownJump),
}

/// [A388 step 3] A forward jump of the reckoning flown by the client's own jump from its kept controller ([`JumpFlight::Controller`]),
/// one step a reckoned tick (`controller::jump::Flying`, `WalkGrid::kept_fly_step`): each step with that tick's heading (the yaw
/// after the input before it, as the client turns each step, `apply_rotation` 0x2D8AD0) and its forward key's air control. At its
/// landing step the controller is the body's kept one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlownJump {
    flying: mapdata::controller::jump::Flying,
    /// The body and world it flies by ([`mapdata::controller::jump::Flight`]): a sprint press's variants are flown by it
    /// ([`Self::sprint_variant`]).
    flight: mapdata::controller::jump::Flight,
    /// The flying body: its controller, and the reckoned feet less the controller's (where the reckoning has the body against
    /// the controller's own feet, kept across the flight).
    body: KeptBody,
    shift: Vec3,
    /// Whose flight: its steps' clock ([`kept_clock`]); the reckoning's alone count in [`flown_jumps`].
    clock: kept_clock::Of,
}

/// [A388 step 3] A step of a [`FlownJump`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum FlownStep {
    /// In the air (or before the take-off, on the ground) at these feet.
    Air(Vec3),
    /// The landing step: its feet, whether it is on the ground, the controller after it, its vertical speed (m/s, up) and its
    /// walk straight ahead (m/s: the clip's last travel, `Flying::last_travel`), which the ground walk after the landing resumes
    /// from.
    Last { feet: Vec3, landed: bool, after: KeptBody, vertical: f32, travel: f32 },
}

impl FlownJump {
    /// The jump a reckoned body at `feet`, its kept controller `kept`, presses with `keys`, its last move `moved` m/s, at the speed
    /// level `level`: the client's kind (a sprint jump with forward and sprint held, none of back, fire, crouch or aim, and the
    /// last move at the walk cap or more; else the short jump at that move's speed). None for a press with a side or back key (the
    /// clip's: the flyer has the forward clips only) and without the grid's walker.
    pub(crate) fn pressed(grid: &WalkGrid, kept: Option<KeptBody>, feet: Vec3, keys: u32, moved: f32, level: f32, clock: kept_clock::Of) -> Option<Self> {
        use mapdata::controller::jump::{Flight, Flying, Leg, Press, SPRINT_FIRST_AIR_FRAMES, WALK_CAP_MS as CAP};
        let counted = clock == kept_clock::Of::Reckoning;
        if super::jump_arc::Direction::of(keys) != super::jump_arc::Direction::Forward {
            if counted {
                flown_jumps::count(flown_jumps::Kind::NotForward);
            }
            return None;
        }
        let body = match kept {
            Some(body) if body.feet.distance_xz(feet) <= KEPT_SAME_M => body,
            _ => {
                let controller = grid.kept_controller_at(feet)?;
                kept_clock::anew(clock);
                KeptBody { controller, feet, airborne: false }
            }
        };
        let cap = CAP * level;
        let sprint = keys & (key::FORWARD | key::SPRINT) == (key::FORWARD | key::SPRINT)
            && keys & (key::BACK | key::FIRE | key::CROUCH | key::AIM) == 0
            && moved >= cap;
        let press = if sprint {
            Press::Sprint { speed: moved, leg: Leg::Left, first_air_frame: SPRINT_FIRST_AIR_FRAMES[0] }
        } else {
            Press::Walk { speed: moved }
        };
        if counted {
            flown_jumps::count(if sprint { flown_jumps::Kind::Sprint } else { flown_jumps::Kind::Short });
        }
        let flight = Flight { cap, dy: 0.0 };
        Some(Self { flying: Flying::new(press, flight), flight, body, shift: feet - body.controller.feet(), clock })
    }

    /// [press forecast, sprint pass] Whether this is the client's sprint jump (not the short jump).
    pub(crate) fn sprints(&self) -> bool {
        matches!(self.flying.press(), mapdata::controller::jump::Press::Sprint { .. })
    }

    /// [press forecast, sprint pass] This sprint jump, not yet in the air, off `leg` with its first air step ending at the clip
    /// frame `first_air_frame` (one of [`mapdata::controller::jump::sprint_variants`]); none for a short jump or one under way.
    pub(crate) fn sprint_variant(&self, leg: mapdata::controller::jump::Leg, first_air_frame: f32) -> Option<Self> {
        use mapdata::controller::jump::{Flying, Press};
        match self.flying.press() {
            Press::Sprint { speed, .. } if self.flying.n() == 0 => {
                Some(Self { flying: Flying::new(Press::Sprint { speed, leg, first_air_frame }, self.flight), ..*self })
            }
            _ => None,
        }
    }

    /// The next step on `grid`: the walk in the heading `yaw` (the step's: after the input before its own, rig rule 7), the air
    /// control from the step's own input, its keys `air_keys` in its heading `air_yaw` (one input later than the walk's: rig rule 7,
    /// 1,392 of 1,392 air steps; the exe review of #1938). The controller turns both by the walk's heading, so the air control is
    /// handed over already turned into it. None without the grid's walker.
    pub(crate) fn step(&mut self, grid: &WalkGrid, yaw: f32, air_keys: u32, air_yaw: f32) -> Option<FlownStep> {
        let timer = kept_clock::Timer::start();
        let [fx, fz] = super::kin::forward(yaw);
        let sign = |plus, minus| i8::from(air_keys & plus != 0) - i8::from(air_keys & minus != 0);
        let (a, r) = mapdata::controller::jump::Flying::air_of(self.flying.press(), sign(key::FORWARD, key::BACK), sign(key::RIGHT, key::LEFT));
        // The air input's frame is `d` turned from the walk's (a positive yaw turns left): (a, r) there is
        // (a cos d + r sin d, r cos d - a sin d) in the walk's (ahead, right).
        let (sin, cos) = super::kin::wrap(air_yaw - yaw).sin_cos();
        let air = (a * cos + r * sin, r * cos - a * sin);
        let step = grid.kept_fly_step(&mut self.body.controller, &mut self.flying, (fx, fz), air)?;
        timer.stop(self.clock);
        let feet = step.feet + self.shift;
        if !self.flying.landed() {
            return Some(FlownStep::Air(feet));
        }
        let after = KeptBody { controller: self.body.controller, feet, airborne: !step.on_ground };
        Some(FlownStep::Last {
            feet,
            landed: step.on_ground,
            after,
            vertical: self.body.controller.velocity.y,
            travel: self.flying.last_travel(),
        })
    }
}

/// [A388 step 3] The reckoning's jump presses by what flew them ([`JumpFlight::Controller`]) on this server: flown short, flown
/// sprint, kept on the clip for a side or back key; and how the flights ended: on the ground, or falling on. For the match-end
/// line; decision-neutral.
pub(crate) mod flown_jumps {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

    #[derive(Clone, Copy)]
    pub(crate) enum Kind {
        Short,
        Sprint,
        NotForward,
        Landed,
        Falling,
    }

    static COUNTS: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];

    pub(crate) fn count(kind: Kind) {
        COUNTS[kind as usize].fetch_add(1, Relaxed);
    }

    /// (short, sprint, not forward, landed, falling) since the last call, and zero again.
    pub(crate) fn take() -> [u64; 5] {
        std::array::from_fn(|i| COUNTS[i].swap(0, Relaxed))
    }

    /// [landing walk] The walk after a flown jump's landing ([`super::advance`]), per whose flight (the reckoning's, the press
    /// forecast's): the landings, and the sums in mm/s of the blend's speed it replaced and of the jump's travel it resumes from.
    static LANDING_WALK: [AtomicU64; 6] = [const { AtomicU64::new(0) }; 6];

    pub(crate) fn landing_walk(press: bool, blend_ms: f32, travel_ms: f32) {
        let at = if press { 3 } else { 0 };
        LANDING_WALK[at].fetch_add(1, Relaxed);
        LANDING_WALK[at + 1].fetch_add((blend_ms * 1000.0).round() as u64, Relaxed);
        LANDING_WALK[at + 2].fetch_add((travel_ms * 1000.0).round() as u64, Relaxed);
    }

    /// The landing walk's tally since the last call, and zero again: (landings, mean replaced blend speed m/s, mean travel m/s)
    /// for the reckoning, then for the press forecast.
    pub(crate) fn take_landing_walk() -> [(u64, f64, f64); 2] {
        let v: [u64; 6] = std::array::from_fn(|i| LANDING_WALK[i].swap(0, Relaxed));
        let mean = |sum: u64, n: u64| if n == 0 { 0.0 } else { sum as f64 / n as f64 / 1000.0 };
        [(v[0], mean(v[1], v[0]), mean(v[2], v[0])), (v[3], mean(v[4], v[3]), mean(v[5], v[3]))]
    }
}
/// A body is reckoned on this far past its last known tick at most, ms.
const PROJECT_MS: u32 = 3_000;
/// The pitch's limit in the game's own unit: +-1 at the clamp 0x2E1012 (PROVEN, exactness FIXES F27 / F29 amended; the unit is
/// 67.48 degrees, not a radian: `pitch::PitchScale`).
const MAX_PITCH: f32 = 1.0;
/// A jump pressed keeps the reckoned body in the air this long, ms
/// ([`jumped_to`]). The worlds of the owner's matches of 2026-10-23 show a
/// body that pressed jump rising from about 200 ms after the press, at the
/// height of a 0.9-1 m ledge by 500 ms, and the jump over by 800 ms
/// (`player_bots_stuck.md` §8.9; worlds a second apart).
pub const JUMP_AIR_MS: u32 = 800;

/// The ticks forward is held for the body to move at the walk cap at a press (0.25 s).
const MOVING_TICKS: u32 = 5;
/// The walk cap, m/s: the speed at a press for the sprint jump (PROVEN, the sprint-jump RE 1.2).
const WALK_CAP_MS: f32 = mapdata::controller::jump::WALK_CAP_MS;

/// The highest rise a jump pressed with `keys` can make ([`Kinematics::jump_snap`]): the sprint jump's with forward
/// and sprint held, none of back, fire, crouch or aim, and the body `moving` at the walk cap; else the plain jump's.
fn press_cap(kin: &Kinematics, keys: u32, moving: bool) -> f32 {
    match kin.jump_snap {
        JumpSnap::Any => return f32::INFINITY,
        JumpSnap::Never => return 0.0,
        JumpSnap::ByKeys => {}
    }
    let sprint = keys & (key::FORWARD | key::SPRINT) == (key::FORWARD | key::SPRINT)
        && keys & (key::BACK | key::FIRE | key::CROUCH | key::AIM) == 0
        && moving;
    if sprint { mapdata::grid::SPRINT_JUMP_LOW_M } else { super::motor::WALK_JUMP_TOP_M }
}

/// One reckoned tick kept to compare with a world: its time, the feet, and whether the walk grid held the body on it.
#[derive(Clone, Copy, Debug)]
struct Reckoned {
    time: u32,
    feet: Vec3,
    /// The keys meant a move and the reckoning ended the tick standing: the slide stopped it short (a wall, an edge, a lip the
    /// reckoning does not pass; a step that slides along a wall still moves). [`advance_held`].
    held: bool,
    /// [A318] The step's [`Estimate::grid_extra`].
    grid_extra: GridExtra,
    /// [F42] The crouch selector state after the tick's input ([`Estimate::creep`]): what a world of this tick would show.
    creep: Creep,
}

/// The decided ticks from the world before to the last one of a life (A302: what the drift line reports of them).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Interval {
    /// The decided ticks after the world before, up to the last world's tick.
    pub ticks: u32,
    /// Those with a walk key held ([`WALK_KEYS`]).
    pub walk_ticks: u32,
    /// Those the walk grid held ([`Reckoned::held`]).
    pub held_ticks: u32,
}

/// [held watch] The decided ticks in a row the walk grid held the body on, up to the last one ([`BodyTrack::held_run`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HeldRun {
    pub ticks: u32,
    /// The reckoned feet on the last held tick; none when the last tick was not held.
    pub feet: Option<Vec3>,
}

/// The walk keys, for [`Interval::walk_ticks`].
const WALK_KEYS: u32 = key::FORWARD | key::BACK | key::LEFT | key::RIGHT;

#[derive(Clone, Debug, Default)]
pub struct BodyTrack {
    ticks: VecDeque<Tick>,
    /// The reckoned feet at each decided tick, to compare with a world.
    trail: VecDeque<Reckoned>,
    fix: Option<Fix>,
    estimate: Option<Estimate>,
    /// The distance between the reckoned feet and a world's, at the
    /// world's tick, for the last world that had both.
    last_error: Option<f32>,
    /// [fix-lip] The last world whose standing body [`FixFloor::UnderInAir`] kept at its height instead of putting it in the air
    /// over the floor under its column ([`StillKept`]).
    still_kept: Option<StillKept>,
    /// How far the reckoning moved the body on the ground from the world
    /// before to the last one (by the bot's own keys, on the walk grid):
    /// how far it meant to go while the worlds show how far it went.
    last_meant: Option<f32>,
    /// Where the reckoning took the body from the world before to the last one: the net of [`Self::last_meant`]'s way (a way out
    /// and back nets nothing).
    last_meant_net: Option<Vec3>,
    /// The decided ticks between the world before and the last one ([`Interval`]), with [`Self::last_meant`].
    last_interval: Option<Interval>,
    /// The last accepted world's tick and the time since the world before it
    /// of the same life ([`Self::gap_of`]).
    last_gap: Option<(u32, u32)>,
    /// This life's speeds over the nominal ones (`Kinematics::level_of`).
    level: Option<f32>,
    /// The level its profile gives (`bot_skills::profile_movement_level`:
    /// skills, the weight carried), taken until a world shows this life's.
    prior_level: Option<f32>,
    /// [A331] The kit in use's computed speed factor for each weapon it could have in hands, the primary's first
    /// ([`Self::set_speed_candidates`], [`LevelSource::Computed`]); empty: not known.
    candidates: Vec<f32>,
    /// Per-place rev 76-78 movement bonuses (`aim_sum`, `crouch_speed`, `backpedal_speed`) of the active kit.
    speed_bonuses: SpeedBonuses,
    /// [A388 (e) gap 18] What the body holds in its hands for its speed level ([`Hands`]).
    hands: Hands,
    /// [A313] The legs' term of the speed factor (`Kinematics::speed_terms`); none is 1. Kept out of the level: a world's level is
    /// read without it and the body moves by both.
    legs: Option<f32>,
    /// [A318] Whether the next press goes ([`Self::set_may_jump`]).
    jump_gate: JumpGate,
    /// [A325f] The legs' `leg_damage` gate ([`Self::set_leg_damage`]): each tick's keys lose what the legs refuse then.
    leg_damage: LegDamage,
    /// [2e] A bot's own sprint gates ([`Self::note_reload`], [`Self::set_aim_out_ms`]); none for other bodies.
    own: OwnGates,
    /// [2e] The body's hits as the last world showed them ([`Self::set_hits`]): the stagger's sprint gate and speed term.
    stagger: Stagger,
    /// [F42] The crouch selector's state a world showed, and that world's time ([`Self::set_creep`]).
    world_creep: Option<(u32, Creep)>,
    /// [A318] The map's walls a jump in the air is held by ([`Self::set_walls`]; none: the grid's floors alone).
    walls: Option<Walls>,
    /// The lives the worlds showed, the present one counted.
    lives: u32,
    /// Where the body was last reckoned alive, and which life that was:
    /// kept past its death, as a world shows a dead body without feet.
    last_alive: Option<(u32, Vec3)>,
}

impl BodyTrack {
    /// The body now (at the last decided tick), if it is alive and was seen.
    pub fn estimate(&self) -> Option<&Estimate> {
        self.estimate.as_ref()
    }

    pub fn fix(&self) -> Option<&Fix> {
        self.fix.as_ref()
    }

    /// The bench only: `estimate` as a human's body is seen, known `late`
    /// ms before `clock` (his ping) and reckoned on to the clock: the feet
    /// of its last decided tick by then and its speed between that tick and
    /// the one before, on in a line. With no trail that old, `estimate`.
    #[cfg(test)]
    pub fn seen_late(&self, estimate: Estimate, clock: u32, late: u32) -> Estimate {
        let known = clock.saturating_sub(late);
        let Some(k) = self.trail.iter().rposition(|r| r.time <= known) else {
            return estimate;
        };
        let Reckoned { time, feet, .. } = self.trail[k];
        let velocity = match k.checked_sub(1).map(|k| self.trail[k]) {
            Some(Reckoned { time: before, feet: from, .. }) if time > before => {
                let s = (time - before) as f32 / 1000.0;
                [(feet.x - from.x) / s, (feet.z - from.z) / s]
            }
            _ => estimate.velocity,
        };
        let ahead = clock.saturating_sub(time) as f32 / 1000.0;
        Estimate {
            time: clock,
            feet: Vec3::new(feet.x + velocity[0] * ahead, feet.y, feet.z + velocity[1] * ahead),
            velocity,
            ..estimate
        }
    }

    pub fn last_error(&self) -> Option<f32> {
        self.last_error
    }

    /// [fix-lip] The last world's standing body kept at its height ([`StillKept`]), if that world was the last one seen.
    pub fn still_kept(&self) -> Option<StillKept> {
        self.still_kept.filter(|kept| self.fix.as_ref().is_some_and(|last| last.time == kept.time))
    }

    /// The reckoned feet at the decided tick `time`, if the trail still has it (A285: the model's place for a world's tick).
    pub fn reckoned_at(&self, time: u32) -> Option<Vec3> {
        self.trail.iter().find(|r| r.time == time).map(|r| r.feet)
    }

    /// The bench only (A325 first divergence): the reckoned ticks after `after` up to and with `until`, ms: their time, feet and
    /// whether the walk grid held the body on them.
    #[cfg(test)]
    pub fn trail_between(&self, after: u32, until: u32) -> Vec<(u32, Vec3, bool)> {
        self.trail.iter().filter(|r| r.time > after && r.time <= until).map(|r| (r.time, r.feet, r.held)).collect()
    }

    /// [held watch] The decided ticks at the end of the trail the walk grid held the body on, in a row ([`Reckoned::held`]: the keys
    /// meant a move and the reckoning ended the tick at rest), and the reckoned feet on the last of them. A slide along a wall moves,
    /// so it is no held tick.
    pub fn held_run(&self) -> HeldRun {
        let ticks = self.trail.iter().rev().take_while(|r| r.held).count() as u32;
        HeldRun { ticks, feet: self.trail.back().filter(|r| r.held).map(|r| r.feet) }
    }

    /// The decided ticks between the last two worlds of this life ([`Interval`]); none where [`Self::last_meant`] is none.
    pub fn last_interval(&self) -> Option<Interval> {
        self.last_interval
    }

    /// The speed level its profile gives, until a world shows the life's
    /// own (see `prior_level`).
    pub fn set_prior_level(&mut self, level: Option<f32>) {
        self.prior_level = level.filter(|level| level.is_finite() && *level > 0.0);
    }

    /// [A331] The kit in use's computed speed factors (`survarium::v026g::bot_skills::profile_movement_candidates`: for each weapon
    /// it could have in hands, the primary's first): the primary's is the level until a world's reading picks one
    /// ([`LevelSource::Computed`]). A new kit drops the reading taken on the old one.
    pub fn set_speed_candidates(&mut self, candidates: Vec<f32>) {
        let candidates: Vec<f32> = candidates.into_iter().filter(|level| level.is_finite() && *level > 0.0).collect();
        if candidates != self.candidates {
            self.prior_level = candidates.first().copied().or(self.prior_level);
            if !self.candidates.is_empty() {
                self.level = None;
            }
            self.candidates = candidates;
        }
    }

    /// Per-place rev 76-78 movement bonuses (`aim_sum`, `crouch_speed`, `backpedal_speed`) of the active kit.
    pub fn set_speed_bonuses(&mut self, bonuses: SpeedBonuses) {
        self.speed_bonuses = bonuses;
    }

    /// [A388 (e) gap 18] What the body holds ([`Hands`]), from the bots' word on who carries a battery (the world's
    /// `m_carried_item`, #1896).
    pub fn set_hands(&mut self, hands: Hands) {
        self.hands = hands;
    }

    /// [A388 (e) gap 18] A carrier's speed factor: the kit's with empty hands (the last of [`Self::set_speed_candidates`]'s, the
    /// gun's term unlinked while the battery is held) with the battery's term (`bot_skills::carried_battery_term`), never under
    /// 0. None while the body holds its kit's own, or without the kit's values or the term.
    fn carrier_level(&self) -> Option<f32> {
        match self.hands {
            Hands::Battery => {
                let none = *self.candidates.last()?;
                let term = survarium::v026g::bot_skills::carried_battery_term()?;
                Some((none + term).max(0.0))
            }
            Hands::Kit => None,
        }
    }

    /// [A331] A world's speed level (`raw`, the speed over the keys' desired one, the legs' term out) as the body takes it: by
    /// [`Kinematics::level_source`] and the kit's computed values. [A388 (e) gap 18] A carrier's is its computed level
    /// ([`Self::carrier_level`]).
    fn read_level(&self, kin: &Kinematics, keys: u32, speed: f32) -> Option<f32> {
        if let Some(level) = self.carrier_level() {
            carrier_levels::count();
            return Some(level);
        }
        match (kin.level_source, self.candidates.as_slice()) {
            (LevelSource::Computed, candidates) if !candidates.is_empty() => {
                let raw = kin.level_raw_with(keys, speed, self.speed_bonuses)?;
                let (lo, hi) = candidates.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), &c| (lo.min(c), hi.max(c)));
                if raw < lo - LEVEL_REACH || raw > hi + LEVEL_REACH {
                    return None;
                }
                let nearest = candidates.iter().copied().min_by(|a, b| (a - raw).abs().total_cmp(&(b - raw).abs()))?;
                Some(if (nearest - raw).abs() <= LEVEL_SNAP { nearest } else { raw })
            }
            _ => kin.level_of_with(keys, speed, self.speed_bonuses),
        }
    }

    /// [A313] The legs' term of the speed factor the body moves by from now (`Kinematics::speed_terms`): 1 or none for none.
    pub fn set_legs(&mut self, factor: Option<f32>) {
        self.legs = factor.filter(|f| f.is_finite() && *f > 0.0 && *f != 1.0);
    }

    /// [A325f] The legs' `leg_damage` affects a world showed (`kin.leg_damage`; [`LegDamage::Sound`] ignores them).
    pub fn set_leg_damage(&mut self, legs: LegDamage) {
        self.leg_damage = legs;
    }

    /// [2e] A world's `m_recent_hits` for this body (the world's ms, each hit's stopping speed).
    pub fn set_hits(&mut self, hits: &[(u32, f32)]) {
        self.stagger.seen(hits);
    }

    /// [F42] The crouch selector's state the world made at `at` shows ([`Creep::of_selector`]), before its [`Self::fixed`].
    pub fn set_creep(&mut self, at: u32, creep: Creep) {
        self.world_creep = Some((at, creep));
    }

    /// [F42] Whether the stagger's value moves between `from` and `to`, a selector event: `update_stagger` 0x2DBCD0 sums the hits
    /// younger than the duration, clamped at the max ([`super::sprint_gates::Stagger::share`], the same sum and clamp), and returns
    /// 1 when the new sum is off the last by more than [0x9CBA48] = 1e-5, which its only caller ORs into +33Eh (0x2D8FE5..0x2D8FFF):
    /// a hit, a second hit within 500 ms, and each hit's end, also with another still in.
    fn stagger_edge(&self, from: u32, to: u32) -> bool {
        (self.stagger.share(from) - self.stagger.share(to)).abs() > STAGGER_EVENT
    }

    /// [2e] The bot's own reload from `from` until `until`, ms (its reflex's note).
    pub fn note_reload(&mut self, from: u32, until: u32) {
        self.own.reload(from, until);
    }

    /// [A388 (e) gap 5] A world's word on this body's reload: under way at `at`, its clip ending at `until` (any body, not
    /// only a bot's own: [`super::sprint_gates::OwnGates::world_reload`]). Returns whether the gates changed.
    pub fn world_reload(&mut self, at: u32, until: u32) -> bool {
        self.own.world_reload(at, until)
    }

    /// [A388 (e)] A world's word on this body's tube reload loop ([`super::sprint_gates::OwnGates::world_tube_reload`]).
    pub fn world_tube_reload(&mut self, at: u32, under_way: bool) -> bool {
        self.own.world_tube_reload(at, under_way)
    }

    /// [2e] The bot's gun in hands' `aim_time`, ms.
    pub fn set_aim_out_ms(&mut self, ms: u32) {
        self.own.set_aim_out_ms(ms);
    }

    /// [A364 P10] The bot's reckoned bar's low flag: `can_sprint` takes no sprint under it.
    pub fn set_low_stamina(&mut self, low: bool) {
        self.own.set_low_stamina(low);
    }

    /// [A325f] The tick as the client takes it: its keys without what the legs refuse at its time ([`super::legs`]). [2e] With
    /// [`SprintGates::Client`] also without what `can_sprint` refuses: no sights and no sprint in a reload, no sprint in a stagger
    /// or for the gun's `aim_time` after AIM went up ([`super::sprint_gates`]).
    fn as_taken(&self, tick: Tick, kin: &Kinematics) -> Tick {
        let legs = self.leg_damage.at(tick.time);
        let legs_broken = legs == LegGate::Stand;
        let mut keys = legs.keys(tick.keys);
        if kin.sprint_gates == SprintGates::Client {
            keys = self.own.taken(tick.time, keys);
        }
        // [register #24 `kin.aim_gates`] The aimed class is the hands' aim state: never for a battery carrier (its hands put in 0,
        // 0x30130C), and not while a world showed the gun not aimed under AIM ([`AimGates::World`]). AIM held refuses the sprint in
        // the client either way, so the sprint goes with it and nothing else reads AIM here.
        if kin.aim_gates == AimGates::World && keys & key::AIM != 0 && (self.hands == Hands::Battery || self.own.aim_refused(tick.time)) {
            keys &= !(key::AIM | key::SPRINT);
        }
        if kin.sprint_gates == SprintGates::Client && keys & key::SPRINT != 0 {
            let aim_out = self.own.aim_out_ms();
            let aiming_out = aim_out > 0
                && keys & key::AIM == 0
                && self
                    .ticks
                    .iter()
                    .rev()
                    .filter(|t| t.time < tick.time)
                    .take_while(|t| tick.time - t.time <= aim_out)
                    .any(|t| t.keys & key::AIM != 0);
            if aiming_out || self.stagger.on(tick.time) {
                keys &= !key::SPRINT;
            }
        }
        Tick { keys, legs_broken, ..tick }
    }

    /// The speed level the body moves by at `time`: [`Self::level`], less a hit's stagger with [`SpeedTerms::LegsStagger`].
    fn level_at(&self, time: u32, kin: &Kinematics) -> f32 {
        let level = self.level();
        if kin.speed_terms == SpeedTerms::LegsStagger { (level - self.stagger.share(time)).max(0.0) } else { level }
    }

    /// [A318] Whether a jump the body presses next would go ([`JumpGate`]): a bot's own reckoning sets it before each tick.
    pub fn set_may_jump(&mut self, may: bool) {
        self.jump_gate = JumpGate::of(may);
    }

    /// [A318] The map's walls a jump in the air is held by (`kin.jump_arc`): its walker mesh's rays, kept from the first world on.
    pub fn set_walls(&mut self, walls: Option<Arc<RayTree>>) {
        if self.walls.is_none() {
            self.walls = walls.map(Walls);
        }
    }

    /// The speed level the body is moved at: this life's from a world, else
    /// its profile's, else the nominal 1; times the legs' term.
    pub fn level(&self) -> f32 {
        self.carrier_level().or(self.level).or(self.prior_level).unwrap_or(1.0) * self.legs.unwrap_or(1.0)
    }

    /// How far the body was reckoned to move between the last two worlds
    /// of this life ([`Self::fixed`]); none at a life's first world or
    /// when the world's tick has no reckoning.
    pub fn last_meant(&self) -> Option<f32> {
        self.last_meant
    }

    /// [A318] How far the grid's steps up alone would have taken the reckoning past where the client's walk tick held it, since
    /// the last world (the trail's [`GridExtra::up_m`]): what a world would have put the grid's reckoning
    /// back by. Zero without the grid's walker.
    pub fn held_short_since_fix(&self) -> f32 {
        self.trail.iter().map(|r| r.grid_extra.up_m).sum()
    }

    /// Where the body was reckoned to move between the last two worlds of this life, net ([`Self::last_meant`]'s way's ends).
    pub fn last_meant_net(&self) -> Option<Vec3> {
        self.last_meant_net
    }

    /// The time, ms, between the world of tick `time` and the one before it
    /// of the same life, when that is the last world this track took (an
    /// older world than the last is not used, and has none).
    pub fn gap_of(&self, time: u32) -> Option<u32> {
        self.last_gap.filter(|&(at, _)| at == time).map(|(_, gap)| gap)
    }

    /// The body reckoned on to `time` with the keys it holds (a human's,
    /// between two of its inputs); at most [`PROJECT_MS`] past the last
    /// tick known, as its inputs may have stopped coming.
    pub fn at(&self, time: u32, kin: &Kinematics, grid: Option<&WalkGrid>) -> Option<Estimate> {
        let estimate = *self.estimate.as_ref()?;
        let until = time.min(estimate.time + PROJECT_MS);
        let ticks = until.saturating_sub(estimate.time) / TICK_MS;
        if ticks == 0 {
            return Some(estimate);
        }
        let tick = Tick {
            time: estimate.time + ticks * TICK_MS,
            keys: estimate.keys,
            turn: (0.0, 0.0),
            kick: estimate.kick,
            jump: JumpGate::Open,
            legs_broken: false,
        };
        // A stall holds the keys: only the stagger's edge is an event.
        let event = self.stagger_edge(estimate.time, tick.time);
        Some(advance_with(estimate, self.as_taken(tick, kin), kin, self.level_at(tick.time, kin), self.speed_bonuses, grid, self.walls.as_ref().map(|w| &*w.0), Role::Reckoning, event))
    }

    /// Where the body is, or was last reckoned alive, and in which of its
    /// lives (counted from 1 as the worlds showed them): its feet now while
    /// it lives, else where its last life was reckoned when a world first
    /// showed it dead (that world has no feet for it: the kill feed's spot
    /// of a death the world already shows). None for a body never placed.
    pub fn last_alive(&self) -> Option<(u32, Vec3)> {
        match self.estimate.as_ref() {
            Some(estimate) => Some((self.lives, estimate.feet)),
            None => self.last_alive,
        }
    }

    /// Whether the last world showed the body dead.
    pub fn dead(&self) -> bool {
        self.fix.as_ref().is_some_and(|fix| !fix.alive)
    }

    /// The bot decided the tick at `time`: its keys, the turn as sent (the
    /// pitch's with the part the kick took) and the kick after it.
    pub fn decided(
        &mut self,
        time: u32,
        keys: u32,
        turn: (f32, f32),
        kick: f32,
        kin: &Kinematics,
        grid: Option<&WalkGrid>,
    ) {
        let tick = Tick {
            time,
            keys,
            turn,
            kick,
            jump: self.jump_gate,
            legs_broken: false,
        };
        // [F42] The input's actions word as sent, against the input before: a change of any bit is a selector event.
        let word_changed = self.ticks.back().is_some_and(|before| before.keys != keys);
        self.ticks.push_back(tick);
        while self
            .ticks
            .front()
            .is_some_and(|tick| tick.time + KEPT_MS < time)
        {
            self.ticks.pop_front();
        }
        let level = self.level_at(time, kin);
        let tick = self.as_taken(tick, kin);
        let staggered = self.estimate.is_some_and(|estimate| self.stagger_edge(estimate.time, time));
        // Counted at the decided tick only: a replay goes over the same span again.
        if staggered {
            creep_steps::stagger();
        }
        let event = word_changed || staggered;
        if let Some(estimate) = self.estimate.as_mut() {
            let held;
            (*estimate, held) = advance_held(*estimate, tick, kin, level, self.speed_bonuses, grid, self.walls.as_ref().map(|w| &*w.0), event);
            self.trail.push_back(Reckoned { time, feet: estimate.feet, held, grid_extra: estimate.grid_extra, creep: estimate.creep });
            while self
                .trail
                .front()
                .is_some_and(|r| r.time + KEPT_MS < time)
            {
                self.trail.pop_front();
            }
        }
    }

    /// A world showed the body. An older world than the last is not used.
    /// Returns whether it starts a new life (or the first one).
    pub fn fixed(&mut self, fix: Fix, kin: &Kinematics, grid: Option<&WalkGrid>) -> bool {
        if self.fix.as_ref().is_some_and(|last| last.time >= fix.time) {
            return false;
        }
        // [Gap 5] The hands' sprint refusal the world shows, every body's, held to the next world that shows it over; a world whose
        // gates are not read leaves the hold as it was.
        if let Some(gates) = fix.gates {
            let refusal = gates.refuses_sprint();
            let changed = self.own.world_sprint_refusal(fix.time, refusal);
            if let Some(why) = refusal {
                super::sprint_gates::world_refusals::seen(why, changed);
            }
            // [register #24] The aim the world shows refused (AIM held, the gun not aimed), held to the next world that shows it
            // over; a world without a gun read leaves the hold as it was.
            if kin.aim_gates == AimGates::World
                && let Some(refused) = gates.refuses_aim(fix.keys)
            {
                let changed = self.own.world_aim_refusal(fix.time, refused);
                super::sprint_gates::world_aim_refusals::seen(refused, changed);
                if changed {
                    log::debug!(
                        "{}reckoned body at {} ms: {}",
                        super::nav_log::PREFIX,
                        fix.time,
                        if refused {
                            "AIM held, the gun not aimed: the unaimed class until a world shows it aimed"
                        } else {
                            "the aimed class back (the gun aimed or AIM up)"
                        }
                    );
                }
            }
        }
        let new_life = fix.alive
            && self
                .fix
                .as_ref()
                .is_none_or(|last| !last.alive || last.inserted != fix.inserted);
        let feet = match (fix.alive, fix.feet) {
            (true, Some(feet)) => feet,
            _ => {
                // Where it fell, as near as is known: the reckoning at the
                // world's tick (it was dead by then), else the last world's
                // feet, else the reckoning now.
                if let Some(estimate) = self.estimate.take() {
                    let feet = self
                        .trail
                        .iter()
                        .rev()
                        .find(|r| r.time <= fix.time)
                        .map(|r| r.feet)
                        .or_else(|| self.fix.as_ref().and_then(|last| last.feet))
                        .unwrap_or(estimate.feet);
                    self.last_alive = Some((self.lives, feet));
                }
                self.trail.clear();
                self.level = None;
                self.fix = Some(fix);
                return false;
            }
        };
        self.last_gap = (fix.alive && !new_life)
            .then(|| self.fix.as_ref().filter(|last| last.alive).map(|last| (fix.time, fix.time - last.time)))
            .flatten();
        if new_life {
            self.level = None;
            self.lives += 1;
        }
        // The world's speed with the legs' term taken out: the level is the rest of the factor.
        // [A318] [`LevelRead::Settled`]: only once the keys moving the world's last ticks have settled, by those keys.
        let read_keys = match kin.level_read {
            LevelRead::Any => Some(fix.keys),
            LevelRead::Settled => {
                let n = kin.blend_ticks as usize;
                // [2e] The keys as the client took them (a refused sprint walks).
                let last: Vec<u32> = self
                    .ticks
                    .iter()
                    .rev()
                    .filter(|tick| tick.time < fix.time)
                    .take(n)
                    .map(|tick| self.as_taken(*tick, kin).keys & LEVEL_KEYS)
                    .collect();
                (last.len() == n && last.iter().all(|&k| k == last[0])).then(|| last[0])
            }
        };
        // [2e] A staggered world's speed is not the life's level ([`SpeedTerms::LegsStagger`]).
        let read_keys = read_keys.filter(|_| kin.speed_terms != SpeedTerms::LegsStagger || !self.stagger.on(fix.time));
        if let Some(level) = read_keys.zip(fix.speed).and_then(|(keys, speed)| self.read_level(kin, keys, speed / self.legs.unwrap_or(1.0))) {
            self.level = Some(level);
            // [A331] A reading that picked one of the kit's values: the place's prior for its next lives (the weapon it keeps in
            // hands), instead of the primary's.
            if self.candidates.contains(&level) {
                self.prior_level = Some(level);
            }
        }
        let level = self.level_at(fix.time, kin);
        let reckoned = (!new_life)
            .then(|| {
                self.trail
                    .iter()
                    .find(|r| r.time == fix.time)
                    .map(|r| r.feet)
            })
            .flatten();
        self.last_error = reckoned.map(|reckoned| reckoned.distance_xz(feet));
        // [body physics S3, diagnosis] Each world against the reckoning at its tick: the world's speed and the reckoned one into the
        // same tick, the level, the keys, the error along and across the world's move (bench only, `SRP_BENCH_RECKON_LOG`).
        #[cfg(test)]
        if std::env::var_os("SRP_BENCH_RECKON_LOG").is_some()
            && let (Some(reckoned), Some(before)) = (reckoned, self.trail.iter().find(|r| r.time + TICK_MS == fix.time).map(|r| r.feet))
            && let Some(at) = self.trail.iter().find(|r| r.time == fix.time).map(|r| r.feet)
            && let Some(last) = self.fix.as_ref().and_then(|last| last.feet)
        {
            let moved = Vec3::new(feet.x - last.x, 0.0, feet.z - last.z);
            let len = moved.x.hypot(moved.z);
            let err = Vec3::new(reckoned.x - feet.x, 0.0, reckoned.z - feet.z);
            let (along, across) = if len > 1e-3 {
                ((err.x * moved.x + err.z * moved.z) / len, (err.z * moved.x - err.x * moved.z) / len)
            } else {
                (0.0, 0.0)
            };
            eprintln!(
                "RECKON world {} moved {len:.3} along {along:+.3} across {across:+.3} speed world {:.3} reckoned {:.3} level {:.4} legs {:.3} keys {:#x} client {}",
                fix.time,
                fix.speed.unwrap_or(-1.0),
                at.distance_xz(before) / TICK_S,
                self.level_at(fix.time, kin),
                self.legs.unwrap_or(1.0),
                fix.keys,
                self.estimate.is_some_and(|e| e.client.is_some())
            );
        }
        // The way reckoned from the world before to this one's tick, step
        // by step (a turning body's way is longer than its displacement).
        let before = self
            .fix
            .as_ref()
            .filter(|last| last.alive)
            .and_then(|last| last.feet);
        self.last_meant = reckoned.zip(before).map(|(_, from)| {
            let mut at = from;
            let mut way = 0.0;
            for r in self.trail.iter().filter(|r| r.time <= fix.time) {
                // [A318] Where the client's walk tick held a step short of the grid's, the keys meant the grid's step: a body
                // the client's collision holds at a wall the grid lacks is still meant to move, so the stuck watch sees it.
                way += at.distance_xz(r.feet) + r.grid_extra.way_m;
                at = r.feet;
            }
            way
        });
        self.last_meant_net = reckoned.zip(before).map(|(reckoned, from)| {
            let extra = self.trail.iter().filter(|r| r.time <= fix.time).fold(Vec3::ZERO, |sum, r| sum + r.grid_extra.net);
            reckoned - from + extra
        });
        // The same span's ticks: the trail since the world before (cleared there) up to this world's tick.
        let since = self.fix.as_ref().map_or(0, |last| last.time);
        self.last_interval = self.last_meant.map(|_| {
            let mut interval = Interval::default();
            for r in self.trail.iter().filter(|r| r.time <= fix.time) {
                interval.ticks += 1;
                interval.held_ticks += u32::from(r.held);
            }
            interval.walk_ticks = self
                .ticks
                .iter()
                .filter(|tick| tick.time > since && tick.time <= fix.time && tick.keys & WALK_KEYS != 0)
                .count() as u32;
            interval
        });
        // [fix-lip] Whether the world shows its body standing ([`StandsBy`]): put in the air below, a body held at a rim the grid has
        // no floor for is reckoned on the floor under the drop, and every search after starts there (the combined bench's drop tops).
        let stands = StandsBy::of(&fix, feet, before.filter(|_| !new_life));
        let mut kept = None;
        let node = grid.and_then(|grid| {
            let nearest = || grid.locate(feet, LOCATE_M);
            let under = || grid.locate_within(feet, LOCATE_M, FIX_ABOVE_M).or_else(nearest);
            match kin.fix_floor {
                FixFloor::Nearest => nearest(),
                FixFloor::Under => under(),
                FixFloor::UnderInJump | FixFloor::UnderInAir => {
                    // Its own jump in the air at the world's tick: a decided tick within the jump's air time with the key held.
                    let jumping = self
                        .ticks
                        .iter()
                        .any(|tick| tick.time <= fix.time && tick.time + JUMP_AIR_MS >= fix.time && tick.keys & key::JUMP != 0);
                    #[cfg(test)]
                    if nearest() != under() {
                        counts::fix_floor(jumping);
                    }
                    let column = || column_floor(grid, feet).map(|node| (node, feet.y - grid.position(node).y));
                    if jumping {
                        under()
                    } else if kin.fix_floor == FixFloor::UnderInAir
                        && let Some(by) = stands
                        && let under = column()
                        && under.is_none_or(|(_, under_m)| under_m > grid.body().step)
                    {
                        let under_m = under.map(|(_, under_m)| under_m);
                        // [fix-lip] Standing over no floor of its column (a rim the grid lacks): not in the air, kept at its height.
                        #[cfg(test)]
                        counts::fix_floor_still();
                        kept = Some(StillKept { time: fix.time, feet, by, under_m });
                        nearest()
                    } else if kin.fix_floor == FixFloor::UnderInAir
                        && let column = column().map(|(node, _)| node)
                        && column.is_none_or(|node| feet.y - grid.position(node).y > grid.body().step)
                    {
                        // [FixFloor::UnderInAir] In the air out of its own jump: the floor it comes down on.
                        #[cfg(test)]
                        counts::fix_floor_in_air(column.is_some() && column != nearest());
                        column.or_else(nearest)
                    } else {
                        nearest()
                    }
                }
            }
        });
        self.still_kept = kept;
        // The world has its own tick's keys (PROVEN, `kin`); its velocity
        // is its speed along the way the keys before were taking it.
        let held = fix.keys;
        let before = self
            .ticks
            .iter()
            .rev()
            .find(|tick| tick.time < fix.time)
            .map_or(fix.keys, |tick| self.as_taken(*tick, kin).keys);
        let mut local = kin.target_local_with(before, level, self.speed_bonuses);
        if let Some(speed) = fix.speed.filter(|speed| speed.is_finite()) {
            let now = local[0].hypot(local[1]);
            local = if now > 1e-3 {
                [local[0] / now * speed, local[1] / now * speed]
            } else {
                [speed, 0.0]
            };
        }
        let blend = match kin.fix_blend {
            FixBlend::Measured => Blend::at(local),
            FixBlend::Replayed => self.replayed_blend(fix.time, kin, level).unwrap_or(Blend::at(local)),
        };
        let local = blend.now(kin.blend_ticks);
        let (air_until, air_cap) = self.air_at(fix.time, kin);
        // [Gap 10] The jump the world's selector is in picks the clip ([`super::jump_arc::Clip::of_world`]).
        let world_clip = match fix.jump {
            Some(super::jump_arc::WorldJump::Jumping { kind, .. }) => super::jump_arc::Clip::of_world(kind),
            _ => None,
        };
        let arc = if kin.jump_arc { self.arc_at(fix.time, feet, fix.yaw, world_clip, false).map(Jump::Clip) } else { None };
        // [Gap 10] The world's selector (PROVEN, the exe review of gap 10): the stand jump is entered only by the jump transition,
        // whose test is the client's gate (0x2FBDC0 -> 0x2FC230), by the tick of the input after the press (the key change sets
        // +33Eh at 0x2D8995; saved worlds show it at the press's own tick too, so a tick later is safe); in the normal case it is
        // left only after the landing's
        // substate is finished (0x337330), after the reckoned flight is over. So a world a tick or more after the press that shows
        // the selector out of the jump means the client refused the press, or left the jump early (both legs broken, death): the
        // reckoned jump is dropped. A world before that tick says nothing of it.
        let arc = match (arc, fix.jump) {
            (Some(Jump::Clip(clip)), Some(super::jump_arc::WorldJump::NotJumping)) if clip.pressed_at() + TICK_MS <= fix.time => {
                super::jump_arc::world_jumps::dropped();
                None
            }
            // [Gap 10 (a)] The world's selector before the landing with no reckoned jump: the client took a press the reckoning's
            // gates held back. The jump is the last press at or before the world (saved worlds show the jump at the press's own
            // tick), on the world's clip, where it is by then. In the landing's substate the selector outlasts the reckoned clip
            // (0x337330: a short jump about a step past its first ground step, a sprint jump 400-500 ms past `end_jump`): no miss.
            (
                None,
                Some(super::jump_arc::WorldJump::Jumping {
                    phase: super::jump_arc::JumpPhase::Prepare | super::jump_arc::JumpPhase::Start | super::jump_arc::JumpPhase::ShortStart,
                    ..
                }),
            ) if kin.jump_arc => {
                let started = self.arc_at(fix.time, feet, fix.yaw, world_clip, true).map(Jump::Clip);
                super::jump_arc::world_jumps::unseen(started.is_some());
                started
            }
            (arc, _) => arc,
        };
        let creep_at_fix = match self.world_creep {
            _ if self.leg_damage.at(fix.time) != LegGate::Stand => Creep::Free,
            Some((at, creep)) if at == fix.time => creep,
            _ => Creep::Unknown,
        };
        if creep_at_fix != Creep::Unknown && self.leg_damage.at(fix.time) == LegGate::Stand {
            creep_steps::world();
            // [F42] The state the reckoning had at the world's tick, against the world's: a differing one is a flip by an event
            // the reckoning does not see (a leg's movement value, the weight, the gun's aim or ammo, ...: [`Creep`]).
            creep_steps::said(self.trail.iter().find(|r| r.time == fix.time).map(|r| r.creep), creep_at_fix);
        }
        let mut estimate = Estimate {
            time: fix.time,
            feet,
            velocity: to_world(local, fix.yaw),
            blend,
            yaw: wrap(fix.yaw),
            pitch: fix.pitch,
            // The world has no kick; the bot's own for that tick.
            kick: self
                .ticks
                .iter()
                .find(|tick| tick.time == fix.time)
                .map_or(0.0, |tick| tick.kick),
            keys: held,
            node,
            air_until: if kin.jump_arc { 0 } else { air_until },
            air_cap,
            arc,
            scale: kin.pitch_scale,
            fall: Fall::Ground,
            grid_extra: GridExtra::default(),
            // The client's own controller at the world (exactness, Mamayev Kurgan cases 12 and 14: a body crouched under a beam with
            // the key released and no room to stand stays down; a standing controller pushed out of the beam walks on).
            kept: fix.controller.as_ref().and_then(|saved| {
                let controller = grid?.kept_controller_saved(saved)?;
                Some(KeptBody { feet: controller.feet(), controller, airborne: false })
            }),
            // [A318] The world's keys are input W's (PROVEN): the step before them takes input W-50's keys and the world's yaw
            // less input W's turn. [A325f] Those keys as the client takes them (the legs' gate, [`Self::as_taken`]).
            step: (kin.step_input == StepInput::Previous)
                .then(|| {
                    let keys = self.as_taken(*self.ticks.iter().find(|tick| tick.time + TICK_MS == fix.time)?, kin).keys;
                    let turn = self.ticks.iter().find(|tick| tick.time == fix.time)?.turn.0;
                    Some((keys, wrap(fix.yaw - turn)))
                })
                .flatten(),
            // [F42] The world's selector state is after input W's; the step after the world moves by input W-50's, whose state is
            // the same unless input W's actions word changed, an event that flipped it (then its state before: on site before a
            // run; either before an on-site state, so not known).
            creep: creep_at_fix,
            step_creep: creep_at_fix,
            landing_walk: None,
            client: None,
            client_due: None,
        };
        if kin.step_input == StepInput::Previous
            && estimate.step.is_some()
            && self.ticks.iter().find(|tick| tick.time + TICK_MS == fix.time).is_some_and(|before| before.keys != held)
            && self.leg_damage.at(fix.time) == LegGate::Stand
        {
            estimate.step_creep = match creep_at_fix {
                Creep::Run => Creep::OnSite,
                Creep::OnSite | Creep::Unknown => Creep::Unknown,
                // Not with both legs broken (the test above): kept as it is.
                Creep::Free => Creep::Free,
            };
        }
        // [A318] A world that has the body more than a step over its floor, out of its own jump, has it falling (the client's fall,
        // `client_fall_tick`). A body in the client's jump (`kin.jump_arc`: the arc runs past the old 800 ms air window, a sprint clip
        // 955 ms) is the arc's. A body the world has going down (its own vertical speed) over its floor falls at that speed, a step
        // or less over it too; else at the speed the reckoning had it fall at, else from rest.
        // [fix-lip] A standing body kept at its height ([`StillKept`]) is no fall, whatever floor it is over.
        let world_fall = fix.fall;
        // [body physics S3] The client's body at the world ([`Self::client_at`]): its controller's own fall, not the grid's.
        if let Some(grid) = grid.filter(|grid| grid.has_client_walker()) {
            estimate.client = self.client_at(&fix, feet, (kin, level), grid, (&mut estimate.arc, &mut estimate.client_due));
            if let Some(body) = estimate.client {
                let down = -body.controller().velocity.y;
                estimate.kept = Some(KeptBody { controller: *body.controller(), feet: body.feet(), airborne: false });
                estimate.feet = body.feet();
                estimate.fall = if !body.flying() && down > CLIENT_FALLING_MS { Fall::Falling { speed: down } } else { Fall::Ground };
            }
        }
        if let (Some(grid), Some(node), 0, None, None, None) =
            (grid, node, air_until, estimate.arc, kept, estimate.client)
        {
            let above = feet.y - grid.position(node).y;
            let falls = above > grid.body().step || world_fall.is_some_and(|down| down > 0.0 && above > FIX_FALL_ABOVE_M);
            if falls {
                let speed = match (world_fall, self.estimate.map(|e| e.fall)) {
                    (Some(down), _) => down.max(0.0),
                    (None, Some(Fall::Falling { speed })) => speed,
                    (None, _) => 0.0,
                };
                estimate.fall = Fall::Falling { speed };
            }
        }
        self.trail.clear();
        // The ticks after the world's, again from where the world has it.
        // [F42] The actions word as sent before each replayed tick (the world's own first), for its selector events.
        let mut word = fix.keys;
        for tick in self.ticks.iter().filter(|tick| tick.time > fix.time) {
            let held;
            let event = tick.keys != word || self.stagger_edge(estimate.time, tick.time);
            word = tick.keys;
            (estimate, held) = advance_held(
                estimate,
                self.as_taken(*tick, kin),
                kin,
                self.level_at(tick.time, kin),
                self.speed_bonuses,
                grid,
                self.walls.as_ref().map(|w| &*w.0),
                event,
            );
            self.trail.push_back(Reckoned { time: tick.time, feet: estimate.feet, held, grid_extra: estimate.grid_extra, creep: estimate.creep });
        }
        // A world newer than every decided tick: the body is as it shows.
        self.estimate = Some(estimate);
        self.fix = Some(fix);
        new_life
    }
}

/// [body physics S3] The inputs before a world [`BodyTrack::client_at`] replays the walk blend from: two blends' worth.
const CLIENT_INPUTS_BEFORE: usize = 12;

impl BodyTrack {
    /// [body physics S3] The client's body at the world `fix` (feet `feet`): its controller block with the inputs before the world's
    /// own (`client_body::ClientBody::from_saved`: the walk blend replayed from them, oldest first; each input's yaw is the world's
    /// less the turns sent after it; the world's own input moves the next step, [`client_steps`]), else put down at the feet. A jump
    /// the world shows under way ([`Self::arc_at`]'s clip in `arc`) pressed forward by this body is resumed in it at its step
    /// (`ClientBody::resume_jump`), or left waiting in `due` when the world is the press's own; the clip is dropped. A side or back
    /// one keeps the clip, and the body is none until the clip lands ([`client_walks`]).
    fn client_at(
        &self,
        fix: &Fix,
        feet: Vec3,
        (kin, level): (&Kinematics, f32),
        grid: &WalkGrid,
        (arc, due): (&mut Option<Jump>, &mut Option<ClientPress>),
    ) -> Option<client_body::ClientBody> {
        let taken: Vec<Tick> = self.ticks.iter().filter(|tick| tick.time <= fix.time).map(|tick| self.as_taken(*tick, kin)).collect();
        let legs_broken = taken.last().is_some_and(|tick| tick.time == fix.time && tick.legs_broken);
        let ck = client_body::Kin { level, legs_broken };
        let mut body = match fix.controller.as_ref() {
            Some(saved) => {
                // The world's body is before the step input W - 50 moves ([`client_steps`]): the inputs up to that one, oldest first,
                // each one's yaw the world's less the turns of the inputs after it (input W's own too).
                let mut inputs = Vec::with_capacity(CLIENT_INPUTS_BEFORE);
                let mut yaw = fix.yaw;
                for tick in taken.iter().rev() {
                    if tick.time == fix.time {
                        yaw -= tick.turn.0;
                        continue;
                    }
                    if inputs.len() == CLIENT_INPUTS_BEFORE {
                        break;
                    }
                    inputs.push(client_body::Input { keys: tick.keys, yaw: wrap(yaw) });
                    yaw -= tick.turn.0;
                }
                if inputs.is_empty() {
                    inputs.push(client_body::Input { keys: 0, yaw: wrap(yaw) });
                }
                inputs.reverse();
                client_body::ClientBody::from_saved(saved, &inputs, ck)
            }
            None => put_down(grid, feet, wrap(fix.yaw), level),
        };
        if let Some(Jump::Clip(clip)) = *arc {
            let pressed = clip.pressed_at();
            let press = taken.iter().find(|tick| tick.time == pressed).map(|tick| tick.keys)?;
            if super::jump_arc::Direction::of(press) != super::jump_arc::Direction::Forward {
                return None;
            }
            // The press's speed (the client's player+334h when the jump state starts): [jump start] the reckoned move of the step
            // ending a tick before the press (the decided tick before the press's), not the press tick's own step, which the jump
            // state already holds (`initialize` 0x337040 reads +334h at 0x33705A; the census of 116 traced jumps,
            // `notes-jump-state.md` §8.3: that step gives the traced kind in 116 of 116); else the world's.
            let speed = self
                .reckoned_at(pressed.saturating_sub(TICK_MS))
                .zip(self.reckoned_at(pressed.saturating_sub(2 * TICK_MS)))
                .map(|(at, before)| at.distance_xz(before) / TICK_S)
                .or(fix.speed)
                .unwrap_or(0.0);
            // The flight's first step is the one after the press's own (`client_steps`: the input pressing at P is taken by the step
            // the world at P + 50 is after): at a world W, (W - P) / 50 - 1 of its steps are flown; at the press's own world, none yet,
            // and the press waits for the body's next step.
            let walker = super::client_walker::GridWalker(grid);
            *arc = None;
            match fix.time.saturating_sub(pressed) / TICK_MS {
                0 => *due = Some(ClientPress::of(press)),
                ticks => {
                    let leg = (mapdata::controller::jump::Leg::Left, mapdata::controller::jump::SPRINT_FIRST_AIR_FRAMES[0]);
                    body.resume_jump(&walker, (press, speed), ck, leg, ticks - 1).ok()?;
                }
            }
        }
        Some(body)
    }
}

impl BodyTrack {
    /// [A318] The blend the client's body is in at a world of `time` ([`FixBlend::Replayed`]): the keys of the ticks before it,
    /// one a tick with none missing, played by [`Kinematics::mixer`] from the keys in force the blend's ticks earlier at full
    /// weight (a layer that old has hidden all under it). None when the ticks do not reach that far back.
    fn replayed_blend(&self, time: u32, kin: &Kinematics, level: f32) -> Option<Blend> {
        let n = kin.blend_ticks as usize + 1;
        let before: Vec<&Tick> = self.ticks.iter().rev().filter(|tick| tick.time < time).take(n).collect();
        if before.len() < n || before.windows(2).any(|w| w[0].time != w[1].time + TICK_MS) || before[0].time + TICK_MS != time {
            return None;
        }
        let mut ticks = before.into_iter().rev();
        // [2e] Each tick's keys as the client took them ([`Self::as_taken`]: a refused sprint blends as a walk).
        let mut blend = Blend::at(kin.target_local_with(self.as_taken(*ticks.next()?, kin).keys, level, self.speed_bonuses));
        for tick in ticks {
            blend.tick_mixed(kin.target_local_with(self.as_taken(*tick, kin).keys, level, self.speed_bonuses), kin.blend_ticks, kin.mixer);
        }
        Some(blend)
    }

    /// Until when a jump pressed at or before `time` keeps the body in the
    /// air ([`JUMP_AIR_MS`]); 0 if none does.
    fn air_at(&self, time: u32, kin: &Kinematics) -> (u32, f32) {
        let mut held = false;
        let mut pressed = None;
        // How many ticks forward has been held up to the tick, for the speed at a press.
        let mut forward = 0u32;
        for tick in self.ticks.iter().take_while(|tick| tick.time <= time) {
            let jump = tick.keys & key::JUMP != 0;
            if jump && !held {
                pressed = Some((tick.time, press_cap(kin, tick.keys, forward >= MOVING_TICKS)));
            }
            held = jump;
            forward = if tick.keys & key::FORWARD != 0 { forward + 1 } else { 0 };
        }
        pressed
            .map(|(at, cap)| (at + JUMP_AIR_MS, cap))
            .filter(|&(until, _)| until > time)
            .unwrap_or((0, f32::INFINITY))
    }

    /// [A318] The client's jump a world at `time` with its feet at `feet` and its yaw `yaw` is in ([`Kinematics::jump_arc`]): the last press at
    /// or before it, uncrouched, whose clip has not ended; the press's speed as the ticks show it (forward held long enough for
    /// the walk cap). [Gap 10] `accepted`: the world's selector is in the jump, so the client took the last JUMP hold whatever the
    /// reckoning's own jump gate said. Its gate is level on the key, not an edge (0x2FC230 tests the current actions' JUMP bit), and
    /// the crouch states have no jump test (the crouch tests come first in the still, walk and sprint lists; the crouch lists have
    /// none: the exe review of #1979), so a hold is taken no earlier than its first tick with CROUCH up: that tick starts the jump.
    fn arc_at(&self, time: u32, feet: Vec3, yaw: f32, world: Option<super::jump_arc::Clip>, accepted: bool) -> Option<JumpArc> {
        let mut held = false;
        let mut pressed = None;
        let mut forward = 0u32;
        let mut taken = false;
        for tick in self.ticks.iter().take_while(|tick| tick.time <= time) {
            let jump = tick.keys & key::JUMP != 0;
            let uncrouched = tick.keys & key::CROUCH == 0;
            taken &= jump;
            let starts = if accepted { jump && !taken && uncrouched } else { jump && !held && uncrouched && tick.jump == JumpGate::Open };
            if starts {
                taken = true;
                // [A364 P6] The press's walk: the walk cap along the view once forward was held long enough (a world's body mid-jump
                // shows no walk vector), else at rest.
                let speed = if forward >= MOVING_TICKS { WALK_CAP_MS } else { 0.0 };
                pressed = Some((tick.time, tick.keys, to_world([speed, 0.0], wrap(yaw))));
            }
            held = jump;
            forward = if tick.keys & key::FORWARD != 0 { forward + 1 } else { 0 };
        }
        pressed.and_then(|(at, keys, walk)| JumpArc::seen(at, keys, walk, time, feet, wrap(yaw), world))
    }
}

/// [`advance`], and whether the walk grid held the body on that tick ([`Reckoned::held`]): the keys it moved by meant a move
/// ([`Kinematics::target_local`]) and the reckoning ends the tick at rest, which only a slide stopped short does (a blend from rest
/// toward a move is under way after its first tick).
#[allow(clippy::too_many_arguments)]
fn advance_held(
    at: Estimate,
    tick: Tick,
    kin: &Kinematics,
    level: f32,
    bonuses: SpeedBonuses,
    grid: Option<&WalkGrid>,
    walls: Option<&RayTree>,
    event: bool,
) -> (Estimate, bool) {
    let meant = kin.target_local_with(at.step_by(kin).0, level, bonuses);
    let next = advance_with(at, tick, kin, level, bonuses, grid, walls, Role::Reckoning, event);
    let held = grid.is_some() && meant[0].hypot(meant[1]) > 1e-3 && next.velocity == [0.0, 0.0];
    (next, held)
}

/// The body at the next decided tick: moved by the keys it held (a tick
/// missed between two decided ones, a stall, held the same keys), then the
/// tick's turn and keys taken. In the air ([`Estimate::air_until`]), a step
/// a ledge stops that walks into a floor its floor jumps to gets up on it. `event`: the tick's input is a selector event the
/// reckoning sees (its actions word changed, or the stagger started or ended since the last tick: [`Creep`]).
#[allow(clippy::too_many_arguments)] // the body's step: the track's own inputs, passed apart so the forecasts can leave each out
fn advance(
    at: Estimate,
    tick: Tick,
    kin: &Kinematics,
    level: f32,
    grid: Option<&WalkGrid>,
    walls: Option<&RayTree>,
    role: Role,
    event: bool,
) -> Estimate {
    advance_with(at, tick, kin, level, SpeedBonuses::default(), grid, walls, role, event)
}

#[allow(clippy::too_many_arguments)]
fn advance_with(
    at: Estimate,
    tick: Tick,
    kin: &Kinematics,
    level: f32,
    bonuses: SpeedBonuses,
    grid: Option<&WalkGrid>,
    walls: Option<&RayTree>,
    role: Role,
    event: bool,
) -> Estimate {
    let steps = (tick.time.saturating_sub(at.time) / TICK_MS).max(1);
    let (at, started, client_walker) = advance_move(at, steps, tick.legs_broken, kin, level, bonuses, grid, walls, role);
    advance_finish(at, tick, steps, kin, level, grid, role, event, started, client_walker)
}

/// First phase of [`advance`]: steps the body forward by `steps` ticks using its already-held input
/// `(at.keys, at.yaw)` (independent of the incoming tick's `keys` and `turn`). Returns the moved
/// estimate, its starting feet, and whether the client walker moved it.
#[allow(clippy::too_many_arguments)]
fn advance_move(
    mut at: Estimate,
    steps: u32,
    legs_broken: bool,
    kin: &Kinematics,
    level: f32,
    bonuses: SpeedBonuses,
    grid: Option<&WalkGrid>,
    walls: Option<&RayTree>,
    role: Role,
) -> (Estimate, Vec3, bool) {
    let falls = role.steps_as_reckoning();
    at.grid_extra = GridExtra::default();
    // [A364] The body's last horizontal move, the client's player+334h: what a jump pressed now reads for its kind and its carry.
    let started = at.feet;
    // [body physics S3] The client's body moves these steps ([`client_steps`]); the lattice's steps below then run none.
    let client_walker = client_walks(&at, role, grid);
    let lattice_steps = match client_walker {
        Some(grid) => {
            client_steps(&mut at, legs_broken, level, grid, steps, role);
            0
        }
        None => steps,
    };
    for step in 1..=lattice_steps {
        // [A318] [`StepInput::Previous`]: the held-back input moves the first step only; a stall's further steps (no input
        // decided between) move with the newest input, as the client holds it.
        let (step_keys, step_yaw) = if step == 1 { at.step_by(kin) } else { (at.keys, at.yaw) };
        // [F42] Both legs broken: the move keys move the body in the crouch run state only ([`Creep`]).
        let creep = if step == 1 && kin.step_input == StepInput::Previous { at.step_creep } else { at.creep };
        if legs_broken && role != Role::Press {
            creep_steps::step(creep);
        }
        let target = if legs_broken {
            creep.target(kin.target_local_with(step_keys, level, bonuses))
        } else {
            kin.target_local_with(step_keys, level, bonuses)
        };
        // [landing walk] The step after a flown jump's landing walks at the jump's travel, its input aside ([`Estimate::landing_walk`]).
        let target = match at.landing_walk.take() {
            Some(travel) => [travel, 0.0],
            None => target,
        };
        // [A318] A falling body moves across from its floor; its height is played after the step.
        let top = at.feet.y;
        if let (Some(grid), Fall::Falling { .. }, Some(node), None) = (grid, at.fall, at.node, at.arc) {
            at.feet.y = grid.position(node).y;
        }
        let local = at.blend.tick_mixed(target, kin.blend_ticks, kin.mixer);
        // [A318] The client's jump: the clip's arc moves the body, the blend ticks on under it so the landing resumes from the
        // client's mix (fx-zones' `kin.mixer`).
        // [A388 step 3] The client's own flight: its next step's feet; at its landing step the controller it left is the body's kept
        // one, on the ground or falling on from there (`fall_step`, the client's fall).
        if let (Some(Jump::Flown(mut flown)), Some(grid), Some(node)) = (at.arc, grid, at.node) {
            // [press forecast] A flight the press forecast steps is on its clock, whoever pressed it.
            if role == Role::Press {
                flown.clock = kept_clock::Of::Press;
            }
            let Some(out) = flown.step(grid, step_yaw, at.keys, at.yaw) else {
                // No walker any more (no grid change does that within a match): the jump is over where it is.
                at.arc = None;
                continue;
            };
            match out {
                FlownStep::Air(feet) => {
                    at.velocity = [(feet.x - at.feet.x) / TICK_S, (feet.z - at.feet.z) / TICK_S];
                    at.feet = feet;
                    at.arc = Some(Jump::Flown(flown));
                }
                FlownStep::Last { feet, landed, after, vertical, travel } => {
                    at.velocity = [(feet.x - at.feet.x) / TICK_S, (feet.z - at.feet.z) / TICK_S];
                    at.arc = None;
                    at.kept = Some(after);
                    // The ground walk after the landing resumes from the jump's own travel, straight ahead, not from the blend
                    // the keys held through the flight would have reached (the walk cap): the client's walk in the jump is the
                    // clip's, and its walk after `end_jump` blends from it. Recorded (exactness, `landing-walk-check-v2`):
                    // 10 of 10 short landings with the keys let go run the travel (0.83 m/s from a slow press) down to rest
                    // in 6 steps, and with forward held the walk rises from it to the cap over 6 steps; after a sprint landing
                    // it is at the cap, the travel there. The step after the landing still walks at the travel, whatever its input
                    // (the landing substate; 17 of 17 recorded short landings), so the keys' blend starts a step later.
                    if matches!(role, Role::Reckoning | Role::Press) {
                        let [a, l] = at.blend.now(kin.blend_ticks);
                        flown_jumps::landing_walk(role == Role::Press, a.hypot(l), travel);
                    }
                    at.blend = Blend::at([travel, 0.0]);
                    at.landing_walk = Some(travel);
                    let under = grid.locate(feet, LOCATE_M).or(Some(node));
                    // The press forecast's flights are not the reckoning's count (a stop forecast stepping a flight it was handed
                    // counts as before).
                    let counted = role != Role::Press;
                    if landed {
                        if counted {
                            flown_jumps::count(flown_jumps::Kind::Landed);
                        }
                        at.feet = feet;
                        at.node = under;
                        at.fall = Fall::Ground;
                    } else {
                        if counted {
                            flown_jumps::count(flown_jumps::Kind::Falling);
                        }
                        // Falling on: onto the floor under the feet open above them, from where the flight left it.
                        let floor = under_edge(grid, feet, feet.y, feet.y).or(under);
                        at.feet = feet;
                        at.node = floor;
                        at.fall = Fall::Falling { speed: (-vertical).max(0.0) };
                        // [press forecast] The press forecast follows the controller down ([`press_forecast`]); the reckoning
                        // falls by its own rule.
                        at.kept = (role == Role::Press).then_some(after);
                    }
                }
            }
            continue;
        }
        if let (Some(Jump::Clip(mut arc)), Some(grid), Some(node)) = (at.arc, grid, at.node) {
            let out = arc.step(grid, walls, at.feet, step_yaw, step_keys, at.time + step * TICK_MS);
            at.arc = Some(Jump::Clip(arc));
            match out {
                ArcStep::Ground(travel) => {
                    let to = Vec3::new(at.feet.x + travel[0], at.feet.y, at.feet.z + travel[1]);
                    let offs = WalkOffs::of(kin.walk_off_landing, travel[0].hypot(travel[1]) / TICK_S);
                    let (next, feet, _) = slide_edge(kin, grid, node, at.feet, to, offs);
                    at.velocity = [(feet.x - at.feet.x) / TICK_S, (feet.z - at.feet.z) / TICK_S];
                    at.node = Some(next);
                    at.feet = feet;
                }
                ArcStep::Air(feet) => {
                    at.velocity = [(feet.x - at.feet.x) / TICK_S, (feet.z - at.feet.z) / TICK_S];
                    at.feet = feet;
                }
                ArcStep::Landed(feet, landed) => {
                    at.velocity = [(feet.x - at.feet.x) / TICK_S, (feet.z - at.feet.z) / TICK_S];
                    at.feet = feet;
                    at.node = landed.or_else(|| grid.locate(feet, LOCATE_M)).or(Some(node));
                    at.arc = None;
                    at.fall = Fall::Ground;
                }
            }
            continue;
        }
        // [A318] The client's step cap (`max_speed` 0x2DC010 in 0x2D9060) on the blend's speed; not in a jump. [A364 P10] Its sprint
        // flag is one input AHEAD of the walk vector: the step ending at t moves by the input stamped t-50 but its flag follows the
        // input stamped t (99.5 % of 220,994 traced steps, 98.4 % at t-50: `docs/notes/sprint_state.md`), so the cap is the newest
        // input's (`at.keys`), the move the held-back one's.
        let jumping = at.time + step * TICK_MS <= at.air_until;
        let local = if jumping { local } else { kin.speed_cap.capped(local, at.keys, level) };
        at.velocity = to_world(local, step_yaw);
        let to = Vec3::new(
            at.feet.x + at.velocity[0] * TICK_S,
            at.feet.y,
            at.feet.z + at.velocity[1] * TICK_S,
        );
        match (grid, at.node) {
            (Some(grid), Some(node)) => {
                let offs = WalkOffs::of(kin.walk_off_landing, at.velocity[0].hypot(at.velocity[1]));
                let (mut node, mut feet, mut stopped) = slide_edge(kin, grid, node, at.feet, to, offs);
                // [A304] On the ground, a step over a slope covers its grade's cosine of the run ([`SlopeSpeed`]).
                let in_air = at.time + step * TICK_MS <= at.air_until;
                let ramp_deg = grid
                    .ramp_slope_deg(node)
                    .or_else(|| at.node.and_then(|start| grid.ramp_slope_deg(start)))
                    .filter(|&deg| deg >= kin.ramp_min_deg);
                let share =
                    if in_air { 1.0 } else { kin.slope_speed.share(at.feet.distance_xz(feet), feet.y - at.feet.y, ramp_deg) };
                // [A388 step 2] The kept controller's step left the ground ([`KeptStep::airborne`]).
                let mut airborne = false;
                let client = match (in_air, at.fall) {
                    // [A364 P9] Every ground step by the body's kept controller. [A388 step 2b] The lip guard's stop forecast's too:
                    // its body is the reckoning's, so it leaves an edge where the reckoned body does. [press forecast] The press
                    // forecast's too.
                    (false, Fall::Ground) => {
                        let by = Vec3::new(to.x - at.feet.x, 0.0, to.z - at.feet.z);
                        kept_step(grid, &mut at.kept, at.feet, by, crouch_input(step_keys, legs_broken), Kinematics::sprint_state(at.keys), role.clock()).map(|step| {
                            airborne = step.airborne;
                            step.to
                        })
                    }
                    _ => None,
                };
                #[cfg(test)]
                {
                    if role == Role::Reckoning && !in_air && matches!(at.fall, Fall::Ground) {
                        client_steps::ground();
                    }
                    if client.is_some() && role != Role::Press {
                        client_steps::count();
                    }
                }
                if let Some(target) = client {
                    // The grid's step alone (its slide, its slope share) for the stuck watch's meaning.
                    let grid_feet = if share < 1.0 {
                        let short = Vec3::new(
                            at.feet.x + (to.x - at.feet.x) * share,
                            at.feet.y,
                            at.feet.z + (to.z - at.feet.z) * share,
                        );
                        slide_edge(kin, grid, at.node.unwrap_or(node), at.feet, short, offs).1
                    } else {
                        feet
                    };
                    (node, feet, stopped) = slide_edge(kin, grid, at.node.unwrap_or(node), at.feet, target, offs);
                    let net = Vec3::new(grid_feet.x - feet.x, 0.0, grid_feet.z - feet.z);
                    let short = at.feet.distance_xz(grid_feet) - at.feet.distance_xz(feet);
                    at.grid_extra.way_m += short;
                    if grid_feet.y - at.feet.y > STEP_UP_RISE_M {
                        at.grid_extra.up_m += short;
                    }
                    at.grid_extra.net = at.grid_extra.net + net;
                    #[cfg(test)]
                    if feet.distance_xz(grid_feet) > 1e-3 {
                        client_steps::moved();
                    }
                } else if share < 1.0 {
                    let short = Vec3::new(
                        at.feet.x + (to.x - at.feet.x) * share,
                        at.feet.y,
                        at.feet.z + (to.z - at.feet.z) * share,
                    );
                    (node, feet, stopped) = slide_edge(kin, grid, at.node.unwrap_or(node), at.feet, short, offs);
                }
                // [A388 step 2] [`Edge::Controller`]: where the kept controller leaves the ground, so does the body: on the floor it
                // falls onto at the controller's feet, and [`fall_step`] plays the client's fall from the top (not held by the grid to
                // [`SUPPORT_M`] past its floor's centre, where the client's capsule has already rolled off the walker's rim: falls
                // report R4, 66 of 110 notes, a median 0.26 m / 0.3 s). The controller is set anew after the fall.
                let mut left = false;
                let off = client.filter(|_| airborne && kin.edge == Edge::Controller).map(|target| kept_off_ground(grid, target, top));
                if let (Role::Reckoning, Some(off)) = (role, off) {
                    kept_edges::count(off);
                }
                if let Some(KeptOff::Left(down, at_down)) = off {
                    (node, feet, stopped, left) = (down, at_down, false, true);
                    at.kept = None;
                }
                if in_air
                    && feet.distance_xz(to) > 1e-3
                    && let Some(up) = jumped_to(grid, node, feet, to)
                    && grid.position(up).y - grid.position(node).y <= at.air_cap
                {
                    node = up;
                    feet = grid.position(up);
                    stopped = false;
                    at.air_until = 0;
                }
                // [A366] A step the grid takes onto a floor more than a step under the body, where the client's walker (the map's
                // walker triangles) still has ground within a step under its feet, is no fall: the grid has no floor in that cell
                // (eroded by a beam or a rail over it) and the next one down is under the ground (School's sealed void 6 m below,
                // `nav-builder-20261112/A366-root-cause.md`). The body stays on the walker's ground with its last floor.
                if role.steps_as_reckoning()
                    && !in_air
                    && !left
                    && matches!(at.fall, Fall::Ground)
                    && top - feet.y > grid.body().step
                    && let Some(ground) = grid.walker_ground_below(to, top + WALKER_GROUND_OVER_M, WALKER_GROUND_OVER_M + grid.body().step)
                {
                    #[cfg(test)]
                    if role == Role::Reckoning {
                        walker_holds::held();
                    }
                    // Where the walk asked to go, on the ground (the grid's slide put it on the lower floor's cell).
                    feet = Vec3::new(to.x, ground, to.z);
                    node = at.node.unwrap_or(node);
                    stopped = false;
                }
                at.node = Some(node);
                at.feet = feet;
                if stopped {
                    at.velocity = [0.0, 0.0];
                }
                at.fall = if falls && !in_air { fall_step(at.fall, top, &mut at.feet, grid.body().step) } else { Fall::Ground };
            }
            _ => at.feet = to,
        }
    }
    (at, started, client_walker.is_some())
}

/// Second phase of [`advance`]: applies the incoming tick's jump press and input (`keys`, `turn`, `time`).
#[allow(clippy::too_many_arguments)]
fn advance_finish(
    mut at: Estimate,
    tick: Tick,
    steps: u32,
    kin: &Kinematics,
    level: f32,
    grid: Option<&WalkGrid>,
    role: Role,
    event: bool,
    started: Vec3,
    client_walker: bool,
) -> Estimate {
    if kin.jump_arc {
        // [A318] A press starts the client's jump when it may (`on_ground` 0x7EF90: standing, uncrouched, not falling; none under
        // way). [A390] Uncrouched is the capsule, not the key: a body let go of the key where it has no room to stand stays
        // crouched (the stand test 0x7F7B0 fails), and so does a body on a floor a standing capsule does not fit.
        if tick.keys & key::JUMP != 0
            && at.keys & key::JUMP == 0
            && tick.keys & key::CROUCH == 0
            && !capsule_crouched(&at, grid)
            && tick.jump == JumpGate::Open
            && !at.in_jump()
            && at.fall == Fall::Ground
            && {
                if at.node.is_none()
                    && let Some(grid) = grid
                {
                    at.node = grid.locate(at.feet, LOCATE_M);
                }
                at.node.is_some()
            }
        {
            // [A364] The kind (a sprint jump from the walk cap up) and a short jump's carry read the body's last MOVE (player+334h,
            // `docs/notes/turning_and_jumps.md`), not the speed its keys asked for: a body pushing into a face moves short of its
            // keys, and the client then gives it the short jump (a 1.2 m pit wall pressed at the face: the sprint clip would clear
            // it, the short one does not).
            let span = (steps * TICK_MS) as f32 / 1000.0;
            let moved = [(at.feet.x - started.x) / span, (at.feet.z - started.z) / span];
            // [body physics S3] The client's body flies a forward press itself: after its next step, which takes this input
            // ([`client_steps`], one input behind the ticks); a side or back one goes to the clip below, and the body is put down
            // anew where the clip lands ([`client_walks`]).
            if client_walker && at.client.is_some() {
                if super::jump_arc::Direction::of(tick.keys) == super::jump_arc::Direction::Forward {
                    at.client_due = Some(ClientPress::of(tick.keys));
                    return finish(at, tick, kin, event);
                }
                at.client = None;
            }
            // [A388 step 3] A forward press of the reckoning is flown by the client's own jump ([`JumpFlight::Controller`]); a side
            // or back one, the stop forecasts' and a grid with no walker keep the clip.
            let flown = match (kin.jump_flight, role, grid) {
                (JumpFlight::Controller, Role::Reckoning | Role::Press, Some(grid)) => {
                    FlownJump::pressed(grid, at.kept, at.feet, tick.keys, moved[0].hypot(moved[1]), level, role.clock())
                }
                _ => None,
            };
            at.arc = Some(match flown {
                Some(flown) => Jump::Flown(flown),
                None => Jump::Clip(JumpArc::pressed(tick.time, tick.keys, moved, at.feet, at.yaw)),
            });
        }
    } else if tick.keys & key::JUMP != 0 && at.keys & key::JUMP == 0 {
        at.air_until = tick.time + JUMP_AIR_MS;
        at.air_cap = press_cap(kin, tick.keys, at.velocity[0].hypot(at.velocity[1]) >= WALK_CAP_MS);
    } else if tick.time > at.air_until {
        at.air_until = 0;
    }
    finish(at, tick, kin, event)
}

/// The end of [`advance`]: the tick's input taken (its turn, keys and selector state) after its steps.
fn finish(mut at: Estimate, tick: Tick, kin: &Kinematics, event: bool) -> Estimate {
    at.step = (kin.step_input == StepInput::Previous).then_some((at.keys, at.yaw));
    // [F42] The new input's selector tick: a change of the key word or the stagger's edge is an event ([`Creep`]).
    let creep = at.creep.next(tick.keys, event, tick.legs_broken);
    at.step_creep = if kin.step_input == StepInput::Previous { at.creep } else { creep };
    at.creep = creep;
    at.yaw = wrap(at.yaw + tick.turn.0);
    at.pitch = (at.pitch + tick.turn.1).clamp(-MAX_PITCH, MAX_PITCH);
    at.kick = tick.kick;
    at.keys = tick.keys;
    at.time = tick.time;
    at
}

/// [body physics S3] A body not in a jump counts as falling ([`Fall::Falling`], for the decisions that read it) while its controller
/// goes down faster than this, m/s: `on_ground_max_vertical_speed` (2.0, `controller::tick::Settings::LIVE`), past which `step_down`
/// no longer snaps a body down, so a walk down a slope or a stair is no fall. The bench stand-in's rule (S2).
const CLIENT_FALLING_MS: f32 = 2.0;

/// [body physics S3] The client's body put down at `feet` (no controller block to start from: a world without one, after a clip's
/// landing): standing ([`client_body::ClientBody::placed`]), or crouched where the grid's floor leaves a standing capsule no room
/// (`WalkGrid::can_stand`: the client's body there is crouched, its block's `capsule_crouch` with `can_stand` false, as the
/// reckoning's controller started crouched there before S3).
fn put_down(grid: &WalkGrid, feet: Vec3, yaw: f32, level: f32) -> client_body::ClientBody {
    if !grid.locate(feet, LOCATE_M).is_some_and(|node| !grid.can_stand(node)) {
        return client_body::ClientBody::placed(feet, yaw);
    }
    let crouched = Saved {
        feet: feet + Vec3::new(0.0, client_body::PUT_OVER_M, 0.0),
        jumping: false,
        input_crouch: false,
        logic_crouch: true,
        capsule_crouch: true,
        can_stand: false,
        colliding_with_player: false,
        velocity: Vec3::new(0.0, -0.01, 0.0),
        support_normal: Vec3::new(0.0, 1.0, 0.0),
        ceiling_normal: Vec3::new(0.0, -1.0, 0.0),
        ceiling_slide: Vec3::ZERO,
    };
    client_body::ClientBody::from_saved(&crouched, &[client_body::Input { keys: 0, yaw }], client_body::Kin { level, legs_broken: false })
}

/// [body physics S3] The grid whose client walker moves `at` by the client's body ([`client_steps`]): for the reckoning and the
/// stop forecasts, and the press forecast from a body that has one, on a grid with the client's walker, while no clip is flying (a
/// side or back jump: the clip's, then a body put down anew).
fn client_walks<'g>(at: &Estimate, role: Role, grid: Option<&'g WalkGrid>) -> Option<&'g WalkGrid> {
    let steps_it = match role {
        Role::Reckoning | Role::Forecast => true,
        // [body physics S4] The press forecast plays the client's body when the estimate it forecasts from has one (the reckoning's).
        Role::Press => at.client.is_some(),
    };
    grid.filter(|grid| steps_it && at.arc.is_none() && grid.has_client_walker())
}

/// [body physics S3] `steps` steps of the client's body (`client_body::ClientBody::tick` on the grid's client walker): the controller
/// owns the feet. Its input stream runs one input behind the estimate's ticks, as a world shows the body: a world at W carries the
/// body before the step that input W - 50 moves (the client's walk tick moves the step ending at t by input t - 50; the bench's
/// stand-in records its world before its tick's movement; the reckoning before S3 took input W - 50 for the step after a world,
/// [`StepInput::Previous`]). So each step takes the estimate's last input (its keys as taken and its yaw after its turn), and a stall's
/// further steps the same, as the client holds an input. A forward press waiting ([`Estimate::client_due`]) is taken after these
/// steps, at the move of the step before them ([jump start]: player+334h as the jump state reads it, the step ending a tick before
/// the press; the press tick's own step, these steps' first, is the jump state's already: `initialize` 0x337040 at 0x33705A, the
/// census of 116 traced jumps in `notes-jump-state.md` §8.3).
/// The feet. A body without one yet is put down at the feet ([`client_body::ClientBody::placed`]). The rest of the estimate is read off
/// it: the feet, the last step's move, the floor `locate` names, a fall ([`CLIENT_FALLING_MS`]), and for the press forecast (S4) its
/// controller as the kept one and its move as the blend.
fn client_steps(at: &mut Estimate, legs_broken: bool, level: f32, grid: &WalkGrid, steps: u32, role: Role) {
    // [bot CPU] Enable exact bit-for-bit sweep memoization for Reckoning, Press, and Forecast steps
    // (nested holds are reference-counted in `sweep_memo::On`): Reckoning's `k = 0` hits right after
    // `lip_guard`, and the six sprint `press_forecast` variants share their identical prefix sweeps.
    let _sweep_memo = mapdata::controller::sweep_memo::On::new();
    let timer = kept_clock::Timer::start();
    let mut body = match at.client {
        Some(body) => body,
        None => {
            kept_clock::anew(role.clock());
            put_down(grid, at.feet, at.yaw, level)
        }
    };
    let walker = super::client_walker::GridWalker(grid);
    let ck = client_body::Kin { level, legs_broken };
    let now = client_body::Input { keys: at.keys, yaw: at.yaw };
    // [jump start] The move of the step before these: a waiting press's speed.
    let press_move = at.velocity[0].hypot(at.velocity[1]);
    let mut before = at.feet;
    let mut last = None;
    for _ in 0..steps {
        before = body.feet();
        last = Some(body.tick(&walker, ck, now));
    }
    let Some(t) = last else { return };
    at.feet = t.feet;
    at.velocity = [(t.feet.x - before.x) / TICK_S, (t.feet.z - before.z) / TICK_S];
    if let Some(ClientPress { keys, leg, first_air_frame }) = at.client_due.take()
        && body.press_forward(keys, press_move, ck, leg, first_air_frame).is_ok()
        && role == Role::Reckoning
    {
        flown_jumps::count(if client_body::sprints(keys) { flown_jumps::Kind::Sprint } else { flown_jumps::Kind::Short });
    }
    timer.stop(role.clock());
    // Defer `grid.locate` when callers do not read `at.node`:
    // - `Reckoning`: always locate (world estimates expose `node`).
    // - `Press`: only `at.node.is_some()` is ever read (jump gate), so skip once `Some`.
    // - `Forecast`: `stop_path` never reads `at.node`, and `stays_up_step_ok` locates lazily only when `speed > 0.3 && margin > 0`.
    match role {
        Role::Reckoning => at.node = grid.locate(t.feet, LOCATE_M).or(at.node),
        Role::Press => {
            if at.node.is_none() {
                at.node = grid.locate(t.feet, LOCATE_M);
            }
        }
        Role::Forecast => {}
    }
    let down = -body.controller().velocity.y;
    at.fall = if !t.in_jump && !body.flying() && down > CLIENT_FALLING_MS { Fall::Falling { speed: down } } else { Fall::Ground };
    at.kept = Some(KeptBody { controller: *body.controller(), feet: t.feet, airborne: t.airborne });
    let [fx, fz] = super::kin::forward(now.yaw);
    at.blend = Blend::at([at.velocity[0] * fx + at.velocity[1] * fz, -at.velocity[0] * fz + at.velocity[1] * fx]);
    at.landing_walk = None;
    at.air_until = 0;
    at.client = Some(body);
}

/// [A390] Whether the reckoned body's capsule is crouched with the key up: its kept controller's own state
/// ([`KeptBody`]), else a floor a standing capsule does not fit under (`WalkGrid::can_stand` false: the client's standing
/// body cannot be there, `crouch_logic.md`). `on_ground` 0x7EF90 is false for a crouched capsule: no jump starts.
fn capsule_crouched(at: &Estimate, grid: Option<&WalkGrid>) -> bool {
    match at.kept {
        Some(kept) => kept.controller.crouched,
        None => at.node.zip(grid).is_some_and(|(node, grid)| !grid.can_stand(node)),
    }
}

/// [A318] One step of the reckoned body's height over a drop, the client's fall ([`client_fall_tick`]), `feet` on its floor after
/// the step and `top` the height it had before: falling, it goes down by the client's tick until it is on the floor; on the ground,
/// a floor more than `step` under where it was starts the fall from there, from rest (the capsule finds no ground within its step:
/// the edge tick is the fall's first).
fn fall_step(fall: Fall, top: f32, feet: &mut Vec3, step: f32) -> Fall {
    let floor = feet.y;
    let speed = match fall {
        Fall::Falling { speed } => speed,
        Fall::Ground if top - floor > step => 0.0,
        Fall::Ground => return Fall::Ground,
    };
    let (after, down) = client_fall_tick(speed);
    let y = top - down;
    if y <= floor {
        Fall::Ground
    } else {
        feet.y = y;
        Fall::Falling { speed: after }
    }
}

/// [A318] How far over its floor a world's body going down must be to be taken as falling: a floor's height is
/// its cell centre's, a few centimetres off the feet on a walkable slope's cell (LIKELY, as `FIX_ABOVE_M`).
const FIX_FALL_ABOVE_M: f32 = 0.05;

/// [A318] The live client's controller settings (`startup.cfg`): the client fall's slow start.
pub(super) const CLIENT: mapdata::controller::tick::Settings = mapdata::controller::tick::Settings::LIVE;

/// [A318] One tick of the client's airborne capsule falling at `speed` (m/s down at the tick's start): its speed after the tick and
/// how far it goes down in it. `step_down` 0x7E1B0 (PROVEN, port `mapdata::controller::tick`): slow while the speed at the tick's
/// start is under `on_ground_max_vertical_speed` (2.0 m/s, `startup.cfg`, port tick.rs:267-269), then down by
/// `additional_down_speed` (0.05 m); else by the speed at its start (`(v + a dt).y * tick`, `a` the slope's slide: none in the air,
/// tick.rs:357-359); `g * tick` goes into the speed after the move (`fall_params.gravity`, tick.rs:924-926). From rest: 5 slow ticks,
/// then 2.45, 2.94 m/s (fx-gear-2's probe). The reckoning's fall ([`fall_step`]), the jump arc's fall after its clip and the bench
/// stand-in's fall play it.
pub(crate) fn client_fall_tick(speed: f32) -> (f32, f32) {
    let down = if speed < CLIENT.on_ground_max_vertical_speed { CLIENT.additional_down_speed } else { speed * TICK_S };
    (speed + GRAVITY * TICK_S, down)
}

/// The reckoned body's slide with its edge ([`Kinematics::edge`]): held to [`SUPPORT_M`] past its floor's centre, and with
/// [`Edge::ClientWalksOff`] the client's walk off an open side ([`walk_off_open`]).
fn slide_edge(kin: &Kinematics, grid: &WalkGrid, node: NodeId, from: Vec3, to: Vec3, offs: WalkOffs) -> (NodeId, Vec3, bool) {
    match kin.edge {
        // [A388 step 2] With [`Edge::Controller`] the grid still holds the feet on its floors; the body leaves them where its kept
        // controller leaves the ground (`advance`).
        Edge::Controller => slide_supported_by(grid, node, from, to, f32::INFINITY, SUPPORT_M, offs, Bridges::of(kin), kin.wall_slide),
        Edge::ClientWalksOff => {
            let slid = slide_supported_by(grid, node, from, to, f32::INFINITY, SUPPORT_M, offs, Bridges::of(kin), kin.wall_slide);
            walk_off_open(grid, slid.0, slid.1, to).map_or(slid, |(node, feet)| (node, feet, false))
        }
    }
}

/// [`Edge::ClientWalksOff`]: a body the slide stopped short of `to` (on `node`, at `feet`) at an open side of its floor
/// ([`WalkGrid::open_toward`]: no link that way, no floor of its level beside, no wall) goes on as the client's capsule: to `to`
/// while a floor of its level within [`SUPPORT_M`] still holds it, else straight down onto the highest floor under `to` open above the
/// edge ([`under_edge`]). `None` at a side that is not open (a wall, a grid without the table) and over no floor (held at the edge
/// until a world shows where the body is). The stand-in's `past_edge`, with the grid's table for its ray against the walker's
/// triangles.
fn walk_off_open(grid: &WalkGrid, node: NodeId, feet: Vec3, to: Vec3) -> Option<(NodeId, Vec3)> {
    if feet.distance_xz(to) <= 1e-3 || grid.open_toward(node, to.x - feet.x, to.z - feet.z) != Some(true) {
        return None;
    }
    let (base, step) = (grid.position(node).y, grid.body().step);
    let held = std::iter::once(node)
        .chain(grid.links(node).filter(|(_, kind)| !kind.is_leap()).map(|(next, _)| next))
        .filter(|&n| (grid.position(n).y - base).abs() <= step && grid.position(n).distance_xz(to) <= SUPPORT_M)
        .min_by(|&a, &b| grid.position(a).distance_xz(to).total_cmp(&grid.position(b).distance_xz(to)));
    let moved = match held {
        Some(n) => Some((n, Vec3::new(to.x, grid.position(n).y, to.z))),
        None => under_edge(grid, to, base, base - step).map(|n| (n, Vec3::new(to.x, grid.position(n).y, to.z))),
    };
    #[cfg(test)]
    open_walks::count(match (held, moved) {
        (Some(_), _) => open_walks::Kind::Held,
        (None, Some(_)) => open_walks::Kind::Down,
        (None, None) => open_walks::Kind::NoFloor,
    });
    moved
}

/// The model's walks off open sides ([`walk_off_open`]), the reckoning's and the stop forecasts' alike, for the bench.
#[cfg(test)]
pub(crate) mod open_walks {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

    /// How a walk off an open side went.
    #[derive(Clone, Copy)]
    pub(crate) enum Kind {
        /// On, held by a floor of its level.
        Held,
        /// Down onto the floor under it.
        Down,
        /// No floor under it: held at the edge.
        NoFloor,
    }

    static COUNTS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

    pub(crate) fn count(kind: Kind) {
        COUNTS[kind as usize].fetch_add(1, Relaxed);
    }

    /// Held, down, no floor.
    pub(crate) fn counts() -> Vec<u64> {
        COUNTS.iter().map(|c| c.load(Relaxed)).collect()
    }
}

/// A move from `from` (on `node`) toward `to` over the grid, in steps of
/// at most half a cell: each step goes to a floor linked to the one it is
/// on, or along one axis only (a body slides along a wall), or not at all.
/// Returns the floor, the feet, and whether the move was stopped before
/// it got anywhere.
pub fn slide(grid: &WalkGrid, node: NodeId, from: Vec3, to: Vec3) -> (NodeId, Vec3, bool) {
    slide_up_to(grid, node, from, to, f32::INFINITY, Bridges::Leap)
}

/// [`slide`] with no step up a walk link higher than `max_rise`: the
/// tests' stand-in game walks a body at the client's step
/// (`Body::step`), not up the grid's "forced" stair links of up to
/// 0.75 m, which the client does not climb (owner-test analysis,
/// Mamayev Kurgan). The bots' reckoning keeps [`slide`].
#[cfg(test)]
pub fn slide_capped(
    grid: &WalkGrid,
    node: NodeId,
    from: Vec3,
    to: Vec3,
    max_rise: f32,
) -> (NodeId, Vec3, bool) {
    slide_up_to(grid, node, from, to, max_rise, Bridges::Leap)
}

/// [A366] How far over the body's height the walker's ground is looked for (a lip the capsule steps on).
const WALKER_GROUND_OVER_M: f32 = 0.1;

/// [A366] The reckoned steps the walker's ground held where the grid had the body fall (the bench's count).
#[cfg(test)]
pub(crate) mod walker_holds {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

    static HELD: AtomicU64 = AtomicU64::new(0);

    pub(crate) fn held() {
        HELD.fetch_add(1, Relaxed);
    }

    pub(crate) fn count() -> u64 {
        HELD.load(Relaxed)
    }
}

/// [A388] The kept controllers' steps and their time on this server (every match), for the match-end CPU line
/// (`Bots::drift_report`): decision-neutral, read only by the log.
pub(crate) mod kept_clock {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

    /// Whose kept controller's step.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(crate) enum Of {
        /// The reckoning's (`BodyTrack`).
        Reckoning,
        /// [A388 step 2b] The lip guard's stop forecast's (`stays_up`).
        Forecast,
        /// [press forecast] The press forecast's (`press_forecast`): its ground chain and its flights.
        Press,
        /// The bench's stand-in body's.
        #[cfg(test)]
        StandIn,
    }

    static STEPS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
    static NS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
    /// [CPU] The steps' time on the thread's CPU (`cpu_time::thread`), beside their wall time (`NS`): in the bench only (a read is a
    /// system call; the server keeps the wall clock alone).
    #[cfg(test)]
    static CPU_NS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
    /// [CPU] Controllers made anew (`WalkGrid::kept_controller_at`: no kept one at the feet).
    static ANEW: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

    /// [CPU] A step's clocks, started: the wall's, and in the bench the thread's CPU.
    pub(crate) struct Timer {
        wall: std::time::Instant,
        #[cfg(test)]
        cpu: std::time::Duration,
    }

    impl Timer {
        pub(crate) fn start() -> Self {
            Self {
                wall: std::time::Instant::now(),
                #[cfg(test)]
                cpu: super::super::cpu_time::thread(),
            }
        }

        /// `of`'s step ended: counted with its wall time (and in the bench its CPU time). Its wall time, ns.
        pub(crate) fn stop(self, of: Of) -> u64 {
            #[cfg(test)]
            CPU_NS[of as usize].fetch_add(super::super::cpu_time::thread().saturating_sub(self.cpu).as_nanos() as u64, Relaxed);
            let ns = self.wall.elapsed().as_nanos() as u64;
            STEPS[of as usize].fetch_add(1, Relaxed);
            NS[of as usize].fetch_add(ns, Relaxed);
            ns
        }
    }

    /// [CPU] `of` made a kept controller anew.
    pub(crate) fn anew(of: Of) {
        ANEW[of as usize].fetch_add(1, Relaxed);
    }

    /// [A388 (e) gap 16] The reckoning's controller steps crouched by both legs broken with the crouch key up.
    static LEGS_CROUCHED: AtomicU64 = AtomicU64::new(0);

    pub(crate) fn legs_crouched() {
        LEGS_CROUCHED.fetch_add(1, Relaxed);
    }

    /// [`legs_crouched`]'s count since the last call, and zero again.
    pub(crate) fn take_legs_crouched() -> u64 {
        LEGS_CROUCHED.swap(0, Relaxed)
    }

    /// What one clock counted: its steps, their wall time (and in the bench their thread CPU), ns, and the controllers it made anew.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub(crate) struct Counted {
        pub(crate) steps: u64,
        pub(crate) ns: u64,
        #[cfg(test)]
        pub(crate) cpu_ns: u64,
        pub(crate) anew: u64,
    }

    /// `of`'s counts since the last call, and zero again.
    pub(crate) fn take(of: Of) -> Counted {
        let i = of as usize;
        Counted {
            steps: STEPS[i].swap(0, Relaxed),
            ns: NS[i].swap(0, Relaxed),
            #[cfg(test)]
            cpu_ns: CPU_NS[i].swap(0, Relaxed),
            anew: ANEW[i].swap(0, Relaxed),
        }
    }

    /// [CPU] The thread CPU of the bots' own kept steps so far (the reckoning's, the lip guard forecast's, the press forecast's; not
    /// the stand-in's), not zeroed: the bench's split of a poll (`bench_cpu`).
    #[cfg(test)]
    pub(crate) fn bots_cpu_ns() -> u64 {
        [Of::Reckoning, Of::Forecast, Of::Press].iter().map(|&of| CPU_NS[of as usize].load(Relaxed)).sum()
    }
}

/// [A388 step 2] The steps whose kept controller left the ground ([`kept_off_ground`], the reckoning's and the bench stand-in's) on
/// this server, by what they did: left the floor, kept on it by the walker's ground under the feet (a ramp, a stair), held with no
/// floor under them. For the match-end line (`Bots::drift_report`) and the bench; decision-neutral.
pub(crate) mod kept_edges {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

    static OFF: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

    pub(crate) fn count(off: super::KeptOff) {
        let i = match off {
            super::KeptOff::Left(..) => 0,
            super::KeptOff::WalkerGround => 1,
            super::KeptOff::NoFloor => 2,
            // No kept controller without the walker: not a kept step's.
            super::KeptOff::NoWalker => return,
        };
        OFF[i].fetch_add(1, Relaxed);
    }

    /// (left the floor, the walker's ground under the feet, no floor under them) so far.
    #[cfg(test)]
    pub(crate) fn counts() -> (u64, u64, u64) {
        (OFF[0].load(Relaxed), OFF[1].load(Relaxed), OFF[2].load(Relaxed))
    }

    /// [`counts`] since the last call, and zero again.
    pub(crate) fn take() -> (u64, u64, u64) {
        (OFF[0].swap(0, Relaxed), OFF[1].swap(0, Relaxed), OFF[2].swap(0, Relaxed))
    }
}

/// [A318] The rise (m) over which a reckoned step is a step up (the stuck watch's [`GridExtra::up_m`], the stand-in's walk tick):
/// the grid's floors are level to the centimetre, so any rise above it is a climb.
pub const STEP_UP_RISE_M: f32 = 0.02;

/// The reckoning's steps played by the kept controller, for the bench's CPU line.
#[cfg(test)]
pub(crate) mod client_steps {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

    static COUNT: AtomicU64 = AtomicU64::new(0);
    static GROUND: AtomicU64 = AtomicU64::new(0);
    static MOVED: AtomicU64 = AtomicU64::new(0);
    static KEPT: AtomicU64 = AtomicU64::new(0);
    static KEPT_NS: AtomicU64 = AtomicU64::new(0);

    /// [A364 P9] A kept controller's step and its time, ns.
    pub(crate) fn kept(ns: u64) {
        KEPT.fetch_add(1, Relaxed);
        KEPT_NS.fetch_add(ns, Relaxed);
    }

    /// [A364 P9] Kept steps so far and their time, ns.
    pub(crate) fn kept_all() -> (u64, u64) {
        (KEPT.load(Relaxed), KEPT_NS.load(Relaxed))
    }

    pub(crate) fn count() {
        COUNT.fetch_add(1, Relaxed);
    }

    /// A reckoned ground step with a grid.
    pub(crate) fn ground() {
        GROUND.fetch_add(1, Relaxed);
    }

    /// A client step whose feet end 1 mm+ (flat) from the grid's.
    pub(crate) fn moved() {
        MOVED.fetch_add(1, Relaxed);
    }

    /// How many so far.
    pub(crate) fn total() -> u64 {
        COUNT.load(Relaxed)
    }

    /// (reckoned ground steps, client steps, client steps that moved the feet otherwise).
    pub(crate) fn all() -> (u64, u64, u64) {
        (GROUND.load(Relaxed), COUNT.load(Relaxed), MOVED.load(Relaxed))
    }
}

/// [A318] How far short of its target (m) a grid step ends for the stand-in's walk tick to take it as stopped by a wall.
pub const CLIENT_BLOCKED_M: f32 = 1e-3;

/// How far past a floor's centre the client's capsule stays held at a ledge, metres: the lattice drops a body at its last cell's
/// boundary (0.125 m past the centre), the client's capsule (r 0.38) stays grounded until the hemisphere no longer reaches the edge
/// and the slope slide takes it from about 0.31 m (`bullet_character_controller::step_down` 0x7E1B0 with `impassable_slope`
/// 0x7DE10, which refuses a hit only for a climb); the last cell's centre lies up to 0.25 m inside the edge. The value is the
/// support the live players show at lip floors: of 62,000 on-ground samples of Vector Laboratory, those whose nearest floor is a
/// lip floor stand 0.18-0.32 m past its centre in 20 % of the cases (2.5-2.7 % at floors with no lip near), and the samples
/// beyond 0.4 m are the drops themselves.
pub const SUPPORT_M: f32 = 0.435;

/// [`slide_capped`] for the stand-in's body at a ledge: a step off a ledge ([`dropped_to`]) is not the fall until the feet are
/// [`SUPPORT_M`] past the centre of the floor they are held by (that floor or one it walks to). The bots' reckoning and the lip
/// guard hold the body so too ([`slide_supported_by`]): the lattice's picture of a body falls at the cell boundary, the
/// client's body later. `max_rise` is the step up a walk link (infinite for the reckoning, which climbs the grid's forced stairs); what
/// counts as a fall is a floor lower than the grid body's step.
pub fn slide_supported(grid: &WalkGrid, node: NodeId, from: Vec3, to: Vec3, max_rise: f32, support_m: f32) -> (NodeId, Vec3, bool) {
    slide_supported_by(grid, node, from, to, max_rise, support_m, WalkOffs::Landings, Bridges::Leap, WallSlide::Axes)
}

/// [POCKETS (b)] Which landings a step off a ledge comes down on ([`slide_supported_by`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WalkOffs {
    /// Every walk-off drop of the floor, an off-mesh walk-off's landing included, at any speed.
    Landings,
    /// The body is slower than an off-mesh walk-off is flown for: over such a walk-off it comes down on the highest floor under
    /// it ([`under_edge`]), else it is held at the edge; a drop link's landing as with [`Self::Landings`].
    Under,
}

impl WalkOffs {
    /// The rule for the reckoned body at `speed` (m/s): under [`WalkOffLanding::BySpeed`], slower than the slowest of the speeds
    /// an off-mesh walk-off is kept for (`gap::WALK_OFF_SPEEDS`, the walk's 3.0 m/s) does not come down on its landing.
    pub fn of(landing: WalkOffLanding, speed: f32) -> Self {
        match landing {
            WalkOffLanding::BySpeed if speed < mapdata::grid::gap::WALK_OFF_SPEEDS[0] => Self::Under,
            WalkOffLanding::BySpeed | WalkOffLanding::Link => Self::Landings,
        }
    }
}

/// What a step past a floor's cells comes down on ([`slide_supported_by`]).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Down {
    /// This floor, the feet there.
    Onto(NodeId, Vec3),
    /// Over a walk-off it is too slow for ([`WalkOffs::Under`]) with no floor found under it: a fall, held at the edge.
    Unseen,
    /// No drop ahead: not a fall.
    None,
}

/// Whether `node`'s link to `next` is an off-mesh walk-off (a `GapDrop` walked off with no key).
fn is_walk_off(grid: &WalkGrid, node: NodeId, next: NodeId) -> bool {
    grid.off_link(node, next).is_some_and(|l| l.kind == LinkKind::GapDrop && l.press.is_walk_off())
}

/// [A313] How a slide takes a walk-off bridge (an off-mesh `GapJump` walked off with no key, two cells on over a cell no floor
/// covers: `mapdata::grid::controlled`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bridges {
    /// As any off-mesh link: not walked (the body stops in the cell between).
    Leap,
    /// Walked as a Walk link within the step: a step that lands in the cell between goes on to the far floor, at its cell's near
    /// edge (the client's capsule crosses the cell in one stride).
    Walked,
}

impl Bridges {
    /// The reckoned body's rule ([`Kinematics::walk_bridges`]).
    pub fn of(kin: &Kinematics) -> Self {
        if kin.walk_bridges { Self::Walked } else { Self::Leap }
    }
}

/// [`slide_supported`] with a bridge rule ([`Bridges`]) and a wall rule ([`WallSlide`]).
#[allow(clippy::too_many_arguments)]
pub fn slide_supported_with(
    grid: &WalkGrid,
    node: NodeId,
    from: Vec3,
    to: Vec3,
    max_rise: f32,
    support_m: f32,
    bridges: Bridges,
    walls: WallSlide,
) -> (NodeId, Vec3, bool) {
    slide_supported_by(grid, node, from, to, max_rise, support_m, WalkOffs::Landings, bridges, walls)
}

/// [`slide_supported`] with the landings a step off a ledge may come down on ([`WalkOffs`]) and a bridge rule ([`Bridges`]).
#[allow(clippy::too_many_arguments)]
pub fn slide_supported_by(
    grid: &WalkGrid,
    mut node: NodeId,
    from: Vec3,
    to: Vec3,
    max_rise: f32,
    support_m: f32,
    offs: WalkOffs,
    bridges: Bridges,
    walls: WallSlide,
) -> (NodeId, Vec3, bool) {
    let half = grid.cell_size() * 0.5;
    let (dx, dz) = (to.x - from.x, to.z - from.z);
    let steps = ((dx.abs().max(dz.abs()) / half).ceil() as usize).max(1);
    let (sx, sz) = (dx / steps as f32, dz / steps as f32);
    let fall_below = grid.body().step;
    let mut at = from;
    for _ in 0..steps {
        // The step, its axes, and with [`WallSlide::Diagonal`] its projection on each 45 degree diagonal (the step's dot with the
        // diagonal, along it); where the cell a diagonal step ahead is a floor of this level (a wall the cells draw as a 45 degree
        // staircase), the projection's axis parts too, so the body climbs the staircase as the capsule slides along the wall. An
        // axis-aligned wall has no such cell: a push square into it stays.
        let (p, q) = ((sx + sz) * 0.5, (sx - sz) * 0.5);
        let cell = grid.cell_size();
        let level = grid.position(node).y;
        let stair = |(dx, dz): (f32, f32)| {
            let ahead = Vec3::new(at.x + cell * dx.signum(), at.y, at.z + cell * dz.signum());
            (dx != 0.0 && dz != 0.0)
                && grid.locate(ahead, cell).is_some_and(|n| (grid.position(n).y - level).abs() <= grid.body().step)
        };
        let parts = |d: (f32, f32)| if stair(d) { [(d.0, 0.0), (0.0, d.1)] } else { [(0.0, 0.0); 2] };
        // [A318] [`WallSlide::Round`]: the step turned by +-22.5, 45 and 67.5 degrees at its projection (cos of the turn), the
        // capsule's slide along a corner or a thin post whose contact normal is at any angle, the least turn first.
        let turned = |deg: f32| {
            let (sin, cos) = deg.to_radians().sin_cos();
            ((sx * cos - sz * sin) * cos, (sx * sin + sz * cos) * cos)
        };
        let none = (0.0, 0.0);
        let tries: [(f32, f32); 15] = match walls {
            WallSlide::Axes => [(sx, sz), (sx, 0.0), (0.0, sz), none, none, none, none, none, none, none, none, none, none, none, none],
            WallSlide::Diagonal => {
                let ([a, b], [c, d]) = (parts((p, p)), parts((q, -q)));
                [(sx, sz), (sx, 0.0), (0.0, sz), (p, p), (q, -q), a, b, c, d, none, none, none, none, none, none]
            }
            WallSlide::Round => {
                let ([a, b], [c, d]) = (parts((p, p)), parts((q, -q)));
                [
                    (sx, sz),
                    turned(22.5),
                    turned(-22.5),
                    (sx, 0.0),
                    (0.0, sz),
                    (p, p),
                    (q, -q),
                    turned(67.5),
                    turned(-67.5),
                    a,
                    b,
                    c,
                    d,
                    none,
                    none,
                ]
            }
        };
        let moved = tries.iter().find_map(|&(mx, mz)| {
            if mx == 0.0 && mz == 0.0 {
                return None;
            }
            let point = Vec3::new(at.x + mx, at.y, at.z + mz);
            let base = grid.position(node).y;
            // A step down onto a floor lower than a step is a fall, whether the cell is walked to or the drop skips one.
            let walked = walked_to(grid, node, point, max_rise, bridges);
            let fall = match walked {
                Some((next, _)) if grid.position(next).y >= base - fall_below => return walked,
                Some((next, _)) => Down::Onto(next, grid.position(next)),
                None => match dropped_to(grid, node, at, (mx, mz)).or_else(|| dropped_past(grid, node, point, (mx, mz))) {
                    // Too slow for a walk-off's flight: straight down onto the floor under the body, its feet where they went
                    // over; none found there (yet), over the edge all the same.
                    Some(next) if offs == WalkOffs::Under && is_walk_off(grid, node, next) => under_edge(grid, point, base, base - fall_below)
                        .map_or(Down::Unseen, |under| Down::Onto(under, Vec3::new(point.x, grid.position(under).y, point.z))),
                    Some(next) => Down::Onto(next, grid.position(next)),
                    None => Down::None,
                },
            };
            // Held: the nearest floor of this one and those it walks to (not down a drop) within the support; with no drop
            // ahead, only a lip floor holds a body past its cells (a wall is not a ledge), so a body past the edge still walks
            // along it.
            let held = std::iter::once(node)
                .chain(
                    grid.links(node)
                        .filter(|(_, kind)| !kind.is_leap())
                        .map(|(next, _)| next)
                        .filter(|&next| grid.position(next).y >= base - fall_below && grid.position(next).y - base <= max_rise),
                )
                .map(|n| (n, grid.position(n).distance_xz(point)))
                .filter(|&(n, d)| d <= support_m && (fall != Down::None || grid.is_lip(n)))
                .min_by(|a, b| a.1.total_cmp(&b.1));
            match (held, fall) {
                (Some((n, _)), _) => Some((n, Vec3::new(point.x, grid.position(n).y, point.z))),
                (None, Down::Onto(n, feet)) => Some((n, feet)),
                // Past the support over a walk-off it is too slow for, with no floor under it: held at the edge until a world
                // shows where it is.
                (None, Down::Unseen | Down::None) => None,
            }
        });
        let Some((next, point)) = moved else {
            break;
        };
        node = next;
        at = point;
    }
    (node, at, at == from)
}

fn slide_up_to(
    grid: &WalkGrid,
    mut node: NodeId,
    from: Vec3,
    to: Vec3,
    max_rise: f32,
    bridges: Bridges,
) -> (NodeId, Vec3, bool) {
    let half = grid.cell_size() * 0.5;
    let (dx, dz) = (to.x - from.x, to.z - from.z);
    let steps = ((dx.abs().max(dz.abs()) / half).ceil() as usize).max(1);
    let (sx, sz) = (dx / steps as f32, dz / steps as f32);
    let mut at = from;
    for _ in 0..steps {
        // The step, else along one axis (a body slides along a wall): each
        // to a floor walked to, else off a ledge to the floor below (its
        // drop skips the cell eroded at the ledge's foot: [`dropped_to`]).
        // A body walking into a ledge's edge at a slant goes over it, not
        // along it.
        let tries = [(sx, sz), (sx, 0.0), (0.0, sz)];
        let moved = tries.iter().find_map(|&(mx, mz)| {
            if mx == 0.0 && mz == 0.0 {
                return None;
            }
            let point = Vec3::new(at.x + mx, at.y, at.z + mz);
            walked_to(grid, node, point, max_rise, bridges)
                .or_else(|| {
                    dropped_to(grid, node, at, (mx, mz)).map(|next| (next, grid.position(next)))
                })
        });
        let Some((next, point)) = moved else {
            break;
        };
        node = next;
        at = point;
    }
    (node, at, at == from)
}

/// The floor below a ledge that a step `(sx, sz)` from `at` (on `node`)
/// walks off: a drop link of `node`'s ahead of the step whose line from
/// `node` passes within half a cell of where the step ends. The grid's
/// drop from the last floor of a sheer ledge lands two cells on, past the
/// cell eroded at the foot of its face, so no floor holds the step between:
/// a body walked to the edge and stood there, the server's reckoning of a
/// bot as well as the tests' stand-in (`player_bots_stuck.md` §8.4).
fn dropped_to(grid: &WalkGrid, node: NodeId, at: Vec3, (sx, sz): (f32, f32)) -> Option<NodeId> {
    let half = grid.cell_size() * 0.5 + 1e-4;
    let from = grid.position(node);
    let (px, pz) = (at.x + sx, at.z + sz);
    walk_off_drops(grid, node)
        .filter(|&next| {
            let to = grid.position(next);
            let (dx, dz) = (to.x - from.x, to.z - from.z);
            let len2 = dx * dx + dz * dz;
            if len2 <= 0.0 || dx * sx + dz * sz <= 0.0 {
                return false;
            }
            let t = (((px - from.x) * dx + (pz - from.z) * dz) / len2).clamp(0.0, 1.0);
            let (ex, ez) = (from.x + dx * t - px, from.z + dz * t - pz);
            ex * ex + ez * ez <= half * half
        })
        .min_by(|&a, &b| {
            let d = |n: NodeId| {
                let p = grid.position(n);
                (p.x - px).powi(2) + (p.z - pz).powi(2)
            };
            d(a).total_cmp(&d(b))
        })
}

/// The floors `node` drops to that a body walks off: a drop link, or a gap drop walked off (no key: the body walks over the
/// edge and comes down on its landing, `mapdata::grid::gap`).
fn walk_off_drops(grid: &WalkGrid, node: NodeId) -> impl Iterator<Item = NodeId> + '_ {
    grid.links(node)
        .filter(move |&(next, kind)| {
            kind == LinkKind::Drop
                || (kind == LinkKind::GapDrop
                    && grid
                        .off_link(node, next)
                        .is_some_and(|l| l.press.is_walk_off()))
        })
        .map(|(next, _)| next)
}

/// The floor a body too slow for a walk-off's flight comes down on when it falls straight ([`WalkOffs::Under`]) from the edge
/// of a floor `top` high: the highest floor lower than `below` whose cell overlaps the square of the body's radius and half a
/// cell around `point` and whose free space reaches above `top` ([`WalkGrid::open_to`]: no slab, plate or overhang between it
/// and the edge, A247), a floor of the grid whether a walk reaches it or not; the grid's `slip_landing` with
/// `grid.slip_landings`.
fn under_edge(grid: &WalkGrid, point: Vec3, top: f32, below: f32) -> Option<NodeId> {
    let r = grid.body().radius + grid.cell_size() * 0.5;
    grid.floors_in([point.x - r, point.z - r, point.x + r, point.z + r])
        .filter(|&n| grid.position(n).y < below && grid.open_to(n, top))
        .max_by(|&a, &b| grid.position(a).y.total_cmp(&grid.position(b).y))
}

/// The drop of `node` a body that has gone past the support of its floors comes down on: `node`'s drop ahead of the step
/// `(sx, sz)` nearest to `point`. A body held past the edge is further out than [`dropped_to`]'s line reaches.
fn dropped_past(grid: &WalkGrid, node: NodeId, point: Vec3, (sx, sz): (f32, f32)) -> Option<NodeId> {
    let from = grid.position(node);
    walk_off_drops(grid, node)
        .filter(|&next| {
            let to = grid.position(next);
            (to.x - from.x) * sx + (to.z - from.z) * sz > 0.0
        })
        .min_by(|&a, &b| {
            let d = |n: NodeId| grid.position(n).distance_xz(point);
            d(a).total_cmp(&d(b))
        })
}

/// The floor a body in the air at `feet` (on `node`) gets up on walking
/// toward `to`: a jump link of `node`'s ahead of the step whose line from
/// `node` passes within half a cell of `to`, the nearest to it. The
/// reckoning's ([`JUMP_AIR_MS`]) and the tests' stand-in game's.
pub fn jumped_to(grid: &WalkGrid, node: NodeId, feet: Vec3, to: Vec3) -> Option<NodeId> {
    let half = grid.cell_size() * 0.5 + 1e-4;
    let from = grid.position(node);
    let (sx, sz) = (to.x - feet.x, to.z - feet.z);
    grid.links(node)
        .filter(|(_, kind)| kind.is_leap())
        .map(|(next, _)| next)
        .filter(|&next| {
            let at = grid.position(next);
            let (dx, dz) = (at.x - from.x, at.z - from.z);
            let len2 = dx * dx + dz * dz;
            if len2 <= 0.0 || dx * sx + dz * sz <= 0.0 {
                return false;
            }
            let t = (((to.x - from.x) * dx + (to.z - from.z) * dz) / len2).clamp(0.0, 1.0);
            let (ex, ez) = (from.x + dx * t - to.x, from.z + dz * t - to.z);
            ex * ex + ez * ez <= half * half
        })
        .min_by(|&a, &b| {
            let d = |n: NodeId| grid.position(n).distance_xz(to);
            d(a).total_cmp(&d(b))
        })
}

/// Where a step to `point` from `node` walks: the floor whose cell holds it ([`floor_under`]), its feet at `point`; else with
/// [`Bridges::Walked`], over a walk-off bridge of `node`'s within the step whose cell between holds `point`, its far floor, the
/// feet at the near edge of that floor's cell.
fn walked_to(grid: &WalkGrid, node: NodeId, point: Vec3, max_rise: f32, bridges: Bridges) -> Option<(NodeId, Vec3)> {
    if let Some(next) = floor_under(grid, node, point, max_rise) {
        return Some((next, Vec3::new(point.x, grid.position(next).y, point.z)));
    }
    if bridges == Bridges::Leap {
        return None;
    }
    let half = grid.cell_size() * 0.5;
    let a = grid.position(node);
    let step = grid.body().step;
    grid.links(node)
        .filter(|&(next, kind)| {
            kind == LinkKind::GapJump
                && grid.off_link(node, next).is_some_and(|l| l.press == mapdata::grid::gap::Takeoff::WalkOff)
        })
        .map(|(next, _)| (next, grid.position(next)))
        .find(|&(_, b)| {
            let rise = b.y - a.y;
            let mid = Vec3::new((a.x + b.x) * 0.5, 0.0, (a.z + b.z) * 0.5);
            rise <= max_rise.min(step)
                && rise >= -step
                && (point.x - mid.x).abs() <= half + 1e-4
                && (point.z - mid.z).abs() <= half + 1e-4
                && ((b.x - a.x).abs() > half || (b.z - a.z).abs() > half)
        })
        .map(|(next, b)| {
            let inside = half - 1e-3;
            (next, Vec3::new(point.x.clamp(b.x - inside, b.x + inside), b.y, point.z.clamp(b.z - inside, b.z + inside)))
        })
}

/// The floor whose cell holds `point`: `node` itself or one it walks or
/// drops to.
fn floor_under(grid: &WalkGrid, node: NodeId, point: Vec3, max_rise: f32) -> Option<NodeId> {
    let half = grid.cell_size() * 0.5 + 1e-4;
    let base = grid.position(node).y;
    let holds = |n: NodeId| {
        let p = grid.position(n);
        (p.x - point.x).abs() <= half && (p.z - point.z).abs() <= half
    };
    if holds(node) {
        return Some(node);
    }
    grid.links(node)
        .filter(|(_, kind)| !kind.is_leap())
        .map(|(next, _)| next)
        .find(|&next| holds(next) && grid.position(next).y - base <= max_rise)
}

/// [fix-lip] Two worlds of one life whose feet are this close on every axis show a standing body, m: a body in the air moves
/// more than this between worlds (1-2 s apart; gravity alone takes it 4.9 m down in the first second).
const STILL_M: f32 = 0.05;

/// [fix-lip] How a world shows its body standing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StandsBy {
    /// The world's own controller block (`serialize` 0x7F7F0): not in a jump, and no fall-and-slide velocity. `step_down`
    /// 0x7E1B0 zeroes the velocity on walkable ground and adds gravity to it with none under the step (port `tick.rs`
    /// `step_down`), so a zero velocity is a body that stood that tick.
    Controller,
    /// No controller block (the bench's stand-in worlds): the feet where the world before had them, within [`STILL_M`].
    Still,
}

impl StandsBy {
    /// How `fix` (its body at `feet`) shows it standing, if it does; `before`: the feet of the world before in the same life.
    /// A controller block that shows the body moving or falling is believed over still feet.
    fn of(fix: &Fix, feet: Vec3, before: Option<Vec3>) -> Option<Self> {
        match &fix.controller {
            Some(saved) => (!saved.jumping && saved.velocity == Vec3::ZERO).then_some(Self::Controller),
            None => before
                .filter(|from| (from.x - feet.x).abs() <= STILL_M && (from.y - feet.y).abs() <= STILL_M && (from.z - feet.z).abs() <= STILL_M)
                .map(|_| Self::Still),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Controller => "its controller stands",
            Self::Still => "its feet still since the world before",
        }
    }
}

/// [fix-lip] A world whose standing body ([`StandsBy`]) [`FixFloor::UnderInAir`] would have put in the air, the floor under its
/// column more than a step below (or none): kept at its height on the nearest floor, with no fall.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StillKept {
    pub time: u32,
    pub feet: Vec3,
    pub by: StandsBy,
    /// How far under the feet the column's floor was (none: no floor in the column), m.
    pub under_m: Option<f32>,
}

/// [`FixFloor::UnderInAir`] The floor under a body's feet: the highest floor at most [`FIX_ABOVE_M`] over the feet, however far
/// under them, in the cells of the points where a top holds the capsule: its centre and rings at `Body::hold_radius` (its round
/// bottom meets an edge at a normal within the walkable slope, `r sin(acos(cc_max_slope_angle_cos))`, 0.311 m with the clients'
/// numbers) and half of it, the points the grid's own walk-off reads (`grid/gap.rs` `hold_points`). A top farther out does not
/// hold the falling body, which falls past it (nav-team on #1759: with the whole 0.38 m square, 4 of 34 side ledges under 0.4 m
/// off were fixed).
fn column_floor(grid: &WalkGrid, feet: Vec3) -> Option<NodeId> {
    let r = grid.body().hold_radius();
    let ring = (0..16).map(|i| {
        let t = (i % 8) as f32 * std::f32::consts::FRAC_PI_4;
        let r = if i < 8 { r } else { 0.5 * r };
        (feet.x + r * t.cos(), feet.z + r * t.sin())
    });
    std::iter::once((feet.x, feet.z))
        .chain(ring)
        .flat_map(|(x, z)| grid.floors_in([x, z, x, z]))
        .filter(|&node| grid.position(node).y <= feet.y + FIX_ABOVE_M)
        .max_by(|&a, &b| grid.position(a).y.total_cmp(&grid.position(b).y))
}

/// The bench's counts of [`FixFloor::UnderInJump`] (all matches of the run): the worlds whose nearest floor and floor under the
/// feet differ, put on the nearest (no jump of its own in the air) and on the floor under the feet (its jump in the air).
#[cfg(test)]
pub mod counts {
    use std::sync::atomic::{AtomicU64, Ordering};

    static FIX_FLOORS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

    pub fn fix_floor(jumping: bool) {
        FIX_FLOORS[usize::from(jumping)].fetch_add(1, Ordering::Relaxed);
    }

    pub fn fix_floors() -> [u64; 2] {
        std::array::from_fn(|k| FIX_FLOORS[k].load(Ordering::Relaxed))
    }

    static IN_AIR: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

    /// [`super::FixFloor::UnderInAir`] A world with the body in the air out of its own jump: put on the floor under its feet
    /// where that differs from the nearest (`moved`), or on the same floor.
    pub fn fix_floor_in_air(moved: bool) {
        IN_AIR[usize::from(moved)].fetch_add(1, Ordering::Relaxed);
    }

    pub fn fix_floors_in_air() -> [u64; 2] {
        std::array::from_fn(|k| IN_AIR[k].load(Ordering::Relaxed))
    }

    static STILL: AtomicU64 = AtomicU64::new(0);

    /// [fix-lip] A world whose standing body was kept at its height ([`super::StillKept`]) instead of put in the air.
    pub fn fix_floor_still() {
        STILL.fetch_add(1, Ordering::Relaxed);
    }

    pub fn fix_floors_still() -> u64 {
        STILL.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::v026g::drive::key;
    use mapdata::{Body, Triangle, WalkerBehaviour};

    /// [fix-lip] The margin is `RECKONING_M` until three worlds of the life were measured, then their largest error, capped; a new
    /// life starts again.
    #[test]
    fn the_margin_is_the_largest_of_the_last_three_worlds_errors() {
        let mut error = MeasuredError::default();
        assert_eq!(error.margin_m(0.0), RECKONING_M);
        error.world(0.02);
        error.world(0.05);
        assert_eq!(error.margin_m(0.0), RECKONING_M);
        error.world(0.04);
        assert_eq!(error.margin_m(0.0), 0.05);
        error.world(0.01);
        error.world(0.03);
        assert_eq!(error.margin_m(0.0), 0.04);
        // [body physics S3] At least one step's travel at the body's speed: a sprint's 5 m/s gives 0.25 m.
        assert!((error.margin_m(5.0) - 0.25).abs() < 1e-6);
        assert_eq!(error.margin_m(10.0), RECKONING_M);
        error.world(0.9);
        assert_eq!(error.margin_m(0.0), RECKONING_M);
        error.new_life();
        assert_eq!(error.margin_m(0.0), RECKONING_M);
    }

    /// [F42] Both legs broken: the forced crouch puts the body on site; each selector event flips run <-> on site while the crouch
    /// key and a move are held; with no move the run ends at the next event and on site stays; no event, no change. Unbroken legs:
    /// free.
    #[test]
    fn a_broken_legs_crouch_flips_at_each_selector_event() {
        let creep = key::CROUCH | key::FORWARD;
        assert_eq!(Creep::OnSite.next(creep, true, true), Creep::Run);
        assert_eq!(Creep::Run.next(creep, true, true), Creep::OnSite);
        assert_eq!(Creep::Run.next(creep, false, true), Creep::Run, "steady keys: no event");
        assert_eq!(Creep::OnSite.next(key::FORWARD, true, true), Creep::OnSite, "no crouch key: crouch_run refuses");
        assert_eq!(Creep::OnSite.next(key::CROUCH | key::FORWARD | key::BACK, true, true), Creep::OnSite, "forward and back: no move");
        assert_eq!(Creep::Unknown.next(creep, true, true), Creep::Unknown);
        assert_eq!(Creep::Free.next(creep, true, true), Creep::OnSite, "the legs break: the forced crouch, on site");
        assert_eq!(Creep::OnSite.next(creep, false, false), Creep::Free);
        assert_eq!(Creep::Free.target([2.0, 0.0]), [2.0, 0.0]);
        assert_eq!(Creep::OnSite.target([2.0, 0.0]), [0.0, 0.0]);
        assert_eq!(Creep::Run.target([2.0, 0.0]), [2.0, 0.0]);
        use creep_steps::Against;
        assert_eq!(Against::of(Some(Creep::OnSite), Creep::OnSite), Against::Agreed);
        assert_eq!(Against::of(Some(Creep::Run), Creep::Run), Against::Agreed);
        assert_eq!(Against::of(Some(Creep::OnSite), Creep::Run), Against::MissedRun);
        assert_eq!(Against::of(Some(Creep::Run), Creep::OnSite), Against::MissedOnSite);
        assert_eq!(Against::of(Some(Creep::Unknown), Creep::Run), Against::NotReckoned);
        assert_eq!(Against::of(Some(Creep::Free), Creep::OnSite), Against::NotReckoned, "the legs broke after the reckoned tick");
        assert_eq!(Against::of(None, Creep::OnSite), Against::NotReckoned);
    }

    /// A flat floor from (x0, z0) to (x1, z1) at height y (as the mapdata
    /// crate's tests make one).
    pub fn floor(x0: f32, z0: f32, x1: f32, z1: f32, y: f32) -> [Triangle; 2] {
        let walker = WalkerBehaviour::BySlope;
        let (a, b, c, d) = (
            Vec3::new(x0, y, z0),
            Vec3::new(x1, y, z0),
            Vec3::new(x1, y, z1),
            Vec3::new(x0, y, z1),
        );
        [
            Triangle {
                v: [a, b, c],
                walker,
            },
            Triangle {
                v: [a, c, d],
                walker,
            },
        ]
    }

    /// [POCKETS (b)] A lip whose drop is an off-mesh walk-off landing cells out (here 2 m down onto a floor 1.8 m past the
    /// edge), over a lower ledge 0.75 m past the edge that no link reaches (Vector Laboratory's 20.6 lip, the 17.80 landing and the
    /// 16.22 ledge): a body that goes over at a slip comes down on the walk-off's landing as before, and with
    /// [`WalkOffLanding::BySpeed`] on the ledge under it; at the walk it takes the landing either way.
    #[test]
    fn a_body_that_slips_off_a_walk_off_lip_comes_down_under_the_edge_by_its_speed() {
        let mut tris = Vec::new();
        tris.extend(floor(0.0, 0.0, 10.0, 8.0, 4.0));
        tris.extend(floor(10.75, 0.0, 11.0, 4.0, 0.5));
        tris.extend(floor(11.8, 0.0, 20.0, 4.0, 2.0));
        // The way back up (a gap link is kept only where it saves a walk round): a ramp from the far floor to a top that walks
        // back to the lip's floor along a walkway beside the gap.
        tris.push(Triangle { v: [Vec3::new(20.0, 2.0, 0.0), Vec3::new(24.0, 4.0, 0.0), Vec3::new(24.0, 4.0, 4.0)], walker: WalkerBehaviour::BySlope });
        tris.push(Triangle { v: [Vec3::new(20.0, 2.0, 0.0), Vec3::new(24.0, 4.0, 4.0), Vec3::new(20.0, 2.0, 4.0)], walker: WalkerBehaviour::BySlope });
        tris.extend(floor(24.0, 0.0, 26.0, 8.0, 4.0));
        tris.extend(floor(10.0, 6.0, 24.0, 8.0, 4.0));
        let grid = WalkGrid::build_with_links(&tris, [0.0, -1.0, 27.0, 9.0], 0.25, Body::default(), mapdata::OffMeshLinks::Gaps);
        let ledge = |n: NodeId| (grid.position(n).y - 0.5).abs() < 0.05;
        let landing = |n: NodeId| (grid.position(n).y - 2.0).abs() < 0.05;
        // The grid's way down is the walk-off onto the far floor (one a metre of edge: from one of the lip's last floors);
        // nothing links the ledge.
        let edge = grid
            .off_links()
            .iter()
            .find(|l| l.press == mapdata::grid::gap::Takeoff::WalkOff && landing(l.to) && grid.position(l.from).y > 3.9)
            .map(|l| l.from)
            .unwrap_or_else(|| panic!("no walk-off from the lip: {:?}", grid.off_links()));
        assert!(!(0..grid.len() as NodeId).any(|n| grid.links(n).any(|(to, _)| ledge(to) && !ledge(n))));
        // A slip east at 0.1 m/s a tick (0.005 m), from the floor's centre over its edge.
        let slip = |offs: WalkOffs| {
            let (mut node, mut feet) = (edge, grid.position(edge));
            for _ in 0..400 {
                let to = Vec3::new(feet.x + 0.005, feet.y, feet.z);
                (node, feet, _) = slide_supported_by(&grid, node, feet, to, f32::INFINITY, SUPPORT_M, offs, Bridges::Leap, WallSlide::Axes);
                if feet.y < 3.9 {
                    break;
                }
            }
            node
        };
        assert!(landing(slip(WalkOffs::Landings)), "today: the walk-off's landing");
        let under = slip(WalkOffs::Under);
        let ledges: Vec<Vec3> = (0..grid.len() as NodeId).filter(|&n| ledge(n)).map(|n| grid.position(n)).take(4).collect();
        assert!(ledge(under), "by speed: the ledge under the edge, not {:?} (from {:?}; ledge floors {ledges:?})", grid.position(under), grid.position(edge));
        // The rule: under BySpeed (the default since A93) a step slower than the walk's 3.0 m/s comes down under the edge; Link
        // takes the link.
        assert_eq!(WalkOffs::of(WalkOffLanding::BySpeed, 0.1), WalkOffs::Under);
        assert_eq!(WalkOffs::of(WalkOffLanding::BySpeed, 3.0), WalkOffs::Landings);
        assert_eq!(WalkOffs::of(WalkOffLanding::Link, 0.1), WalkOffs::Landings);
        assert_eq!(Kinematics::default().walk_off_landing, WalkOffLanding::BySpeed);
    }

    /// [A313] A floor at 0 and a top `rise` up past one 0.25 m cell holding only the riser (x 5.0-5.25), built with the client's
    /// body and the controller pass (`grid.client_controller`): the bridge the pass makes over it, if any, and the grid.
    fn riser_bridge(rise: f32) -> (WalkGrid, Option<mapdata::OffLink>) {
        let mut tris = Vec::new();
        tris.extend(floor(0.0, 0.0, 5.0, 6.0, 0.0));
        tris.extend(floor(5.25, 0.0, 10.0, 6.0, rise));
        tris.push(Triangle { v: [Vec3::new(5.25, 0.0, 0.0), Vec3::new(5.25, rise, 0.0), Vec3::new(5.25, rise, 6.0)], walker: WalkerBehaviour::BySlope });
        tris.push(Triangle { v: [Vec3::new(5.25, 0.0, 0.0), Vec3::new(5.25, rise, 6.0), Vec3::new(5.25, 0.0, 6.0)], walker: WalkerBehaviour::BySlope });
        let body = Body { client_controller: true, ..Body::client() };
        let grid = WalkGrid::build_with_links(&tris, [0.0, 0.0, 10.0, 6.0], 0.25, body, mapdata::OffMeshLinks::Gaps);
        let bridge = grid.off_links().iter().copied().find(|l| {
            l.kind == LinkKind::GapJump
                && l.press == mapdata::grid::gap::Takeoff::WalkOff
                && grid.position(l.from).y.abs() < 0.05
                && (grid.position(l.to).y - rise).abs() < 0.05
        });
        (grid, bridge)
    }

    /// [A318, `kin.fix_blend`] The blend a world finds the body in is the keys of its last ticks played through the mixer: three
    /// ticks forward then four left, a world at the next tick, and the replay is the straight play of those keys from rest (the
    /// forward layer still under the left one); with too few ticks there is no replay.
    #[test]
    fn a_fix_replays_the_blend_from_the_last_ticks() {
        let kin = Kinematics::default();
        let keys = [key::FORWARD, key::FORWARD, key::FORWARD, key::LEFT, key::LEFT, key::LEFT, key::LEFT];
        let mut track = BodyTrack::default();
        for (k, &keys) in keys.iter().enumerate() {
            track.decided(1_000 + k as u32 * TICK_MS, keys, (0.0, 0.0), 0.0, &kin, None);
        }
        let time = 1_000 + keys.len() as u32 * TICK_MS;
        let replayed = track.replayed_blend(time, &kin, 1.0).expect("seven ticks");
        let mut straight = Blend::at(kin.target_local(keys[0], 1.0));
        for &k in &keys[1..] {
            straight.tick_mixed(kin.target_local(k, 1.0), kin.blend_ticks, kin.mixer);
        }
        assert_eq!(replayed.now(kin.blend_ticks), straight.now(kin.blend_ticks));
        let [ahead, left] = replayed.now(kin.blend_ticks);
        assert!(ahead > 0.5 && left > 0.5, "both layers show: {ahead} {left}");
        assert!(track.replayed_blend(1_000 + 3 * TICK_MS, &kin, 1.0).is_none(), "too few ticks");
    }

    /// [A318, `kin.wall_slide`] A body walking at 45 degrees into a wall the grid draws as a diagonal staircase: with
    /// [`WallSlide::Axes`] both of its axis parts are stopped and it stands; with [`WallSlide::Diagonal`] it slides along the wall.
    #[test]
    fn a_step_into_a_diagonal_wall_slides_along_it_with_diagonal_wall_slide() {
        let p = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
        // The floor where z < x - 2, and a wall over its edge.
        let tris = vec![
            Triangle { v: [p(2.0, 0.0, 0.0), p(12.0, 0.0, 10.0), p(12.0, 0.0, 0.0)], walker: WalkerBehaviour::BySlope },
            Triangle { v: [p(2.0, 0.0, 0.0), p(2.0, 3.0, 0.0), p(12.0, 3.0, 10.0)], walker: WalkerBehaviour::BySlope },
            Triangle { v: [p(2.0, 0.0, 0.0), p(12.0, 3.0, 10.0), p(12.0, 0.0, 10.0)], walker: WalkerBehaviour::BySlope },
        ];
        let grid = WalkGrid::build(&tris, [0.0, -2.0, 14.0, 12.0], 0.25, Body::client());
        let walk = |walls: WallSlide| {
            // Off the cells' boundaries (a start on one stands where the diagonal's first step meets an eroded cell).
            let mut feet = p(8.1, 0.0, 3.1);
            let mut node = grid.locate(feet, 0.5).expect("a floor at the start");
            for _ in 0..40 {
                let to = p(feet.x, feet.y, feet.z + 0.1);
                (node, feet, _) = slide_supported_by(&grid, node, feet, to, f32::INFINITY, SUPPORT_M, WalkOffs::Landings, Bridges::Leap, walls);
            }
            feet
        };
        let (axes, diagonal) = (walk(WallSlide::Axes), walk(WallSlide::Diagonal));
        assert!((axes.x - 8.1).abs() < 0.05, "Axes: stands at the wall, at {axes:?}");
        assert!(diagonal.x > 8.6 && diagonal.z > axes.z, "Diagonal: along the wall, at {diagonal:?} (axes {axes:?})");
        // Square into a wall along an axis, Diagonal stays as Axes does (the capsule's projection on that wall is nil).
        let square = WalkGrid::build(
            &[floor(0.0, 0.0, 10.0, 5.0, 0.0).as_slice(), &[
                Triangle { v: [p(0.0, 0.0, 5.0), p(10.0, 0.0, 5.0), p(10.0, 3.0, 5.0)], walker: WalkerBehaviour::BySlope },
                Triangle { v: [p(0.0, 0.0, 5.0), p(10.0, 3.0, 5.0), p(0.0, 3.0, 5.0)], walker: WalkerBehaviour::BySlope },
            ]]
            .concat(),
            [0.0, 0.0, 10.0, 5.0],
            0.25,
            Body::client(),
        );
        let mut feet = p(5.1, 0.0, 3.1);
        let mut node = square.locate(feet, 0.5).expect("a floor at the start");
        for _ in 0..40 {
            let to = p(feet.x, feet.y, feet.z + 0.1);
            (node, feet, _) = slide_supported_by(&square, node, feet, to, f32::INFINITY, SUPPORT_M, WalkOffs::Landings, Bridges::Leap, WallSlide::Diagonal);
        }
        assert!((feet.x - 5.1).abs() < 0.05, "square into an axis wall: no slide, at {feet:?}");
        assert_eq!(Kinematics::default().wall_slide, WallSlide::Round);
    }

    /// [A313, `kin.walk_bridges`] Up a 0.75 m riser the pass walks off (the client's tick climbs it in a stride over the riser
    /// cell): a body walked from the bridge's take-off toward the top stalls at the face with [`Bridges::Leap`] (as the bench's
    /// missed jumps) and is on the top with [`Bridges::Walked`].
    #[test]
    fn a_walk_off_bridge_up_a_riser_is_walked_only_with_walk_bridges() {
        let (grid, bridge) = riser_bridge(0.75);
        let l = bridge.unwrap_or_else(|| panic!("no walk-off bridge up the 0.75 m riser: {:?}", grid.off_links()));
        let (a, b) = (grid.position(l.from), grid.position(l.to));
        let walk = |bridges: Bridges| {
            let (mut node, mut feet) = (l.from, a);
            let to = Vec3::new(b.x + (b.x - a.x), a.y, b.z + (b.z - a.z));
            for _ in 0..40 {
                let step = Vec3::new(feet.x + (to.x - a.x) / 40.0, feet.y, feet.z + (to.z - a.z) / 40.0);
                (node, feet, _) = slide_supported_by(&grid, node, feet, step, f32::INFINITY, SUPPORT_M, WalkOffs::Landings, bridges, WallSlide::Axes);
            }
            (node, feet)
        };
        let (_, stalled) = walk(Bridges::Leap);
        assert!(stalled.y < 0.05, "Leap: held at the face, at {stalled:?}");
        let (node, over) = walk(Bridges::Walked);
        assert!((grid.position(node).y - 0.75).abs() < 0.05 && over.x > 5.25, "Walked: on the top, at {over:?}");
        assert_eq!(Bridges::of(&Kinematics::default()), Bridges::Walked, "ON by default");
        assert_eq!(Bridges::of(&Kinematics { walk_bridges: false, ..Kinematics::default() }), Bridges::Leap);
    }

    /// [A313] A 1.0 m riser is over the client's step (0.80): the pass makes no walk-off bridge up it, so a body walked into it with
    /// [`Bridges::Walked`] still stays below: it needs the jump.
    #[test]
    fn a_riser_over_the_step_still_needs_the_jump() {
        let (grid, bridge) = riser_bridge(1.0);
        assert!(bridge.is_none(), "no walk-off up 1.0 m: {bridge:?}");
        let start = (0..grid.len() as NodeId)
            .filter(|&n| grid.position(n).y.abs() < 0.05 && (grid.position(n).z - 3.0).abs() < 0.2)
            .max_by(|&p, &q| grid.position(p).x.total_cmp(&grid.position(q).x))
            .expect("a floor at the foot");
        let a = grid.position(start);
        let (mut node, mut feet) = (start, a);
        for _ in 0..40 {
            let step = Vec3::new(feet.x + 0.05, feet.y, feet.z);
            (node, feet, _) = slide_supported_by(&grid, node, feet, step, f32::INFINITY, SUPPORT_M, WalkOffs::Landings, Bridges::Walked, WallSlide::Axes);
        }
        assert!(grid.position(node).y < 0.05 && feet.x < 5.25, "below the 1.0 m riser, at {feet:?}");
    }

    /// A wall across x at `x` from z0 to z1, 3 m high.
    pub fn wall_x(x: f32, z0: f32, z1: f32) -> [Triangle; 2] {
        let walker = WalkerBehaviour::BySlope;
        let (a, b, c, d) = (
            Vec3::new(x, 0.0, z0),
            Vec3::new(x, 0.0, z1),
            Vec3::new(x, 3.0, z1),
            Vec3::new(x, 3.0, z0),
        );
        [
            Triangle {
                v: [a, b, c],
                walker,
            },
            Triangle {
                v: [a, c, d],
                walker,
            },
        ]
    }

    /// A 40 x 40 m floor with a wall along x = 20 from z = 0 to z = 30:
    /// the way round is past z = 30.
    pub fn walled() -> WalkGrid {
        let mut triangles: Vec<Triangle> = floor(0.0, 0.0, 40.0, 40.0, 0.0).to_vec();
        triangles.extend(wall_x(20.0, 0.0, 30.0));
        WalkGrid::build(&triangles, [0.0, 0.0, 40.0, 40.0], 0.25, Body::default())
    }

    fn fix(time: u32, feet: Vec3, yaw: f32) -> Fix {
        Fix { fall: None, controller: None, gates: None, jump: None,
            time,
            alive: true,
            inserted: 100,
            feet: Some(feet),
            yaw,
            pitch: 0.0,
            keys: 0,
            speed: None,
        }
    }

    /// A302: between two worlds, the decided ticks with a walk key held and those the walk grid held the reckoning on (walked
    /// head-on into a wall: the slide stops it there); a body that stands is held on none, whatever is in its way.
    #[test]
    fn the_span_counts_walk_keys_and_the_ticks_the_grid_held() {
        let kin = Kinematics { blend_ticks: 1, ..Kinematics::default() };
        let grid = walled();
        let mut track = BodyTrack::default();
        // Facing +x (forward is (-sin a, cos a)), 2 m short of the wall at x = 20.
        let yaw = -std::f32::consts::FRAC_PI_2;
        let start = Vec3::new(18.0, 0.0, 10.0);
        track.fixed(fix(1_000, start, yaw), &kin, Some(&grid));
        assert_eq!(track.last_interval(), None, "a life's first world");
        for time in (1_050..=2_500).step_by(50) {
            track.decided(time, key::FORWARD, (0.0, 0.0), 0.0, &kin, Some(&grid));
        }
        track.fixed(fix(2_500, Vec3::new(19.6, 0.0, 10.0), yaw), &kin, Some(&grid));
        let walked = track.last_interval().unwrap();
        assert_eq!((walked.ticks, walked.walk_ticks), (30, 30));
        // About 2 m of walking reaches the wall well inside 1.5 s; the rest is held.
        assert!(walked.held_ticks >= 10 && walked.held_ticks < 30, "{walked:?}");
        for time in (2_550..=4_000).step_by(50) {
            track.decided(time, 0, (0.0, 0.0), 0.0, &kin, Some(&grid));
        }
        track.fixed(fix(4_000, Vec3::new(19.6, 0.0, 10.0), yaw), &kin, Some(&grid));
        let stood = track.last_interval().unwrap();
        // The first tick after the world still moves by the keys the world showed (none): nothing held, no walk key.
        assert_eq!((stood.ticks, stood.walk_ticks, stood.held_ticks), (30, 0, 0));
    }

    /// Between two worlds the keys meant a walk's length (the stuck
    /// watch compares it with how far the worlds show the body went), and
    /// nothing while it stood.
    #[test]
    fn the_way_the_keys_meant_between_two_worlds_is_kept() {
        let kin = Kinematics {
            blend_ticks: 1,
            // [A318] The step timing has its own test (`the_step_moves_with_the_input_before`); these numbers are the old one's.
            step_input: StepInput::Same,
            ..Kinematics::default()
        };
        let mut track = BodyTrack::default();
        let at = Vec3::new(5.0, 0.0, 5.0);
        track.fixed(fix(1_000, at, 0.0), &kin, None);
        assert_eq!(track.last_meant(), None, "a life's first world");
        for time in (1_050..=3_000).step_by(50) {
            track.decided(time, key::FORWARD, (0.0, 0.0), 0.0, &kin, None);
        }
        // The world shows it where it was: caught.
        track.fixed(fix(2_500, at, 0.0), &kin, None);
        let meant = track.last_meant().unwrap();
        assert!((meant - kin.walk[0] * 1.45).abs() < 1e-3, "{meant}");
        for time in (3_050..=4_500).step_by(50) {
            track.decided(time, 0, (0.0, 0.0), 0.0, &kin, None);
        }
        track.fixed(fix(4_000, at, 0.0), &kin, None);
        let meant = track.last_meant().unwrap();
        // The forward ticks up to 3 000 only.
        assert!((meant - kin.walk[0] * 0.5).abs() < 1e-3, "{meant}");
        track.fixed(fix(4_500, at, 0.0), &kin, None);
        assert!(track.last_meant().unwrap() < 1e-3, "it stood");
    }

    /// A world whose tick is not one the bot decided (it came newer than
    /// the last tick, or between two) has no reckoning to compare: the way
    /// the keys meant is unknown even for a body that stood (A87: four bots
    /// at rest were flagged stuck by a burst of such worlds; the stuck watch
    /// reads an unknown way by the keys, `unknown_meant_needs_keys`).
    #[test]
    fn a_world_off_the_decided_ticks_has_no_way_even_for_a_body_at_rest() {
        let kin = Kinematics {
            blend_ticks: 1,
            ..Kinematics::default()
        };
        let mut track = BodyTrack::default();
        let at = Vec3::new(5.0, 0.0, 5.0);
        track.fixed(fix(1_000, at, 0.0), &kin, None);
        for time in (1_050..=3_000).step_by(50) {
            track.decided(time, 0, (0.0, 0.0), 0.0, &kin, None);
        }
        track.fixed(fix(2_000, at, 0.0), &kin, None);
        assert!(track.last_meant().unwrap() < 1e-3, "on a tick: it stood");
        // Between two ticks, and past the last one.
        track.fixed(fix(2_525, at, 0.0), &kin, None);
        assert_eq!(track.last_meant(), None);
        track.fixed(fix(3_400, at, 0.0), &kin, None);
        assert_eq!(track.last_meant(), None);
    }

    /// The time since the world before is kept for the world that came, of the same life only, and an older world
    /// than the last has none.
    #[test]
    fn the_time_since_the_world_before_is_kept_for_the_world_that_came() {
        let kin = Kinematics::default();
        let mut track = BodyTrack::default();
        let at = Vec3::new(5.0, 0.0, 5.0);
        track.fixed(fix(1_000, at, 0.0), &kin, None);
        assert_eq!(track.gap_of(1_000), None, "a life's first world");
        track.fixed(fix(1_150, at, 0.0), &kin, None);
        assert_eq!(track.gap_of(1_150), Some(150));
        assert_eq!(track.gap_of(1_000), None, "only the last world's");
        track.fixed(fix(9_150, at, 0.0), &kin, None);
        assert_eq!(track.gap_of(9_150), Some(8_000));
        // An older world is not used.
        assert!(!track.fixed(fix(9_000, at, 0.0), &kin, None));
        assert_eq!(track.gap_of(9_000), None);
        assert_eq!(track.gap_of(9_150), Some(8_000));
    }

    #[test]
    fn the_body_is_moved_on_by_its_inputs_and_put_back_by_a_world() {
        // Speeds reached at once, to count the metres.
        let kin = Kinematics {
            blend_ticks: 1,
            // [A318] The step timing has its own test (`the_step_moves_with_the_input_before`); these numbers are the old one's.
            step_input: StepInput::Same,
            ..Kinematics::default()
        };
        let mut track = BodyTrack::default();
        assert!(track.estimate().is_none());
        // Inputs before any world are kept for when one comes.
        for time in (1_050..=2_000).step_by(50) {
            track.decided(time, key::FORWARD, (0.0, 0.0), 0.0, &kin, None);
        }
        assert!(track.fixed(fix(1_000, Vec3::new(5.0, 0.0, 5.0), 0.0), &kin, None));
        let at = *track.estimate().unwrap();
        assert_eq!(at.time, 2_000);
        // Forward at yaw 0 is +z; the keys of a tick move the body from the
        // next one: 19 ticks of walking.
        assert!(
            (at.feet.z - (5.0 + kin.walk[0] * 0.95)).abs() < 1e-3,
            "{at:?}"
        );
        assert!((at.feet.x - 5.0).abs() < 1e-3);
        // A world of a later tick: the body is put where it shows, the
        // ticks after it played again, and how far off the reckoning was is
        // kept.
        track.decided(2_050, key::FORWARD, (0.0, 0.0), 0.0, &kin, None);
        // The world has its tick's keys: forward.
        let walking = Fix { fall: None, controller: None, gates: None, jump: None,
            keys: key::FORWARD,
            ..fix(1_500, Vec3::new(5.0, 0.0, 6.0), 0.0)
        };
        assert!(!track.fixed(walking, &kin, None));
        let error = track.last_error().unwrap();
        assert!(
            (error - (kin.walk[0] * 0.45 - 1.0).abs()).abs() < 1e-3,
            "{error}"
        );
        let at = *track.estimate().unwrap();
        assert!(
            (at.feet.z - (6.0 + kin.walk[0] * 0.55)).abs() < 1e-3,
            "{at:?}"
        );
        // An older world is not used.
        assert!(!track.fixed(fix(1_400, Vec3::new(0.0, 0.0, 0.0), 0.0), &kin, None));
        // A turn is applied at its tick: a quarter turn, then forward goes
        // to -x.
        track.decided(
            2_100,
            0,
            (std::f32::consts::FRAC_PI_2, 0.0),
            0.0,
            &kin,
            None,
        );
        let before = track.estimate().unwrap().feet;
        track.decided(2_150, key::FORWARD, (0.0, 0.0), 0.0, &kin, None);
        assert_eq!(
            track.estimate().unwrap().feet,
            before,
            "the keys move it a tick later"
        );
        track.decided(2_200, key::FORWARD, (0.0, 0.0), 0.0, &kin, None);
        let after = track.estimate().unwrap().feet;
        assert!(after.x < before.x - 0.1 && (after.z - before.z).abs() < 1e-3);
        // Dead: nothing reckoned; alive again with a new spawn time is a
        // new life.
        track.fixed(
            Fix { fall: None, controller: None, gates: None, jump: None,
                alive: false,
                feet: None,
                ..fix(2_000, Vec3::ZERO, 0.0)
            },
            &kin,
            None,
        );
        assert!(track.dead() && track.estimate().is_none());
        assert!(track.fixed(
            Fix { fall: None, controller: None, gates: None, jump: None,
                inserted: 3_000,
                ..fix(3_200, Vec3::new(1.0, 0.0, 1.0), 0.0)
            },
            &kin,
            None
        ));
    }

    /// A body moves at its profile's speed level (its skills, its weight)
    /// until a world shows the life's own; a new life starts from the
    /// profile's again.
    #[test]
    fn a_body_moves_at_its_profiles_level_until_a_world_shows_its_own() {
        // Speeds reached at once, to count the metres.
        let kin = Kinematics {
            blend_ticks: 1,
            // [A318] The step timing has its own test (`the_step_moves_with_the_input_before`); these numbers are the old one's.
            step_input: StepInput::Same,
            ..Kinematics::default()
        };
        let walk = |track: &mut BodyTrack, from: u32, to: u32| {
            for time in (from..=to).step_by(50) {
                track.decided(time, key::FORWARD, (0.0, 0.0), 0.0, &kin, None);
            }
        };
        let mut track = BodyTrack::default();
        assert_eq!(track.level(), 1.0);
        track.set_prior_level(Some(0.9));
        assert_eq!(track.level(), 0.9);
        track.fixed(fix(0, Vec3::ZERO, 0.0), &kin, None);
        walk(&mut track, 50, 1_000);
        // 19 ticks of walking at 0.9 of the walk.
        let z = track.estimate().unwrap().feet.z;
        assert!((z - kin.walk[0] * 0.9 * 0.95).abs() < 1e-3, "{z}");
        // A world shows it walking at 1.1: that is the life's level.
        let walking = Fix { fall: None, controller: None, gates: None, jump: None,
            keys: key::FORWARD,
            speed: Some(kin.walk[0] * 1.1),
            ..fix(1_000, Vec3::ZERO, 0.0)
        };
        track.fixed(walking, &kin, None);
        assert!((track.level() - 1.1).abs() < 1e-5);
        // A new life: the profile's again.
        track.fixed(
            Fix { fall: None, controller: None, gates: None, jump: None,
                inserted: 5_000,
                ..fix(5_000, Vec3::ZERO, 0.0)
            },
            &kin,
            None,
        );
        assert_eq!(track.level(), 0.9);
        // Nonsense is not taken.
        track.set_prior_level(Some(f32::NAN));
        assert_eq!(track.level(), 1.0);
    }

    /// [A313] With the legs' term set, a world's speed is read without it (the level stays the rest of the factor) and the body
    /// moves by both: a leg under 20 % (0.9) and a world showing it walk at 0.9 of the walk is a level of 1; at 0.81 a level of 0.9.
    #[test]
    fn a_hurt_legs_term_is_kept_out_of_the_level_and_moves_the_body() {
        // Worlds with no decided ticks before them: read as they come ([`LevelRead::Any`]; the settled read is tested apart).
        let kin = Kinematics { blend_ticks: 1, level_read: LevelRead::Any, ..Kinematics::default() };
        let mut track = BodyTrack::default();
        track.set_legs(Some(0.9));
        assert!((track.level() - 0.9).abs() < 1e-6);
        let walking = |speed: f32, time: u32| Fix { fall: None, controller: None, gates: None, jump: None, keys: key::FORWARD, speed: Some(speed), ..fix(time, Vec3::ZERO, 0.0) };
        track.fixed(walking(kin.walk[0] * 0.9, 0), &kin, None);
        assert!((track.level() - 0.9).abs() < 1e-5, "the level is 1, the legs 0.9: {}", track.level());
        track.fixed(walking(kin.walk[0] * 0.81, 1_000), &kin, None);
        assert!((track.level() - 0.81).abs() < 1e-5, "{}", track.level());
        // The leg mended: the level alone.
        track.set_legs(Some(1.0));
        assert!((track.level() - 0.9).abs() < 1e-5);
        track.set_legs(None);
        assert!((track.level() - 0.9).abs() < 1e-5);
    }

    /// [A388 (e) gap 18] A body the bots believe carries a battery moves at its kit's empty-hands level (the last computed value) with
    /// the battery's term from the game data, never under 0; back at the kit's own once it holds none.
    #[test]
    fn a_carriers_level_is_its_kits_empty_hands_level_with_the_batterys_term() {
        let mut track = BodyTrack::default();
        track.set_speed_candidates(vec![0.83, 0.78]);
        let kit = track.level();
        track.set_hands(Hands::Battery);
        let expected = survarium::v026g::bot_skills::carried_battery_term().map_or(kit, |term| (0.78 + term).max(0.0));
        assert!((track.level() - expected).abs() < 1e-6, "{} {expected}", track.level());
        track.set_hands(Hands::Kit);
        assert!((track.level() - kit).abs() < 1e-6);
    }

    /// [A331] [`LevelSource::Computed`]: a settled world's reading takes the nearest of the kit's values when within
    /// [`LEVEL_SNAP`], stands when farther (a battery's -0.05), and is dropped beyond [`LEVEL_REACH`]; before any, the primary's.
    #[test]
    fn a_reading_picks_the_kits_computed_level() {
        let kin = Kinematics::default();
        let walked = |track: &mut BodyTrack, at: u32, speed: f32| {
            for k in 1..=7u32 {
                track.decided(at + k * 50, key::FORWARD, (0.0, 0.0), 0.0, &kin, None);
            }
            track.fixed(Fix { fall: None, controller: None, gates: None, jump: None, keys: key::FORWARD, speed: Some(speed), ..fix(at + 400, Vec3::ZERO, 0.0) }, &kin, None);
            track.level()
        };
        let mut track = BodyTrack::default();
        track.set_speed_candidates(vec![0.83, 0.78]);
        assert!((track.level() - 0.83).abs() < 1e-6, "the primary's before any reading");
        track.fixed(fix(0, Vec3::ZERO, 0.0), &kin, None);
        assert!((walked(&mut track, 0, 3.71 * 0.79) - 0.78).abs() < 1e-6, "snapped to the other weapon's");
        assert!((walked(&mut track, 1_000, 3.71 * 0.73) - 0.73).abs() < 1e-5, "a battery's -0.05 stands");
        assert!((walked(&mut track, 2_000, 3.71 * 0.5) - 0.73).abs() < 1e-5, "beyond the reach: dropped");
        // A heavy kit's 0.8 that the old band dropped.
        let mut old = BodyTrack::default();
        let measured = Kinematics { level_source: LevelSource::Measured, ..Kinematics::default() };
        old.fixed(fix(0, Vec3::ZERO, 0.0), &measured, None);
        for k in 1..=7u32 {
            old.decided(k * 50, key::FORWARD, (0.0, 0.0), 0.0, &measured, None);
        }
        old.fixed(Fix { fall: None, controller: None, gates: None, jump: None, keys: key::FORWARD, speed: Some(3.71 * 0.8), ..fix(400, Vec3::ZERO, 0.0) }, &measured, None);
        assert!((old.level() - 1.0).abs() < 1e-6, "the old band drops 0.8");
    }

    /// [A318] [`LevelRead::Settled`]: a world in the fade after a key change (its speed between the two keys') leaves the level as it
    /// was; once the last `blend_ticks` ticks held the same keys, the world's speed over those keys' sets it.
    #[test]
    fn the_level_is_read_only_from_a_settled_world() {
        let kin = Kinematics::default();
        let mut track = BodyTrack::default();
        track.fixed(fix(0, Vec3::ZERO, 0.0), &kin, None);
        let world = |time: u32, speed: f32| Fix { fall: None, controller: None, gates: None, jump: None, keys: key::FORWARD, speed: Some(speed), ..fix(time, Vec3::ZERO, 0.0) };
        // Two ticks into a walk from rest: in the fade (3.18 m/s of 3.71 would read 0.857).
        for k in 1..=2u32 {
            track.decided(k * 50, key::FORWARD, (0.0, 0.0), 0.0, &kin, None);
        }
        track.fixed(world(150, 3.18), &kin, None);
        assert!((track.level() - 1.0).abs() < 1e-6, "a fade's speed is no level: {}", track.level());
        // Settled: six ticks of the same keys before the world.
        for k in 3..=9u32 {
            track.decided(k * 50, key::FORWARD, (0.0, 0.0), 0.0, &kin, None);
        }
        track.fixed(world(500, 3.71 * 0.95), &kin, None);
        assert!((track.level() - 0.95).abs() < 1e-5, "settled: {}", track.level());
    }

    #[test]
    fn a_wall_stops_the_reckoned_body_and_it_slides_along() {
        let grid = walled();
        // Speeds reached at once, to count the metres.
        let kin = Kinematics {
            blend_ticks: 1,
            ..Kinematics::default()
        };
        let mut track = BodyTrack::default();
        // At x = 17, facing +x (yaw -π/2), walking into the wall for 2 s.
        let yaw = -std::f32::consts::FRAC_PI_2;
        assert!((crate::v026g::bots::kin::forward(yaw)[0] - 1.0).abs() < 1e-5);
        track.fixed(fix(0, Vec3::new(17.0, 0.0, 10.0), yaw), &kin, Some(&grid));
        assert!(track.estimate().unwrap().node.is_some());
        for time in (50..=2_000).step_by(50) {
            track.decided(time, key::FORWARD, (0.0, 0.0), 0.0, &kin, Some(&grid));
        }
        let at = track.estimate().unwrap();
        // The body's radius keeps it short of the wall.
        assert!(at.feet.x < 19.8 && at.feet.x > 19.0, "{at:?}");
        assert!((at.feet.z - 10.0).abs() < 0.2);
        // Diagonally into it: it slides along the wall in z.
        let yaw = -std::f32::consts::FRAC_PI_4;
        let mut track = BodyTrack::default();
        track.fixed(fix(0, Vec3::new(18.5, 0.0, 10.0), yaw), &kin, Some(&grid));
        for time in (50..=2_000).step_by(50) {
            track.decided(time, key::FORWARD, (0.0, 0.0), 0.0, &kin, Some(&grid));
        }
        let at = track.estimate().unwrap();
        assert!(at.feet.x < 19.8 && at.feet.z > 13.0, "{at:?}");
    }

    /// [press forecast] A wall across x (a vertical quad from z0 to z1, y0 up to y1): the pit's sides the capsule meets.
    fn pit_wall(x: f32, z0: f32, z1: f32, y0: f32, y1: f32) -> [Triangle; 2] {
        let walker = WalkerBehaviour::BySlope;
        let (a, b, c, d) = (Vec3::new(x, y0, z0), Vec3::new(x, y0, z1), Vec3::new(x, y1, z1), Vec3::new(x, y1, z0));
        [Triangle { v: [a, b, c], walker }, Triangle { v: [a, c, d], walker }]
    }

    /// [press forecast] A gap with the client's walker: the floor at y 0 to x 10, a pit 1 m deep from 10 to 11.2 with its two
    /// walls, the far floor at y 0 again from 11.2 on (z 0..10); a body walked +x from x 6 for 0.4 s with forward held (at the cap
    /// from its 6th step), as the reckoning has it; the press's link across the pit.
    fn press_gap() -> (WalkGrid, Kinematics, Estimate) {
        let mut triangles: Vec<Triangle> = floor(0.0, 0.0, 10.0, 10.0, 0.0).to_vec();
        triangles.extend(floor(10.0, 0.0, 11.2, 10.0, -1.0));
        triangles.extend(floor(11.2, 0.0, 20.0, 10.0, 0.0));
        triangles.extend(pit_wall(10.0, 0.0, 10.0, -1.0, 0.0));
        triangles.extend(pit_wall(11.2, 0.0, 10.0, -1.0, 0.0));
        let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default()).with_client_walker(&triangles);
        let kin = Kinematics { jump_arc: true, ..Kinematics::default() };
        assert_eq!(kin.jump_flight, JumpFlight::Controller, "the default");
        let yaw = -std::f32::consts::FRAC_PI_2;
        let mut track = BodyTrack::default();
        track.fixed(fix(0, Vec3::new(6.0, 0.0, 5.0), yaw), &kin, Some(&grid));
        for time in (50..=400).step_by(50) {
            track.decided(time, key::FORWARD, (0.0, 0.0), 0.0, &kin, Some(&grid));
        }
        (grid, kin, *track.estimate().unwrap())
    }

    fn gap_plan(walk: u32, press_in: u32) -> PressPlan {
        PressPlan { walk, press_in, take_off: Vec3::new(9.9, 0.0, 5.0), landing: Vec3::new(11.7, 0.0, 5.0), after: AfterLanding::Hold }
    }

    /// Where a forecast ends: the rest, or the feet still in the air; none with no flight.
    fn end_of(outcome: PressOutcome) -> Option<Vec3> {
        match outcome {
            PressOutcome::Lands { rest } | PressOutcome::Short { rest } | PressOutcome::Over { rest } => Some(rest),
            PressOutcome::NotDown { at } => Some(at),
            PressOutcome::NoFlight => None,
        }
    }

    /// [press forecast] The match's one forecast a poll: taken once in a poll, free again in the next.
    #[test]
    fn the_press_token_gives_one_forecast_a_poll() {
        let mut token = PressToken::default();
        token.begin(50);
        assert!(token.take());
        assert!(!token.take(), "the second forecast of the poll");
        token.begin(50);
        assert!(!token.take(), "the same poll begun again by the next bot");
        token.begin(100);
        assert!(token.take(), "the next poll");
    }

    /// [press forecast] On the gap, from the walking body: some press lands on the far floor and stays (`motor::is_up`), and every
    /// press called a landing rests on the far floor; every press that ends in the pit or on the near floor is neither a landing
    /// nor `Over`. A press with a side key starts no flight of the client's.
    #[test]
    fn a_press_forecast_tells_a_landing_press_from_a_short_one() {
        let (grid, kin, at) = press_gap();
        let world = PressWorld { kin: &kin, level: 1.0, grid: &grid };
        let outcomes: Vec<PressOutcome> = (0..20).map(|k| press_forecast(&at, &gap_plan(key::FORWARD, k), &world)).collect();
        let lands: Vec<usize> = (0..outcomes.len()).filter(|&k| matches!(outcomes[k], PressOutcome::Lands { .. })).collect();
        assert!(!lands.is_empty(), "from {:?}: {outcomes:?}", at.feet);
        for (k, outcome) in outcomes.iter().enumerate() {
            let end = end_of(*outcome).unwrap_or_else(|| panic!("press {k}: no flight"));
            // On the far floor: at its height, past where the near floor's rim holds the capsule (its edge at x 10, the capsule's
            // radius under 0.4 m); a capsule may stand on the far rim with its centre short of x 11.2.
            let on_far_floor = end.x > 10.5 && end.y.abs() < 0.05;
            // A landing is on the far floor; a press that ends in the pit or on the near floor is never one. One far past the
            // landing is `Over` (the motor's `is_up` keeps to `UP_NEAR_M` of it).
            if matches!(outcome, PressOutcome::Lands { .. }) {
                assert!(on_far_floor, "press {k}: {outcome:?}");
            }
            if !on_far_floor {
                assert!(!matches!(outcome, PressOutcome::Lands { .. } | PressOutcome::Over { .. }), "press {k}: {outcome:?}");
            }
        }
        assert_eq!(press_forecast(&at, &gap_plan(key::FORWARD | key::RIGHT, 0), &world), PressOutcome::NoFlight, "a side key");
    }

    /// [press forecast] The cost of a forecast on the gap: 20 presses (0-19 ground ticks before the press), 50 times, twice; the
    /// clock is around the loop alone. Prints ms a forecast and the press clock's ns a controller step.
    #[test]
    #[ignore = "a measurement"]
    fn press_forecast_cost() {
        let (grid, kin, at) = press_gap();
        let world = PressWorld { kin: &kin, level: 1.0, grid: &grid };
        let _ = kept_clock::take(kept_clock::Of::Press);
        for round in 0..2 {
            let started = std::time::Instant::now();
            let mut forecasts = 0u32;
            for _ in 0..50 {
                for k in 0..20 {
                    std::hint::black_box(press_forecast(&at, &gap_plan(key::FORWARD, k), &world));
                    forecasts += 1;
                }
            }
            let ns = started.elapsed().as_nanos() as f64;
            let kept_clock::Counted { steps, ns: step_ns, .. } = kept_clock::take(kept_clock::Of::Press);
            eprintln!(
                "PRESS COST round {round}: {forecasts} forecasts, {:.3} ms a forecast (the loop), {} controller steps, {:.1} a forecast, {} ns a step (the press clock)",
                ns / 1e6 / f64::from(forecasts),
                steps,
                steps as f64 / f64::from(forecasts),
                step_ns.checked_div(steps).unwrap_or(0)
            );
        }
    }

    /// [A318] The jump arc and the reckoning's fall do not overlap (fx-zones' review): a world 820 ms into a sprint jump (past the old
    /// 800 ms air window, inside its air phase: 845 ms, [A364 P6]) with the body 1 m over its floor keeps the arc and no fall, and its feet follow the arc, not the floor; a
    /// press while the body falls starts no jump (`on_ground`).
    #[test]
    fn a_jump_arc_and_a_fall_do_not_overlap() {
        let grid = walled();
        let kin = Kinematics { jump_arc: true, ..Kinematics::default() };
        let run = key::FORWARD | key::SPRINT;
        let mut track = BodyTrack::default();
        track.fixed(fix(0, Vec3::new(5.0, 0.0, 5.0), 0.0), &kin, Some(&grid));
        for time in (50..=300).step_by(50) {
            track.decided(time, run, (0.0, 0.0), 0.0, &kin, Some(&grid));
        }
        track.decided(350, run | key::JUMP, (0.0, 0.0), 0.0, &kin, Some(&grid));
        for time in (400..=1_150).step_by(50) {
            track.decided(time, run, (0.0, 0.0), 0.0, &kin, Some(&grid));
        }
        track.fixed(fix(1_170, Vec3::new(5.0, 1.0, 9.0), 0.0), &kin, Some(&grid));
        let at = *track.estimate().unwrap();
        assert!(at.arc.is_some() && at.fall == Fall::Ground, "the arc's, not a fall: {at:?}");
        track.decided(1_200, run, (0.0, 0.0), 0.0, &kin, Some(&grid));
        let next = *track.estimate().unwrap();
        assert!(next.feet.y > 0.5, "the feet follow the arc, not the floor: {next:?}");
        // A press while falling starts nothing.
        let falling = Estimate { fall: Fall::Falling { speed: 1.0 }, arc: None, ..at };
        let pressed = advance(
            falling,
            Tick { time: at.time + TICK_MS, keys: key::JUMP, turn: (0.0, 0.0), kick: 0.0, jump: JumpGate::Open, legs_broken: false },
            &kin,
            1.0,
            Some(&grid),
            None,
            Role::Reckoning,
            false,
        );
        assert!(pressed.arc.is_none(), "{pressed:?}");
    }

    /// [A325f] Two legs holding `leg_damage`: the walk keys move the body nowhere until the first affect ends, then it walks;
    /// one leg: the sprint keys move it at the run's speed, not the sprint's. The world's leg state holds over the ticks that came
    /// before it was known (a world fixes the body and its ticks are played again under it).
    #[test]
    fn leg_damage_stands_the_body_on_two_legs_and_stops_the_sprint_on_one() {
        let grid = walled();
        let kin = Kinematics::default();
        let walk = |legs: LegDamage, keys: u32, until: u32| {
            let mut track = BodyTrack::default();
            track.fixed(fix(1_000, Vec3::new(5.0, 0.0, 5.0), 0.0), &kin, Some(&grid));
            for time in (1_050..=until).step_by(50) {
                track.decided(time, keys, (0.0, 0.0), 0.0, &kin, Some(&grid));
            }
            // The world that shows the legs comes after those ticks (a later world: an older one is not taken).
            track.set_leg_damage(legs);
            track.fixed(fix(1_050, Vec3::new(5.0, 0.0, 5.0), 0.0), &kin, Some(&grid));
            track.estimate().unwrap().feet.distance_xz(Vec3::new(5.0, 0.0, 5.0))
        };
        let both = LegDamage::Both { first: 2_000, second: 3_000 };
        assert!(walk(both, key::FORWARD, 2_000) < 1e-3, "no walk while both legs hold it");
        assert!(walk(both, key::FORWARD, 2_500) > 0.5, "it walks once the first ends");
        let run = key::FORWARD | key::SPRINT;
        let (sound, one) = (walk(LegDamage::Sound, run, 3_000), walk(LegDamage::One { until: 9_000 }, run, 3_000));
        assert!(one < sound - 1.0, "one leg runs, the sound body sprints: {one} {sound}");
        assert!((walk(LegDamage::One { until: 9_000 }, key::FORWARD, 3_000) - one).abs() < 1e-3, "one leg's sprint is its run");
    }

    /// [A318] With `kin.jump_arc` a press in place starts the client's jump (the body rises, then stands where it was at the
    /// clip's end) unless the gate is shut (a carrier, a low bar): then the press does nothing; with the switch off, no arc.
    #[test]
    fn a_jump_arc_starts_only_through_the_gate() {
        let grid = walled();
        let on = Kinematics { jump_arc: true, ..Kinematics::default() };
        let run = |kin: &Kinematics, may: bool| {
            let mut track = BodyTrack::default();
            track.fixed(fix(0, Vec3::new(10.0, 0.0, 10.0), 0.0), kin, Some(&grid));
            track.set_may_jump(may);
            track.decided(50, key::JUMP, (0.0, 0.0), 0.0, kin, Some(&grid));
            let mut top = 0.0f32;
            for time in (100..=1_000).step_by(50) {
                track.decided(time, 0, (0.0, 0.0), 0.0, kin, Some(&grid));
                top = top.max(track.estimate().unwrap().feet.y);
            }
            (top, *track.estimate().unwrap())
        };
        let (top, at) = run(&on, true);
        assert!(top > 0.9, "the clip's rise: {top}");
        assert!(at.arc.is_none() && at.feet.y.abs() < 1e-3 && at.node.is_some(), "{at:?}");
        assert!(at.feet.distance_xz(Vec3::new(10.0, 0.0, 10.0)) < 0.05, "no keys: no travel, {at:?}");
        let (top, at) = run(&on, false);
        assert!(top.abs() < 1e-3 && at.arc.is_none(), "shut gate: {top} {at:?}");
        let (top, _) = run(&Kinematics { jump_arc: false, ..Kinematics::default() }, true);
        assert!(top.abs() < 1e-3, "switch off: {top}");
    }

    /// A body that walks off a ledge lands on the floor below, though the
    /// drop skips the cells eroded at the ledge's edge.
    #[test]
    fn a_body_walks_off_a_ledge_to_the_floor_below() {
        // A block 2 m high from x 0 to 10.1 (its top and its face) on the
        // ground: the ground at the face's foot is eroded, and the drop
        // from the top's last floor skips that cell.
        let mut triangles: Vec<Triangle> = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
        triangles.extend(floor(0.0, 0.0, 10.1, 10.0, 2.0));
        triangles.extend(wall_x(10.1, 0.0, 10.0).map(|mut t| {
            t.v.iter_mut().for_each(|v| v.y = v.y.min(2.0));
            t
        }));
        let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default());
        let start = grid.locate(Vec3::new(8.0, 2.0, 5.0), 0.5).unwrap();
        let skips = (0..grid.len() as NodeId).any(|n| {
            grid.links(n).any(|(m, kind)| {
                kind == LinkKind::Drop && grid.position(n).distance_xz(grid.position(m)) > 0.4
            })
        });
        assert!(skips, "the drops here skip a cell");
        let (mut node, mut feet) = (start, grid.position(start));
        // At a slant to the edge, as a body steering rarely walks square
        // to it: it goes over, not along.
        for _ in 0..40 {
            let to = feet + Vec3::new(0.25, 0.0, 0.03);
            (node, feet, _) = slide(&grid, node, feet, to);
        }
        assert!(feet.x > 11.0 && feet.y.abs() < 0.1, "{feet:?}");
        assert_eq!(grid.locate(feet, 0.5), Some(node));
    }

    /// The stand-in's body at a ledge is held by the client's capsule: [`slide_supported`] lets the feet go past the last floor's
    /// boundary and drops them only [`SUPPORT_M`] past its centre, where [`slide_capped`] falls at the cell boundary; a body walking
    /// along the edge stays up.
    #[test]
    fn a_body_at_a_ledge_is_held_to_the_clients_support_not_the_lattices_boundary() {
        let mut triangles: Vec<Triangle> = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
        triangles.extend(floor(0.0, 0.0, 10.1, 10.0, 2.0));
        triangles.extend(wall_x(10.1, 0.0, 10.0).map(|mut t| {
            t.v.iter_mut().for_each(|v| v.y = v.y.min(2.0));
            t
        }));
        let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default());
        let start = grid.locate(Vec3::new(8.0, 2.0, 5.0), 0.5).unwrap();
        // The last floor cell centre of the top along the walk.
        let last = (0..grid.len() as NodeId)
            .map(|n| grid.position(n))
            .filter(|p| p.y > 1.9 && (p.z - 5.0).abs() < 0.2)
            .map(|p| p.x)
            .fold(f32::MIN, f32::max);
        let first_fall = |held: bool| {
            let (mut node, mut feet) = (start, grid.position(start));
            for _ in 0..80 {
                let (before, to) = (feet, feet + Vec3::new(0.05, 0.0, 0.0));
                (node, feet, _) = if held { slide_supported(&grid, node, feet, to, grid.body().step, SUPPORT_M) } else { slide_capped(&grid, node, feet, to, grid.body().step) };
                if feet.y < 1.0 {
                    // Where the feet were the tick before the fall (the fall puts them on the landing).
                    return Some(before.x - last);
                }
            }
            None
        };
        let (lattice, held) = (first_fall(false).expect("falls"), first_fall(true).expect("falls"));
        assert!(lattice < 0.2, "the lattice drops the body at the boundary: {lattice}");
        assert!(held > SUPPORT_M - 0.1 && held < SUPPORT_M + 0.35, "the capsule holds it to about the support: {held}");
        // Along the edge at 0.3 m past the last centre, it stays up for 4 m.
        let mut node = grid.locate(Vec3::new(last, 2.0, 5.0), 0.5).unwrap();
        let mut feet = Vec3::new(last + 0.3, 2.0, 5.0);
        for _ in 0..80 {
            let to = feet + Vec3::new(0.0, 0.0, 0.05);
            (node, feet, _) = slide_supported(&grid, node, feet, to, grid.body().step, SUPPORT_M);
        }
        assert!(feet.y > 1.9, "along the edge it stays up: {feet:?}");
    }

    /// [A318] The client's fall ([`fall_step`]): a body going over a 3 m drop sinks 0.05 m a tick for five ticks (the speed at each tick's start
    /// under 2 m/s: 0, 0.49, 0.98, 1.47, 1.96), then by the speed at the tick's start (2.45, 2.94 m/s, ...), as fx-gear-2's probe of
    /// the port's `step_down` 0x7E1B0 shows; it lands on the floor and stays.
    #[test]
    fn the_client_fall_starts_with_five_slow_ticks() {
        let (top0, floor) = (3.0f32, 0.0f32);
        let mut fall = Fall::Ground;
        let mut top = top0;
        let mut drops = Vec::new();
        for _ in 0..40 {
            let mut feet = Vec3::new(0.0, floor, 0.0);
            fall = fall_step(fall, top, &mut feet, 0.8);
            drops.push(top - feet.y);
            top = feet.y;
            if fall == Fall::Ground {
                break;
            }
        }
        for d in &drops[..5] {
            assert!((d - 0.05).abs() < 1e-5, "slow: {drops:?}");
        }
        assert!((drops[5] - 2.45 * TICK_S).abs() < 1e-4 && (drops[6] - 2.94 * TICK_S).abs() < 1e-4, "then the start speed * dt: {drops:?}");
        assert_eq!(fall, Fall::Ground);
        assert!(top.abs() < 1e-6, "on the floor: {top}");
        // A walk across a floor no lower than the step stays on the ground.
        let mut feet = Vec3::new(0.0, 0.5, 0.0);
        assert_eq!(fall_step(Fall::Ground, 1.0, &mut feet, 0.8), Fall::Ground);
    }

    /// [A318] [`SpeedCap::Client`]: a sprint released moves at the walk's cap (3.5 m/s) on its first tick, the client's `max_speed`
    /// 0x2DC010, while the blend still carries the sprint's speed; with the cap off it carries it (4.75 m/s); a sprint is not cut.
    #[test]
    fn a_released_sprint_drops_to_the_walk_cap_at_once() {
        use super::super::kin::SpeedCap;
        let run = |speed_cap: SpeedCap| {
            let kin = Kinematics { speed_cap, step_input: StepInput::Same, ..Kinematics::default() };
            let mut track = BodyTrack::default();
            track.fixed(fix(0, Vec3::new(0.0, 0.0, 0.0), 0.0), &kin, None);
            let mut speeds = Vec::new();
            for k in 1..=30u32 {
                let keys = if k <= 20 { key::FORWARD | key::SPRINT } else { key::FORWARD };
                track.decided(k * 50, keys, (0.0, 0.0), 0.0, &kin, None);
                let v = track.estimate().unwrap().velocity;
                speeds.push(v[0].hypot(v[1]));
            }
            speeds
        };
        let (on, off) = (run(SpeedCap::Client), run(SpeedCap::Off));
        // Tick 21 releases the sprint; the move into tick 22 is the first by its keys (speeds[21]).
        assert!((on[19] - 5.2562).abs() < 1e-3 && (off[19] - 5.2562).abs() < 1e-3, "sprinting: {on:?}");
        assert!((on[21] - 3.71).abs() < 1e-3, "the walk cap at once: {on:?}");
        assert!(off[21] > 4.8, "the blend alone carries the sprint: {off:?}");
        assert!(on.iter().all(|v| *v <= 5.3 + 1e-3));
    }

    /// [A366] A body walking into cells the grid has no floor in, where the client's walker still has the ground (a beam eroded the
    /// cells; a floor 5 m down under them), stays on the ground: no fall through it. Without the walker it falls (the grid alone).
    #[test]
    fn a_body_walks_over_a_grid_hole_on_the_walkers_ground() {
        let mut grid_tris: Vec<Triangle> = floor(0.0, 0.0, 4.0, 10.0, 5.0).to_vec();
        grid_tris.extend(floor(6.0, 0.0, 12.0, 10.0, 5.0));
        grid_tris.extend(floor(0.0, 0.0, 12.0, 10.0, 0.0));
        let ground: Vec<Triangle> = floor(0.0, 0.0, 12.0, 10.0, 5.0).to_vec();
        let bare = WalkGrid::build(&grid_tris, [0.0, 0.0, 12.0, 10.0], 0.25, Body::default());
        let walker = WalkGrid::build(&grid_tris, [0.0, 0.0, 12.0, 10.0], 0.25, Body::default()).with_client_walker(&ground);
        let yaw = -std::f32::consts::FRAC_PI_2;
        // Walking +x from x 2 for 1.5 s (into the hole's cells): the lowest height the feet had.
        let lowest = |grid: &WalkGrid| {
            let kin = Kinematics { blend_ticks: 1, ..Kinematics::default() };
            let mut track = BodyTrack::default();
            track.fixed(fix(0, Vec3::new(2.0, 5.0, 5.0), yaw), &kin, Some(grid));
            let mut low = f32::INFINITY;
            for time in (50..=1_500).step_by(50) {
                track.decided(time, key::FORWARD, (0.0, 0.0), 0.0, &kin, Some(grid));
                low = low.min(track.estimate().unwrap().feet.y);
            }
            (low, track.estimate().unwrap().feet.x)
        };
        let (held, x) = lowest(&walker);
        // On the ground over the hole's edge cells (the grid's slide holds the walk short of the cells it has no floor in, as at a
        // wall: across it the client's own step carries it, the kept controller).
        assert!(held > 4.9 && x > 4.5, "on the ground over the hole: {held} at x {x}");
        let (fell, _) = lowest(&bare);
        assert!(fell < 4.8, "the grid alone falls: {fell}");
    }

    /// The kept controller starts at a world from the client's own saved block (exactness, Mamayev Kurgan cases 12 and 14): a body
    /// crouched under a beam with the key released and no room to stand starts crouched at the world's feet and stays down while it
    /// walks under it; a world without the block puts the client's body down crouched there too, the floor leaving a standing
    /// capsule no room ([`put_down`]).
    #[test]
    fn a_world_that_saved_a_crouched_controller_keeps_the_body_crouched() {
        let mut triangles: Vec<Triangle> = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
        // A beam 1.3 m up over x 2-8: room for the crouched capsule (1.1 m), none for the standing one (1.8 m).
        triangles.extend(floor(2.0, 0.0, 8.0, 10.0, 1.3));
        let walker = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default()).with_client_walker(&triangles);
        let kin = Kinematics { blend_ticks: 1, ..Kinematics::default() };
        let feet = Vec3::new(4.0, 0.0, 5.0);
        let saved = Saved {
            feet,
            jumping: false,
            input_crouch: false,
            logic_crouch: true,
            capsule_crouch: true,
            can_stand: false,
            colliding_with_player: false,
            velocity: Vec3::ZERO,
            support_normal: Vec3::new(0.0, 1.0, 0.0),
            ceiling_normal: Vec3::new(0.0, -1.0, 0.0),
            ceiling_slide: Vec3::ZERO,
        };
        let yaw = -std::f32::consts::FRAC_PI_2;
        let mut track = BodyTrack::default();
        track.fixed(Fix { controller: Some(saved), ..fix(0, feet, yaw) }, &kin, Some(&walker));
        let kept = track.estimate().unwrap().kept.unwrap();
        assert!(kept.controller.crouched && !kept.controller.can_stand);
        assert!((kept.feet - feet).length() < 1e-4, "at the world's feet: {:?}", kept.feet);
        for time in (50..=500).step_by(50) {
            track.decided(time, key::FORWARD, (0.0, 0.0), 0.0, &kin, Some(&walker));
        }
        let at = track.estimate().unwrap();
        assert!(at.kept.is_some_and(|kept| kept.controller.crouched), "still crouched under the beam");
        assert!(at.feet.x > feet.x + 0.3, "it walks on: {:?}", at.feet);
        // No block: put down crouched where a standing capsule has no room.
        let mut plain = BodyTrack::default();
        plain.fixed(fix(0, feet, yaw), &kin, Some(&walker));
        assert!(plain.estimate().unwrap().kept.is_some_and(|kept| kept.controller.crouched), "{:?}", plain.estimate());
    }

    /// [A390] A press starts no jump while the capsule is crouched with the key up (`on_ground` 0x7EF90 is false for it): the kept
    /// controller crouched under a beam with no room to stand, or, without it, a floor a standing capsule does not fit. On open
    /// ground the same press starts the jump.
    #[test]
    fn a_crouched_capsule_starts_no_jump() {
        let mut triangles: Vec<Triangle> = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
        // A beam 1.3 m up over x 2-8: room for the crouched capsule (1.1 m), none for the standing one (1.8 m).
        triangles.extend(floor(2.0, 0.0, 8.0, 10.0, 1.3));
        let walker = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default()).with_client_walker(&triangles);
        let yaw = -std::f32::consts::FRAC_PI_2;
        let saved = |feet: Vec3| Saved {
            feet,
            jumping: false,
            input_crouch: false,
            logic_crouch: true,
            capsule_crouch: true,
            can_stand: false,
            colliding_with_player: false,
            velocity: Vec3::ZERO,
            support_normal: Vec3::new(0.0, 1.0, 0.0),
            ceiling_normal: Vec3::new(0.0, -1.0, 0.0),
            ceiling_slide: Vec3::ZERO,
        };
        // Whether a jump press at 50 ms (after a world at `feet`) starts the client's jump.
        let jumps = |feet: Vec3, crouched: bool| {
            let kin = Kinematics { blend_ticks: 1, jump_arc: true, ..Kinematics::default() };
            let mut track = BodyTrack::default();
            let world = if crouched { Fix { controller: Some(saved(feet)), ..fix(0, feet, yaw) } } else { fix(0, feet, yaw) };
            track.fixed(world, &kin, Some(&walker));
            track.decided(50, key::JUMP, (0.0, 0.0), 0.0, &kin, Some(&walker));
            track.estimate().unwrap().in_jump()
        };
        let under = Vec3::new(4.0, 0.0, 5.0);
        let open = Vec3::new(14.0, 0.0, 5.0);
        assert!(!walker.can_stand(walker.locate(under, 1.5).unwrap()), "the beam leaves no standing room");
        assert!(!jumps(under, true), "the kept controller crouched under the beam");
        assert!(!jumps(under, false), "a floor a standing capsule does not fit");
        assert!(jumps(open, false), "open ground: it jumps");
    }

    /// [A318] [`StepInput::Previous`] (the client's): the step into the feet at N moves with input N-100's keys and its yaw after
    /// that input's turn; [`StepInput::Same`] (the old reckoning) one tick early.
    #[test]
    fn the_step_moves_with_the_input_before() {
        // [A318] [`StepInput`]: from a world at rest, inputs at 50, 100, 150, ...: forward from 50 on, a quarter turn at 100. The
        // client's step into the feet at N moves with input N-100's keys and its yaw after that input's turn (fx-review A336).
        let walk = |step_input: StepInput| {
            let kin = Kinematics { blend_ticks: 1, step_input, ..Kinematics::default() };
            let mut track = BodyTrack::default();
            track.fixed(fix(0, Vec3::new(10.0, 0.0, 10.0), 0.0), &kin, None);
            let mut feet = vec![];
            for time in (50..=250).step_by(50) {
                let turn = if time == 100 { std::f32::consts::FRAC_PI_2 } else { 0.0 };
                track.decided(time, key::FORWARD, (turn, 0.0), 0.0, &kin, None);
                feet.push(track.estimate().unwrap().feet);
            }
            feet
        };
        let moved = |feet: &[Vec3], i: usize| feet[i].distance_xz(feet[i - 1]) > 1e-3;
        let way = |feet: &[Vec3], i: usize| (feet[i].x - feet[i - 1].x, feet[i].z - feet[i - 1].z);
        let (same, previous) = (walk(StepInput::Same), walk(StepInput::Previous));
        // Same: the step into 100 moves with input 50's forward; Previous: first the step into 150.
        assert!(moved(&same, 1) && !moved(&previous, 1));
        assert!(moved(&previous, 2));
        // The turn at 100: Same's step into 150 already goes the new way, Previous's goes the old way (into 200 the new one).
        let old = way(&previous, 2);
        let new = way(&previous, 3);
        assert!((way(&same, 2).0 - new.0).abs() < 1e-3 && (way(&same, 2).1 - new.1).abs() < 1e-3, "{same:?} {previous:?}");
        assert!((old.0 - new.0).abs() + (old.1 - new.1).abs() > 0.05, "{previous:?}");
    }

    /// [A318] A stall (no input decided for several ticks) under [`StepInput::Previous`] moves its first step with the input held
    /// back, the rest with the newest, as the client holds it.
    #[test]
    fn a_stall_holds_the_input_back_for_its_first_step_only() {
        let kin = Kinematics { blend_ticks: 1, step_input: StepInput::Previous, ..Kinematics::default() };
        let mut track = BodyTrack::default();
        track.fixed(fix(0, Vec3::new(10.0, 0.0, 10.0), 0.0), &kin, None);
        track.decided(50, 0, (0.0, 0.0), 0.0, &kin, None);
        track.decided(100, key::FORWARD, (0.0, 0.0), 0.0, &kin, None);
        let at = track.estimate().unwrap().feet;
        // Nothing decided from 150 to 550: ten steps, the first with input 50's stand, nine with input 100's forward.
        track.decided(600, key::FORWARD, (0.0, 0.0), 0.0, &kin, None);
        let gone = track.estimate().unwrap().feet.distance_xz(at);
        let tick = track.estimate().unwrap().velocity[0].hypot(track.estimate().unwrap().velocity[1]) * TICK_S;
        assert!((gone - 9.0 * tick).abs() < 0.02, "gone {gone} tick {tick}");
    }

    /// [A318] A world that has the body 0.5 m over its floor (under the step) going down at 3 m/s starts the reckoned fall at that
    /// speed.
    #[test]
    fn a_world_falling_body_keeps_its_speed_down() {
        let grid = walled();
        let world = Fix { fall: Some(3.0), ..fix(0, Vec3::new(10.0, 0.5, 10.0), 0.0) };
        let kin = Kinematics::default();
        let mut track = BodyTrack::default();
        track.fixed(world.clone(), &kin, Some(&grid));
        assert_eq!(track.estimate().unwrap().fall, Fall::Falling { speed: 3.0 });
        // Going up or still: no fall.
        let mut track = BodyTrack::default();
        track.fixed(Fix { fall: Some(-1.0), ..world }, &kin, Some(&grid));
        assert_eq!(track.estimate().unwrap().fall, Fall::Ground);
    }

    /// [A318] The reckoned body walking off a 2 m ledge (a grid with no client walker: the grid's steps) comes down by the client's
    /// fall ([`fall_step`]) and stays on the floor below. The stop forecast plays a falling body from its floor.
    #[test]
    fn the_reckoned_body_falls_down_a_drop_and_the_stop_forecast_plays_it_from_its_floor() {
        let mut triangles: Vec<Triangle> = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
        triangles.extend(floor(0.0, 0.0, 10.1, 10.0, 2.0));
        triangles.extend(wall_x(10.1, 0.0, 10.0).map(|mut t| {
            t.v.iter_mut().for_each(|v| v.y = v.y.min(2.0));
            t
        }));
        let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default());
        let yaw = -std::f32::consts::FRAC_PI_2;
        // The heights and x of the feet each tick, walking out +x for 3 s.
        let kin = Kinematics { blend_ticks: 1, ..Kinematics::default() };
        let mut track = BodyTrack::default();
        track.fixed(fix(0, Vec3::new(8.0, 2.0, 5.0), yaw), &kin, Some(&grid));
        let falling: Vec<_> = (50..=3_000)
            .step_by(50)
            .map(|time| {
                track.decided(time, key::FORWARD, (0.0, 0.0), 0.0, &kin, Some(&grid));
                let e = track.estimate().unwrap();
                (time, e.feet, e.fall)
            })
            .collect();
        let over = falling.iter().position(|(_, _, fall)| *fall != Fall::Ground).expect("falls");
        let down = falling.iter().position(|(_, feet, _)| feet.y < 0.01).expect("comes down");
        assert!(down > over, "comes down after it goes over: {over} {down}");
        assert!(falling[down..].iter().all(|(_, _, fall)| *fall == Fall::Ground), "and stays on it");
        // The stop forecast of a falling body is the landed body's.
        let mid = falling[over + 2];
        let kin = Kinematics::default();
        let mut track = BodyTrack::default();
        track.fixed(fix(0, Vec3::new(8.0, 2.0, 5.0), yaw), &kin, Some(&grid));
        let falling = Estimate { feet: mid.1, fall: mid.2, node: grid.locate(Vec3::new(mid.1.x, 0.0, mid.1.z), 0.5), ..*track.estimate().unwrap() };
        let stop = Stop { kin: &kin, level: 1.0, grid: &grid, planned: &[], hold: 2, margin: RECKONING_M };
        assert_eq!(
            stays_up(&falling, key::FORWARD, 0.0, &stop),
            stays_up(&falling.landed(&grid), key::FORWARD, 0.0, &stop),
            "the forecast plays it from its floor"
        );
        // [#2081] `stop_path` walks the same forecast: with the key held 8 ticks from 0.6 m short of the rim its last point is down
        // the ledge, where `stays_up` says the stop falls; from 5 m short it is on the top, where `stays_up` says it keeps up.
        let held = Stop { hold: 8, ..stop };
        for (x, up) in [(5.0, true), (9.5, false)] {
            let mut track = BodyTrack::default();
            track.fixed(fix(0, Vec3::new(x, 2.0, 5.0), yaw), &kin, Some(&grid));
            let at = *track.estimate().unwrap();
            let path = stop_path(&at, key::FORWARD, 0.0, &held);
            let last = *path.last().unwrap();
            assert_eq!(path.len() as u32, kin.blend_ticks + held.hold + 3);
            assert_eq!(stays_up(&at, key::FORWARD, 0.0, &held), up, "at x {x}");
            assert_eq!(last.y > 2.0 - mapdata::grid::LIP_DROP_M, up, "at x {x}: {last:?}");
        }
    }

    /// [`Edge::ClientWalksOff`] (A269): a ledge 6 m high, deeper than the harmless drop, has no link off it. The reckoned body walking
    /// out stays on the top with the default edge ([`Edge::Controller`], no client walker here), as at a wall, while the client's
    /// capsule walks off; with the grid's open sides it is held to the support and comes down as the capsule does. A grid without the
    /// table holds it as the default edge.
    #[test]
    fn the_reckoned_body_walks_off_an_open_side_with_no_link_as_the_capsule_does() {
        let mut triangles: Vec<Triangle> = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
        triangles.extend(floor(0.0, 0.0, 10.1, 10.0, 6.0));
        let bare = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default());
        let last = (0..bare.len() as NodeId).map(|n| bare.position(n)).filter(|p| p.y > 5.9 && (p.z - 5.0).abs() < 0.2).map(|p| p.x).fold(f32::MIN, f32::max);
        let rim = bare.locate(Vec3::new(last, 6.0, 5.0), 0.3).unwrap();
        assert!(bare.links(rim).all(|(b, _)| bare.position(b).y > 5.0), "no link off the 6 m edge");
        let open = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default()).with_open_sides(&triangles, SUPPORT_M);
        let yaw = -std::f32::consts::FRAC_PI_2;
        // The overhang past the last centre the tick before the feet are down (None: never), walking out +x.
        let first_down = |edge: Edge, grid: &WalkGrid| {
            // Where it goes over, not when it is down: its first tick under the top (the client's fall starts slow).
            let kin = Kinematics { blend_ticks: 1, edge, ..Kinematics::default() };
            let mut track = BodyTrack::default();
            track.fixed(fix(0, Vec3::new(8.0, 6.0, 5.0), yaw), &kin, Some(grid));
            let mut before = 8.0;
            for time in (50..=4_000).step_by(50) {
                track.decided(time, key::FORWARD, (0.0, 0.0), 0.0, &kin, Some(grid));
                let at = track.estimate().unwrap().feet;
                if at.y < 5.99 {
                    return Some(before - last);
                }
                before = at.x;
            }
            None
        };
        assert_eq!(first_down(Edge::Controller, &open), None, "held on the top as at a wall");
        assert_eq!(first_down(Edge::ClientWalksOff, &bare), None, "no table: as the client edge");
        let walks_off = first_down(Edge::ClientWalksOff, &open).expect("walks off");
        assert!(walks_off > 0.125 && walks_off <= SUPPORT_M, "held to the support, a tick short of the fall: {walks_off}");
    }

    /// [`FixFloor::Under`]: a world that shows the body in the air at a ledge's face (a jump against it) puts it on the floor
    /// under it, where [`FixFloor::Nearest`] puts it on the top over the face, the nearer; walking on into the face, the body
    /// reckoned from the top walks on over it, the one from the floor under it stays at the face.
    #[test]
    fn a_world_of_the_body_in_the_air_at_a_face_puts_it_on_the_floor_under_it() {
        let mut triangles: Vec<Triangle> = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
        triangles.extend(floor(10.0, 0.0, 20.0, 10.0, 1.3));
        triangles.extend(wall_x(10.0, 0.0, 10.0).map(|mut t| {
            t.v.iter_mut().for_each(|v| v.y = v.y.min(1.3));
            t
        }));
        let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default());
        // Facing the face (+x), 0.7 m up in a jump, 0.2 m short of it.
        let yaw = -std::f32::consts::FRAC_PI_2;
        let feet = Vec3::new(9.8, 0.7, 5.0);
        let on = |fix_floor: FixFloor| {
            let kin = Kinematics { blend_ticks: 1, fix_floor, ..Kinematics::default() };
            let mut track = BodyTrack::default();
            track.fixed(fix(0, feet, yaw), &kin, Some(&grid));
            let floor = grid.position(track.estimate().unwrap().node.unwrap()).y;
            for time in (50..=1_000).step_by(50) {
                track.decided(time, key::FORWARD, (0.0, 0.0), 0.0, &kin, Some(&grid));
            }
            (floor, track.estimate().unwrap().feet)
        };
        let (nearest, under) = (on(FixFloor::Nearest), on(FixFloor::Under));
        assert!(nearest.0 > 1.2, "the nearest floor is the top over the face: {nearest:?}");
        assert!(under.0 < 0.1 && under.1.x < 10.0, "the floor under the feet, at the face: {under:?}");
    }

    /// [`FixFloor::UnderInJump`]: the same world of the body between the floor and the top over the face is put on the floor under
    /// it when the body's own jump is in the air (its key held at a decided tick within [`JUMP_AIR_MS`]), and on the nearest, the
    /// top, when it is not (a body coming down from a top it walked off); a jump held longer ago than the air time is no jump.
    #[test]
    fn a_world_in_its_own_jump_takes_the_floor_under_it_and_one_without_the_nearest() {
        let mut triangles: Vec<Triangle> = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
        triangles.extend(floor(10.0, 0.0, 20.0, 10.0, 1.3));
        triangles.extend(wall_x(10.0, 0.0, 10.0).map(|mut t| {
            t.v.iter_mut().for_each(|v| v.y = v.y.min(1.3));
            t
        }));
        let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default());
        let (yaw, feet) = (-std::f32::consts::FRAC_PI_2, Vec3::new(9.8, 0.7, 5.0));
        let kin = Kinematics { blend_ticks: 1, fix_floor: FixFloor::UnderInJump, ..Kinematics::default() };
        // The floor the world at 1,000 ms is put on, the jump key held at the tick `jump_at` if any.
        let floor_with = |jump_at: Option<u32>| {
            let mut track = BodyTrack::default();
            for time in (0..=1_000).step_by(50) {
                let keys = if Some(time) == jump_at { key::FORWARD | key::JUMP } else { key::FORWARD };
                track.decided(time, keys, (0.0, 0.0), 0.0, &kin, Some(&grid));
            }
            track.fixed(fix(1_000, feet, yaw), &kin, Some(&grid));
            grid.position(track.estimate().unwrap().node.unwrap()).y
        };
        assert!(floor_with(Some(600)) < 0.1, "its own jump 400 ms before: the floor under it");
        assert!(floor_with(None) > 1.2, "no jump: the nearest, the top over the face");
        assert!(floor_with(Some(100)) > 1.2, "a jump 900 ms before is over");
    }

    /// [`FixFloor::UnderInAir`]: a world with the body in the air beside a top it left (no jump of its own) puts it on the floor
    /// under its feet, which [`FixFloor::UnderInJump`] took for the nearest, the top 0.7 m aside; a world a step or less over its
    /// floor, going down or not, and a body standing at the face keep the nearest.
    #[test]
    fn a_world_in_the_air_out_of_its_own_jump_takes_the_floor_under_its_feet() {
        let mut triangles: Vec<Triangle> = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
        triangles.extend(floor(10.0, 0.0, 20.0, 10.0, 1.3));
        triangles.extend(wall_x(10.0, 0.0, 10.0).map(|mut t| {
            t.v.iter_mut().for_each(|v| v.y = v.y.min(1.3));
            t
        }));
        let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default());
        let yaw = -std::f32::consts::FRAC_PI_2;
        let floor_of = |rule: FixFloor, feet: Vec3, fall: Option<f32>| {
            let kin = Kinematics { blend_ticks: 1, fix_floor: rule, ..Kinematics::default() };
            let mut track = BodyTrack::default();
            for time in (0..=1_000).step_by(50) {
                track.decided(time, key::FORWARD, (0.0, 0.0), 0.0, &kin, Some(&grid));
            }
            track.fixed(Fix { fall, ..fix(1_000, feet, yaw) }, &kin, Some(&grid));
            grid.position(track.estimate().unwrap().node.unwrap()).y
        };
        // 1 m over the floor, 0.6 m from the face: more than a step over the floor under it.
        let aside = Vec3::new(9.4, 1.0, 5.0);
        assert!(floor_of(FixFloor::UnderInJump, aside, None) > 1.2, "the old rule: the nearest, the top aside");
        assert!(floor_of(FixFloor::UnderInAir, aside, None) < 0.1, "in the air: the floor under its feet");
        // Going down 0.5 m over its floor at the face, the top's cells under its hold points but over its feet.
        assert!(floor_of(FixFloor::UnderInAir, Vec3::new(9.8, 0.5, 5.0), Some(3.0)) < 0.1);
        // On the top at its edge, not going down: the top.
        assert!(floor_of(FixFloor::UnderInAir, Vec3::new(10.1, 1.3, 5.0), Some(0.0)) > 1.2);
    }

    /// [fix-lip] [`FixFloor::UnderInAir`] keeps a standing body at its height ([`StillKept`]): over no floor of its column (a rim
    /// the grid lacks, the combined bench's drop tops), a world whose feet are where the world before had them, or whose controller
    /// block stands, is on the nearest floor (the top) with no fall; the first world there, with nothing to say it stands, is in
    /// the air as before.
    #[test]
    fn a_standing_body_over_no_floor_of_its_column_is_kept_at_its_height() {
        let mut triangles: Vec<Triangle> = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
        triangles.extend(floor(10.0, 0.0, 20.0, 10.0, 1.3));
        triangles.extend(wall_x(10.0, 0.0, 10.0).map(|mut t| {
            t.v.iter_mut().for_each(|v| v.y = v.y.min(1.3));
            t
        }));
        let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default());
        let yaw = -std::f32::consts::FRAC_PI_2;
        let kin = Kinematics { blend_ticks: 1, fix_floor: FixFloor::UnderInAir, ..Kinematics::default() };
        // 1 m over the floor, 0.6 m from the face: more than a step over the floor under its column.
        let aside = Vec3::new(9.4, 1.0, 5.0);
        let worlds = |fixes: &[Fix]| {
            let mut track = BodyTrack::default();
            for fix in fixes {
                for time in (fix.time.saturating_sub(950)..=fix.time).step_by(50) {
                    track.decided(time, key::FORWARD, (0.0, 0.0), 0.0, &kin, Some(&grid));
                }
                track.fixed(fix.clone(), &kin, Some(&grid));
            }
            let estimate = *track.estimate().unwrap();
            (grid.position(estimate.node.unwrap()).y, estimate.fall, track.still_kept())
        };
        let (first, fall, kept) = worlds(&[fix(1_000, aside, yaw)]);
        assert!(first < 0.1 && matches!(fall, Fall::Falling { .. }) && kept.is_none(), "one world: in the air, as before");
        let (still, fall, kept) = worlds(&[fix(1_000, aside, yaw), fix(2_000, aside, yaw)]);
        assert!(still > 1.2, "still since the world before: the top");
        assert_eq!(fall, Fall::Ground, "no fall");
        let kept = kept.expect("kept");
        assert_eq!(kept.by, StandsBy::Still);
        assert!(kept.under_m.is_some_and(|m| (m - 1.0).abs() < 0.05), "{kept:?}");
        assert!(super::super::nav_log::still_kept_line(kept).contains("kept at its height"));
        // Moved since the world before: in the air, as before.
        let (moved, _, kept) = worlds(&[fix(1_000, Vec3::new(9.4, 1.6, 5.0), yaw), fix(2_000, aside, yaw)]);
        assert!(moved < 0.1 && kept.is_none());
        let saved = |velocity: Vec3| Saved {
            feet: aside,
            jumping: false,
            input_crouch: false,
            logic_crouch: false,
            capsule_crouch: false,
            can_stand: true,
            colliding_with_player: false,
            velocity,
            support_normal: Vec3::Y,
            ceiling_normal: Vec3::ZERO,
            ceiling_slide: Vec3::ZERO,
        };
        // Its controller stands (no velocity): kept at the first world.
        let (stands, _, kept) = worlds(&[Fix { controller: Some(saved(Vec3::ZERO)), ..fix(1_000, aside, yaw) }]);
        assert!(stands > 1.2 && kept.is_some_and(|k| k.by == StandsBy::Controller));
        // Its controller falls: in the air, still feet or not.
        let falling = Fix { controller: Some(saved(Vec3::new(0.0, -0.5, 0.0))), ..fix(2_000, aside, yaw) };
        let (falls, _, kept) = worlds(&[fix(1_000, aside, yaw), falling]);
        assert!(falls < 0.1 && kept.is_none());
    }

    /// A held body walking out over the edge at any slant comes down: it neither freezes past the support (the drop-link line of
    /// [`dropped_to`] ends at the landing, short of where a held body is) nor stays up.
    #[test]
    fn a_held_body_walking_out_over_a_ledge_at_any_slant_comes_down() {
        let mut triangles: Vec<Triangle> = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
        triangles.extend(floor(0.0, 0.0, 10.1, 10.0, 2.0));
        triangles.extend(wall_x(10.1, 0.0, 10.0).map(|mut t| {
            t.v.iter_mut().for_each(|v| v.y = v.y.min(2.0));
            t
        }));
        let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default());
        for deg in [-60.0_f32, -45.0, -30.0, -15.0, 0.0, 15.0, 30.0, 45.0, 60.0] {
            let start = grid.locate(Vec3::new(8.0, 2.0, 5.0), 0.5).unwrap();
            let (mut node, mut feet) = (start, grid.position(start));
            let (s, c) = deg.to_radians().sin_cos();
            for _ in 0..120 {
                let to = feet + Vec3::new(c * 0.05, 0.0, s * 0.05);
                (node, feet, _) = slide_supported(&grid, node, feet, to, grid.body().step, SUPPORT_M);
            }
            assert!(feet.y < 1.0, "at {deg} degrees the body comes down: {feet:?}");
        }
    }

    /// With `JumpSnap::ByKeys` a jump the clip cannot make does not take the reckoned body up: a 1.2 m ledge pressed with
    /// no sprint (the plain jump's 1.09 m) leaves it at the foot, pressed with forward and sprint held after a run (the sprint
    /// jump's 1.28 m) gets it up; with the switch off both get it up, as before.
    #[test]
    fn a_jump_the_clip_cannot_make_does_not_take_the_reckoned_body_up() {
        let mut triangles: Vec<Triangle> = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
        triangles.extend(floor(10.0, 0.0, 20.0, 10.0, 1.2));
        triangles.extend(wall_x(10.0, 0.0, 10.0).map(|mut t| {
            t.v.iter_mut().for_each(|v| v.y = v.y.min(1.2));
            t
        }));
        let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::client());
        let yaw = -std::f32::consts::FRAC_PI_2;
        let reckoned = |snap: JumpSnap, keys: u32| {
            // `JumpSnap` is the old jump's rule (`kin.jump_arc` off).
            let kin = Kinematics { blend_ticks: 1, jump_snap: snap, jump_arc: false, ..Kinematics::default() };
            let mut track = BodyTrack::default();
            track.fixed(fix(0, Vec3::new(4.0, 0.0, 5.0), yaw), &kin, Some(&grid));
            for time in (50..=2_000).step_by(50) {
                let jump = if time == 1_000 { key::JUMP } else { 0 };
                track.decided(time, keys | jump, (0.0, 0.0), 0.0, &kin, Some(&grid));
            }
            track.estimate().unwrap().feet.y
        };
        let walk = key::FORWARD;
        let sprint = key::FORWARD | key::SPRINT;
        assert!(reckoned(JumpSnap::Any, walk) > 1.1, "any jump link");
        assert!(reckoned(JumpSnap::ByKeys, walk) < 0.1, "a plain jump cannot make 1.2 m");
        assert!(reckoned(JumpSnap::ByKeys, sprint) > 1.1, "a sprint jump can");
        assert!(reckoned(JumpSnap::Never, sprint) < 0.1, "none: until a world shows it");
    }

    /// The reckoned body walking into a 0.9 m ledge stops at its foot;
    /// with jump pressed, it gets up it within [`JUMP_AIR_MS`], also when
    /// a world of a tick after the press puts it back at the foot (the
    /// ticks since played again). A world after the jump showing it still
    /// below keeps it there.
    #[test]
    fn a_jump_pressed_takes_the_reckoned_body_up_a_ledge() {
        let mut triangles: Vec<Triangle> = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
        triangles.extend(floor(10.0, 0.0, 20.0, 10.0, 0.9));
        triangles.extend(wall_x(10.0, 0.0, 10.0).map(|mut t| {
            t.v.iter_mut().for_each(|v| v.y = v.y.min(0.9));
            t
        }));
        let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default());
        let kin = Kinematics {
            blend_ticks: 1,
            ..Kinematics::default()
        };
        // Facing +x.
        let yaw = -std::f32::consts::FRAC_PI_2;
        let start = |track: &mut BodyTrack| {
            track.fixed(fix(0, Vec3::new(8.0, 0.0, 5.0), yaw), &kin, Some(&grid));
        };
        let walk = |track: &mut BodyTrack, from: u32, to: u32, jump_at: Option<u32>| {
            for time in (from..=to).step_by(50) {
                let jump = if jump_at == Some(time) { key::JUMP } else { 0 };
                track.decided(
                    time,
                    key::FORWARD | jump,
                    (0.0, 0.0),
                    0.0,
                    &kin,
                    Some(&grid),
                );
            }
        };
        let mut track = BodyTrack::default();
        start(&mut track);
        walk(&mut track, 50, 2_000, None);
        let at = track.estimate().unwrap();
        assert!(at.feet.x < 10.0 && at.feet.y.abs() < 0.1, "no jump: {at:?}");
        let mut track = BodyTrack::default();
        start(&mut track);
        walk(&mut track, 50, 2_000, Some(450));
        let at = *track.estimate().unwrap();
        assert!(
            at.feet.x > 11.0 && (at.feet.y - 0.9).abs() < 0.1,
            "jumped: {at:?}"
        );
        assert_eq!(at.air_until, 0);
        // A world after the jump: it did not get up.
        let below = Fix { fall: None, controller: None, gates: None, jump: None,
            keys: key::FORWARD,
            ..fix(2_000, Vec3::new(9.6, 0.0, 5.0), yaw)
        };
        track.fixed(below, &kin, Some(&grid));
        walk(&mut track, 2_050, 3_000, None);
        let at = track.estimate().unwrap();
        assert!(
            at.feet.x < 10.0 && at.feet.y.abs() < 0.1,
            "shown below: {at:?}"
        );
        // A world in the jump's air, at the foot: up again.
        let mut track = BodyTrack::default();
        start(&mut track);
        walk(&mut track, 50, 1_000, Some(450));
        let foot = Fix { fall: None, controller: None, gates: None, jump: None,
            keys: key::FORWARD,
            ..fix(600, Vec3::new(9.4, 0.0, 5.0), yaw)
        };
        track.fixed(foot, &kin, Some(&grid));
        let at = track.estimate().unwrap();
        assert!((at.feet.y - 0.9).abs() < 0.1, "in the air: {at:?}");
    }

    #[test]
    fn the_view_is_the_base_pitch_and_the_kick_of_the_last_tick() {
        let kin = Kinematics { pitch_scale: PitchScale::Radian, ..Kinematics::default() };
        let mut track = BodyTrack::default();
        track.fixed(fix(0, Vec3::ZERO, 0.0), &kin, None);
        // Up 0.02 with no kick; then the kick at 0.03 and a pull of 0.01
        // all taken off it (the base turn 0).
        track.decided(50, 0, (0.0, 0.02), 0.0, &kin, None);
        track.decided(100, key::FIRE, (0.0, 0.0), 0.03, &kin, None);
        track.decided(150, key::FIRE, (0.0, 0.0), 0.02, &kin, None);
        let at = track.estimate().unwrap();
        assert!((at.pitch - 0.02).abs() < 1e-6 && (at.view_pitch() - 0.04).abs() < 1e-6);
        // A world of tick 100: its base pitch, the bot's kick of that tick,
        // the ticks after played again.
        let world = Fix { fall: None, controller: None, gates: None, jump: None,
            pitch: 0.025,
            ..fix(100, Vec3::ZERO, 0.0)
        };
        track.fixed(world, &kin, None);
        let at = track.estimate().unwrap();
        assert!((at.view_pitch() - 0.045).abs() < 1e-6, "{at:?}");
        // The view is clamped as the client clamps it.
        track.decided(200, 0, (0.0, 0.97), 0.1, &kin, None);
        assert_eq!(track.estimate().unwrap().view_pitch(), 1.0);
    }

    /// [body physics S3] The gap-and-shelf world of fix-lip's #2562 (a 0.15 m gap past a 2 m top, a shelf 0.15 m lower beyond it).
    fn gap_and_shelf() -> WalkGrid {
        let clamp = |h: f32| {
            move |mut t: Triangle| {
                t.v.iter_mut().for_each(|v| v.y = v.y.min(h));
                t
            }
        };
        let mut triangles: Vec<Triangle> = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
        triangles.extend(floor(0.0, 0.0, 10.1, 10.0, 2.0));
        triangles.extend(wall_x(10.1, 0.0, 10.0).map(clamp(2.0)));
        triangles.extend(floor(10.25, 0.0, 20.0, 10.0, 1.85));
        triangles.extend(wall_x(10.25, 0.0, 10.0).map(clamp(1.85)));
        WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default()).with_client_walker(&triangles)
    }

    /// [body physics S3] (fix-lip's #2562 case, batt-m7-s1 bot 0's 44.0-47.7 s in small) The client's body walking over a narrow gap
    /// leaves the ground, sinks and is caught on the shelf beyond: the reckoned body goes where its controller goes, never down onto the
    /// floor under the gap (the lattice put it on floors 0.87-4.45 m down there), and the floor it names is the shelf's.
    #[test]
    fn the_client_body_sinks_over_a_gap_and_is_caught_on_the_shelf() {
        let grid = gap_and_shelf();
        let kin = Kinematics::default();
        let mut track = BodyTrack::default();
        track.fixed(fix(0, Vec3::new(8.0, 2.0, 5.0), -std::f32::consts::FRAC_PI_2), &kin, Some(&grid));
        let mut low = f32::MAX;
        for time in (50..=4_000).step_by(50) {
            track.decided(time, key::FORWARD, (0.0, 0.0), 0.0, &kin, Some(&grid));
            let at = track.estimate().unwrap();
            low = low.min(at.feet.y);
            assert!(at.client.is_some(), "the client's body moves it: {at:?}");
            if at.feet.x > 12.0 {
                break;
            }
        }
        let at = track.estimate().unwrap();
        assert!(at.feet.x > 12.0 && (at.feet.y - 1.85).abs() < 0.05, "on the shelf past the gap: {:?}", at.feet);
        assert!(low > 1.7, "never down onto the floor under the gap: lowest {low}");
        assert!(
            at.node.is_some_and(|node| (grid.position(node).y - 1.85).abs() < 0.1),
            "the shelf's floor named: {:?}",
            at.node.map(|n| grid.position(n))
        );
    }

    /// [body physics S3] One model: the reckoned body is the client's body (`client_body::ClientBody` on the grid's client walker, as
    /// the bench's stand-in moves its bodies) to the bit, through changing keys, turns, a sprint and a stop.
    #[test]
    fn the_reckoned_body_is_the_client_body_to_the_bit() {
        let grid = gap_and_shelf();
        let kin = Kinematics::default();
        let (feet, yaw) = (Vec3::new(2.0, 2.0, 5.0), -std::f32::consts::FRAC_PI_2);
        let mut track = BodyTrack::default();
        track.fixed(fix(0, feet, yaw), &kin, Some(&grid));
        let walker = super::super::client_walker::GridWalker(&grid);
        let mut body = client_body::ClientBody::placed(feet, wrap(yaw));
        let mut now_yaw = wrap(yaw);
        // The reckoning's body takes each tick's input on the step after it (its stream one input behind, as a world shows the body).
        let mut before = client_body::Input { keys: 0, yaw: wrap(yaw) };
        for k in 1..=60u32 {
            let keys = match k {
                1..=10 => key::FORWARD,
                11..=25 => key::FORWARD | key::SPRINT,
                26..=35 => key::FORWARD | key::LEFT,
                36..=45 => key::BACK,
                _ => 0,
            };
            let turn = if (20..30).contains(&k) { 0.03 } else { 0.0 };
            track.decided(k * 50, keys, (turn, 0.0), 0.0, &kin, Some(&grid));
            now_yaw = wrap(now_yaw + turn);
            let t = body.tick(&walker, client_body::Kin { level: 1.0, legs_broken: false }, before);
            before = client_body::Input { keys, yaw: now_yaw };
            let at = track.estimate().unwrap();
            assert_eq!(at.feet, t.feet, "tick {k}: the reckoning {:?}, the client's body {:?}", at.feet, t.feet);
        }
    }

    /// [body physics S3] A forward press of the reckoning is flown by the client's body itself (no `FlownJump`, no clip): in the jump
    /// until it lands on the floor ahead, on the ground after.
    #[test]
    fn a_forward_press_is_flown_by_the_client_body() {
        let triangles = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
        let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default()).with_client_walker(&triangles);
        let kin = Kinematics::default();
        let mut track = BodyTrack::default();
        track.fixed(fix(0, Vec3::new(3.0, 0.0, 5.0), -std::f32::consts::FRAC_PI_2), &kin, Some(&grid));
        for time in (50..=500).step_by(50) {
            track.decided(time, key::FORWARD, (0.0, 0.0), 0.0, &kin, Some(&grid));
        }
        let from = track.estimate().unwrap().feet;
        track.decided(550, key::FORWARD | key::JUMP, (0.0, 0.0), 0.0, &kin, Some(&grid));
        let at = track.estimate().unwrap();
        assert!(at.in_jump() && at.arc.is_none(), "the client's body flies it: {at:?}");
        let (mut time, mut top) = (550, 0.0f32);
        while track.estimate().unwrap().in_jump() && time < 2_000 {
            time += 50;
            track.decided(time, key::FORWARD, (0.0, 0.0), 0.0, &kin, Some(&grid));
            top = top.max(track.estimate().unwrap().feet.y);
        }
        assert!(!track.estimate().unwrap().in_jump(), "landed");
        // The landing step leaves the capsule a few cm over the floor; the ground steps after it settle it.
        for _ in 0..3 {
            time += 50;
            track.decided(time, key::FORWARD, (0.0, 0.0), 0.0, &kin, Some(&grid));
        }
        let at = track.estimate().unwrap();
        assert!(at.feet.y.abs() < 0.01 && at.feet.x - from.x > 2.0 && top > 0.5, "landed ahead: top {top}, {from:?} -> {at:?}");
        assert_eq!(at.fall, Fall::Ground);
    }

    /// [lip client rest cache] A rest's answer depends only on its snapped key: two points in one 5 cm cell, asked in either order and
    /// with the cache emptied or not, get the rest made at the snapped point itself.
    #[test]
    fn a_rest_is_made_at_the_snapped_point_on_a_hit_and_a_miss() {
        let triangles = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
        let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default()).with_client_walker(&triangles);
        let snapped = Vec3::new(5.0, 0.0, 5.0);
        let direct = client_body::ClientBody::at_rest(
            &super::super::client_walker::GridWalker(&grid),
            Vec3::new(snapped.x, REST_PUT_OVER_M - client_body::PUT_OVER_M, snapped.z),
            0.0,
        )
        .map(|b| b.feet());
        assert!(direct.is_some(), "a body comes to rest on the floor");
        clear_rests();
        let a = client_rest_at(&grid, Vec3::new(5.012, 0.0, 4.989), 0.004);
        let b = client_rest_at(&grid, Vec3::new(4.981, 0.0, 5.021), -0.006);
        clear_rests();
        let c = client_rest_at(&grid, Vec3::new(4.981, 0.0, 5.021), -0.006);
        assert_eq!((a, b, c), (direct, direct, direct));
    }

    /// [lip client] The lip guard's stop forecast from the reckoned estimate (`Bot::reckoned`, a client body) is the reckoning's own
    /// steps: a run reckoned tick by tick, then the guard's `stop_path` of its keys (held `hold` ticks, then let go) ends tick for tick
    /// where the reckoning stepped through the same keys ends.
    #[test]
    fn the_lip_guards_stop_forecast_from_the_reckoned_body_is_the_reckonings_own_steps() {
        let triangles = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
        let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default()).with_client_walker(&triangles);
        let kin = Kinematics::default();
        let mut track = BodyTrack::default();
        track.fixed(fix(0, Vec3::new(3.0, 0.0, 5.0), -std::f32::consts::FRAC_PI_2), &kin, Some(&grid));
        let mut time = 0;
        for _ in 0..10 {
            time += 50;
            track.decided(time, key::FORWARD, (0.0, 0.0), 0.0, &kin, Some(&grid));
        }
        let at = *track.estimate().unwrap();
        assert!(at.client.is_some(), "the reckoning keeps the client's body: {at:?}");
        let hold = 2;
        let stop = Stop { kin: &kin, level: 1.0, grid: &grid, planned: &[], hold, margin: RECKONING_M };
        let forecast = stop_path(&at, key::FORWARD, 0.0, &stop);
        let mut reckoned = vec![at.landed(&grid).feet];
        for k in 0..kin.blend_ticks + hold + 2 {
            time += 50;
            let keys = if k < hold { key::FORWARD } else { 0 };
            track.decided(time, keys, (0.0, 0.0), 0.0, &kin, Some(&grid));
            reckoned.push(track.estimate().unwrap().feet);
        }
        assert_eq!(forecast.len(), reckoned.len());
        for (k, (f, r)) in forecast.iter().zip(&reckoned).enumerate() {
            assert!((*f - *r).length() < 1e-3, "tick {k}: the forecast {f:?}, the reckoning {r:?} ({forecast:?} against {reckoned:?})");
        }
        assert!(forecast.last().unwrap().x - forecast[0].x > 0.3, "it slid on: {forecast:?}");
    }

    /// [body physics S3] A world inside a forward flight (its controller block mid-air) resumes the client body's flight at its step:
    /// the body lands where the unbroken reckoning lands.
    #[test]
    fn a_world_inside_a_flight_resumes_it() {
        let triangles = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
        let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default()).with_client_walker(&triangles);
        let kin = Kinematics::default();
        let yaw = -std::f32::consts::FRAC_PI_2;
        let keys_at = |time: u32| if time == 550 { key::FORWARD | key::JUMP } else { key::FORWARD };
        let run = |world_at: Option<u32>| {
            let mut track = BodyTrack::default();
            track.fixed(fix(0, Vec3::new(3.0, 0.0, 5.0), yaw), &kin, Some(&grid));
            for time in (50..=1_600).step_by(50) {
                track.decided(time, keys_at(time), (0.0, 0.0), 0.0, &kin, Some(&grid));
                if world_at == Some(time) {
                    let at = *track.estimate().unwrap();
                    let body = at.client.expect("the client's body");
                    assert!(body.flying(), "the world is inside the flight: {at:?}");
                    let world = Fix { controller: Some(body.save()), keys: keys_at(time), ..fix(time, at.feet, yaw) };
                    track.fixed(world, &kin, Some(&grid));
                    let resumed = track.estimate().unwrap();
                    assert!(resumed.in_jump() && resumed.arc.is_none(), "resumed in the client's body, not the clip: {resumed:?}");
                }
            }
            track.estimate().unwrap().feet
        };
        let whole = run(None);
        for world_at in [650, 800, 950] {
            // Within 0.1 mm: the world's body has its walk blend replayed from the inputs before it, not the live body's own.
            let resumed = run(Some(world_at));
            assert!((resumed - whole).length() < 1e-4, "a world at {world_at}: {resumed:?} against {whole:?}");
        }
    }

    /// [body physics S4] With the client's body, the press forecast is the reckoning's own steps to the bit: on `press_gap`'s pit,
    /// each press timing 0..20 forecast ends (its rest, or its feet still in the air) where the reckoning ends, playing the same keys
    /// (the walk, the press, forward in the air, let go at the landing tick, falling on, the stay steps).
    #[test]
    fn a_client_press_forecast_is_the_reckonings_own_steps() {
        let mut triangles: Vec<Triangle> = floor(0.0, 0.0, 10.0, 10.0, 0.0).to_vec();
        triangles.extend(floor(10.0, 0.0, 11.2, 10.0, -1.0));
        triangles.extend(floor(11.2, 0.0, 20.0, 10.0, 0.0));
        triangles.extend(pit_wall(10.0, 0.0, 10.0, -1.0, 0.0));
        triangles.extend(pit_wall(11.2, 0.0, 10.0, -1.0, 0.0));
        let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default()).with_client_walker(&triangles);
        let kin = Kinematics { jump_arc: true, ..Kinematics::default() };
        let mut track = BodyTrack::default();
        track.fixed(fix(0, Vec3::new(6.0, 0.0, 5.0), -std::f32::consts::FRAC_PI_2), &kin, Some(&grid));
        for time in (50..=400).step_by(50) {
            track.decided(time, key::FORWARD, (0.0, 0.0), 0.0, &kin, Some(&grid));
        }
        let at = *track.estimate().unwrap();
        assert!(at.client.is_some(), "the client's body");
        let world = PressWorld { kin: &kin, level: 1.0, grid: &grid };
        let tick = |at: &Estimate, keys: u32| Tick { time: at.time + TICK_MS, keys, turn: (0.0, 0.0), kick: 0.0, jump: JumpGate::Open, legs_broken: false };
        let step = |at: Estimate, keys: u32| advance(at, tick(&at, keys), &kin, 1.0, Some(&grid), None, Role::Reckoning, false);
        let mut landed = 0;
        for press_in in 0..20 {
            let outcome = press_forecast(&at, &gap_plan(key::FORWARD, press_in), &world);
            let end = end_of(outcome).unwrap_or_else(|| panic!("press {press_in}: no flight"));
            let mut r = at;
            for _ in 0..press_in {
                r = step(r, key::FORWARD);
            }
            r = step(r, key::FORWARD | key::JUMP);
            assert!(r.in_jump() && r.arc.is_none(), "press {press_in}: the client's body flies it: {r:?}");
            let mut n = 0;
            while r.in_jump() && n < PRESS_FLIGHT_STEPS {
                r = step(r, key::FORWARD);
                n += 1;
            }
            r.keys = 0;
            let mut n = 0;
            while r.fall != Fall::Ground && n < PRESS_FALL_STEPS {
                r = step(r, 0);
                n += 1;
            }
            r.keys = 0;
            if r.fall == Fall::Ground && !r.in_jump() {
                for _ in 0..mapdata::controller::jump::STAY_STEPS {
                    r = step(r, 0);
                }
            }
            assert_eq!(end, r.feet, "press {press_in}: the forecast ends where the reckoning does ({outcome:?})");
            landed += u32::from(matches!(outcome, PressOutcome::Lands { .. }));
        }
        assert!(landed > 0 && landed < 20, "some timings land and some do not: {landed} of 20");
    }

    /// [jump start] A forward press of the client's body reads player+334h as the jump state does: the move of the step before the
    /// press tick's own (`initialize` 0x337040 at 0x33705A; the census of 116 traced jumps, `notes-jump-state.md` §8.3), not the
    /// press tick's own step. Two bodies alike but for the step before (4.9 m/s, at the sprint; 1.0 m/s) pressing the sprint jump:
    /// the first flies the sprint jump and the second the short one, so they come down apart; reading the press tick's own step
    /// (the same for both) flew them alike.
    #[test]
    fn a_client_press_reads_the_step_before_the_press_ticks_own() {
        let triangles: Vec<Triangle> = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
        let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default()).with_client_walker(&triangles);
        let kin = Kinematics { jump_arc: true, ..Kinematics::default() };
        let mut track = BodyTrack::default();
        track.fixed(fix(0, Vec3::new(3.0, 0.0, 5.0), -std::f32::consts::FRAC_PI_2), &kin, Some(&grid));
        track.decided(50, 0, (0.0, 0.0), 0.0, &kin, Some(&grid));
        let rest = *track.estimate().unwrap();
        assert!(rest.client.is_some(), "the client's body");
        let tick = |at: &Estimate, keys: u32| Tick { time: at.time + TICK_MS, keys, turn: (0.0, 0.0), kick: 0.0, jump: JumpGate::Open, legs_broken: false };
        let sprint = key::FORWARD | key::SPRINT;
        let flown = |before: f32| {
            let mut at = Estimate { velocity: [before, 0.0], keys: sprint, client_due: Some(ClientPress::of(sprint)), ..rest };
            let t = tick(&at, sprint);
            client_steps(&mut at, t.legs_broken, 1.0, &grid, 1, Role::Reckoning);
            assert!(at.client.is_some_and(|c| c.flying()), "{before} m/s: the press is flown");
            for _ in 0..30 {
                at = advance(at, tick(&at, key::FORWARD), &kin, 1.0, Some(&grid), None, Role::Reckoning, false);
            }
            at.feet
        };
        let (fast, slow) = (flown(4.9), flown(1.0));
        assert!(fast.x > slow.x + 0.5, "the sprint jump from the step before goes on past the short one: {fast:?} {slow:?}");
    }

    /// [body physics S4] A press lands only if the client's body is up where it comes down: on a two-step riser a standing press comes
    /// down on the middle step, and the stay steps of a route that walks on (`AfterLanding::WalkOn`) walk it up the next step onto the
    /// landing; the forecast says short (the S4a gate's level_05 riser: down at 7.22 under the 7.90 landing).
    #[test]
    fn a_client_press_down_short_is_short_though_the_walk_on_goes_up() {
        let mut triangles: Vec<Triangle> = floor(0.0, 0.0, 10.0, 10.0, 0.0).to_vec();
        triangles.extend(floor(10.0, 0.0, 11.6, 10.0, 0.75));
        triangles.extend(floor(11.6, 0.0, 20.0, 10.0, 1.45));
        triangles.extend(pit_wall(10.0, 0.0, 10.0, 0.0, 0.75));
        triangles.extend(pit_wall(11.6, 0.0, 10.0, 0.75, 1.45));
        let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default()).with_client_walker(&triangles);
        let kin = Kinematics { jump_arc: true, ..Kinematics::default() };
        let mut track = BodyTrack::default();
        track.fixed(fix(0, Vec3::new(9.8, 0.0, 5.0), -std::f32::consts::FRAC_PI_2), &kin, Some(&grid));
        for time in (50..=400).step_by(50) {
            track.decided(time, 0, (0.0, 0.0), 0.0, &kin, Some(&grid));
        }
        let at = *track.estimate().unwrap();
        assert!(at.client.is_some(), "the client's body");
        let world = PressWorld { kin: &kin, level: 1.0, grid: &grid };
        let (take_off, landing) = (Vec3::new(9.9, 0.0, 5.0), Vec3::new(12.1, 1.45, 5.0));
        let plan = |press_in, after| PressPlan { walk: key::FORWARD, press_in, take_off, landing, after };
        let mut short_walked_up = 0;
        for press_in in 0..2 {
            let walk_on = press_forecast(&at, &plan(press_in, AfterLanding::WalkOn), &world);
            let hold = press_forecast(&at, &plan(press_in, AfterLanding::Hold), &world);
            let PressOutcome::Short { rest } = hold else { panic!("press {press_in}: down on the middle step: {hold:?}") };
            assert!((rest.y - 0.75).abs() < 0.1, "press {press_in}: on the middle step: {rest:?}");
            match walk_on {
                PressOutcome::Short { rest } => short_walked_up += u32::from(rest.y > 1.3),
                other => panic!("press {press_in}: down short is short, whatever the stay walk: {other:?}"),
            }
        }
        assert_eq!(short_walked_up, 2, "the stay walk went up the step on both presses");
    }

    #[test]
    fn stop_path_fixpoint_matches_full_step_by_step_forecast() {
        let triangles = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
        let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default()).with_client_walker(&triangles);
        let kin = Kinematics::default();
        let mut track = BodyTrack::default();
        track.fixed(fix(0, Vec3::new(5.0, 0.0, 5.0), -std::f32::consts::FRAC_PI_2), &kin, Some(&grid));
        let at = *track.estimate().unwrap();
        let hold = 2;
        let stop = Stop { kin: &kin, level: 1.0, grid: &grid, planned: &[], hold, margin: RECKONING_M };
        for keys in [0, key::FORWARD] {
            let fast = stop_path(&at, keys, 0.0, &stop);
            let mut cur = at.landed(&grid);
            let mut naive = vec![cur.feet];
            for k in 0..kin.blend_ticks + hold + 2 {
                let held = if k < hold { keys } else { keys & !MOVE_KEYS };
                cur = advance(cur, Tick { time: cur.time + TICK_MS, keys: held, turn: (0.0, 0.0), kick: 0.0, jump: JumpGate::Open, legs_broken: false }, &kin, 1.0, Some(&grid), None, Role::Forecast, false);
                naive.push(cur.feet);
            }
            assert_eq!(fast.len(), naive.len(), "keys={keys:#x}");
            for (k, (a, b)) in fast.iter().zip(&naive).enumerate() {
                assert_eq!(a.to_array().map(f32::to_bits), b.to_array().map(f32::to_bits), "tick {k} keys={keys:#x}");
            }
        }
    }

    #[test]
    fn stop_step0_hoist_matches_stays_up_across_edges_and_keys() {
        // Raised slab at y = 3.0 over a lower floor at y = 0.0: tests both safe interior, rim approach,
        // and immediate k=0 fail-fast past the rim.
        let mut triangles = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
        triangles.extend(floor(0.0, 0.0, 10.0, 10.0, 3.0));
        let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default()).with_client_walker(&triangles);
        let kin = Kinematics::default();
        let yaw_east = -std::f32::consts::FRAC_PI_2;
        let candidates = [
            0,
            key::FORWARD,
            key::FORWARD | key::SPRINT,
            key::FORWARD | key::CROUCH,
            key::BACK,
            key::LEFT,
            key::FORWARD | key::RIGHT,
        ];
        // Test interior (safe), approaching rim (some swap, some fall), and right at rim (k=0 fail-fast).
        let starts = [
            (Vec3::new(5.0, 3.0, 5.0), 0),
            (Vec3::new(9.55, 3.0, 5.0), key::FORWARD),
            (Vec3::new(9.75, 3.0, 5.0), key::FORWARD | key::SPRINT),
            (Vec3::new(9.95, 3.0, 5.0), key::FORWARD | key::SPRINT),
        ];
        for (pos, prev_keys) in starts {
            let mut track = BodyTrack::default();
            track.fixed(fix(0, pos, yaw_east), &kin, Some(&grid));
            for t in (50..=250).step_by(50) {
                track.decided(t, prev_keys, (0.0, 0.0), 0.0, &kin, Some(&grid));
            }
            let at = *track.estimate().unwrap();
            for hold in [1, 2] {
                let stop = Stop { kin: &kin, level: 1.0, grid: &grid, planned: &[], hold, margin: RECKONING_M };
                let step0 = StopStep0::of(&at, &stop);
                for &keys in &candidates {
                    for turn in [0.0, 0.25, -0.25] {
                        let direct = stays_up(&at, keys, turn, &stop);
                        let hoisted = step0.stays_up(keys, turn, &stop);
                        assert_eq!(
                            hoisted, direct,
                            "pos={pos:?} prev={prev_keys:#x} hold={hold} keys={keys:#x} turn={turn}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn under_edge_before_bvh_matches_planned_and_unplanned_drops() {
        let mut triangles = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
        triangles.extend(floor(0.0, 0.0, 10.0, 10.0, 3.0));
        let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default()).with_client_walker(&triangles);
        let kin = Kinematics::default();
        let yaw_east = -std::f32::consts::FRAC_PI_2;
        let mut track = BodyTrack::default();
        track.fixed(fix(0, Vec3::new(9.35, 3.0, 5.0), yaw_east), &kin, Some(&grid));
        for t in (50..=250).step_by(50) {
            track.decided(t, key::FORWARD | key::SPRINT, (0.0, 0.0), 0.0, &kin, Some(&grid));
        }
        let at = *track.estimate().unwrap();
        let unplanned = Stop { kin: &kin, level: 1.0, grid: &grid, planned: &[], hold: 2, margin: RECKONING_M };
        assert!(!stays_up(&at, key::FORWARD | key::SPRINT, 0.0, &unplanned), "unplanned drop off 3 m slab must fail");
        let landing = [Vec3::new(10.5, 0.0, 5.0)];
        let planned = Stop { planned: &landing, ..unplanned };
        assert!(stays_up(&at, key::FORWARD | key::SPRINT, 0.0, &planned), "planned drop landing must be allowed");
    }

    #[test]
    fn client_steps_sweep_memo_hits_on_repeated_reckoning_step() {
        let triangles = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
        let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default()).with_client_walker(&triangles);
        let kin = Kinematics::default();
        let mut track = BodyTrack::default();
        track.fixed(fix(0, Vec3::new(5.0, 0.0, 5.0), -std::f32::consts::FRAC_PI_2), &kin, Some(&grid));
        // Walk a few ticks so the body is moving and issues ground/move sweeps on every tick.
        for t in (50..=250).step_by(50) {
            track.decided(t, key::FORWARD, (0.0, 0.0), 0.0, &kin, Some(&grid));
        }
        let start = *track.estimate().unwrap();
        let _ = mapdata::controller::sweep_memo::clear_table();
        let _ = mapdata::controller::sweep_memo::take_counts();
        let mut a = start;
        let mut b = start;
        client_steps(&mut a, false, 1.0, &grid, 1, Role::Reckoning);
        let after_first = mapdata::controller::sweep_memo::counts();
        client_steps(&mut b, false, 1.0, &grid, 1, Role::Reckoning);
        let after_second = mapdata::controller::sweep_memo::counts();
        assert_eq!(a.feet.to_array().map(f32::to_bits), b.feet.to_array().map(f32::to_bits));
        assert!(
            after_first.asked > 0 && after_second.remembered > after_first.remembered,
            "second identical Reckoning client_steps should hit sweep_memo: {after_first:?} -> {after_second:?}"
        );
    }
}
