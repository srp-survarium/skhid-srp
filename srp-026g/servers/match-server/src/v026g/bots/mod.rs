//! The match server's bots: stages 2 and 3 of the player bots
//! (`docs/notes/player_bots.md` §6), built to the design of
//! `docs/notes/player_bots_research.md` part B:
//!
//! ```text
//! view    -> what the match is: every body, sound, death, battery  (view.rs)
//! sense   -> what one bot sees and hears                           (sense.rs, cheats.rs)
//! know    -> what it and its team know, each fact with its source  (know.rs)
//! team    -> the commander hands out plays every ~0.5 s             (team.rs, signals.rs)
//! play    -> one play at a time, a small state machine              (plays/)
//! tactics -> spots and routes; hazards and spawn areas kept off     (tactics.rs, hazards.rs, path.rs)
//! motor   -> aim, move, fire, smooth as a player's hands           (motor.rs, reflex.rs, stuck.rs)
//! guns    -> each weapon's rounds, shots and reloads, from the game (guns.rs)
//! recoil  -> its kick, which moves the view, as the client moves it  (recoil.rs)
//! encode  -> the inputs a client would send                         (encode.rs)
//! ```
//!
//! Orders go down, reports come up. Two tracks per bot: the play (where to
//! be and why) and the combat reflex (target, aim, fire), which overrides
//! only the look and the trigger. Every number is the tuning's
//! (`tuning.rs`, `SRP_BOT_TUNING`); each bot's random numbers are its own
//! (`rng.rs`); every decision can be traced (`trace.rs`,
//! `SRP_BOT_TRACE_DIR`).
//!
//! [`Bots`] holds a match's bots and is all the match (`game/driven.rs`)
//! sees of them: entries, every player's inputs, the trusted worlds' word
//! on bodies and statistics, the map once its grid is built; and the
//! inputs the bots make.

pub mod accuracy;
pub mod aim_settle;
pub mod aimpoint;
pub mod anomalies;
pub mod apart;
pub mod arc;
pub mod artefact_know;
pub mod body;
pub mod breach;
pub mod carrier_ahead;
pub mod carrier_home;
pub mod carrier_strike;
pub mod cheats;
#[cfg(any(test, feature = "client-test"))]
pub mod client_tests;
pub(crate) mod client_walker;
pub mod clip_tree;
pub mod concede;
pub mod contact;
pub mod control;
#[cfg(test)]
pub(crate) mod cpu_time;
pub mod crossing;
pub mod curve;
pub mod dead_links;
pub mod death_log;
pub mod encode;
pub mod escape;
pub mod field_source;
pub mod foliage;
pub mod friends;
pub mod grass;
pub mod grenade_threat;
pub mod group;
pub mod guns;
pub mod hands;
pub mod hazards;
pub mod hit_kind;
pub mod hit_share;
pub mod jump_arc;
pub mod jump_carry;
#[cfg(feature = "jump-test")]
pub mod jump_test;
pub mod key_sources;
pub mod kin;
pub mod know;
pub mod lab;
pub mod lane_ahead;
pub mod lane_draw;
pub mod legs;
pub mod link_time;
pub mod live_grenades;
pub mod live_zones;
pub mod maps;
pub mod maps_cache;
pub mod motor;
pub mod nav_drift;
pub mod nav_log;
pub mod objective;
pub mod path;
pub mod pincer;
pub mod pitch;
pub mod plays;
pub mod pockets;
pub mod pools;
pub mod precise;
pub mod press_plan;
pub mod protection;
pub mod push;
pub mod recoil;
pub mod reflex;
pub mod rest;
pub mod rng;
pub mod route_end;
pub mod route_filter;
pub mod routes;
pub mod sense;
pub mod shot_reach;
pub mod signals;
pub mod smoke;
pub mod sprint_gates;
pub mod stamina;
pub mod stock;
pub mod stuck;
pub mod switch_log;
pub mod switch_take;
pub mod tactics;
pub mod tdm_strike;
pub mod team;
pub mod threat;
pub mod trace;
pub mod trap_know;
pub mod trap_react;
pub mod traps;
pub mod tuning;
pub mod unreachable;
pub mod view;
pub mod view_schedule;
pub mod walk_off;
pub mod worth;
pub mod zone_cost;
pub mod zone_search;

#[cfg(test)]
pub(crate) mod bench_cpu;
#[cfg(test)]
pub mod bench_work;
mod commander;
mod drive;
mod facts;
pub mod fairness;
mod features;
mod geom;
#[cfg(test)]
pub mod hold_trace;
mod layers;
pub mod pace;
#[cfg(test)]
pub mod pair_counts;
mod polls;
pub mod rays;
#[cfg(test)]
pub mod route_twins;
mod search;
mod think;

use std::sync::Arc;

use mapdata::NodeId;
use mapdata::Vec3;
use mapdata::World;
use survarium::v026g::loadouts::BotEquipment;
use survarium::v026g::loadouts::BotRole;
use survarium::v026g::loadouts::BotTier;
use survarium::v026g::loadouts::RusherKits;
use survarium::v026g::match_msgs::PlayerInput;
use survarium::v026g::match_msgs::traps::PlacedTrap;
use survarium::v026g::match_msgs::traps::TrapState;

use crate::v026g::drive::half_value;
use crate::v026g::drive::key;
use body::Fix;
use cheats::CheatClock;
use commander::TeamState;
#[cfg(test)]
use commander::learn_no_way;
use control::Driver;
#[cfg(test)]
use drive::JUMP_HOLD_MS;
use drive::JumpWatch;
use drive::Landed;
use drive::REPLAN_ERROR_M;
use drive::REPLAN_MOVED_M;
use drive::drive_tick;
#[cfg(test)]
use drive::jumping;
use drive::unstick_step;
#[cfg(test)]
use drive::weave;
use encode::Decision;
use encode::Encoder;
use features::BotFeatures;
use features::Life;
use features::MatchFeatures;
use features::TeamFeatures;
use know::DangerSpot;
use know::LookSpot;
use know::Loss;
use know::Memory;
use know::Percept;
use know::Source;
use know::TeamKnowledge;
use layers::MapLayers;
use motor::Hurt;
use motor::JumpBy;
use motor::Motor;
use motor::Pose;
use motor::RoutePress;
use motor::Walked;
use objective::Mode;
use path::Route;
use plays::BotFacts;
use plays::Ctx;
use plays::EscapeWhy;
use plays::Go;
use plays::Intent;
use plays::Look;
use plays::Pace;
use plays::PlayKind;
use plays::Running;
use plays::Step;
use plays::goals::goal_shut;
use pools::Pools;
use reflex::Reflex;
use rng::Rng;
use route_end::RouteEnd;
use route_filter::RouteFilter;
use search::NO_WAY_KEEP_MS;
use search::NO_WAY_RETRY_MS;
use search::Pending;
use search::SearchMemory;
use search::Searching;
use search::TEAM_NO_WAY_KEEP_MS;
use search::long_kept;
use sense::RayBudget;
use signals::Duel;
use signals::MatchSignals;
use signals::Mods;
use signals::Skill;
use stuck::Recovery;
use stuck::Stuck;
use tactics::Tactics;
use team::Asking;
use team::Assignment;
use trace::Trace;
use tuning::Tuning;
use view::BatteryState;
use view::Clock;
use view::MatchView;
use view::Place;
use view::PlaceView;
use view::Tracker;
use view::WorldFacts;

/// From a bot's entry to its first move, ms.
const START_AFTER_MS: u32 = 2_000;
/// An input a bot made.
#[derive(Clone, Debug)]
pub struct Made {
    pub place: usize,
    /// Its tick's time on the match clock.
    pub time: u32,
    pub input: PlayerInput,
}

/// [S3] What a [`Note`] is to the bench's decision digest (`tests/tallies/decisions.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteKind {
    /// A note that records what a bot decided: hashed into the decision digest.
    Decision,
    /// A line for the log only, made from what was already decided: never hashed.
    Log,
}

/// Something worth a line in the log.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub place: usize,
    pub time: u32,
    pub text: String,
    /// [S3] Whether the decision digest hashes it.
    pub kind: NoteKind,
}

impl Note {
    /// A note of what a bot decided ([`NoteKind::Decision`]).
    pub fn decision(place: usize, time: u32, text: String) -> Self {
        Self { place, time, text, kind: NoteKind::Decision }
    }

    /// A line for the log only ([`NoteKind::Log`]).
    pub fn log(place: usize, time: u32, text: String) -> Self {
        Self { place, time, text, kind: NoteKind::Log }
    }
}

/// [Gap 5] The line for a body's world gates as they change: its keys' SPRINT and AIM and what the world saves.
fn gates_line(keys: u32, gates: sprint_gates::WorldGates) -> String {
    let held = |k: u32| if keys & k != 0 { "held" } else { "up" };
    format!(
        "world gates: keys SPRINT {} AIM {}, world sprinting {}, hands {:?}",
        held(crate::v026g::drive::key::SPRINT),
        held(crate::v026g::drive::key::AIM),
        gates.sprinting,
        gates.hands
    )
}

/// [S6] What may lower a lethal fall's hit, as a bot's latest world shows it, so that a fall is closed as lethal
/// ([`mapdata::FallRoom::Survives`]) only with [`Self::Nothing`]:
/// - the damage model's second chance armed (`m_have_second_chance`: `damage_model::second_chance` 0x332940 runs in every
///   `hit_by_type`, 0x32A121, and zeroes the first part's hit, the right foot's, halving the fall's pain; never armed in 0.26g,
///   `docs/notes/hand-kill.md`).
///
/// No artefact lowers a bot's fall: Onyx's own protection acts only on its configured hit type (`artefact_onyx_core` protect
/// 0x312BF0 compares the hit's +1Ch with +EE8h; ranged in the data), and Onyx II's (exe patch 54, `artefact.landing` at
/// 0x2D8220) only for a player with skill 532 and his own Onyx active (`docs/notes/artefact-skills.md`): no bot tier has 532
/// (`bot_skills::BOT_SKILL_TIERS`).
///
/// A drug course does not: `medkit::reduce_damage` 0x33DB30 lowers a hit only by the drug's protection for that part and
/// type (0x33DAC0; none, unchanged at 0x33DB4A), and the stock drugs protect pain from ranged hits and infection from toxic
/// ones only (`drugs_zones_artefacts.md`, PROVEN), never a fall's blunt hit (the exe review of #1969).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FallSave {
    /// No world read yet.
    Unread,
    /// Not armed: the fall's hit lands whole.
    Nothing,
    /// The second chance armed: no fall is closed.
    SecondChance,
}

/// [A395a] A bot's walk over a zone's floors (`Bot::zone_walk`): since when (ms) its lines are tested over them,
/// whether the route it walks was planned since (`Tactics::route_shut_ahead`), and its ticks on floors a zone on hurts
/// by the client's contact test (`Hazards::hits_at`), for the log.
#[derive(Clone, Copy, Debug, PartialEq)]
struct ZoneWalk {
    since: u32,
    route: tactics::WalkRoute,
    hurt_ticks: u32,
}

/// How an active unstick replay interacts with the lip guard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum UnstickKind {
    /// Normal escape on flat or known floor: guarded by `lip_guard` so it cannot walk off a ledge.
    Floor,
    /// Intentional harmless drop off a lip (`Tactics::drop_free_step` on `Recovery::GiveUp`):
    /// skips `lip_guard` because dropping off the ledge is the escape.
    LedgeDrop,
}

/// When an armed unstick's keys go out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum UnstickPress {
    /// From its first tick (a JUMP in them on that tick only).
    Now,
    /// [NV1] A hop along `yaw`: the view turns to it first with no key, at the bots' own turn limits (`Motor::turn_to`), and
    /// the keys go out on the first tick it faces the way (`stuck::HOP_FACE_RAD`); a turn not done within `turn_ticks`
    /// presses nothing.
    Facing { yaw: f32, turn_ticks: u32 },
}

/// Active unstick replay: the keys to hold, remaining ticks, starting feet position for early exit
/// once the bot clears the spot, whether `lip_guard` governs the replay, and when its keys go out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Unstick {
    pub keys: u32,
    pub ticks: u32,
    pub start: Vec3,
    pub kind: UnstickKind,
    pub press: UnstickPress,
}

/// One bot.
pub struct Bot {
    place: Place,
    team: u8,
    /// The smoke clouds it knows of, and its watches of their edges (`smoke.rs`).
    clouds: smoke::KnownClouds,
    /// [own base] The smoke plans it refused for holding the team's own container or a battery of ours lying loose (the
    /// match's, never reset; [`Bots::smoke_report`]).
    own_base_smokes: smoke::OwnBaseRefusals,
    rng: Rng,
    encoder: Encoder,
    motor: Motor,
    reflex: Reflex,
    memory: Memory,
    /// Its target sights that ended, for the match-end log line.
    sight_counts: polls::SightCounts,
    /// By place, when a ray test of that enemy last came to an answer
    /// (seen or no part showing; one the rays ran out on did not): the
    /// longest unchecked is looked at first (`sense::look_order`).
    tested: Vec<u32>,
    stuck: Stuck,
    /// Its stamina bar as the bot reckons it from the keys it sent ([`stamina`]), and those keys.
    stamina: stamina::Reckoning,
    /// The sprint gate (`pace.rs`): its walk from the ring, and its last answer for the counts.
    pace: pace::PaceState,
    sent_keys: u32,
    /// [keys] Where its sent keys came from: this tick's stages and the ticks before (`key_sources`, a debug trace).
    key_tick: key_sources::Tick,
    key_trail: key_sources::Trail,
    /// [keys] The lip guard's last swap, held its ticks (`drive::LipHold`).
    lip_hold: drive::LipHold,
    /// [fix-lip] A route jump's flight, which the lip guard leaves until the body is on the ground ([`drive::JumpAir`]).
    jump_air: drive::JumpAir,
    /// Its rest, kept off a lip ([`rest`]).
    rest: rest::RestWatch,
    /// Whether it presses against something as it walks ([`contact`]), counted only.
    contact: contact::ContactWatch,
    /// Its last resort when nothing is left to try (`stuck::SelfKill`), and
    /// when it last used it (any life).
    self_kill: stuck::SelfKill,
    self_killed_at: Option<u32>,
    /// The regions the team's held threat spots see ([`threat`]), told at
    /// the commander's ticks; its routes keep out of them where they can.
    threat: Arc<threat::Covered>,
    /// The regions K1's sprint and the lane smoke read: [`Self::threat`]'s, or (a `SniperMemory` switch apart from the
    /// routes') those of the other held spots.
    sprint_threat: Arc<threat::Covered>,
    smoke_threat: Arc<threat::Covered>,
    /// [smoke] The team's held lanes, told at the commander's ticks while `smoke.cross_lane` is on.
    lanes: Arc<[threat::HeldLane]>,
    personality: usize,
    /// The skill it took at its last spawn.
    skill: f32,
    /// [fix-team 5] Its life's key for the advanced tactics split by lives (`signals::life_key`).
    life_key: u64,
    /// Its map side (the spawns' team it first came out of).
    side: Option<i32>,
    /// Where its first life began: the side is read from it when the map comes after that spawn (a map built
    /// cold, after the countdown's spawns: without a side its first life had no Cut, HoldExit or Crossfire).
    first_feet: Option<Vec3>,
    running: Option<Running>,
    assignment: Option<Assignment>,
    last_ran: Vec<(PlayKind, u32)>,
    /// What it means to do now, for its play (`Bot::set_intent`).
    intent: Intent,
    /// The plays the commander has given it, counted (a new assignment, `commander.rs`).
    plays_given: u32,
    /// The count of plays given when `intent` was made: the intent is for the play it has now when they agree
    /// (`Bot::intent_is_current`).
    intent_for: u32,
    /// The route and the goal it was planned to.
    route: Option<(Route, Vec3)>,
    /// When the current route was installed (ms, always tracked for off-route spin backoff).
    route_set_ms: u32,
    /// Consecutive immediate `RouteEnd::Off` tracker at a single spot (`drive::OffSpin`).
    off_spin: drive::OffSpin,
    /// When the route was put in place, and how the last one ended with its
    /// age in ms (the bench's counts and the jump test's log, `route_end.rs`).
    #[cfg(any(test, feature = "jump-test"))]
    route_born: u32,
    #[cfg(any(test, feature = "jump-test"))]
    route_end: Option<(RouteEnd, u32)>,
    /// A goal no way was found to, and until when it is not tried again.
    no_way: Option<(Vec3, u32)>,
    /// Goals a search from its own floor proved no way to (over the floors
    /// it may walk on then), and until when the plays leave them
    /// ([`NO_WAY_KEEP_MS`]): a battery ringed by fire is not fetched again
    /// and again, standing.
    no_way_to: Vec<(Vec3, u32)>,
    /// [bot traps] Goals its own exhaustive searches failed to reach from where it stands, on cool-down (`unreachable.rs`).
    unreachable: unreachable::UnreachableGoals,
    /// [take.world_stand] The feet the latest world put its body at, and that world's time (alive; `body::Fix`), set before
    /// each think: a take presses at a stand only where the world, not only the reckoning, has the body.
    world_feet: Option<(Vec3, u32)>,
    /// [take.on_the_move, take.press_on_meet] The USE presses the drive made for the play's [`Intent::use_on_meet`]
    /// (`drive::press_on_meet`); cleared once the play's intent asks for no such press (`think`).
    use_pressed: Option<plays::collect::UsePresses>,
    /// The enemy and the place its Crossfire began on, and when
    /// (`commit.crossfire_point`): the choke after the memory forgot him.
    held_choke: Option<(Place, Vec3, u32)>,
    /// The lip guard's watch over its own hold on this bot's keys (`drive::LipWatch`).
    lip_watch: drive::LipWatch,
    /// [A388 step 2b] The lip guard's last forecast and what it was asked ([`drive::LipMemo`]).
    lip_memo: drive::LipMemo,
    /// The bench's stood line (`real_bot_cost`): whether the reflex had the
    /// legs at its last motor tick (a fight, not a route missing), and the
    /// poll clock of that tick (a play taken after it has had no motor
    /// tick yet to plan its route).
    #[cfg(test)]
    pub(crate) bench_legs: bool,
    /// Which reflex play had the legs at that tick (the falls probe; a client test's `Mind`).
    #[cfg(any(test, feature = "client-test"))]
    pub(crate) bench_legs_why: Option<reflex::LegsWhy>,
    /// The goal the last motor tick walked to, after every override of the play's (the reflex's legs, the grenade
    /// avoid, the rest point); `None` when the tick walked to none (the stood count reads this, not the play's goal).
    #[cfg(test)]
    pub(crate) bench_go: Option<plays::Go>,
    /// TEST ONLY: the spot suite's goal (`tests/spot_suite.rs`): the bot plays nothing and walks there.
    #[cfg(test)]
    pub(crate) bench_pin: Option<Vec3>,
    /// The side step of the last motor tick: 0 none, 1 standing and taken, 2 woven into a walk and taken, 3 refused.
    #[cfg(test)]
    pub(crate) bench_stepped: u8,
    /// The step apart from a teammate of the last drive tick (`spacing.apart`): 0 no teammate inside, 1 taken, 2 refused (no clear ground that side), 3 held off (the reflex strafes or fires, a use is held, a side key is down).
    #[cfg(test)]
    pub(crate) bench_apart: u8,
    /// What gave the last drive tick its side keys before the lip guard (A269c): 0 the walk, 1 the reflex's side step (its own
    /// side or slid), 2 the step apart from a teammate.
    #[cfg(test)]
    pub(crate) bench_keys_from: u8,
    /// The line the bot walks (`spacing.lane`, A175): the route's own, or one beside it.
    pub(crate) lane: apart::Lane,
    /// Hysteresis hold state for the teammate queue (`spacing.queue`, `apart::queue_step`).
    pub(crate) queue_hold: apart::QueueHold,
    /// What the lane did to the steering point in the last walk tick.
    #[cfg(test)]
    pub(crate) bench_lane: apart::LaneUse,
    /// What the queue (`spacing.queue`, A212) did on the last drive tick.
    #[cfg(test)]
    pub(crate) bench_queue: apart::QueueUse,
    /// The lip guard of the last motor tick: 0 not near a lip, 1 keys safe, 2 changed, 3 none safe (braked), 4 planned drop, 5 jumping.
    #[cfg(test)]
    pub(crate) bench_guard: u8,
    /// Why that verdict said the keys fall (`drive::GUARD_WHY`): 0 not, 1 the walk, 2 only a side's, plus 2 seen only about the feet.
    #[cfg(test)]
    pub(crate) bench_guard_why: u8,
    #[cfg(test)]
    pub(crate) bench_guard_dbg: u8,
    /// How the route was walked at the last motor tick: 0 not, 1 facing the way, 2 aiming (the eight keys).
    #[cfg(test)]
    pub(crate) bench_walk: u8,
    /// The keys the motor gave at the last drive tick, before the side step, the step apart and the lip guard (A198).
    #[cfg(test)]
    pub(crate) bench_motor_keys: u32,
    /// The velocity and feet the last guard check was made from.
    #[cfg(test)]
    pub(crate) bench_guard_at: ([f32; 2], Vec3),
    /// The feet the bot reckoned for a tick (known_at ms), the last ten (the falls probe's reckoning error).
    #[cfg(test)]
    pub(crate) bench_est: std::collections::VecDeque<(u32, Vec3)>,
    /// The reflex's mirror of the kick at each of its last ticks (`time`, [`Reflex::seen`]): what the stand-in's own kick is read against.
    #[cfg(test)]
    pub(crate) bench_mirror: std::collections::VecDeque<(u32, (f32, u8))>,
    /// The time of its last route search, for the bench's counts of asks (`search::asks`).
    #[cfg(test)]
    pub(crate) bench_asked: search::asks::Asked,
    /// Whether the last drive tick had it shut in its pocket (`search::asks::Ask::Episodes`).
    #[cfg(test)]
    pub(crate) bench_shut_in: bool,
    /// Why the drive last asked for a new route while it had a goal (the smoke topic's throw classes).
    #[cfg(test)]
    pub(crate) bench_replan: &'static str,
    /// The polls in a row it wanted a search and got none (`search::queue`).
    #[cfg(test)]
    pub(crate) bench_starved_polls: u32,
    /// [A362] The bench's times of this life's start: the world that started it, its first think, its first route, its first move
    /// key (`life_start`).
    #[cfg(test)]
    pub(crate) bench_life: Option<life_start::Life>,
    /// Whether its route is a search's way so far (a partial route), and when it last walked one (`search::queue`).
    #[cfg(test)]
    pub(crate) bench_on_partial: bool,
    #[cfg(test)]
    pub(crate) bench_partial_at: Option<u32>,
    #[cfg(test)]
    pub(crate) bench_driven: u32,
    /// Who has the body: its play, the bench's stand-in camper or a client test's script (`control.rs`).
    pub(crate) control: Driver,
    /// The bench's zone stretches: this tick's motives ([`why`]), what its
    /// route is, and whether the search that went on over polls ended in a
    /// ring's walk out.
    #[cfg(test)]
    pub(crate) bench_why: u16,
    #[cfg(test)]
    bench_route: u16,
    #[cfg(test)]
    bench_found_ring: bool,
    /// [goal check] What set [`Self::no_way`] last (the bench's "no way by cause" row).
    #[cfg(test)]
    pub(crate) bench_no_way_why: &'static str,
    /// Keys to press for one tick.
    press: u32,
    /// Keys held for a few ticks to get unstuck.
    unstick: Option<Unstick>,
    /// [A318] The body track's [`body::BodyTrack::held_short_since_fix`] this tick (set before the drive), for the hop.
    held_short_m: f32,
    /// [A386] The body's own walk cap this tick (set before the drive, from the reckoning's speed level), for the sprint jump's
    /// speed test ([`motor::WalkCap`]).
    walk_cap: motor::WalkCap,
    /// [A386] Whether the reckoned body is on the ground or in a jump or a fall this tick (set before the drive), for the let-go
    /// after a reckoned landing ([`motor::Footing`]).
    footing: motor::Footing,
    /// Since when it stands for want of a world (`UnstickTuning::blind_stop_ms`); none: it walks as it will.
    blind_since: Option<u32>,
    /// Ticks left of a jump held with the trigger let go ([`JUMP_HOLD_MS`]),
    /// and the last tick the trigger was down.
    jump_hold: u32,
    /// [F3] The jump held is a press from a crouch: the crouch key stays up while it is held.
    jump_crouch: bool,
    /// [fix-move S284] The riser it sprints into at the face, and since when ([`drive::RiserFace`]); none away from one.
    riser_face: Option<drive::RiserFace>,
    /// [2d] The route jump carried through its clip ([`jump_carry`], `feel.carry_jumps`).
    carry: jump_carry::JumpCarry,
    fired_at: Option<u32>,
    /// Its hurts as the last trusted world showed them ([`Bots::hurt`]).
    hurt: Hurt,
    /// [Gap 14] Whether its last hits were an enemy's ([`hit_kind::HitKind`]), and the last hit its fight decisions go by
    /// ([`Bots::hit_kind`]): an enemy's with `combat.hit_kind`, else any.
    hit_kind: hit_kind::HitKind,
    fight_hit_ms: Option<u32>,
    fight_hit_source: reflex::HitSource,
    /// The last jump, until what followed it is traced.
    jump_watch: Option<JumpWatch>,
    /// [jump start] The bot's reckoned feet at its last ticks (time, feet), newest first: a route press's start speed for the log.
    reckoned_recent: [Option<(u32, Vec3)>; 3],
    /// [S7] The crouched climb under way, for its log line ([`drive::crouch_climb_watch`]): (take-off, top, crouched at).
    crouch_climb: Option<(Vec3, Vec3, u32)>,
    /// [held watch] Its reckoning's held ticks in a row up to the last decided one (`body::BodyTrack::held_run`), as think read
    /// them for this tick.
    held_run: body::HeldRun,
    /// [held watch] A hold of its walk under way ([`drive::held_watch`]).
    held: drive::Held,
    /// [F42] A creep under way (both legs broken, the crouch key with move keys): where and when it began
    /// ([`drive::creep_watch`]).
    creep: Option<(Vec3, u32)>,
    /// [A388 step 2b] Its own reckoned body's kept controller at its last decided tick ([`body::Estimate::kept`]), which the lip
    /// guard's forecast starts from; set before each drive.
    reckoned_kept: Option<body::KeptBody>,
    /// [N1] Since when its reckoned body has been in the air on its own (the kept controller's verdict) while a search was due:
    /// none is started then ([`drive::IN_FLIGHT_HOLD_MS`]).
    in_flight_since: Option<u32>,
    /// [pull unknown] When its route was cut back before a leg that failed its walk test ahead of the body
    /// ([`path::LegCheck::FailsAhead`]): a plan from the body is due at once, the cut route walked meanwhile; none once a
    /// route is set or ends.
    leg_cut: Option<u32>,
    /// Last in-place relayed route leg `(from, to, time)` in `drive.rs`: repeated relays on the same leg within
    /// `5_000 ms` are refused so the route cuts/ends and replans around unwalkable geometry.
    last_relaid: Option<(Vec3, Vec3, u32)>,
    /// [press forecast] Its own reckoned body before this tick's decision and its speed level ([`body::BodyTrack::level`]): what
    /// the motor's forecast presses fly from (`motor::PressFlyer`).
    reckoned: Option<(body::Estimate, f32)>,
    /// [F42] Its own reckoned body's crouch selector state at its last decided tick ([`body::Creep`]), for the steady creep
    /// ([`drive::steady_creep`]); set before each drive.
    reckoned_creep: body::Creep,
    /// [fix-lip] The reckoning's error measured at its last worlds: the lip guard's margin ([`body::MeasuredError`]).
    reckon_error: body::MeasuredError,
    /// Its falls and route jumps for the log (A285, `nav_log.rs`): written, never read back.
    nav_log: nav_log::NavLog,
    /// [A416] Where its walking view is: on the course, in a glance, or free ([`view_schedule::View`]).
    view: view_schedule::View,
    /// [A391] Its last offer of each job role since it was given ([`threat::LastOffers`]): the class of a role let go.
    offers: threat::LastOffers,
    /// Its drift over the match for the match-end table (A294, `nav_drift.rs`): written, never read back.
    drift: nav_drift::Tally,
    /// [patch 143] [measure] Its keep-off from enemy carriers' strikes this match, and whether the last tick kept off.
    carrier_keep: carrier_strike::KeepCounts,
    carrier_keeping: bool,
    /// Whether the match traces, and the trace lines made while driving
    /// (written at the bot's ticks).
    tracing: bool,
    traced: Vec<serde_json::Value>,
    /// Standing still until, after giving a spot up.
    pause_until: u32,
    next_think: u32,
    /// Sounds up to this time were heard already.
    heard_until: u32,
    /// [patch 179] Its enemies' gun shots it heard or saw, and the lives whose protection they ended.
    shots_known: protection::ShotsKnown,
    entered: Option<u32>,
    last_trace: u32,
    partner: Option<Place>,
    /// Whether its partner has it for partner too (a pair); a team's odd
    /// bot has a partner one way, for its trades only.
    paired: bool,
    /// Its route searches dropped since it last noted them.
    dropped: path::Dropped,
    /// Its walk over a zone's floors, because it stands on floors the zone refuses (`Tactics::zone_exit`); none off
    /// them. The note of each change is `zone_note`, said once.
    zone_walk: Option<ZoneWalk>,
    zone_note: Option<String>,
    /// Its kits by index (the profile's, `survarium::v026g::loadouts::
    /// bot_kits` of its tier and role) and the rounds of weapon 1's ammo
    /// each has left for the match (its storage, `guns::Arms::reserve`):
    /// a spawn fills a life's rounds from it, and only the rounds fired
    /// are gone. Empty for a bot of no role.
    kits: Vec<(&'static guns::Arms, u32)>,
    /// The stamina rates of each of its kits, by the same index (`stamina::Rates::of_kit`); empty for a bot of no role
    /// (the light kit's then). A life's reckoning takes them with `think.stamina_rates` kit.
    kit_rates: Vec<stamina::Rates>,
    /// [S6] Its fall-damage scale, `max(0, 1 + modifier 30)` of its kit's modifier block (`bot_skills::bot_modifiers`: the
    /// `fall_damage` modifier, `apply_modifier` 0x2D5AE0 at 0x2D82C8, PROVEN `docs/notes/fall_damage.md`); `None` for a bot of
    /// no role (its block not known).
    pub(super) fall_scale: Option<f32>,
    /// [S6] What may stop a lethal fall's hit, as its latest world shows ([`FallSave`]).
    pub(super) fall_save: FallSave,
    /// The rounds this life started with (what its kit's storage gave).
    life_carried: u32,
    /// Its role, read from its gear (`Bots::new`'s `roles`).
    role: Option<BotRole>,
    /// Rolls for a grenade refused because its kit held no frag (`CombatTuning::grenade_kit_cap`), the lives before this one's
    /// reflex (which counts its own).
    frag_rolls_refused: u32,
    /// [A277] [measure] Reloads at an emptying shot's clip end (`CombatTuning::empty_reload`), the lives before this one's
    /// reflex (which counts its own).
    empty_reloads: reflex::EmptyReloads,
    /// [Gap 3] [measure] What the worlds did to its gun ledger, the lives before this one's ([`Self::gun_reads`]).
    gun_reads: guns::GunReads,
    /// [G624] [measure] Its grenade logic's counts, the lives before this one's ([`Self::grenade_stats`]).
    grenade_stats: reflex::GrenadeStats,
    /// [Gap 15] [measure] Lives put in the world's kit in use, not the one it counted on ([`Self::wear`]).
    worn_kit_moves: u32,
    /// [measure] [A241] Its trigger ticks with the aim sway taken back and the degrees taken back, the lives before this one's
    /// reflex (which counts its own).
    sway_taken: (u32, f32),
    /// [measure] [range-fire] Its bursts begun, the lives before this one's ([`Self::burst_stats`]).
    burst_stats: reflex::BurstStats,
    /// [A241] Whether the client sways its aimed automatic shots ([`Bots::with_client_sway`]); told to the reflex each tick.
    client_sway: recoil::ClientSway,
    /// The frags its lives carried and threw (the lives over; the present life's throws are the reflex's).
    frag_lives: live_grenades::FragLives,
    /// The kit of this life, and the one it picked for its next (a kit
    /// choice, 0xF3, takes effect at the spawn).
    kit: usize,
    kit_chosen: usize,
    /// The equipment its kits are of ([`Self::arm`]); none: a bot of no role's.
    equipment: Option<BotEquipment>,
    /// The weapon lab version its weapons' values are of ([`Self::follow_lab`]): the game data's in every match but a
    /// lab's.
    lab: weapon_lab::Version,
    /// The resupply holds it finished this match (`Intent::resupplied`).
    resupplies: u32,
    /// What each feature keeps of it ([`features`]).
    features: BotFeatures,
}

impl Bot {
    fn new(match_id: u32, place: Place, team: u8, role: Option<&str>, tuning: &Tuning) -> Self {
        let mut rng = Rng::for_bot(match_id, place);
        let motor = Motor::new(tuning.feel.clone(), &mut rng);
        // The personality of its role (play 14: the lobby gave it that
        // role's gear, `survarium::v026g::loadouts::BotRole`), else one
        // drawn by the shares.
        let mut pick = rng.unit();
        let personality = role
            .and_then(|role| tuning.personalities.iter().position(|p| p.name == role))
            .unwrap_or_else(|| {
                tuning
                    .personalities
                    .iter()
                    .position(|p| {
                        pick -= p.share;
                        pick < 0.0
                    })
                    .unwrap_or(0)
            });
        // What it carries: its role's gear (the lowest tier's until
        // `Bots::with_tiers` says another), else its personality's name as
        // a role (the tests' bots), else the fallback.
        let low = BotEquipment::of(BotTier::Low, RusherKits::default());
        let kits = Self::kits_of(role, low);
        let equipment = (!kits.is_empty()).then_some(low);
        let arms = role.and_then(guns::Arms::of_role).or_else(|| {
            tuning
                .personalities
                .get(personality)
                .and_then(|p| guns::Arms::of_role(&p.name))
        });
        let life_carried = kits
            .first()
            .map_or(arms.map_or(0, |arms| arms.primary.1), |&(arms, _)| {
                arms.primary.1
            });
        Self {
            place,
            team,
            clouds: smoke::KnownClouds::default(),
            own_base_smokes: smoke::OwnBaseRefusals::default(),
            rng,
            encoder: Encoder::default(),
            motor,
            reflex: Reflex::armed(arms),
            memory: Memory::default(),
            sight_counts: Default::default(),
            tested: Vec::new(),
            stuck: Stuck::default(),
            stamina: stamina::Reckoning::default(),
            pace: pace::PaceState::default(),
            sent_keys: 0,
            key_tick: key_sources::Tick::default(),
            key_trail: key_sources::Trail::default(),
            lip_hold: drive::LipHold::default(),
            jump_air: drive::JumpAir::default(),
            rest: rest::RestWatch::default(),
            contact: contact::ContactWatch::default(),
            self_kill: stuck::SelfKill::default(),
            self_killed_at: None,
            threat: Arc::default(),
            sprint_threat: Arc::default(),
            smoke_threat: Arc::default(),
            lanes: Arc::from(Vec::new()),
            personality,
            skill: tuning.skill.of_tier(BotTier::default()).start,
            life_key: 0,
            side: None,
            first_feet: None,
            running: None,
            assignment: None,
            last_ran: Vec::new(),
            intent: Intent::stay(),
            plays_given: 0,
            intent_for: 0,
            route: None,
            route_set_ms: 0,
            off_spin: drive::OffSpin::default(),
            #[cfg(any(test, feature = "jump-test"))]
            route_born: 0,
            #[cfg(any(test, feature = "jump-test"))]
            route_end: None,
            no_way: None,
            no_way_to: Vec::new(),
            unreachable: Default::default(),
            world_feet: None,
            use_pressed: None,
            held_choke: None,
            lip_watch: drive::LipWatch::default(),
            lip_memo: drive::LipMemo::default(),
            #[cfg(test)]
            bench_legs: false,
            #[cfg(any(test, feature = "client-test"))]
            bench_legs_why: None,
            #[cfg(test)]
            bench_go: None,
            #[cfg(test)]
            bench_pin: None,
            #[cfg(test)]
            bench_stepped: 0,
            #[cfg(test)]
            bench_apart: 0,
            #[cfg(test)]
            bench_keys_from: 0,
            lane: apart::Lane::Centre,
            queue_hold: apart::QueueHold::Free,
            #[cfg(test)]
            bench_lane: apart::LaneUse::Idle,
            #[cfg(test)]
            bench_queue: apart::QueueUse::Idle,
            #[cfg(test)]
            bench_guard: 0,
            #[cfg(test)]
            bench_guard_why: 0,
            #[cfg(test)]
            bench_guard_dbg: 0,
            #[cfg(test)]
            bench_walk: 0,
            #[cfg(test)]
            bench_motor_keys: 0,
            #[cfg(test)]
            bench_guard_at: ([0.0; 2], Vec3::ZERO),
            #[cfg(test)]
            bench_est: std::collections::VecDeque::new(),
            #[cfg(test)]
            bench_mirror: std::collections::VecDeque::new(),
            #[cfg(test)]
            bench_asked: Default::default(),
            #[cfg(test)]
            bench_shut_in: false,
            #[cfg(test)]
            bench_replan: "none",
            #[cfg(test)]
            bench_starved_polls: 0,
            #[cfg(test)]
            bench_life: None,
            #[cfg(test)]
            bench_on_partial: false,
            #[cfg(test)]
            bench_partial_at: None,
            #[cfg(test)]
            bench_driven: 0,
            control: Driver::Own,
            #[cfg(test)]
            bench_why: 0,
            #[cfg(test)]
            bench_route: 0,
            #[cfg(test)]
            bench_found_ring: false,
            #[cfg(test)]
            bench_no_way_why: "",
            press: 0,
            unstick: None,
            held_short_m: 0.0,
            walk_cap: motor::WalkCap::default(),
            footing: motor::Footing::default(),
            blind_since: None,
            jump_hold: 0,
            jump_crouch: false,
            riser_face: None,
            carry: jump_carry::JumpCarry::Free,
            fired_at: None,
            hurt: Hurt::default(),
            hit_kind: hit_kind::HitKind::default(),
            fight_hit_ms: None,
            fight_hit_source: reflex::HitSource::HealthFallback,
            jump_watch: None,
            reckoned_recent: [None; 3],
            crouch_climb: None,
            held_run: body::HeldRun::default(),
            held: drive::Held::Free,
            creep: None,
            reckoned_kept: None,
            in_flight_since: None,
            leg_cut: None,
            last_relaid: None,
            reckoned: None,
            reckoned_creep: body::Creep::Unknown,
            reckon_error: body::MeasuredError::default(),
            nav_log: nav_log::NavLog::default(),
            view: view_schedule::View::default(),
            offers: threat::LastOffers::default(),
            drift: nav_drift::Tally::default(),
            carrier_keep: carrier_strike::KeepCounts::default(),
            carrier_keeping: false,
            tracing: false,
            traced: Vec::new(),
            pause_until: 0,
            next_think: 0,
            heard_until: 0,
            shots_known: protection::ShotsKnown::default(),
            entered: None,
            last_trace: 0,
            partner: None,
            paired: false,
            dropped: path::Dropped::default(),
            zone_walk: None,
            zone_note: None,
            kits,
            kit_rates: Vec::new(),
            fall_scale: None,
            fall_save: FallSave::Unread,
            life_carried,
            role: role.and_then(|role| BotRole::ALL.into_iter().find(|each| each.name() == role)),
            frag_rolls_refused: 0,
            empty_reloads: reflex::EmptyReloads::default(),
            gun_reads: guns::GunReads::default(),
            grenade_stats: reflex::GrenadeStats::default(),
            worn_kit_moves: 0,
            sway_taken: (0, 0.0),
            burst_stats: reflex::BurstStats::default(),
            client_sway: recoil::ClientSway::Absent,
            frag_lives: live_grenades::FragLives::default(),
            kit: 0,


            kit_chosen: 0,
            equipment,
            lab: weapon_lab::Version::GAME_DATA,
            resupplies: 0,
            features: BotFeatures::default(),
        }
    }

    /// In a weapon lab match, at its tick `time`: its weapons' values are those in force then
    /// (`docs/notes/weapon-lab.md`, "Bots"). Its kits' arms are made again over the table ([`lab::Weapons`]), each
    /// keeping the rounds it has left, and the life under way goes on with them ([`Reflex::retune`]).
    pub(super) fn follow_lab(&mut self, lab: &crate::v026g::weapon_lab::Lab, time: u32) {
        let Some((version, table)) = lab.in_force_at(time) else {
            return;
        };
        if self.lab == version {
            return;
        }
        self.lab = version;
        let weapons = lab::Weapons::under(table);
        if let (Some(role), Some(equipment)) = (self.role, self.equipment) {
            let loadouts = survarium::v026g::loadouts::bot_kits(equipment, role);
            let kept = (0..role.kit_roles().len()).filter(|&k| guns::Arms::of_kit(equipment, role, k).is_some());
            // The starter kits already exist before arm() fills the rates.
            self.kit_rates.clear();
            for (kit, k) in self.kits.iter_mut().zip(kept) {
                let mut modifiers = survarium::v026g::bot_skills::bot_kit_modifiers(&loadouts, k);
                let worn: Vec<_> = loadouts[k].items.iter().map(|item| item.dict_id).collect();
                for set in survarium::v026g::armour_sets::ArmourSets::lab_sets() {
                    if set.worn(&worn) { set.apply(table, &mut modifiers); }
                }
                self.kit_rates.push(stamina::Rates::of_kit(loadouts[k], &modifiers));
                if let Some(arms) = weapons.arms(loadouts[k], &modifiers) {
                    kit.0 = arms;
                }
            }
        }
        if let Some(&rates) = self.kit_rates.get(self.kit) { self.stamina.set_rates(rates); }
        let arms = self.kits.get(self.kit).map(|kit| kit.0);
        self.reflex.retune(time, arms, recoil::Kicks(weapons.kicks));
    }

    /// The kits of a bot of `role` (a personality's name) with `equipment`,
    /// each with its whole storage; none for no role.
    fn kits_of(role: Option<&str>, equipment: BotEquipment) -> Vec<(&'static guns::Arms, u32)> {
        role.and_then(|role| BotRole::ALL.into_iter().find(|each| each.name() == role))
            .map(|role| guns::Arms::kits_of(equipment, role))
            .unwrap_or_default()
            .into_iter()
            .map(|arms| (arms, arms.reserve))
            .collect()
    }

    /// Its kits are those of `equipment` (its role's): each full, the first
    /// in hand. For a bot made before its life begins.
    fn arm(&mut self, equipment: BotEquipment) {
        // The bench's upgrades for one team only (`SRP_BENCH_UPGRADES_ONLY`): the team that has none gets its arms as if they were off.
        #[cfg(test)]
        let _kit = tests::team_kit_scope(self.team);
        let kits = Self::kits_of(self.role.map(BotRole::name), equipment);
        if kits.is_empty() {
            return;
        }
        self.kits = kits;
        (self.equipment, self.lab) = (Some(equipment), weapon_lab::Version::GAME_DATA);
        self.kit_rates = self.role.map_or_else(Vec::new, |role| {
            let loadouts = survarium::v026g::loadouts::bot_kits(equipment, role);
            // The kits `kits_of` kept (those with arms), in its order.
            (0..role.kit_roles().len())
                .filter(|&k| guns::Arms::of_kit(equipment, role, k).is_some())
                .map(|k| {
                    let modifiers = survarium::v026g::bot_skills::bot_kit_modifiers(&loadouts, k);
                    stamina::Rates::of_kit(loadouts[k], &modifiers)
                })
                .collect()
        });
        self.fall_scale = self.role.map(|role| {
            let loadouts = survarium::v026g::loadouts::bot_kits(equipment, role);
            let modifiers = survarium::v026g::bot_skills::bot_modifiers(&loadouts);
            let fall = survarium::v026g::skills::modifier_index("fall_damage").expect("a modifier of the 68");
            (1.0 + modifiers[fall]).max(0.0)
        });
        self.kit = 0;
        self.kit_chosen = 0;
        // The traps its kit carries (none in the old pockets): the habit is told at the spawn.
        self.features.traps.habit = traps::Habit::of_kit(self.role.and_then(|role| {
            survarium::v026g::loadouts::bot_trap(survarium::v026g::loadouts::bot_kit(equipment, role))
        }));
        let (arms, reserve) = self.kits[0];
        self.life_carried = reserve.min(arms.primary.1);
        self.features.weapon_mods.0.add(&self.reflex.mod_counts());
        self.frag_rolls_refused += self.reflex.refused_no_frag();
        self.empty_reloads += self.reflex.empty_reloads();
        self.gun_reads += self.reflex.gun_reads();
        self.grenade_stats.add(&self.reflex.grenade_stats());
        self.sway_taken.0 += self.reflex.sway_taken().0;
        self.sway_taken.1 += self.reflex.sway_taken().1;
        self.burst_stats.add(&self.reflex.burst_stats());
        self.frag_lives.thrown += u32::from(self.reflex.grenades_thrown());
        self.reflex = Reflex::armed_carrying(Some(arms), self.life_carried);
    }

    /// [Gap 15] This life is in kit `kit` (the world's kit in use), not the one it counts on: its arms and this life's
    /// ammo become that kit's, as at a spawn in it (0x2FCB70: the slot's rounds, at most what the storage has). The kit it
    /// counted on keeps its storage whole (this life fired none of it). Whether it moved: not for its present kit, nor
    /// for a kit it has no arms of.
    fn wear(&mut self, kit: usize) -> bool {
        if kit == self.kit {
            return false;
        }
        let Some(&(arms, left)) = self.kits.get(kit) else {
            return false;
        };
        self.kit = kit;
        self.life_carried = left.min(arms.primary.1);
        self.reflex.rearm(arms, self.life_carried);
        self.worn_kit_moves += 1;
        true
    }

    /// [A277] [measure] Its reloads at an emptying shot's clip end in the match (`CombatTuning::empty_reload`).
    pub fn empty_reloads(&self) -> reflex::EmptyReloads {
        let mut all = self.empty_reloads;
        all += self.reflex.empty_reloads();
        all
    }

    /// [Gap 15] [measure] Lives it was put in the world's kit in use, not the one it counted on.
    pub fn worn_kit_moves(&self) -> u32 {
        self.worn_kit_moves
    }

    /// [G624] [measure] Its grenade logic's counts in the match, every life's ([`reflex::GrenadeStats`]).
    pub fn grenade_stats(&self) -> reflex::GrenadeStats {
        let mut all = self.grenade_stats;
        all.add(&self.reflex.grenade_stats());
        all
    }

    /// [Gap 3] [measure] What the worlds did to its gun ledger in the match (`CombatTuning::gun_from_world`).
    /// [measure] [range-fire] Its bursts begun in the match: the lives before this one's and this one's.
    pub fn burst_stats(&self) -> reflex::BurstStats {
        let mut all = self.burst_stats;
        all.add(&self.reflex.burst_stats());
        all
    }

    pub fn gun_reads(&self) -> guns::GunReads {
        let mut all = self.gun_reads;
        all += self.reflex.gun_reads();
        all
    }

    /// Its weapon 1's ammo and what a resupply could bring it to; none for
    /// a bot of no role.
    pub fn ammo(&self) -> guns::Ammo {
        let Some(&(arms, _)) = self.kits.get(self.kit) else {
            return guns::Ammo::default();
        };
        let have = self.reflex.left();
        guns::Ammo {
            have,
            whole: arms.primary.1,
            storage: self.kit_left(self.kit).saturating_sub(have),
        }
    }

    /// A resupply zone's top-up came: the rounds go from the kit's storage
    /// to the stack (what the kit has for the match is the same), and how
    /// many.
    fn top_up(&mut self) -> u32 {
        let take = self.ammo().missing();
        if take > 0 {
            self.reflex.top_up(take);
            self.life_carried += take;
        }
        take
    }

    /// The rounds kit `i` has left for the match: the present kit's
    /// storage less what this life fired.
    fn kit_left(&self, i: usize) -> u32 {
        let Some(&(_, left)) = self.kits.get(i) else {
            return 0;
        };
        if i == self.kit {
            left.saturating_sub(self.life_carried.saturating_sub(self.reflex.left()))
        } else {
            left
        }
    }

    /// The kit for its next life, when it changes (the owner's words,
    /// 2026-10-16 and 2026-10-23: another kit, with its own ammo, when the
    /// present one is spent). Only when the present kit has less than a
    /// magazine left for the match: the kit of the others with the most
    /// rounds; when every other has less than a magazine too, that one
    /// only if it has more rounds than the present one; none with no
    /// round. Ties go to the lower index. Chosen once: a choice is not
    /// made again while it stands, so the choice does not go back and
    /// forth. Its index, and the rounds left in the present kit and in
    /// it.
    fn pick_kit(&mut self) -> Option<(usize, u32, u32)> {
        let low = |bot: &Self, i: usize| bot.kit_left(i) < bot.kits[i].0.primary.0.magazine;
        if self.kits.len() < 2 || !low(self, self.kit) {
            return None;
        }
        let present = self.kit_left(self.kit);
        let mut best: Option<usize> = None;
        for i in (0..self.kits.len()).filter(|&i| i != self.kit && self.kit_left(i) > 0) {
            if best.is_none_or(|b| self.kit_left(i) > self.kit_left(b)) {
                best = Some(i);
            }
        }
        let best = best?;
        if low(self, best) && self.kit_left(best) <= present {
            return None;
        }
        if best == self.kit_chosen {
            return None;
        }
        self.kit_chosen = best;
        Some((best, present, self.kit_left(best)))
    }

    fn note(&self, notes: &mut Vec<Note>, time: u32, text: String) {
        notes.push(Note::decision(self.place, time, text));
    }

    fn personality<'t>(&self, tuning: &'t Tuning) -> &'t tuning::Personality {
        &tuning.personalities[self.personality.min(tuning.personalities.len() - 1)]
    }

    /// The kind of its weapon 1: the one the match gave its place
    /// (`weapons`, the kit it wears: an SMG rusher is an SMG), else its
    /// personality's name as a role (the tests' bots, whose place has none).
    /// With `weapon_class_by_data` on, the kind of the weapon it holds, by
    /// the game data's class (it follows a change of kit).
    fn weapon(
        &self,
        weapons: &[Option<reflex::WeaponKind>],
        tuning: &Tuning,
    ) -> Option<reflex::WeaponKind> {
        self.weapon_by(weapons, tuning, true)
    }

    /// [`Self::weapon`] with the choice made: `by_data` or not.
    fn weapon_by(
        &self,
        weapons: &[Option<reflex::WeaponKind>],
        tuning: &Tuning,
        by_data: bool,
    ) -> Option<reflex::WeaponKind> {
        let held = if by_data {
            self.reflex
                .arms()
                .map(|_| reflex::WeaponKind::of_class(self.reflex.held_gun().class))
        } else {
            None
        };
        held.or_else(|| weapons.get(self.place).copied().flatten())
            .or_else(|| reflex::WeaponKind::of_role(&self.personality(tuning).name))
    }

    /// The commander gave it play `next`: the running play stops, and its
    /// cooldown counts from now. A switch to another target of the same
    /// play goes on with it, so the cooldown counts from the play's own end
    /// instead: stamped at the switch, it zeroed the new run's candidate at
    /// the next poll and the run was dropped within the second (Crossfire
    /// to Crossfire 88-93 % of the time in the owner's matches 4-7 of
    /// 2026-10-24, Cut to Cut 70-89 %).
    fn give_way(&mut self, next: PlayKind, now: u32) {
        if let Some(running) = self.running.take()
            && running.kind() != next
        {
            let kind = running.kind();
            self.last_ran.retain(|(k, _)| *k != kind);
            self.last_ran.push((kind, now));
        }
    }

    /// Its play ended: remembered, and the commander asked again.
    fn end_play(&mut self, now: u32, why: &str, notes: &mut Vec<Note>) {
        #[cfg(test)]
        if let Some(a) = self.assignment.as_ref() {
            let dist = match self.intent.go {
                Go::To { at, .. } => Some(hold_trace::feet().distance_xz(at)),
                _ => None,
            };
            hold_trace::ended(a.kind, a.target, now.saturating_sub(a.since), why, dist);
        }
        if let Some(running) = self.running.take() {
            let kind = running.kind();
            self.last_ran.retain(|(k, _)| *k != kind);
            self.last_ran.push((kind, now));
            self.note(notes, now, format!("ends {kind:?}: {why}"));
        }
        self.assignment = None;
        self.held_choke = None;
        // [take.press_on_meet] The play's presses end with it.
        self.use_pressed = None;
        self.end_route(RouteEnd::EndPlay, now);
        self.set_intent(Intent::stay());
    }

    /// Arms an unstick replay. Refuses `keys == 0` or `ticks == 0` so a failed escape lookup
    /// never freezes the bot or suppresses combat via `reflex.skipped_tick`.
    pub(super) fn arm_unstick(&mut self, keys: u32, ticks: u32, start: Vec3, kind: UnstickKind) -> bool {
        if keys == 0 || ticks == 0 {
            log::debug!(
                "bot {} skipped zero-key unstick arm (keys={:#x}, ticks={ticks}) at ({:.2}, {:.2}, {:.2})",
                self.place,
                keys,
                start.x,
                start.y,
                start.z
            );
            self.unstick = None;
            return false;
        }
        self.unstick = Some(Unstick { keys, ticks, start, kind, press: UnstickPress::Now });
        true
    }

    /// [NV1] Arm the ladder's hop along `yaw`: a turn to it within `turn_ticks`, then [`stuck::HOP_KEYS`] and the jump, held
    /// `ticks`.
    pub(super) fn arm_hop(&mut self, yaw: f32, turn_ticks: u32, ticks: u32, start: Vec3, kind: UnstickKind) {
        self.unstick = Some(Unstick {
            keys: stuck::HOP_KEYS | key::JUMP,
            ticks,
            start,
            kind,
            press: UnstickPress::Facing { yaw, turn_ticks },
        });
    }

    /// [NV1] Arm the ladder's step: the hop along `hop`'s yaw, with its turn's ticks, where there is one; else the keys.
    fn arm_step(&mut self, keys: u32, hop: Option<(f32, u32)>, ticks: u32, start: Vec3, kind: UnstickKind) {
        match hop {
            Some((yaw, turn_ticks)) => self.arm_hop(yaw, turn_ticks, ticks, start, kind),
            None => {
                self.arm_unstick(keys, ticks, start, kind);
            }
        }
    }

    /// A new life: a fresh start with the team's present skill (it changes
    /// only at a spawn, play 23). The radio needs no key: it shortens the
    /// respawn by being carried (owner's word; being checked in the
    /// client's code).
    fn new_life(&mut self, skill: f32, tactics: Option<&Tactics>, feet: Vec3) {
        self.held_choke = None;
        self.running = None;
        self.assignment = None;
        self.route = None;
        self.route_set_ms = 0;
        self.off_spin.clear();
        self.leg_cut = None;
        self.last_relaid = None;
        self.set_intent(Intent::stay());
        if self.motor.new_life() {
            log::debug!("bot {} new_life cleared active motor stay/walk_off state", self.place);
        }
        self.stuck.reset();
        // [bot traps] A new life stands elsewhere: its goals are tried again.
        self.unreachable.clear();
        self.no_way = None;
        self.no_way_to.clear();
        self.self_kill = stuck::SelfKill::default();
        self.unstick = None;
        self.lip_watch = drive::LipWatch::default();
        self.lip_hold = drive::LipHold::default();
        self.lip_memo = drive::LipMemo::default();
        self.jump_air = drive::JumpAir::default();
        self.held = drive::Held::Free;
        self.held_run = body::HeldRun::default();
        self.lane = apart::Lane::Centre;
        self.queue_hold = apart::QueueHold::Free;
        self.carry = jump_carry::JumpCarry::Free;
        self.crouch_climb = None;
        self.creep = None;
        self.in_flight_since = None;
        self.use_pressed = None;
        self.press = 0;
        self.blind_since = None;
        self.pause_until = 0;
        self.rest = rest::RestWatch::default();
        self.view = view_schedule::View::default();
        self.reckoned_recent = [None; 3];
        // A death on zone floors ends the walk over them without a note of a way out.
        self.zone_walk = None;
        self.zone_note = None;
        self.jump_hold = 0;
        self.jump_crouch = false;
        self.riser_face = None;
        self.fired_at = None;
        // The kit it spawned in keeps its storage less what it fired; the
        // kit it picked fills this life from its own (0x2FCB70: the slot's
        // rounds, at most what the storage has).
        let left = self.kit_left(self.kit);
        if let Some(kit) = self.kits.get_mut(self.kit) {
            kit.1 = left;
        }
        self.kit = self.kit_chosen.min(self.kits.len().saturating_sub(1));
        self.features.weapon_mods.0.add(&self.reflex.mod_counts());
        self.frag_rolls_refused += self.reflex.refused_no_frag();
        self.empty_reloads += self.reflex.empty_reloads();
        self.gun_reads += self.reflex.gun_reads();
        self.grenade_stats.add(&self.reflex.grenade_stats());
        self.sway_taken.0 += self.reflex.sway_taken().0;
        self.sway_taken.1 += self.reflex.sway_taken().1;
        self.burst_stats.add(&self.reflex.burst_stats());
        self.frag_lives.thrown += u32::from(self.reflex.grenades_thrown());
        self.reflex = match self.kits.get(self.kit) {
            Some(&(arms, left)) => {
                self.life_carried = left.min(arms.primary.1);
                Reflex::armed_carrying(Some(arms), self.life_carried)
            }
            None => Reflex::armed(self.reflex.arms()),
        }
        .kicking_by(self.reflex.kicks());
        self.memory = Memory::default();
        self.skill = skill;
        self.features.new_life(&Life { kit: self.kit });
        self.first_feet.get_or_insert(feet);
        if self.side.is_none() {
            self.side = tactics.and_then(|tactics| tactics.side_at(feet));
        }
    }

    /// The map came after its first spawn: its side from where that life began. Whether it was read now.
    fn side_from_first_life(&mut self, tactics: &Tactics) -> bool {
        if self.side.is_some() {
            return false;
        }
        self.side = self.first_feet.and_then(|feet| tactics.side_at(feet));
        self.side.is_some()
    }
}

thread_local! {
    /// This thread's matches with bots ([`SearchMemory`]).
    static MATCHES_WITH_BOTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// A match's bots.
/// [sliced load] A map's tactics and their load under way.
struct Loading {
    tactics: Tactics,
    work: plays::memo::MapLoad,
}

pub struct Bots {
    level: u8,
    mode: Mode,
    /// Whose the battery containers are, by id, as the server's game
    /// data has the map (`MapMode::container_teams`); without it, as the
    /// built map has them ([`Self::with_container_teams`]).
    container_teams: Option<[u8; 2]>,
    /// The static info's seed (`registry::static_id`): every anomaly's
    /// random stream starts from it (`anomalies.rs`).
    static_seed: u32,
    /// The tuning each team plays by: `tunings.of(team)` for a decision, `tunings.match_wide()` for what exists once
    /// for both teams ([`tuning::TeamTunings`]).
    tunings: tuning::TeamTunings,
    /// The real-map bench's human stand-in (`SRP_BENCH_HUMAN`, CG-12):
    /// the plays take this bot for a human, and its commander gives it
    /// Raid whenever Raid is a candidate.
    #[cfg(test)]
    pub bench_human: Option<Place>,
    /// [A244] The self-balancing counts the stand-in human's duels as a human's (`SRP_BENCH_HUMAN_DIAL=on`): the tracker
    /// takes his place for a bot, so without it the bench's dial never moves.
    #[cfg(test)]
    pub bench_human_dial: bool,
    /// The real-map bench's model of Player vs Bots for the team's lanes of enemy humans (`SRP_BENCH_ENEMY_HUMAN_LANES`,
    /// **model**): every body of the other team counts as a human in [`know::HumanLanes`]; nothing else reads it.
    #[cfg(test)]
    pub(crate) bench_enemy_lanes: tests::EnemyLanes,
    /// Teams whose opening commander pass of the start countdown was made (`roam.fresh_claims`).
    opened: [bool; 2],
    /// The commander's pass in progress is the start countdown's (for its notes).
    opening_pass: bool,
    /// The real-map bench's stand-in camper (`SRP_BENCH_CAMPER`, `campers.md` K1 §4, `tests/camper_move.rs`): one bot holds a
    /// spot (or works an area), and plays by a tuning of its own.
    #[cfg(test)]
    pub(crate) bench_camper: Option<tests::BenchCamper>,
    /// [A318] The route points of the stand-in camper [0] and of the bots [1], folded each decided tick (the bench's line).
    #[cfg(test)]
    pub(crate) bench_route_hash: [u64; 2],
    tracker: Tracker,
    /// TEST ONLY: the jump test for the real client (`jump_test.rs`).
    #[cfg(feature = "jump-test")]
    pub jump_test: Option<jump_test::JumpTest>,
    /// TEST ONLY: the client-test runner of this match (`client_tests`), when `SRP_CLIENT_TEST` has steps for it.
    #[cfg(any(test, feature = "client-test"))]
    pub client_tests: Option<client_tests::Link>,
    polls: polls::PollStats,
    tactics: Option<Tactics>,
    /// [sliced load] The map's tactics while its load runs in the polls (`plays::memo::MapLoad`), before they are the bots'
    /// ([`Self::tactics`] is none until then, so nothing asks a memo half made); the clock and the worlds still reach them.
    loading: Option<Box<Loading>>,
    /// Whether `Self::step_load` already ran a load slice for the current poll (so `Self::poll` does not run a second).
    load_stepped: bool,
    /// [carrier ahead] The carriers' static ways home searched ahead of the ask, in the polls after the load
    /// (`carrier_ahead.rs`): begun when the load ends.
    carrier_ahead: Option<Box<carrier_ahead::CarrierAhead>>,
    /// [item 4] The map's team bases with their protection ([`protection::Base`]), from the map at `tactics_ready`.
    bases: Vec<protection::Base>,
    /// [item 4] The base rule's entries so far: added to a bot's list, and spawn-rule ends it moved later.
    base_counts: (u32, u32),
    /// [patch 179] Enemy lives whose protection a shot a bot heard or saw ended, a bot each.
    shot_ends: u32,
    /// The plays' kept answers about these tactics (`plays::memo`), made
    /// anew with them.
    memo: plays::memo::Memo,
    /// [crossing prewarm] Each place's kits' armours against zones ([`Self::set_kit_armours`]): what its crossings can be
    /// asked with all match, made at map load ([`Self::crossing_asks`]).
    kit_armours: Vec<Vec<std::sync::Arc<zone_cost::ZoneArmour>>>,
    teams: [TeamState; 2],
    bots: Vec<Option<Bot>>,
    trace: Trace,
    /// The map's layers told before the map is built ([`layers`]).
    layers: MapLayers,
    /// What each feature keeps of the match ([`features`]).
    features: MatchFeatures,
    /// By place, the time of the last bullet hit its worlds showed, to see a new one ([`Self::bullet_hit`]).
    seen_hits: Vec<u32>,
    /// [fix-team logging] By place, its statistics' kills by kind at the last world (`death_log::KillCounts`), and the hits its
    /// body took this life (the life's start, the hits' world ms), for the death record ([`Self::facts`]).
    kill_kinds: Vec<death_log::KillCounts>,
    life_hits: Vec<(u32, Vec<u32>)>,
    /// [Gap 9] By place, its statistics' enemy-hit count at the last world, and whether it rose in that world.
    hit_counts: Vec<u32>,
    hit_marked: Vec<bool>,
    /// The match's bullets and hits by shooter: bot teams by skill band, and the humans ([`hit_share`]).
    hit_share: hit_share::HitShare,
    /// [accuracy] The bots' bullets and hits as the game counts them, by bot, weapon class and skill band, at humans and at
    /// bots ([`accuracy`]).
    accuracy: accuracy::Accuracy,
    /// [Gap 14] The last world's received damage from enemies by place ([`Bots::received_damage`]).
    received: Option<Vec<f32>>,
    /// Last, so a search left under way is dropped before it.
    _search_memory: SearchMemory,
}

impl Bots {
    /// `teams[place]`, `driven[place]` (a bot's place), `roles[place]` (a
    /// bot's role by its gear); `mode` and `level` the map's. For tests that name the mode by its id.
    #[cfg(test)]
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        match_id: u32,
        mode: survarium::v026g::maps::RuleMode,
        level: u8,
        teams: &[u8],
        driven: &[bool],
        roles: &[Option<&str>],
        tuning: Arc<Tuning>,
        trace: Trace,
    ) -> Self {
        let mode = Mode::of_rules(mode).expect("a test names a mode the bots play");
        Self::new_with(match_id, mode, level, teams, driven, roles, tuning::TeamTunings::new(tuning), trace)
    }

    /// [`Self::new`] with the tuning each team plays by (the bench's one-sided runs give team 1 another).
    #[allow(clippy::too_many_arguments)]
    pub fn new_with(
        match_id: u32,
        mode: Mode,
        level: u8,
        teams: &[u8],
        driven: &[bool],
        roles: &[Option<&str>],
        tunings: tuning::TeamTunings,
        trace: Trace,
    ) -> Self {
        let team_state = |tuning: &Tuning| TeamState {
            knowledge: TeamKnowledge::default(),
            mods: Mods::default(),
            skill: Skill::new(&tuning.skill, BotTier::default()),
            cheats: CheatClock::default(),
            signals: MatchSignals::default(),
            next_commander: 0,
            last_commander: None,
            commander_deferred: 0,
            features: TeamFeatures::default(),
            suspended: Vec::new(),
        };
        let bots = teams
            .iter()
            .zip(driven)
            .enumerate()
            .map(|(place, (&team, &driven))| {
                let role = roles.get(place).copied().flatten();
                driven.then(|| Bot::new(match_id, place, team, role, tunings.of(team)))
            })
            .collect();
        Self {
            level,
            mode,
            container_teams: None,
            static_seed: crate::v026g::registry::static_id(match_id),
            tracker: Tracker::new(mode, teams, driven, Vec::new()).with_use_ray_m(tunings.match_wide().sense.use_ray_m),
            #[cfg(feature = "jump-test")]
            jump_test: jump_test::JumpTest::from_env(match_id),
            #[cfg(feature = "client-test")]
            client_tests: client_tests::for_match(match_id, client_tests::group_of(level, mode.id(), teams)),
            #[cfg(all(test, not(feature = "client-test")))]
            client_tests: None,
            polls: Default::default(),
            tactics: None,
            loading: None,
            load_stepped: false,
            carrier_ahead: None,
            bases: Vec::new(),
            base_counts: (0, 0),
            shot_ends: 0,
            memo: Default::default(),
            kit_armours: Vec::new(),
            teams: [team_state(tunings.of(0)), team_state(tunings.of(1))],
            bots,
            trace,
            tunings,
            #[cfg(test)]
            bench_human: None,
            #[cfg(test)]
            bench_human_dial: false,
            #[cfg(test)]
            bench_enemy_lanes: tests::EnemyLanes::Off,
            opened: [false; 2],
            opening_pass: false,
            #[cfg(test)]
            bench_camper: None,
            #[cfg(test)]
            bench_route_hash: [0; 2],
            layers: MapLayers::default(),
            features: MatchFeatures::default(),
            seen_hits: Vec::new(),
            kill_kinds: Vec::new(),
            life_hits: Vec::new(),
            hit_counts: Vec::new(),
            hit_marked: Vec::new(),
            hit_share: hit_share::HitShare::default(),
            accuracy: accuracy::Accuracy::default(),
            received: None,
            _search_memory: SearchMemory::hold(),
        }
    }

    /// The map's battery containers' teams by container id, as the
    /// server's game data has them (`MapMode::container_teams`): they win
    /// over the built map's, which may be of other data.
    pub fn with_container_teams(mut self, teams: Option<[u8; 2]>) -> Self {
        self.container_teams = teams;
        self
    }

    /// [A241] Whether the clients sway the bots' aimed automatic shots ([`recoil::ClientSway`]): the live server's do; without
    /// it none, and the bots' counter holds.
    pub fn with_client_sway(mut self, sway: recoil::ClientSway) -> Self {
        for bot in self.bots.iter_mut().flatten() {
            bot.client_sway = sway;
        }
        self
    }

    /// The bots' tier (the equipment band of the kits the lobby gave
    /// them): each team's skill starts at the tier's and keeps above its
    /// floor ([`tuning::SkillTuning::of_tier`]). Without it, the 4-5 tier.
    pub fn with_tier(mut self, tier: BotTier) -> Self {
        for (team, state) in (0u8..).zip(&mut self.teams) {
            state.skill = Skill::new(&self.tunings.of(team).skill, tier);
        }
        for bot in self.bots.iter_mut().flatten() {
            bot.skill = self.tunings.of(bot.team).skill.of_tier(tier).start;
        }
        self
    }

    /// The equipment of each bot's gear (`equipments[place]`, read from its
    /// profile: `survarium::v026g::loadouts::bot_equipment_of`): its kits
    /// are its role's of that tier and of the kit that tier's rusher wears
    /// (`Bots::new` gives the lowest tier's), and the skill starts at the
    /// highest tier among them ([`Bots::with_tier`]; the lobby gives a
    /// match's bots one tier). Before play.
    pub fn with_tiers(mut self, equipments: &[Option<BotEquipment>]) -> Self {
        for (bot, equipment) in self.bots.iter_mut().zip(equipments) {
            if let (Some(bot), Some(equipment)) = (bot.as_mut(), equipment) {
                bot.arm(*equipment);
            }
        }
        match equipments
            .iter()
            .flatten()
            .map(|equipment| equipment.tier)
            .max()
        {
            Some(tier) => self.with_tier(tier),
            None => self,
        }
    }

    /// The kit choices the bots made since the last call: each place and
    /// the index of the kit for its next life, to be relayed as a
    /// player's 0xDE is (0xF3).
    pub fn take_kit_choices(&mut self) -> Vec<(Place, u8)> {
        std::mem::take(&mut self.features.kit_choices)
    }

    /// The speed level each place's profile gives, by place
    /// (`survarium::v026g::bot_skills::profile_movement_level`): the bodies
    /// move at it until a world shows a life's own.
    pub fn set_speed_levels(&mut self, levels: &[Option<f32>]) {
        self.tracker.set_prior_levels(levels);
    }

    /// [A331] `place`'s kit in use's computed speed factors, for each weapon it could have in hands, the primary's first
    /// (`survarium::v026g::bot_skills::profile_movement_candidates`; `BodyTrack::set_speed_candidates`).
    pub fn set_speed_candidates(&mut self, place: Place, candidates: Vec<f32>) {
        self.tracker.set_speed_candidates(place, candidates);
    }

    /// `place`'s active kit empty-hands speed factor (`KitSpeeds::none`; [`BodyTrack::set_none_speed_level`]).
    pub fn set_none_speed_level(&mut self, place: Place, level: Option<f32>) {
        self.tracker.set_none_speed_level(place, level);
    }

    /// Per-place rev 76-78 movement bonuses (`aim_sum`, `crouch_speed`, `backpedal_speed`) of `place`'s active kit.
    pub fn set_speed_bonuses(&mut self, place: Place, bonuses: kin::SpeedBonuses) {
        self.tracker.set_speed_bonuses(place, bonuses);
    }

    /// Active kit's `srp_quiet_steps_modifier` (`#2937`), clamped `0.0..=0.5`.
    pub fn set_quiet_steps(&mut self, place: Place, quiet_steps: f32) {
        self.tracker.set_quiet_steps(place, quiet_steps);
    }

    /// What every place's throw keys throw, for the live list
    /// ([`live_grenades`]).
    pub fn set_throws(&mut self, throws: Vec<live_grenades::Throws>) {
        self.tracker.set_throws(throws);
    }

    /// Every bot's drugs as its own profile has them ([`stock::Pantry::of_profile`]): the store the profile was built
    /// with is the prior of the count, until a world says.
    pub fn set_pantries(&mut self, pantries: Vec<stock::Pantry>) {
        for (place, pantry) in pantries.into_iter().enumerate() {
            if let Some(Some(bot)) = self.bots.get_mut(place) {
                bot.features.stock.pantry = pantry;
            }
        }
    }

    /// The pantry counts of both teams as the match-end log line (`the bots' pockets: ...`).
    pub fn pocket_report(&self) -> String {
        let [one, two] = self.pantry_counts();
        format!("team 0: {}; team 1: {}", one.line(), two.line())
    }

    /// [Gap 3] What the worlds did to the bots' gun ledgers, summed by team, as the match-end log line
    /// (`the bots' guns: ...`, [`guns::GunReads::line`]).
    pub fn gun_report(&self) -> String {
        let mut sums = [guns::GunReads::default(); 2];
        for bot in self.bots.iter().flatten() {
            sums[usize::from(bot.team.min(1))] += bot.gun_reads();
        }
        format!("team 0: {}; team 1: {}", sums[0].line(), sums[1].line())
    }

    /// [range-fire] The bots' bursts summed by team, as the match-end log line (`the bots' bursts: ...`,
    /// [`reflex::BurstStats::line`]).
    pub fn burst_report(&self) -> String {
        let mut sums = [reflex::BurstStats::default(); 2];
        for bot in self.bots.iter().flatten() {
            sums[usize::from(bot.team.min(1))].add(&bot.burst_stats());
        }
        format!("team 0: {}; team 1: {}", sums[0].line(), sums[1].line())
    }

    /// [G624] The bots' grenade throws summed by team, as the match-end log line (`the bots' grenade landings:
    /// ...`, [`reflex::GrenadeStats::landing_line`]): the flown rest against the old roll's, the refusals by reason.
    pub fn landing_report(&self) -> String {
        let mut sums = [reflex::GrenadeStats::default(); 2];
        for bot in self.bots.iter().flatten() {
            sums[usize::from(bot.team.min(1))].add(&bot.grenade_stats());
        }
        format!("team 0: {}; team 1: {}", sums[0].landing_line(), sums[1].landing_line())
    }

    /// What every bot's pantry has done, summed by team ([`stock::PantryCounts`]).
    pub fn pantry_counts(&self) -> [stock::PantryCounts; 2] {
        let mut sums = [stock::PantryCounts::default(); 2];
        for bot in self.bots.iter().flatten() {
            sums[usize::from(bot.team.min(1))] += bot.features.stock.pantry.counts();
        }
        sums
    }

    /// Every place's weapon 1's shot reach (H1c, [`shot_reach`]), where
    /// known: the sense hears a shot that far when `SenseTuning::shots` says.
    pub fn set_shot_reach(&mut self, reach: Vec<Option<f32>>) {
        self.tracker.set_shot_reach(reach);
    }

    /// What a bot wears against a zone's hits (F2, `zone_cost.rs`), from its kit; it is read when
    /// `HazardTuning::zone_pools` says.
    pub fn set_zone_armour(&mut self, place: Place, armour: zone_cost::ZoneArmour) {
        if let Some(Some(bot)) = self.bots.get_mut(place) {
            bot.features.crossing.armour = std::sync::Arc::new(armour);
        }
    }

    /// Every place's weapon 1 kind (the matchup, play 11).
    pub fn set_weapons(&mut self, weapons: Vec<Option<reflex::WeaponKind>>) {
        self.features.weapons = weapons;
    }

    /// [Gap 6] The kind of the weapon a world shows in one place's hands.
    pub fn set_weapon(&mut self, place: Place, weapon: Option<reflex::WeaponKind>) {
        if self.features.weapons.len() <= place {
            self.features.weapons.resize(place + 1, None);
        }
        self.features.weapons[place] = weapon;
    }

    /// [Gap 13] The mode's plain respawn delay, ms (no radio): an enemy's return as a player can know it.
    pub fn set_plain_respawn_ms(&mut self, ms: u32) {
        self.tracker.set_plain_respawn_ms(ms);
    }

    /// [Gap 6] How far a shot of the weapon a world shows in one place's hands is heard.
    pub fn set_shot_reach_of(&mut self, place: Place, reach: Option<f32>) {
        self.tracker.set_shot_reach_of(place, reach);
    }

    /// [FT1] Every place's weapon 1 and its ammunition (`reflex::EnemyShot`), by place.
    pub fn set_enemy_shots(&mut self, shots: Vec<Option<reflex::EnemyShot>>) {
        self.features.shots = shots;
    }

    /// [FT1] The weapon a world shows in one place's hands and its ammunition.
    pub fn set_enemy_shot_of(&mut self, place: Place, shot: Option<reflex::EnemyShot>) {
        if self.features.shots.len() <= place {
            self.features.shots.resize(place + 1, None);
        }
        self.features.shots[place] = shot;
    }

    pub fn tracker(&self) -> &Tracker {
        &self.tracker
    }

    pub fn tactics(&self) -> Option<&Tactics> {
        self.tactics.as_ref()
    }

    /// The map's walk grid is built: the tactics (hazards, exits, the
    /// regions) and the containers. 0.15-0.3 s on the big maps on a fast
    /// machine: the match server builds the tactics on a thread of its own
    /// ([`Self::tactics_ready`]). Returns a line for the log.
    pub fn map_ready(&mut self, world: Arc<World>) -> String {
        let tactics = Tactics::new(world, hazards::Marking::of(&self.tunings.match_wide().hazard));
        let line = self.tactics_ready(tactics);
        // [sliced load] Made at once, as the map's load was: the bots have their map now.
        let parts = self.finish_load_now();
        format!("{line}{parts}")
    }

    /// [`Self::map_ready`] with the tactics built ([`Tactics::new`] with
    /// this match's `tuning.hazard.margin_m`): the routes, the anomalies'
    /// clocks and the containers, a few ms.
    pub fn tactics_ready(&mut self, mut tactics: Tactics) -> String {
        std::mem::take(&mut self.layers).attach(&mut tactics);
        self.tracker.set_walker_walls(tactics.walker_walls());
        // The anomalies that switch (level_03's electric pairs, level_02's
        // cloud) run on the match clock from the seed.
        self.bases = protection::Base::of_map(&tactics.world.map);
        let anomalies = anomalies::Anomalies::new(&tactics.world.map, self.static_seed);
        tactics.hazards.attach(anomalies);
        // [bot CPU] The parts off the floors no zone opens, made here at load and not at a commander's first ask.
        let _ = tactics.never_open_parts();
        self.features.artefacts = Some(artefact_know::ArtefactKnow::of(&tactics.world.map));
        // [NV3] The map's links dead in earlier matches: each is shut at its first failure in this match (`dead_links.rs`).
        let carried = self.features.dead_links.attach_map(tactics.dead_links_known(), format!("map {} ({:?})", self.level, self.mode));
        let teams = self.container_teams;
        let mut containers: Vec<(u8, Vec3)> = Vec::new();
        for container in &tactics.world.map.containers {
            let id = container.id.max(0) as usize;
            if containers.len() <= id {
                containers.resize(id + 1, (0, Vec3::ZERO));
            }
            let team = teams.map_or(container.team.clamp(0, 1) as u8, |teams| teams[id.min(1)]);
            containers[id] = (team, container.use_point());
        }
        self.tracker.set_containers(containers);
        let sides: std::collections::BTreeSet<i32> =
            tactics.world.map.spawns.iter().map(|s| s.team).collect();
        let summary = format!(
            "{} damage zones over {} floors ({}); exits by side {:?}; human routes by side {:?}",
            tactics.hazards.zones.len(),
            tactics.hazards.marked(),
            tactics.base_exit_fields_line(),
            sides
                .iter()
                .map(|side| (*side, tactics.exits(*side).len()))
                .collect::<Vec<_>>(),
            sides
                .iter()
                .map(|side| (*side, tactics.routes_of(*side).count()))
                .collect::<Vec<_>>()
        );
        let summary = match &self.features.artefacts {
            Some(know) => format!(
                "{summary}; {} artefact spots ({} names unlinked)",
                know.spots().len(),
                know.unlinked()
            ),
            None => summary,
        };
        let summary = format!("{summary}; {carried} dead links carried from earlier matches on the map");
        // What the bullet mesh is made of: a file before format 5 gives every face as solid (no material), so the cover
        // tests are the old ones; a v5 file has the armor of the face.
        let census = tactics.world.sight.armor_census();
        let summary = format!(
            "{summary}; bullet mesh {} faces: {} with armor, {} free, {} without a material (solid){}",
            census.total,
            census.armored,
            census.free,
            census.unknown,
            if census.armored == 0 && census.total > 0 { " [no materials: cover is solid, load format 5 files]" } else { "" }
        );
        // Bots that spawned before the map (built cold) take their side now, from where their first life began.
        let mut late = 0;
        for bot in self.bots.iter_mut().flatten() {
            late += usize::from(bot.side_from_first_life(&tactics));
        }
        let summary = if late > 0 { format!("{summary}; {late} bots spawned before the map, sides read now") } else { summary };
        self.memo = Default::default();
        // [sliced load] The load's work for the memo (the energy cores' ways in, both sides, before any live field; the use
        // stands; the routed crossings' entries), run by the polls before the bots enter. The use stands are made at the
        // game's eyes and the match-wide tuning's use ray, which the tactics carry for every later ask (the tunings are fixed
        // from `Bots::new`), so they are those of the first ask.
        let ray_m = self.tunings.match_wide().sense.use_ray_m;
        tactics.use_ray_m = ray_m;
        let asks = self.crossing_asks(&tactics);
        let work = plays::memo::MapLoad::begin(&tactics, asks, plays::memo::stand_eyes(), ray_m);
        self.loading = Some(Box::new(Loading { tactics, work }));
        format!("{summary}; the map's load runs in the polls before the bots enter")
    }

    /// [sliced load] The map's load run to its end now (the map made at once: the tests' and the bench's [`Self::map_ready`]),
    /// the tactics the bots': the parts of its line.
    pub fn finish_load_now(&mut self) -> String {
        let Some(mut loading) = self.loading.take() else {
            return String::new();
        };
        loading.work.run(&self.memo, &mut loading.tactics, None, 0);
        let parts = loading.work.parts_line(&loading.tactics);
        self.tactics = Some(loading.tactics);
        parts
    }

    /// [sliced load] Advance the map's load by one poll slice before entering bots so the poll that finishes loading
    /// hands the map over before entries are stamped; `Self::poll` skips its own load slice for the same poll.
    pub fn step_load(&mut self, now: u32) -> Vec<Note> {
        if self.loading.is_none() {
            return Vec::new();
        }
        let mut notes = Vec::new();
        self.load_poll(now, &mut notes);
        self.load_stepped = true;
        notes
    }

    /// [sliced load] A poll's part of the map's load, with a poll's budgets (`plays::memo::MapLoad::run`); once it ends the
    /// tactics are the bots' (from this poll on) and its line is a note. At the start of every poll (`poll`, and the bench's
    /// `timed_poll`).
    pub(super) fn load_poll(&mut self, now: u32, notes: &mut Vec<Note>) {
        let Some(loading) = self.loading.as_mut() else {
            self.carrier_ahead_poll();
            return;
        };
        if !loading.work.run(&self.memo, &mut loading.tactics, Some(plays::memo::LoadBudget::POLL), now) {
            return;
        }
        let Some(loading) = self.loading.take() else {
            return;
        };
        let text = loading.work.done_line(&loading.tactics);
        self.tactics = Some(loading.tactics);
        notes.push(Note::decision(usize::MAX, now, text));
    }

    /// [carrier ahead] The queue of the carriers' ways home made ahead (`carrier_ahead.rs`), begun on the bots' tactics: the
    /// map's containers and each team's bots' sides. Not before every bot has its side (`Bot::side`, from its first life): the
    /// fetches ask with it. Whether it is begun.
    fn begin_carrier_ahead(&mut self) -> bool {
        if self.carrier_ahead.is_some() {
            return true;
        }
        if self.tactics.is_none() {
            return false;
        }
        let mut sides: Vec<(u8, Option<i32>)> = Vec::new();
        for bot in self.bots.iter().flatten() {
            if bot.side.is_none() {
                return false;
            }
            if !sides.contains(&(bot.team, bot.side)) {
                sides.push((bot.team, bot.side));
            }
        }
        let ahead = carrier_ahead::CarrierAhead::begin(self.tracker.containers(), &sides);
        self.carrier_ahead = Some(Box::new(ahead));
        true
    }

    /// [carrier ahead] A poll's part of the queue, after the load: the batteries come to lie at new places listed, then
    /// [`carrier_ahead::POPS_A_POLL`] floors of its searches.
    fn carrier_ahead_poll(&mut self) {
        if !self.begin_carrier_ahead() {
            return;
        }
        let (Some(tactics), Some(ahead)) = (self.tactics.as_ref(), self.carrier_ahead.as_mut()) else {
            return;
        };
        ahead.watch(tactics, self.tracker.batteries());
        ahead.run(tactics, carrier_ahead::POPS_A_POLL);
    }

    /// [carrier ahead] The queue's line and the ways' (the bench's).
    #[cfg(test)]
    pub(crate) fn carrier_ways_lines(&self) -> Option<String> {
        let tactics = self.tactics.as_ref()?;
        let ahead = self.carrier_ahead.as_ref().map_or_else(|| "no queue".to_owned(), |a| a.line());
        Some(format!("{ahead}; {}", tactics.carrier_ways_line()))
    }

    /// [sliced load] The map's load as the server runs it: [`Self::tactics_ready`] and then polls `poll_ms` apart that run the
    /// load alone, from the clock's 0, until it ends (the bench, before its match begins). The two lines.
    #[cfg(test)]
    pub(crate) fn map_ready_in_polls(&mut self, world: Arc<World>, poll_ms: u32) -> String {
        let tactics = Tactics::new(world, hazards::Marking::of(&self.tunings.match_wide().hazard));
        let line = self.tactics_ready(tactics);
        let (mut notes, mut clock) = (Vec::new(), 0);
        while self.loading.is_some() {
            clock += poll_ms;
            self.load_poll(clock, &mut notes);
        }
        let done: Vec<&str> = notes.iter().map(|n| n.text.as_str()).collect();
        format!("{line}; {}", done.join("; "))
    }

    /// [sliced load] The map's load's counts, while it runs or once it ran in the polls (none for a load made at once).
    #[cfg(test)]
    pub(crate) fn loading(&self) -> bool {
        self.loading.is_some()
    }

    /// [crossing prewarm] Every armour a place's kits wear against zones (the profile's kits, in order): a bot changes kit only
    /// among these (`Bot::pick_kit`), so its crossings are asked with one of them or its present armour.
    pub fn set_kit_armours(&mut self, place: Place, armours: Vec<zone_cost::ZoneArmour>) {
        if self.kit_armours.len() <= place {
            self.kit_armours.resize(place + 1, Vec::new());
        }
        self.kit_armours[place] = armours.into_iter().map(std::sync::Arc::new).collect();
    }

    /// [crossing prewarm] The (armour, rule) pairs the routed crossings' entries are made at map load for
    /// ([`plays::memo::MapLoad`]): each bot's present armour and its kits', under its team's rule; the armour none where its
    /// team's `hazard.zone_pools` is raw (`Ctx::zone_armour`).
    fn crossing_asks(&self, tactics: &Tactics) -> Vec<(Option<std::sync::Arc<zone_cost::ZoneArmour>>, plays::memo::RoutedRule)> {
        let radius = tactics.world.grid.body().radius;
        let mut asks: Vec<(Option<std::sync::Arc<zone_cost::ZoneArmour>>, plays::memo::RoutedRule)> = Vec::new();
        let mut keys: Vec<(u64, plays::memo::RoutedRule)> = Vec::new();
        for (place, bot) in self.bots.iter().enumerate() {
            let Some(bot) = bot else { continue };
            let tuning = self.tunings.of(bot.team);
            let rule = plays::memo::RoutedRule::of(&tuning.hazard, radius);
            let kits = self.kit_armours.get(place).map_or(&[][..], Vec::as_slice);
            for armour in std::iter::once(&bot.features.crossing.armour).chain(kits) {
                let armour = Some(armour.clone());
                let key = (armour.as_deref().map_or(0, zone_cost::ZoneArmour::key), rule);
                if !keys.contains(&key) {
                    keys.push(key);
                    asks.push((armour, rule));
                }
            }
        }
        asks
    }

    /// The human routes of the match's map and mode (play 17), from
    /// `SRP_BOT_ROUTES`; before [`Self::map_ready`].
    pub fn set_routes(&mut self, table: &routes::RouteTable) {
        self.layers.routes = table.for_map(self.level, self.mode.rules());
        self.layers.perches = table.perches_for(self.level);
        self.layers.perch_share = table.perch_share(self.level, self.mode.objective().score());
    }

    /// The map's bushes (`bot-foliage.json`); before [`Self::map_ready`].
    pub fn set_foliage(&mut self, foliage: foliage::Foliage) {
        self.layers.foliage = foliage;
    }

    /// The map's grass (`bot-grass.json`); before [`Self::map_ready`].
    pub fn set_grass(&mut self, grass: grass::Grass) {
        self.layers.grass = grass;
    }

    pub fn has_map(&self) -> bool {
        self.tactics.is_some()
    }

    /// A place added to the match (a late joiner: never a bot).
    pub fn push_place(&mut self, team: u8) {
        self.bots.push(None);
        self.tracker.push_place(team);
    }

    pub fn is_bot(&self, place: Place) -> bool {
        self.bots.get(place).is_some_and(Option::is_some)
    }

    pub fn any(&self) -> bool {
        self.bots.iter().any(Option::is_some)
    }

    /// The place entered (`time` its 0xE9) or left.
    ///
    /// A bot that left gave its place up to a late joiner (`game/driven.rs`)
    /// and never comes back (its place is not used again): it is forgotten,
    /// so it makes no input, holds no play, is nobody's partner and is in
    /// no commander's count. Whoever leaves, a bot's memory of it and its
    /// team's callouts about it go: nobody is to be hunted where it stood.
    pub fn entered(&mut self, place: Place, entered: bool, time: u32) {
        self.tracker.entered(place, entered);
        if entered {
            if let Some(Some(bot)) = self.bots.get_mut(place) {
                bot.entered = Some(time);
            }
            return;
        }
        if let Some(slot) = self.bots.get_mut(place)
            && let Some(bot) = slot.take()
        {
            self.trace.line(serde_json::json!({
                "t": time, "bot": place, "team": bot.team, "left": true,
            }));
        }
        for bot in self.bots.iter_mut().flatten() {
            bot.memory.forget(place);
            if bot.partner == Some(place) {
                bot.partner = None;
            }
        }
        for team in &mut self.teams {
            team.knowledge.forget(place);
        }
    }

    /// Whether a bot waits to see its body in a world (just entered, or
    /// dead).
    pub fn need_world(&self) -> bool {
        self.bots.iter().flatten().any(|bot| {
            bot.entered.is_some()
                && self
                    .tracker
                    .body(bot.place)
                    .is_none_or(|body| body.estimate().is_none())
        })
    }

    /// A human's input as relayed, which reached the server `late_ms` after
    /// its tick.
    pub fn input(&mut self, place: Place, time: u32, late_ms: u32, input: &PlayerInput) {
        if self.is_bot(place) {
            return;
        }
        self.tracker.lateness(place, late_ms);
        let r = input.rotation;
        let turn = (
            half_value(u16::from_le_bytes([r[0], r[1]])),
            half_value(u16::from_le_bytes([r[2], r[3]])),
        );
        let world = self.tactics.as_ref().map(|t| t.world.clone());
        // A human's kick is not known.
        self.tracker.input(
            place,
            time,
            input.actions,
            turn,
            0.0,
            &self.tunings.match_wide().kin,
            world.as_deref(),
        );
    }

    /// A human's profile input as relayed for `time`: client patch 180's Dead Man's Switch is one
    /// ([`view::Tracker::profile_input`]).
    pub fn profile_input(&mut self, place: Place, time: u32, value: u8) {
        if self.is_bot(place) {
            return;
        }
        let world = self.tactics.as_ref().map(|t| t.world.clone());
        self.tracker.profile_input(place, time, value, world.as_deref());
    }

    /// A trusted world's word on one place's hurts (with its body's,
    /// [`Self::fixed`]): what its jumps may do ([`Hurt::may_jump`]).
    pub fn hurt(&mut self, place: Place, hurt: Hurt) {
        self.tracker.set_legs(place, Some(hurt.legs_factor()));
        self.tracker.set_leg_damage(place, hurt.leg_damage);
        if let Some(Some(bot)) = self.bots.get_mut(place) {
            bot.hurt = hurt;
            // [A217] A hit after a drug's press stops it (patch 84): the pantry keeps the first one.
            if let Some(hit) = hurt.last_hit_ms {
                bot.features.stock.pantry.hit(hit);
            }
        }
    }

    /// [S6] A trusted world's word on what may stop a lethal fall's hit for one place ([`FallSave`]).
    pub fn fall_save(&mut self, place: Place, second_chance: Option<bool>) {
        if let Some(Some(bot)) = self.bots.get_mut(place) {
            bot.fall_save = match second_chance {
                None => FallSave::Unread,
                Some(true) => FallSave::SecondChance,
                Some(false) => FallSave::Nothing,
            };
        }
    }

    /// [Gap 8] A trusted world's spawn protection of one place (its damage model's end and fade).
    pub fn protection(&mut self, place: Place, end: Option<u32>, fade: u32) {
        self.tracker.set_protection(place, end, fade);
    }

    /// [Gap 8] The map's spawn protection by team (its respawn points' time, ms).
    pub fn set_spawn_protection_ms(&mut self, by_team: [Option<u32>; 2]) {
        self.tracker.set_spawn_protection_ms(by_team);
    }

    /// [Gap 8] Each bot's enemies that cannot be hurt and until when, by its team's rule (`combat.spawn_protection`,
    /// `cheats.enemy_protection_exact`): after a world.
    /// Returns each base entry that added an enemy to a bot's list or moved his end later (bot, enemy, his base's team,
    /// until), for the log; counted for the match's end ([`Self::base_report`]).
    pub fn share_protection(&mut self) -> Vec<(Place, Place, u8, u32)> {
        let mut changes = Vec::new();
        for bot in self.bots.iter_mut().flatten() {
            let mut list = self.tracker.protected_enemies(bot.team, false);
            // [item 4] An enemy its own senses (or its team's word) last put inside his team's base is protected for the
            // base's duration after that: the fair rule.
            for track in bot.memory.tracks() {
                let Some((at, time)) = track.own else {
                    continue;
                };
                let Some(team) = self.tracker.living_team(track.who).filter(|&team| team != bot.team) else {
                    continue;
                };
                let Some(until) = protection::base_until(&self.bases, team, at, time) else {
                    continue;
                };
                match list.iter_mut().find(|(place, _)| *place == track.who) {
                    Some((_, was)) if *was >= until => {}
                    Some((_, was)) => {
                        *was = until;
                        self.base_counts.1 += 1;
                        changes.push((bot.place, track.who, team, until));
                    }
                    None => {
                        list.push((track.who, until));
                        self.base_counts.0 += 1;
                        changes.push((bot.place, track.who, team, until));
                    }
                }
            }
            // [patch 179] An enemy it heard or saw fire a gun in his present life is protected no more, the base's entry
            // too (the exact rule's world end is already none after his shot).
            #[cfg(test)]
            let rule_off = protection::held::SHOT_RULE_OFF.load(std::sync::atomic::Ordering::Relaxed);
            #[cfg(not(test))]
            let rule_off = false;
            if !rule_off {
                self.shot_ends += bot.shots_known.end_protection(&mut list, |who| self.tracker.spawned_at(who));
            }
            #[cfg(test)]
            bot.reflex.set_shooters(list.iter().map(|&(who, _)| who).filter(|&who| self.tracker.fired_this_life(who)).collect());
            bot.reflex.set_protected(list);
        }
        changes
    }

    /// [item 4] The base rule's entries over the match as the match-end log line: added, and those that moved the spawn
    /// rule's end later, a world and a bot each.
    pub fn breach_report(&self) -> String {
        let line = |c: &threat::BreachCounts| {
            format!(
                "spawn-exit spots due {}, opened {}, went {}, throws asked {}; battery lines due {}, refused {}, took over a Flank {}, seen empty {}",
                c.spawn_exit_due, c.opened, c.went, c.throws_asked, c.battery_due, c.battery_refused, c.battery_takeovers, c.battery_cleared
            )
        };
        format!(
            "team 0: {}; team 1: {}",
            line(&self.teams[0].features.threat.breach_counts),
            line(&self.teams[1].features.threat.breach_counts)
        )
    }

    /// [own base] The match-end smoke line: by team, the smoke keys seen, the clouds placed and those dropped (the
    /// tracker's [`smoke::SmokeCounts`]), and the bots' plans refused for holding the team's own container or a battery of
    /// ours lying loose, by rule ([`smoke::SmokeRule`]).
    pub fn smoke_report(&self) -> String {
        let counts = self.tracker.smoke_counts();
        (0..2u8)
            .map(|team| {
                let i = usize::from(team);
                let refused = smoke::OwnBaseRefusals::sum(
                    self.bots.iter().flatten().filter(|bot| bot.team.min(1) == team).map(|bot| &bot.own_base_smokes),
                );
                let by_rule = smoke::SmokeRule::ALL
                    .iter()
                    .map(|rule| format!("{} {}", rule.name(), refused[rule.index()]))
                    .collect::<Vec<_>>()
                    .join(", ");
                let toxic_ends: u32 =
                    self.bots.iter().flatten().filter(|bot| bot.team.min(1) == team).map(|bot| bot.reflex.toxic_hold_ends()).sum();
                format!(
                    "team {team}: smoke keys {}, clouds {}, dropped {} (patch 180: held by Dense Smoke {}, toxic {}, Dead Man's Switch {}; cloud holds a toxic cloud ended {toxic_ends}), where placed: {} on their grenade at rest, {} on a last sighting moving ({} at rest later), {} by a blast after the predicted pour, {} with no grenade (dropped at the blast), {} dead-hand; plans refused over our own container or batteries [{by_rule}]",
                    counts.thrown[i],
                    counts.clouds[i],
                    counts.dropped[i],
                    counts.held[i],
                    counts.toxic[i],
                    counts.switch[i],
                    counts.bodies_seen[i],
                    counts.last_seen[i],
                    counts.last_rested[i],
                    counts.late_paired[i],
                    counts.no_grenade[i],
                    counts.dead_hand[i]
                )
            })
            .collect::<Vec<_>>()
            .join("; ")
    }

    pub fn base_report(&self) -> String {
        format!(
            "added {}, ends moved later {}, protection ended by a shot {}",
            self.base_counts.0, self.base_counts.1, self.shot_ends
        )
    }

    /// [Gap 7] A trusted world's hand wounds of one place: a bot's own weapon is gated as the client gates it
    /// ([`hands::Hands`], `combat.hands_from_world`).
    pub fn hands(&mut self, place: Place, hands: hands::Hands) {
        let Some(Some(bot)) = self.bots.get_mut(place) else {
            return;
        };
        bot.reflex.set_hands(hands);
    }

    /// [Gap 7] The hands' regeneration delay of the body at `place`: a bot's from its Metabolism.
    pub fn hand_delay_ms(&self, place: Place) -> u32 {
        let sooner = self.bots.get(place).and_then(Option::as_ref).map_or(0, |bot| bot.features.stock.pantry.factors().regeneration_sooner_ms);
        hands::regeneration_delay_ms(sooner)
    }

    /// [Gap 15] A trusted world's kit in use (`current_index`) of a living place: a bot whose life is in another kit than
    /// the one it counts on is put in that kit ([`Bot::wear`], `combat.worn_kit_from_world`): the client spawns a body in
    /// its own list's kit, which a game that loaded a world mid-match keeps over the bot's choice (F56). A note when it
    /// moves.
    pub fn worn_kit(&mut self, place: Place, kit: u8, time: u32) -> Vec<Note> {
        let mut notes = Vec::new();
        let Some(Some(bot)) = self.bots.get_mut(place) else {
            return notes;
        };
        let was = bot.kit;
        if !bot.wear(usize::from(kit)) {
            return notes;
        }
        // Keep the bot's drug pantry in sync with the world's worn kit so subsequent
        // world course/stock updates apply to the active kit.
        bot.features.stock.pantry.new_life(bot.kit);
        // The bar's rates of the kit this life is in, as at a spawn in it.
        bot.stamina.set_rates(bot.kit_rates.get(bot.kit).copied().unwrap_or(stamina::Rates::LIGHT));
        log::debug!("bot place {place} synced worn kit {} (was {}) and pantry", bot.kit + 1, was + 1);
        bot.note(&mut notes, time, format!("wears kit {} (the world's), not kit {}", bot.kit + 1, was + 1));
        notes
    }

    /// [Gap 3, F7] A trusted world's word on one place's weapon in hands ([`guns::GunWorld`]): a bot's own ledger is laid
    /// against it ([`reflex::Reflex::gun_world`], `combat.gun_from_world`), when the world's kit in use is the one its
    /// arms are of.
    /// [Gap 11] A trusted world made at `time` shows a bot's own pockets of the kit in use (`world`): its grenade and
    /// smoke pockets ([`view::Tracker::own_stacks`]) and its trap pocket ([`traps::Habit::read`]) hold the world's units
    /// (`combat.stacks_from_world`).
    pub fn own_stacks(&mut self, place: Place, time: u32, world: &pockets::WorldPockets) {
        let Some(Some(bot)) = self.bots.get_mut(place) else {
            return;
        };
        let trap = survarium::v026g::loadouts::BOT_TRAP.name;
        if let Some((_, stack)) = world.slots.iter().flatten().find(|(name, _)| *name == trap) {
            bot.features.traps.habit.read(time, stack.in_hand);
        }
        self.tracker.own_stacks(place, world.kit, time, world.slots.map(|slot| slot.map(|(_, stack)| stack)));
    }

    /// [Gap 3] A trusted world made at `at` shows a bot's weapon reloading with the reload clip `clip`
    /// ([`guns::ReloadClip`]): its ledger's reload ends at the clip's end
    /// ([`reflex::Reflex::reload_clip`]). Returns the ledger's end before and after when it moved, for the log.
    pub fn reload_clip(&mut self, place: Place, at: u32, clip: guns::ReloadClip) -> Option<(u32, u32)> {
        let Some(Some(bot)) = self.bots.get_mut(place) else {
            return None;
        };
        bot.reflex.reload_clip(at, clip)
    }

    pub fn own_gun(&mut self, place: Place, gun: guns::GunWorld) {
        let Some(Some(bot)) = self.bots.get_mut(place) else {
            return;
        };
        if usize::from(gun.kit) != bot.kit {
            return;
        }
        bot.reflex.gun_world(gun);
    }

    /// [F1] A trusted world's saved stamina record of one place (`srp_validate::world::Stamina`): a bot's own bar is the
    /// record's at the world's time, its ticks since played again on it ([`stamina::Reckoning::saved`]); a human's low-stamina
    /// flag is propagated to the tracker's body so its sprint gate stays accurate between worlds.
    pub fn stamina(&mut self, place: Place, saved: stamina::Saved) {
        if let Some(Some(bot)) = self.bots.get_mut(place) {
            bot.stamina.saved(saved);
        } else {
            self.tracker.set_low_stamina(place, saved.low);
        }
    }

    /// [F12] The leg regeneration delay of the body at `place` (its wounds are held this long after the leg's last hit): a
    /// bot's from its Metabolism, any other body's the game data's alone.
    pub fn wound_delay_ms(&self, place: Place) -> u32 {
        let sooner = self.bots.get(place).and_then(Option::as_ref).map_or(0, |bot| bot.features.stock.pantry.factors().regeneration_sooner_ms);
        legs::regeneration_delay_ms(sooner)
    }

    /// [2e] A trusted world's recent hits on one place (`m_recent_hits`: the world's ms, each hit's stopping speed): the
    /// stagger of its reckoned body ([`kin::SprintGates`], [`kin::SpeedTerms::LegsStagger`]).
    pub fn hits(&mut self, place: Place, hits: &[(u32, f32)]) {
        self.tracker.set_hits(place, hits);
        // [fix-team logging] The hits of this life, for the death record (`death_log`): a new life starts the list.
        let life = self.tracker.body(place).and_then(|body| body.fix()).map_or(0, |fix| fix.inserted);
        if self.life_hits.len() <= place {
            self.life_hits.resize(place + 1, (0, Vec::new()));
        }
        let (start, times) = &mut self.life_hits[place];
        if *start != life {
            *start = life;
            times.clear();
        }
        for &(at, _) in hits {
            if at >= life && !times.contains(&at) {
                times.push(at);
            }
        }
        times.sort_unstable();
    }

    /// [F42] A world's crouch selector state for `place`'s body, made at `at` ([`body::Creep`]).
    pub fn creep(&mut self, place: Place, at: u32, creep: body::Creep) {
        self.tracker.set_creep(place, at, creep);
    }

    /// [A388 (e) gap 5] A world's word on `place`'s reload, any body's: under way at `at`, its reload clip as the world's mixing
    /// tree has it (`None`: its end not read). The body's reckoned sights and sprint are refused until the clip's end.
    pub fn world_reload(&mut self, place: Place, at: u32, clip: Option<guns::ReloadClip>) {
        match clip {
            Some(guns::ReloadClip::Ends(until) | guns::ReloadClip::Foretold(until)) => sprint_gates::world_reloads::read(self.tracker.world_reload(place, at, until)),
            Some(guns::ReloadClip::Cancelled) | None => sprint_gates::world_reloads::not_read(),
        }
    }

    /// [A388 (e)] A world's word on `place`'s tube reload loop, every world of every place: `under_way` while its gun in hands is
    /// in it. The sights and sprint are refused from the first such world until a world shows it over.
    pub fn world_tube_reload(&mut self, place: Place, at: u32, under_way: bool) {
        if under_way {
            sprint_gates::world_reloads::tube();
        }
        self.tracker.world_tube_reload(place, at, under_way);
    }

    /// TEST ONLY: the bot at `place`'s turn cap now, radians a second: its motor's `max_turn_speed` raised by its skill
    /// toward `max_turn_speed_top` (A416d, as `Motor::turn_fed` caps it).
    #[cfg(test)]
    pub(crate) fn turn_cap_of(&self, place: Place) -> Option<f32> {
        let motor = &self.bots.get(place)?.as_ref()?.motor;
        let feel = &motor.feel;
        Some(feel.max_turn_speed + motor.skill.clamp(0.0, 1.0) * (feel.max_turn_speed_top - feel.max_turn_speed).max(0.0))
    }

    /// What the bot at `place` counts of its drugs, for the tests.
    #[cfg(test)]
    pub(crate) fn pantry_of(&self, place: Place) -> Option<&stock::Pantry> {
        self.bots.get(place)?.as_ref().map(|bot| &bot.features.stock.pantry)
    }

    /// A trusted world's word on one place's health pools (with its body's,
    /// [`Self::fixed`]): the consumables' need.
    pub fn pools(&mut self, place: Place, pools: Pools) {
        if let Some(Some(bot)) = self.bots.get_mut(place) {
            bot.features.stock.pools = Some(pools);
        }
        // A client test reads the human's pools (the owner's): the bots have their own.
        #[cfg(any(test, feature = "client-test"))]
        if !self.is_bot(place)
            && let Some(link) = self.client_tests.as_mut()
        {
            link.note_pools(pools);
        }
    }

    /// A trusted world's word on one place's last bullet hit, made at the world's time `hit_ms` (`m_last_hit_time_ms`;
    /// 0: none). A new one on an enemy of a team is a hit its bot saw land if the bot fired at him within that team's
    /// `worth.credit_ms` before it: a hit marker and a puff of blood, not a read of his pools (a zone, a fall or
    /// bleeding is no bullet; a teammate human's bullet is not its bot's). The weapon's nominal damage is the share
    /// ([`worth::Wounds::landed`]); the bot that fired last before the hit gets it.
    /// [Gap 9] A trusted world's enemy-hit counts by place (statistics event 23): a bot whose count rose since the world
    /// before hit an enemy in between (its hit marker).
    /// [Gap 14] A trusted world's received damage from enemies by place (statistics `received_damage`, summed over the
    /// kits and inflictors; `None`: the world carried no statistics). Read before the bodies ([`Self::hit_kind`]).
    pub fn received_damage(&mut self, sums: Option<Vec<f32>>) {
        self.received = sums;
    }

    /// [Gap 14] After the world's body of `place` ([`Self::hurt`]), made at `time`: whether its new last hit was an
    /// enemy's ([`hit_kind::HitKind::world`]), and the last hit its fight decisions go by. A world with no statistics for
    /// the place (an empty statistics section: the client had no statistics object) says nothing of the kind: for that
    /// world the last hit is any hit, as with the switch off, and the world is counted ([`hit_kind::HitKind::unread`]).
    pub fn hit_kind(&mut self, place: Place, time: u32) {
        let received = self.received.as_ref().and_then(|sums| sums.get(place).copied());
        let Some(Some(bot)) = self.bots.get_mut(place) else {
            return;
        };
        let had_baseline = bot.hit_kind.has_reading();
        (bot.fight_hit_ms, bot.fight_hit_source) = match received {
            Some(received) => {
                bot.hit_kind.world(time, bot.hurt.last_hit_ms, received);
                let enemy_hit_ms = bot.hit_kind.enemy_hit_ms();
                let source = if had_baseline {
                    reflex::HitSource::EnemyOnly { enemy_hit_ms }
                } else {
                    reflex::HitSource::HealthFallback
                };
                (enemy_hit_ms, source)
            }
            None => {
                bot.hit_kind.unread += 1;
                (bot.hurt.last_hit_ms, reflex::HitSource::HealthFallback)
            }
        };
    }

    /// [Gap 14] The bots' new last hits so far: those the worlds showed to be an enemy's, the others, and the bots' worlds
    /// with no statistics (read by the old rule).
    pub fn hit_kinds(&self) -> (u32, u32, u32) {
        self.bots.iter().flatten().fold((0, 0, 0), |(enemy, other, unread), bot| {
            (enemy + bot.hit_kind.enemy, other + bot.hit_kind.other, unread + bot.hit_kind.unread)
        })
    }

    pub fn hit_markers(&mut self, hits: &[u32]) {
        self.hit_marked = hits
            .iter()
            .enumerate()
            .map(|(place, &now)| now > self.hit_counts.get(place).copied().unwrap_or(now))
            .collect();
        self.hit_counts = hits.to_vec();
    }

    /// A trusted world's bullets fired and hits by place (statistics events 22 and 23, over the kits), for the match's hit share
    /// by shooter ([`hit_share`]): a bot at its life's skill, any other place a human's.
    pub fn shot_counts(&mut self, counts: &[(u32, u32)]) {
        let bots = &self.bots;
        self.hit_share.world(counts, |place| {
            Some(match bots.get(place).and_then(Option::as_ref) {
                Some(bot) => hit_share::Shooter::Bot { team: bot.team, skill: bot.skill },
                None => hit_share::Shooter::Human,
            })
        });
    }

    /// [accuracy] A trusted world's counts by place ([`accuracy::PlaceCounts`]) at its time `world_ms`: each bot's rounds
    /// pressed up to that time and not taken before, by its targets' kind, and the world's rises go to the match's accuracy
    /// counts.
    pub fn accuracy_world(&mut self, counts: &[accuracy::PlaceCounts], world_ms: u32) {
        let is_bot: Vec<bool> = self.bots.iter().map(Option::is_some).collect();
        let who: Vec<accuracy::Occupant> = self
            .bots
            .iter_mut()
            .map(|bot| match bot {
                Some(bot) => {
                    let mut aimed = accuracy::Aimed::default();
                    for (target, rounds) in bot.reflex.take_rounds_at(world_ms) {
                        if is_bot.get(target).copied().unwrap_or(false) {
                            aimed.bots += rounds;
                        } else {
                            aimed.humans += rounds;
                        }
                    }
                    accuracy::Occupant::Bot(accuracy::BotNow {
                        team: bot.team,
                        skill: bot.skill,
                        held: bot.reflex.held_gun().class,
                        aimed,
                    })
                }
                None => accuracy::Occupant::Other,
            })
            .collect();
        self.accuracy.world(counts, &who);
    }

    /// [accuracy] The match's end: the accuracy record into the trace (`{"t", "accuracy"}`), and its log line.
    pub fn accuracy_end(&mut self, now: u32) -> String {
        self.trace.line(serde_json::json!({ "t": now, "accuracy": self.accuracy.json() }));
        self.accuracy.line()
    }

    /// The match-end line of the hit share by shooter ([`hit_share::HitShare::line`]).
    pub fn hit_share_line(&self) -> String {
        self.hit_share.line()
    }

    pub fn bullet_hit(&mut self, victim: Place, hit_ms: u32) {
        if self.seen_hits.len() <= victim {
            self.seen_hits.resize(victim + 1, 0);
        }
        if hit_ms == 0 || hit_ms <= self.seen_hits[victim] {
            return;
        }
        self.seen_hits[victim] = hit_ms;
        let life = self
            .tracker
            .body(victim)
            .and_then(|body| body.fix())
            .map_or(0, |fix| fix.inserted);
        // Per enemy team: the bot that fired at him last, within its tuning's window, and the weapon's nominal damage.
        let mut best: [Option<(u32, Place, f32)>; 2] = [None, None];
        for bot in self.bots.iter().flatten() {
            let team = usize::from(bot.team & 1);
            let window = self.tunings.of(bot.team & 1).aim.combat.worth.credit_ms;
            // [Gap 9] Its own hit marker went in the interval.
            let marked = self.hit_marked.get(bot.place).copied().unwrap_or(false);
            if marked
                && let Some((at, share)) = bot.reflex.shot_landed(victim, hit_ms, window)
                && best[team].is_none_or(|(last, ..)| at > last)
            {
                best[team] = Some((at, bot.place, share));
            }
        }
        for (team, shot) in self.teams.iter_mut().zip(best) {
            if let Some((_, by, share)) = shot {
                team.knowledge.wounds.landed(victim, life, share, by, hit_ms);
            }
        }
    }

    /// A trusted world's word on what one place's kits hold of drugs
    /// ([`stock::readings`], from `players::Supplies`): the bot's own count
    /// follows it.
    /// [Gap 11] A trusted world made at `time` shows a bot's kit in use `kit` with the drug courses `shown`
    /// ([`stock::world_courses`]): its presses take them (`heal.course_from_world`, [`stock::Pantry::courses`]).
    /// Returns the presses whose course changed ([`stock::Pantry::courses`]), for the log.
    pub fn courses(
        &mut self,
        place: Place,
        time: u32,
        kit: usize,
        shown: &[stock::ShownDrug],
    ) -> Vec<stock::CourseChange> {
        let Some(Some(bot)) = self.bots.get_mut(place) else {
            return Vec::new();
        };
        bot.features.stock.pantry.courses(time, kit, shown)
    }

    pub fn stock(&mut self, place: Place, time: u32, readings: &stock::Readings) {
        if let Some(Some(bot)) = self.bots.get_mut(place) {
            bot.features.stock.pantry.read(time, readings);
        }
    }

    /// The bodies of the jump test's last asked world as the reckoning's worlds: the game passes an asked world on to
    /// nobody, and with the test asking all the time the bots would get none.
    #[cfg(feature = "jump-test")]
    pub fn fix_from_burst(&mut self) -> Vec<Note> {
        let rows = self.jump_test.as_mut().map(jump_test::JumpTest::take_fresh).unwrap_or_default();
        let mut notes = Vec::new();
        for row in rows {
            let fix = Fix { fall: None, controller: None, gates: None, jump: None, carrying: None,
                time: row.time,
                alive: row.alive,
                inserted: row.inserted,
                feet: row.alive.then_some(row.feet),
                yaw: row.yaw,
                pitch: row.pitch,
                keys: row.keys,
                speed: Some(row.speed),
            };
            notes.extend(self.fixed(row.place, fix, None));
        }
        notes
    }

    /// A trusted world's word on one place's body.
    pub fn fixed(&mut self, place: Place, fix: Fix, health: Option<f32>) -> Vec<Note> {
        let mut notes = Vec::new();
        let (time, feet, keys) = (fix.time, fix.feet, fix.keys);
        let world = self.tactics.as_ref().map(|t| t.world.clone());
        // A285: the world before this one, if alive, and the reckoning's feet at this one's tick, for the fall line.
        let (before, reckoned) = self.tracker.body(place).map_or((None, None), |body| {
            let before = body.fix().filter(|last| last.alive && last.inserted == fix.inserted).and_then(|last| last.feet.map(|f| (last.time, f)));
            (before, body.reckoned_at(time))
        });
        let speed = fix.speed;
        // [Gap 5] The world's sprint and aim gates, when they change (decision-neutral): the keys beside them.
        if let Some(gates) = fix.gates
            && self.tracker.body(place).and_then(|body| body.fix()).map(|last| last.gates) != Some(Some(gates))
        {
            notes.push(Note::decision(place, time, gates_line(keys, gates)));
        }
        // [Gap 10] The world's jump, when it changes (decision-neutral): the JUMP key beside it.
        if let Some(jump) = fix.jump
            && self.tracker.body(place).and_then(|body| body.fix()).map(|last| last.jump) != Some(Some(jump))
        {
            let held = if keys & crate::v026g::drive::key::JUMP != 0 { "held" } else { "up" };
            notes.push(Note::decision(place, time, format!("world jump: keys JUMP {held}, selector {jump:?}")));
        }
        let new_life = self
            .tracker
            .fixed(place, fix, health, &self.tunings.match_wide().kin, world.as_deref());
        // A294: what the tracker knows of this world for the drift line (its gap, the way the keys meant and the span's ticks
        // (A302), the nearest body).
        let drift_view = feet.map(|feet| {
            let body = self.tracker.body(place);
            (
                body.and_then(|b| b.gap_of(time)),
                body.and_then(|b| b.last_meant()),
                body.and_then(|b| b.last_interval()),
                self.tracker.neighbour_of(place, feet).map(|beside| beside.distance_m),
            )
        });
        let Some(Some(bot)) = self.bots.get_mut(place) else {
            return notes;
        };
        let team = usize::from(bot.team & 1);
        if let Some(feet) = feet {
            bot.jump_seen(time, feet);
            // [fix-lip] A standing body this world kept at its height over no floor of its column (`body::StillKept`): once a spot.
            if let Some(kept) = self.tracker.body(place).and_then(|body| body.still_kept()) {
                let spot = (kept.feet.x.round() as i32, kept.feet.y.round() as i32, kept.feet.z.round() as i32);
                bot.nav_log.push_once(nav_log::Kind::Drift, nav_log::key(("still kept", spot)), time, nav_log::still_kept_line(kept));
            }
            // [fix-lip] Down the route jump watched, judged from this world on the landing's floors ([`motor::on_landing_floor`]): the
            // log's word only.
            if let Some(world) = world.as_deref()
                && let Some(watch) = bot.jump_watch.as_mut()
                && let Some(route) = watch.route
                && watch.landed.is_none()
                && time > watch.at
                && route.landing.y - route.take_off.y < -motor::UP_M
                && motor::on_landing_floor(&world.grid, feet, route.landing, (time - watch.at) as f32 / 1_000.0)
            {
                watch.landed = Some((time, Landed::Floor { off_m: feet.distance_xz(route.landing) }));
            }
            // [A387] Up the route jump watched, judged from this world on the top's floors ([`motor::on_top`]): the log's word,
            // and the link's tries start again (the motor's tries per link for the match).
            if let Some(world) = world.as_deref()
                && let Some(watch) = bot.jump_watch.as_mut()
                && let Some(route) = watch.route
                && time > watch.at
                && motor::on_top(&world.grid, feet, route.take_off, route.landing, (time - watch.at) as f32 / 1_000.0)
            {
                watch.up.get_or_insert(time);
                bot.motor.link_up_seen(route.take_off, route.landing);
                // [unstick.link_made] No failure on the model's word: a jump given up that this world shows made is taken back
                // (its shut, its failure not told), and the match hears it made (`dead_links.rs`).
                if bot.stuck.link_made(route.take_off, route.landing) {
                    log::debug!(
                        "link made: player {place} up ({:.1}, {:.1}, {:.1}) -> ({:.1}, {:.1}, {:.1}) at {time} ms: its failure taken back",
                        route.take_off.x,
                        route.take_off.y,
                        route.take_off.z,
                        route.landing.x,
                        route.landing.y,
                        route.landing.z
                    );
                    bot.note(
                        &mut notes,
                        time,
                        format!(
                            "a world shows it up the jump to {:?}: the jump it gave up is taken back (its shut lifted, not told failed)",
                            route.landing.to_array()
                        ),
                    );
                }
            }
            // [held fail-fast] A walk step shut to it (its own or the match's dead walk) that the way since the world before
            // crossed: a walk the client makes, opened (`Stuck::walk_passed`; the match hears it made, `DeadLinks::made`).
            if !new_life
                && let Some(world) = world.as_deref()
                && let Some((from_time, from)) = before
            {
                let passed = bot.stuck.walk_passed(&world.grid, from_time, from, feet);
                if passed > 0 {
                    let text = format!(
                        "{}walk passed: the way from {} to {} crossed {passed} walk step(s) shut to it: opened",
                        nav_log::PREFIX,
                        nav_log::at(from),
                        nav_log::at(feet)
                    );
                    bot.nav_log.push(nav_log::Kind::Held, time, text);
                }
            }
            if !new_life
                && let Some(fall) = before.and_then(|before| nav_log::Fall::between(before, (time, feet), reckoned))
                && fall.planned() != Some(true)
            {
                // [owner-5 R4] The route's word on it: planned by a drop at that edge or the model going down it, and
                // the route's next link.
                // [A388] And both bodies' word on the edge at the world before it (decision-neutral).
                let fall = match world.as_deref() {
                    Some(world) => {
                        let edge = nav_log::EdgeWord::at(&world.grid, fall.from, None);
                        nav_log::Fall { edge: Some(edge), ..fall.of_route(&world.grid, bot.route.as_ref().map(|(route, _)| route)) }
                    }
                    None => fall,
                };
                bot.nav_log.push(nav_log::Kind::Fall, time, fall.line());
            }
            if new_life {
                bot.stuck.forget_heights();
                bot.drift.new_life();
                bot.reckon_error.new_life();
            }
            // A294: the drift of the reckoning against this world, with its likely cause.
            if let (false, Some(reckoned), Some((gap_ms, meant_m, ticks, body_m))) = (new_life, reckoned, drift_view) {
                let facts = nav_drift::Facts {
                    world: feet,
                    reckoned,
                    gap_ms,
                    dropped_m: before.map_or(0.0, |(_, from)| (from.y - feet.y).max(0.0)),
                    in_jump: bot.jump_watch.is_some(),
                    body_m,
                    meant_m,
                    moved_m: before.map(|(_, from)| from.distance_xz(feet)),
                    ticks,
                    crouch: keys & key::CROUCH != 0,
                    sprint: keys & key::SPRINT != 0,
                    speed,
                    play: bot.assignment.as_ref().map(|a| format!("{:?}", a.kind)),
                };
                // [S5] Its error along and across the world's own move, at a ground world (log only).
                if !facts.in_jump
                    && facts.dropped_m < nav_log::FALL_M
                    && let Some((along, across)) = before.and_then(|(_, from)| nav_drift::cross_track::split(from, feet, reckoned))
                {
                    nav_drift::cross_track::count(along, across);
                }
                // [S5] The same error split by what the body did (its move) and by the world's age (log only).
                if let (Some((_, from)), Some(gap_ms)) = (before, facts.gap_ms) {
                    let step = nav_drift::cross_track::Step {
                        from,
                        world: feet,
                        crouch: facts.crouch,
                        sprint: facts.sprint,
                        in_jump: facts.in_jump,
                        dropped_m: facts.dropped_m,
                    };
                    let (kind, prior) = nav_drift::cross_track::classify(bot.drift.prior, &step);
                    bot.drift.prior = Some(prior);
                    nav_drift::cross_track::count_by(kind, &step, reckoned, gap_ms, keys & key::FIRE != 0);
                }
                // [fix-lip] The lip guard's margin from the measured error.
                bot.reckon_error.world(facts.error().0);
                if facts.drifts() {
                    let cause = nav_drift::Cause::of(&facts);
                    bot.drift.world(Some((&facts, cause)));
                    bot.nav_log.push(nav_log::Kind::Drift, time, facts.line(cause));
                } else {
                    bot.drift.world(None);
                }
            }
            bot.stuck.track_fall(time, feet, true);
            // [NV2] The stuck spots the body is off; [NV1] a hop that got it off its spot.
            if let Some(freed) = bot.stuck.seen(time, feet) {
                bot.note(
                    &mut notes,
                    time,
                    format!(
                        "unstick: freed by its hop: {:.1} m off the spot {:.1} s after it",
                        freed.moved_m,
                        f64::from(freed.after_ms) / 1_000.0
                    ),
                );
            }
        }
        // A world ends a blind stop (`UnstickTuning::blind_stop_ms`); its reckoning is put right by the world itself.
        if bot.blind_since.is_some() && self.tracker.body(place).and_then(|body| body.fix()).is_some_and(|last| last.time == time) {
            bot.blind_since = None;
            #[cfg(test)]
            {
                stuck::blind::count(1);
                if self.tracker.body(place).and_then(|body| body.last_error()).is_some_and(|error| error < stuck::BLIND_NEEDLESS_M) {
                    stuck::blind::count(2);
                }
            }
        }
        if new_life && let Some(feet) = feet {
            bot.jump_followed(time, None, "a new life");
            bot.stamina.spawn(time);
            bot.sent_keys = 0;
            bot.end_route(RouteEnd::NewLife, time);
            bot.new_life(self.teams[team].skill.skill, self.tactics.as_ref(), feet);
            bot.life_key = signals::life_key(self.static_seed, place, time);
            #[cfg(test)]
            {
                bot.bench_life = Some(life_start::Life::new(time));
            }
            // [A362] The life has no play: the commander chooses one at its next poll, not at its own tick.
            {
                let state = &mut self.teams[team];
                state.next_commander = state.next_commander.min(time);
            }
            // The bar's rates of the kit this life is in; the light kit's by default.
            bot.stamina.set_rates(bot.kit_rates.get(bot.kit).copied().unwrap_or(stamina::Rates::LIGHT));
            // The sprint's gate and this life's bar reserve (`pace.rs`).
            bot.pace.new_life();
            // Drawn from a stream of its own (the spawn's time and the place), so the bot's own random numbers, which every decision shares, are the same with or without the reserve.
            let mut draw = Rng::new(u64::from(time).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ place as u64);
            bot.motor.reserve_for_life(Some(&self.tunings.of(bot.team).pace.reserve), &mut draw);
            // A life begins: the frags its kit in use holds (the tracker refilled it with the world that began the life).
            bot.frag_lives.spawn(self.tracker.frags_left(place));
            bot.note(
                &mut notes,
                time,
                format!("is alive at {:?} (side {:?})", feet.to_array(), bot.side),
            );
            return notes;
        }
        let Some(feet) = feet else {
            return notes;
        };
        let Some((_, goal)) = bot.route.as_ref() else {
            return notes;
        };
        let goal = *goal;
        let meant = self.tracker.body(place).and_then(|body| body.last_meant());
        let meant_net = self.tracker.body(place).and_then(|body| body.last_meant_net());
        // The time since the world before: a long one is noted with the notes that follow it and counted.
        let gap = self.tracker.body(place).and_then(|body| body.gap_of(time));
        #[cfg(test)]
        let after_gap = gap.is_some_and(|gap| gap >= stuck::FIX_GAP_MS);
        #[cfg(test)]
        if after_gap {
            stuck::fix_gaps::count(0);
        }
        // [pockets] A try at a pocket's exit runs up to its rim and jumps:
        // not stuck, and the try has its own clock (`escape::TRY_MS`). No
        // note, no spot for the team, no recovery fighting the try.
        let trying = bot
            .stuck
            .escape
            .as_ref()
            .is_some_and(escape::Escape::trying);
        // [A325f] Both legs holding `leg_damage`: the client stands it whatever its keys until the first ends (`legs`): not
        // stuck, and no watch counts the stand (the walk watch, the progress watch).
        let leg_held = bot.hurt.leg_damage.at(time) == legs::LegGate::Stand;
        // [A1b] A body let go at a walk-off's release stands still on purpose until it is down: not stuck.
        // [stuck watch] Nor one the motor lines up for a route jump (`Motor::lining_up`): it rests, turns and waits there on
        // purpose, and every hold there has the try's own deadline (`Motor::jump_key`), whose failed link is shut and told to the
        // match (`Stuck::failed_jump`). The watch's back-off dropped the route there and the planner handed back the same link
        // (the spot suite on b7463d977: 96 spots' first error a stuck back-off, 117 starts stuck at press-wait places).
        if trying || leg_held || bot.motor.letting_go() || bot.motor.lining_up() {
            bot.stuck.reset();
        } else if bot.control.reacts()
            && let Some((recovery, by_keys)) = bot.stuck.walking_in(time, feet, meant, meant_net, keys, &self.tunings.of(bot.team).unstick)
        {
            bot.jump_followed(time, Some(feet), &format!("stuck: {recovery:?}"));
            #[cfg(test)]
            bot.stuck.watch_drop(time, feet, true);
            #[cfg(test)]
            if after_gap {
                stuck::fix_gaps::count(1);
            }
            let meant_text = stuck::meant_note(by_keys, bot.stuck.meant_checked());
            let beside = self.tracker.neighbour_of(place, feet);
            let route_text = stuck::route_note(
                bot.route.as_ref().map(|(route, _)| route),
                feet,
                self.tracker
                    .body(place)
                    .and_then(|body| body.estimate())
                    .map(|at| at.yaw),
                bot.stuck.avoided(time).count(),
            );
            #[cfg(test)]
            if let Some(b) = beside.filter(|b| b.distance_m <= stuck::BESIDE_M) {
                stuck::fix_gaps::count(if b.enemy { 4 } else { 5 });
            }
            // [A388] At a lip, both bodies' word on the edge there: the grid's hold, the walker's ground and the kept controller's last
            // step (decision-neutral).
            let edge_text = self
                .tactics
                .as_ref()
                .map(|tactics| &tactics.world.grid)
                .filter(|grid| grid.locate(feet, 1.0).is_some_and(|node| grid.near_lip(node) || grid.is_lip(node)))
                .map_or(String::new(), |grid| {
                    let kept = self.tracker.body(place).and_then(|body| body.estimate()).and_then(|at| at.kept);
                    format!(" (at a lip, {})", nav_log::EdgeWord::at(grid, feet, kept.map(|kept| kept.airborne())))
                });
            bot.note(
                &mut notes,
                time,
                format!(
                    "is stuck at {:?}: {recovery:?}{}{}{}{}{}{edge_text}{}",
                    feet.to_array(),
                    if by_keys {
                        " (walk keys held, the body still)"
                    } else {
                        ""
                    },
                    meant_text,
                    stuck::gap_note(gap),
                    stuck::beside_note(beside),
                    route_text,
                    bot.stuck.hopeless_note(time, feet)
                ),
            );
            // [unstick] Held at the top of a drop its route goes down (A199): the drops off where it stands are shut to its
            // searches, so the next one takes another way down, or none is left (`Stuck::hopeless`).
            if let Some(shut) = self.tunings.of(bot.team).unstick.drop_shut
                && let Some(tactics) = self.tactics.as_ref()
                && bot.route.as_ref().is_some_and(|(route, _)| route.heads_down_from(feet))
            {
                let landings = stuck::drops_off(&tactics.world.grid, feet, shut.near_m.get());
                if !landings.is_empty() {
                    // The drop its route went down: its take-off and landing waypoints, for the match's dead links.
                    let taken = bot.route.as_ref().and_then(|(route, _)| {
                        let points = route.points();
                        let k = route.segment();
                        Some((points.get(k)?.at, points.get(k + 1)?.at))
                    });
                    bot.stuck.failed_drop(time, feet, &landings, shut.kept_ms, taken);
                    bot.note(
                        &mut notes,
                        time,
                        format!(
                            "shuts {} drops off {:?} to its searches for {} s: held at their top",
                            landings.len(),
                            feet.to_array(),
                            shut.kept_ms / 1_000
                        ),
                    );
                }
            }
            let (side, other) = if bot.rng.unit() < 0.5 {
                (key::LEFT, key::RIGHT)
            } else {
                (key::RIGHT, key::LEFT)
            };
            // Each time again at the spot it backs off another way; not
            // into a zone that is on (none of the four: it only jumps).
            let escapes = bot.stuck.escapes(side, other);
            let yaw = self
                .tracker
                .body(place)
                .and_then(|body| body.estimate())
                .map(|at| at.yaw);
            // Also a floor under the way the keys go for as long as they are held (0.5-1.3 s at a
            // walk, the sidestep's jump: `stuck::ESCAPE_REACH`), not over an edge or into a wall (A271).
            let floor = true;
            // [ledge-drop escape] Given up at a lip (the third stop at the spot, a back-off and a sidestep gone first; [NV1] the hop's
            // step too: the step off a ledge, where the exe shows one, goes before a hop), a way down
            // off the edge within the harmless fall onto ground the routes go on from is tried before the floor-kept ways
            // (`Tactics::drop_free_step`): the step off a human takes. The m6 ledge (48.93, 37.05, 157.10), v65 batt-m6-s5: a
            // body held there 119 s, the floor-kept escapes all west into the wall; the exe's body at those feet stays walking
            // along the route, back or west, and gets off east, down the ledge, on every gait (rig_real_v3, 2026-11-26).
            let dropped = match (self.tactics.as_ref(), yaw) {
                (Some(tactics), Some(yaw))
                    if floor
                        && matches!(recovery, Recovery::Hop | Recovery::GiveUp)
                        && tactics.world.grid.locate(feet, 1.0).is_some_and(|node| tactics.world.grid.near_lip(node) || tactics.world.grid.is_lip(node)) =>
                {
                    escapes.into_iter().find_map(|keys| {
                        let way = unstick_step(keys, yaw);
                        let reach = feet + way * stuck::ESCAPE_REACH;
                        if !tactics.zone_free_step(feet, reach, time) {
                            return None;
                        }
                        tactics.drop_free_step(feet, reach).map(|fall| (keys, fall))
                    })
                }
                _ => None,
            };
            if let Some((keys, fall)) = dropped {
                bot.note(&mut notes, time, format!("unstick: escape keys {keys:#x} down off the ledge, a fall of {fall:.2} m"));
                #[cfg(test)]
                stuck::escape_floors::count(3);
            }
            let escape = match (self.tactics.as_ref(), yaw) {
                _ if dropped.is_some() => dropped.map_or(0, |(keys, _)| keys),
                (Some(tactics), Some(yaw)) => {
                    let found = escapes.into_iter().find(|&keys| {
                        let way = unstick_step(keys, yaw);
                        let reach = feet + way * stuck::ESCAPE_REACH;
                        tactics.zone_free_step(feet, reach, time) && {
                            let floored = !floor || tactics.floor_free_step(feet, reach);
                            #[cfg(test)]
                            if !floored {
                                stuck::escape_floors::count(1);
                            }
                            floored
                        }
                    });
                    #[cfg(test)]
                    if floor && found.is_none() {
                        stuck::escape_floors::count(2);
                    }
                    found.unwrap_or(0)
                }
                _ => escapes[0],
            };
            #[cfg(test)]
            if floor {
                stuck::escape_floors::count(0);
            }
            let ticks = |rng: &mut Rng, s: (f32, f32)| (rng.range(s.0, s.1) / kin::TICK_S) as u32;
            // [pockets] No jump the game would refuse (a leg's `leg_damage`), nor one the bots' own policy holds after a hit
            // (`motor::HIT_JUMP_HOLD_MS`): the keys alone.
            // [A390] Nor on a floor a standing capsule does not fit under (`WalkGrid::can_stand` false): the body there is
            // crouched, and `on_ground` 0x7EF90 is false for a crouched capsule, so the game refuses the jump.
            let room = self.tactics.as_ref().is_none_or(|tactics| {
                tactics.world.grid.locate(feet, 1.5).is_none_or(|node| tactics.world.grid.can_stand(node))
            });
            let jump = if bot.hurt.may_jump(time) && room {
                key::JUMP
            } else {
                0
            };
            // [unstick] A body pushing at a ledge it can jump up (more than
            // the client's step, under the standing jump's top) jumps up it
            // forward; the world must show it pushing forward, standing,
            // able to jump, and the step ahead off the zones' floors. Any
            // other stop backs off: a back-diagonal jump goes nowhere useful
            // (`Tactics::ledge_ahead`; the first stop at a spot gets no jump,
            // the second keeps the old one).
            let ledge = match (self.tactics.as_ref(), yaw) {
                (Some(tactics), Some(yaw))
                    if matches!(recovery, Recovery::BackOff | Recovery::Sidestep)
                        && keys & key::FORWARD != 0
                        && keys & (key::BACK | key::CROUCH) == 0
                        && jump != 0
                        && tactics.zone_free_step(
                            feet,
                            feet + unstick_step(key::FORWARD, yaw),
                            time,
                        ) =>
                {
                    tactics.ledge_ahead(feet, yaw)
                }
                _ => None,
            };
            if let Some(rise) = ledge {
                bot.note(
                    &mut notes,
                    time,
                    format!("unstick_ledge: forward jump up a ledge of {rise:.2} m"),
                );
                // The bench's: an unstick jump, and whether its bot walked a search's way so far lately.
                #[cfg(test)]
                {
                    search::queue::add(bot.team, search::queue::UNSTICKS, 1);
                    if bot.bench_partial_at.is_some_and(|at| time.saturating_sub(at) <= search::queue::PARTIAL_RECENT_MS) {
                        search::queue::add(bot.team, search::queue::UNSTICKS_PARTIAL, 1);
                    }
                }
            }
            // [NV1] A hop at the hop's step, or at any step whose escape keys found no floor under their way (the live wedges of
            // 2026-12-04: FORWARD alone through every step, no key of the ladder sent, `Bot::arm_unstick`): a jump straight
            // forward (`stuck::HOP_KEYS`) where it lands on floor the grid knows (`stuck::hop_lands`, no hop off a lip) and steps into no zone
            // that is on. The jump only where the client takes it (`jump`); the hold's keys pass the lip guard after the jump's
            // tick (`drive::unstick_replay_at`).
            // [NV1, turned] The hop's way: the first of `stuck::hop_yaws` (straight on, then turned 45, 90 and 135 deg to each
            // side, then about) whose forward flight from that yaw lands and steps into no zone; the body turns to it and jumps
            // forward (`Bot::arm_hop`), as a human does.
            let hop = match (self.tactics.as_ref(), yaw) {
                (Some(tactics), Some(yaw))
                    if jump != 0
                        && ledge.is_none()
                        && dropped.is_none()
                        && (recovery == Recovery::Hop || escape == 0) =>
                {
                    stuck::hop_way(&tactics.world.grid, feet, yaw, |way| {
                        tactics.zone_free_step(feet, feet + way * stuck::HOP_REACH_M, time)
                    })
                }
                _ => None,
            };
            let keys = stuck::unstick_keys(recovery, ledge.is_some(), escape, hop.is_some());
            // The hop's turn's ticks: the bot's own turn for its angle (`Motor::turn_ticks`), with a margin, within a cap.
            let hop_turn = hop.zip(yaw).map(|(along, yaw)| {
                let turn = bot.motor.turn_ticks(kin::wrap(along - yaw), stuck::HOP_FACE_RAD, stuck::HOP_TURN_CAP_TICKS);
                (along, stuck::hop_turn_budget(turn))
            });
            if let Some((along, yaw)) = hop.zip(yaw) {
                // The hop's press is told (and `Stuck::hopped`) by the replay, once it goes out (`drive::unstick_replay_at`).
                bot.note(
                    &mut notes,
                    time,
                    format!(
                        "unstick: hop forward (keys {keys:#x}) after a turn of {:+.0} deg: {}",
                        kin::wrap(along - yaw).to_degrees(),
                        if escape == 0 { "no escape had a floor under its way" } else { "the hop's step" }
                    ),
                );
            } else {
                // Which test refused the hop: the floor (no way lands) or the zones (every way that lands steps into one).
                let lands = || match (self.tactics.as_ref(), yaw) {
                    (Some(tactics), Some(yaw)) => stuck::hop_way(&tactics.world.grid, feet, yaw, |_| true).is_some(),
                    _ => false,
                };
                let no_hop = if jump == 0 {
                    ", and the body may not jump"
                } else if lands() {
                    ", and every way that lands steps into a zone"
                } else {
                    ", and no hop lands"
                };
                if keys == 0 {
                    // [NV1] Nothing to press at this step: the trace says why (before, the arm was skipped with no word).
                    #[cfg(test)]
                    stuck::ladder::count(stuck::ladder::NO_KEYS);
                    bot.note(&mut notes, time, format!("unstick: no key to press: no escape had a floor under its way{no_hop}"));
                } else if recovery == Recovery::Hop && dropped.is_none() {
                    bot.note(&mut notes, time, format!("unstick: no hop at the hop's step{no_hop}: the escape keys {keys:#x}"));
                }
            }
            let kind = if dropped.is_some() {
                UnstickKind::LedgeDrop
            } else {
                UnstickKind::Floor
            };
            let start = self
                .tracker
                .body(place)
                .and_then(|body| body.estimate())
                .map_or(feet, |at| at.feet);
            match recovery {
                Recovery::BackOff => {
                    let hold = ticks(&mut bot.rng, (0.5, 0.8));
                    bot.arm_step(keys, hop_turn, hold, start, kind);
                    bot.end_route(RouteEnd::NoProgress, time);
                }
                Recovery::Sidestep => {
                    let hold = ticks(&mut bot.rng, (0.8, 1.3));
                    bot.arm_step(keys, hop_turn, hold, start, kind);
                    bot.end_play(time, "stuck twice there", &mut notes);
                    self.teams[team].next_commander = time;
                }
                // [NV1] The play was ended at the side step: the hop (or the escape) and the route planned again from where it
                // lands, as a back-off's.
                Recovery::Hop => {
                    let hold = ticks(&mut bot.rng, (0.5, 0.8));
                    bot.arm_step(keys, hop_turn, hold, start, kind);
                    bot.end_route(RouteEnd::NoProgress, time);
                }
                Recovery::GiveUp => {
                    if let Some(tactics) = self.tactics.as_ref()
                        && let Some((from, next)) = bot.route.as_ref().and_then(|(route, _)| {
                            let points = route.points();
                            let k = route.segment();
                            Some((*points.get(k)?, *points.get(k + 1)?))
                        })
                        && bot.stuck.shut_walk_on_give_up(
                            time,
                            &tactics.world.grid,
                            feet,
                            from,
                            next,
                            by_keys,
                            beside,
                            bot.hurt.last_hit_ms,
                            self.tracker.body(place).and_then(|body| body.estimate()).map(|at| at.yaw),
                        )
                    {
                        bot.note(
                            &mut notes,
                            time,
                            format!(
                                "give-up shuts held walk leg {} -> {} for {} s",
                                from.node,
                                next.node,
                                stuck::WALK_SHUT_MS / 1_000
                            ),
                        );
                    }
                    // [held link] Steps it gave up at twice, alone: shut to its searches for the match.
                    let own = bot.stuck.take_own_failed();
                    if !own.is_empty() {
                        bot.note(&mut notes, time, format!("gave up twice at walk steps {own:?}: shut to its own searches for the match"));
                    }
                    let hold = ticks(&mut bot.rng, (0.8, 1.3));
                    bot.arm_step(keys, hop_turn, hold, start, kind);
                    bot.end_play(time, "stuck there again", &mut notes);
                    bot.pause_until = time + 3_000;
                }
            }
            return notes;
        }
        #[cfg(test)]
        bot.stuck.watch_drop(time, feet, false);
        // The progress watch (`UnstickTuning::progress_ms`): a body that walks without getting further along its route.
        if bot.control.reacts()
            && !leg_held
            && !bot.motor.letting_go()
            && let Some(window_ms) = self.tunings.of(bot.team).unstick.progress_ms
            && let Some((route, goal)) = bot.route.as_ref()
        {
            let length = route.length();
            let (s, off) = route.progress_readonly(feet);
            if off < stuck::PROGRESS_OFF_M {
                // On the floor the route walks: the spot kept clear of is compared with the floor heights of a route (`Stuck::clear`).
                let leg = route.floor_point((s + stuck::PROGRESS_LEG_M).min(length));
                if bot.stuck.no_progress(time, s, keys, *goal, length, window_ms, leg) {
                    bot.note(
                        &mut notes,
                        time,
                        format!("makes no progress: {s:.1} of {length:.1} m along its route in {window_ms} ms; keeps clear of {:?} and plans again", leg.to_array()),
                    );
                    bot.end_route(RouteEnd::NoProgress, time);
                    return notes;
                }
            }
        }
        let error = self
            .tracker
            .body(place)
            .and_then(|body| body.last_error())
            .unwrap_or(0.0);
        if error > REPLAN_ERROR_M {
            #[cfg(test)]
            if after_gap {
                stuck::fix_gaps::count(2);
            }
            bot.note(
                &mut notes,
                time,
                format!(
                    "was {error:.1} m off its reckoning; plans again to {:?}{}",
                    goal.to_array(),
                    stuck::gap_note(gap)
                ),
            );
            bot.end_route(RouteEnd::ReckoningError, time);
        }
        notes
    }

    /// A294: the match-end lines of the bots' drift (`nav_drift::report`).
    pub fn drift_report(&self) -> Vec<String> {
        let tallies: Vec<(usize, &nav_drift::Tally)> = self.bots.iter().flatten().map(|bot| (bot.place, &bot.drift)).collect();
        let mut lines = nav_drift::report(&tallies);
        // [S5] The reckoning's error at ground worlds, along and across the world's own move.
        let (along, across) = nav_drift::cross_track::take();
        lines.push(format!("{}{}", nav_log::PREFIX, nav_drift::cross_track::line(&along, &across)));
        lines.push(format!("{}{}", nav_log::PREFIX, precise::counts::line()));
        // [patch 205] The worlds' empty-clip reload reads (`guns::reload_clip_s`): by the reload's own pick, and how many of
        // them the magazine would have read otherwise (after the seat).
        let [picked, differed, unpicked] = guns::reload_picks::take();
        lines.push(format!(
            "{}empty-clip reload reads since the last match end (every match on this server): by the world's pick {picked}, of them unlike the magazine's {differed}, no pick yet {unpicked}",
            nav_log::PREFIX
        ));
        // [patch 143] The bots' keep-off from enemy carriers' strikes (`carrier_strike.rs`).
        let mut keep = carrier_strike::KeepCounts::default();
        for bot in self.bots.iter().flatten() {
            keep.add(&bot.carrier_keep);
        }
        lines.push(format!("{}{}", nav_log::PREFIX, keep.line()));
        let split = nav_drift::cross_track::take_split();
        lines.extend(nav_drift::cross_track::split_lines(&split).into_iter().map(|line| format!("{}{line}", nav_log::PREFIX)));
        // [A388 step 2b] The lip guard's forecasts this match: asked anew, and the same ask's answer used again.
        let (asked, reused) = self.bots.iter().flatten().fold((0u64, 0u64), |(a, r), bot| (a + u64::from(bot.lip_memo.asked), r + u64::from(bot.lip_memo.reused)));
        lines.push(format!("{}lip guard forecasts this match: asked {asked}, the same ask's answer used again {reused}", nav_log::PREFIX));
        // [M2] The replacement key sets the lip guard did not play again within one ask.
        lines.push(format!(
            "{}lip guard key sets not played again within an ask since the last match end (every match on this server): {}",
            nav_log::PREFIX,
            drive::lip_repeats::take()
        ));
        // [crossing prewarm] The routed crossings' entry searches asked in play, and of them searched then (not made at load).
        // [core ways] The energy cores' ways in: made at load, asks in play and what answered them, the ways dropped as the live
        // fields of their box changed, the searches in play, sliced and begun again, and the polls their askers waited.
        let ways = self.memo.zone_way_counts();
        lines.push(format!(
            "{}core ways in this match: made at load {} in {:.1} ms; asked in play {}, kept answers {}, dropped as the live fields in their box changed {}, searched in play {}, over more than one poll {} in {} runs, begun again as the fields changed {}, polls the askers waited {} (the longest {})",
            nav_log::PREFIX,
            ways.prewarmed,
            ways.prewarm_ms,
            ways.asks,
            ways.kept_answers,
            ways.dropped,
            ways.searches,
            ways.sliced,
            ways.runs,
            ways.restarts,
            ways.waited_polls,
            ways.longest_wait
        ));
        let (entry_asks, entry_searches) = self.memo.entry_counts();
        lines.push(format!(
            "{}crossing entries this match: asked in play {entry_asks}, searched then {entry_searches} (the rest made at map load)",
            nav_log::PREFIX
        ));
        // [entry slices] The asks another armour's way answered (searches the bound cut), the searches run over more than one poll
        // and their runs, those dropped as the zones changed under them, and the polls their askers waited for an answer.
        let slices = self.memo.slice_counts();
        lines.push(format!(
            "{}crossing entry slices this match: searches cut by the bound {}, searches over more than one poll {} in {} runs, dropped as the zones changed {}, polls the askers waited {} (the longest {})",
            nav_log::PREFIX,
            slices.bound,
            slices.sliced,
            slices.runs,
            slices.restarts,
            slices.waited_polls,
            slices.longest_wait
        ));
        // [entry steps] The entry searches (at load and in play) walked on another armour's kept steps, and the steps made anew.
        let (steps_reused, steps_made) = plays::memo::entry_steps_counts::take();
        lines.push(format!(
            "{}crossing entry searches since the last match end (every match on this server): on kept steps {steps_reused}, steps made {steps_made}",
            nav_log::PREFIX
        ));
        // [bot CPU] The lip guard forecasts' sweeps remembered (`body::stays_up`; cleared when the thread's last match with bots ends).
        let memo = mapdata::controller::sweep_memo::take_counts();
        lines.push(format!(
            "{}sweep memo since the last match end (every match on this server): asked {}, remembered {}, generations turned {}, most entries {} ({:.1} MB at {} bytes an entry)",
            nav_log::PREFIX,
            memo.asked,
            memo.remembered,
            memo.turned,
            memo.most,
            memo.most as f64 * mapdata::controller::sweep_memo::entry_bytes() as f64 * 8.0 / 7.0 / 1e6,
            mapdata::controller::sweep_memo::entry_bytes()
        ));
        // [bot CPU] The sweeps' casts not run under a kept contact at fraction 0 their contact could not replace.
        let (tri_skips, prim_skips) = mapdata::controller::take_zero_tie_skips();
        lines.push(format!(
            "{}sweep casts skipped under a kept contact at fraction 0 since the last match end (every sweep on this server, grid builds too): triangles {tri_skips}, primitives {prim_skips}",
            nav_log::PREFIX
        ));
        // [fine any] The plays' fine-spot checks that stopped at their first spot.
        let [cut, hold, peek] = plays::goals::fine_any::take();
        lines.push(format!(
            "{}fine-spot checks stopped at their first spot since the last match end (every match on this server): Cut {} ({} found one), HoldExit {} ({}), Crossfire peek spots {} ({})",
            nav_log::PREFIX,
            cut.0,
            cut.1,
            hold.0,
            hold.1,
            peek.0,
            peek.1
        ));
        // [lip fixpoint] The lip guard's stop forecasts ended at their body's fixpoint, and the steps skipped.
        let (fixpoints, skipped) = body::lip_fixpoint::take();
        lines.push(format!(
            "{}lip guard forecasts ended at their fixpoint since the last match end (every match on this server): {fixpoints}, {skipped} steps skipped",
            nav_log::PREFIX
        ));
        // [A388 (e) gap 16] The reckoning's steps the client's legs crouched (both broken, the key up).
        lines.push(format!(
            "{}kept controller steps crouched by both legs broken with the crouch key up since the last match end (every match on this server): {}",
            nav_log::PREFIX,
            body::kept_clock::take_legs_crouched()
        ));
        // [A388 (e) gap 18] The worlds a carrier's computed level gave the body's speed level, and the battery's term read.
        lines.push(format!(
            "{}carrier levels applied since the last match end (every match on this server): {} worlds; the battery's term {}",
            nav_log::PREFIX,
            body::carrier_levels::take(),
            survarium::v026g::bot_skills::carried_battery_term().map_or_else(|| "not in the data".to_string(), |term| format!("{term:+.3}"))
        ));
        // [A386] The flown riser presses held back as off their flown window.
        let [height, side, turn, lead] = drive::riser_window::take();
        lines.push(format!(
            "{}flown riser presses held off their window since the last match end (every match on this server): height {height}, line {side}, heading {turn}, lead {lead}",
            nav_log::PREFIX
        ));
        // [A388 step 2b] The lip guard's forecasts the margin point's walker-ground test alone called off, and the margin points it
        // could not test (no client walker on the grid).
        let (walk_offs, no_walker, refused) = body::margin_walk_offs::take();
        lines.push(format!(
            "{}lip guard forecasts called off by the margin point's walker-ground test alone since the last match end (every match on this server): {walk_offs}; margin points not tested for a grid with no client walker: {no_walker}; walk-offs the client's body at rest refused: {refused}",
            nav_log::PREFIX
        ));
        let (rests, rest_us, rest_max_us) = body::margin_walk_offs::take_rests();
        let rest_hits = body::margin_walk_offs::take_rest_hits();
        let rest_held = body::margin_walk_offs::take_rest_held();
        lines.push(format!(
            "{}lip guard client rests at margin points since the last match end (every match on this server): {rests} made, {rest_us:.0} µs in all ({:.1} µs each, the longest {rest_max_us:.1} µs); {rest_hits} answered from the cache; {rest_held} ended early, held still off the ground",
            nav_log::PREFIX,
            rest_us / rests.max(1) as f64
        ));
        let (from_client, from_view) = drive::lip_client::take();
        lines.push(format!(
            "{}lip guard forecasts since the last match end (every match on this server): from the client's reckoned body {from_client}, from the view (no client body) {from_view}",
            nav_log::PREFIX
        ));
        // [Gap 10] The reckoned jumps the worlds' selectors refused, and the worlds in a jump the reckoning had none of.
        let (dropped, unseen, started, clips, changed) = jump_arc::world_jumps::take();
        lines.push(format!(
            "{}world jumps since the last match end (every match on this server): {dropped} reckoned jumps dropped (the selector out of the jump a tick after the press), {unseen} worlds before a jump's landing with none reckoned ({started} started from the press), {clips} reckoned jumps on the world's clip ({changed} differing from the keys')",
            nav_log::PREFIX
        ));
        // [Gap 5] The hands' sprint refusals the worlds showed, held to the next world.
        let ([busy, melee, aim], changed) = sprint_gates::world_refusals::take();
        lines.push(format!(
            "{}world sprint refusals since the last match end (every match on this server): gun busy {busy}, melee {melee}, aim not down {aim}; {changed} changed a reckoned body's gates",
            nav_log::PREFIX
        ));
        // [register #24] The worlds that showed the aim refused (AIM held, the gun not aimed), held to the next world.
        let (refused, changed) = sprint_gates::world_aim_refusals::take();
        lines.push(format!(
            "{}world aim refusals since the last match end (every match on this server): {refused} worlds with AIM held and the gun not aimed; {changed} changed a reckoned body's aimed class",
            nav_log::PREFIX
        ));
        // [F42] The reckoned steps of bodies with both legs broken by their crouch selector state.
        // [pull unknown] The legs routes kept straight with no walk test, and what their tests said (`path::unverified`).
        let [kept, walked, ahead, on_leg, passed] = path::unverified::take();
        lines.push(format!(
            "{}unverified pulled legs since the last match end (every match on this server): kept {kept}, walked {walked}, failed ahead {ahead}, failed with the body on them {on_leg}, passed untested {passed}",
            nav_log::PREFIX
        ));
        // [pull unknown] The legs carried into routes made from others, and those a splice replaced (`path::unverified::take_carried`).
        let [gates, splice, jump_stand, cut] = path::unverified::take_carried();
        lines.push(format!(
            "{}unverified legs carried into routes made from others since the last match end (every match on this server): through door gates {gates}, through splices (threat detours, relays) {splice}, through a jump or a stand {jump_stand}; cut with a spliced stretch {cut}",
            nav_log::PREFIX
        ));
        // [pull unknown] The failing ones laid again in place from their floors, and those that could not be (cut or ended).
        let [relaid_ahead, relaid_under, relay_none] = path::unverified::take_relays();
        lines.push(format!(
            "{}failing unverified legs laid again in place since the last match end (every match on this server): ahead {relaid_ahead}, under the body {relaid_under}, none (cut or ended) {relay_none}",
            nav_log::PREFIX
        ));
        // [keys] The walk keys' and the crouch key's changes by the stage that made them (`key_sources`).
        lines.extend(key_sources::lines().into_iter().map(|line| format!("{}{line}", nav_log::PREFIX)));
        let (steady, unparks) = drive::steady_creeps::take();
        lines.push(format!(
            "{}steady creep ticks since the last match end (every match on this server): {steady}, of them {unparks} letting the move go to leave on site",
            nav_log::PREFIX
        ));
        let (on_site, run, unknown, worlds, stagger, said) = body::creep_steps::take();
        lines.push(format!(
            "{}both-legs-broken steps reckoned since the last match end (every match on this server): {on_site} on site, {run} crouch run, {unknown} state not known; {worlds} worlds said the state; {stagger} stagger events seen (any body)",
            nav_log::PREFIX
        ));
        // [F42] How often an event the reckoning does not see flipped the state between two worlds.
        let body::creep_steps::Said { agreed, missed_run, missed_on_site, not_reckoned } = said;
        lines.push(format!(
            "{}both-legs-broken worlds against the reckoned state at their tick since the last match end (every match on this server): {agreed} the same, {missed_run} run where it reckoned on site, {missed_on_site} on site where it reckoned the run (unseen events), {not_reckoned} with no reckoned state there",
            nav_log::PREFIX
        ));
        // [A388 (e) gap 5] Every body's reloads from the worlds: the reckoned sights and sprint refused to the clip's end.
        let (read, changed, not_read, tube) = sprint_gates::world_reloads::take();
        lines.push(format!(
            "{}world reloads since the last match end (every match on this server): {read} with the clip's end read, {changed} of them changed a reckoned body's gates, {not_read} with no end read, {tube} worlds in a tube's loop (held to the next world)",
            nav_log::PREFIX
        ));
        // [A388] The kept controllers' CPU: their steps on this server since the last match's end (every match on it), and the
        // time a step took.
        let reckoning = body::kept_clock::take(body::kept_clock::Of::Reckoning);
        let forecast = body::kept_clock::take(body::kept_clock::Of::Forecast);
        // [press forecast] Its ground chains and flights (`body::press_forecast`), last on the line so the parts before keep their place.
        let press = body::kept_clock::take(body::kept_clock::Of::Press);
        let (steps, ns) = (reckoning.steps, reckoning.ns);
        let (forecast_steps, forecast_ns) = (forecast.steps, forecast.ns);
        let (press_steps, press_ns) = (press.steps, press.ns);
        let (chains, flights) = motor::press_casts::take_match();
        let (left, ground, held) = body::kept_edges::take();
        lines.push(format!(
            "{}kept controller steps since the last match end (every match on this server): the reckoning's {steps}, {} ns a step, {:.1} ms in all; the lip guard forecast's {forecast_steps}, {} ns a step, {:.1} ms in all; the reckoning's off the ground {}: left the floor {left}, the walker's ground under the feet {ground}, no floor under them {held}; the press forecast's {press_steps}, {} ns a step, {:.1} ms in all, in {chains} chains and {flights} flights; controllers made anew (no kept one at the feet): the reckoning's {}, the lip guard forecast's {}, the press forecast's {}",
            nav_log::PREFIX,
            ns.checked_div(steps).unwrap_or(0),
            ns as f64 / 1e6,
            forecast_ns.checked_div(forecast_steps).unwrap_or(0),
            forecast_ns as f64 / 1e6,
            left + ground + held,
            press_ns.checked_div(press_steps).unwrap_or(0),
            press_ns as f64 / 1e6,
            reckoning.anew,
            forecast.anew,
            press.anew,
        ));
        // [take-off rest] The rests brought onto a jump link's take-off before their ask, and the presses from there.
        lines.push(format!("{}{}", nav_log::PREFIX, motor::takeoff_rests::take_match_line()));
        // [CPU] In the bench: the same steps on the thread's CPU (`cpu_time`: without the time the thread waited for a core, which
        // the wall time above counts on a loaded machine).
        #[cfg(test)]
        lines.push(format!(
            "{}kept controller steps on the thread's CPU since the last match end (every match on this server): the reckoning's {:.1} ms, {} ns a step; the lip guard forecast's {:.1} ms, {} ns a step; the press forecast's {:.1} ms, {} ns a step",
            nav_log::PREFIX,
            reckoning.cpu_ns as f64 / 1e6,
            reckoning.cpu_ns.checked_div(reckoning.steps).unwrap_or(0),
            forecast.cpu_ns as f64 / 1e6,
            forecast.cpu_ns.checked_div(forecast.steps).unwrap_or(0),
            press.cpu_ns as f64 / 1e6,
            press.cpu_ns.checked_div(press.steps).unwrap_or(0),
        ));
        // [A388 step 3] The reckoning's jump presses by what flew them, and how the client's flights ended.
        let [short, sprint, not_forward, landed, falling] = body::flown_jumps::take();
        lines.push(format!(
            "{}reckoned jumps since the last match end (every match on this server): flown by the client's jump {} (short {short}, sprint {sprint}), on the clip with a side or back key {not_forward}; flights ended on the ground {landed}, falling on {falling}",
            nav_log::PREFIX,
            short + sprint
        ));
        // [landing walk] The walk after the client's flights' landings: resumed from the jump's own travel, against the blend speed
        // the keys held through the flight had reached.
        let [(rn, rb, rt), (pn, pb, pt)] = body::flown_jumps::take_landing_walk();
        lines.push(format!(
            "{}walk after flown landings since the last match end (every match on this server): the reckoning's {rn} (from the jump's travel {rt:.2} m/s, not the blend's {rb:.2} m/s, means), the press forecast's {pn} ({pt:.2} m/s, not {pb:.2} m/s)",
            nav_log::PREFIX,
        ));
        lines
    }

    /// A285: `index`'s falls and route jumps since the last poll, as its notes (`nav_log.rs`). Called by [`Self::poll`] and the
    /// bench's own poll.
    pub(crate) fn nav_notes(&mut self, index: usize, notes: &mut Vec<Note>) {
        if let Some(bot) = self.bots[index].as_mut() {
            for (time, text, kind) in bot.nav_log.take() {
                notes.push(match kind {
                    NoteKind::Log => nav_log::note(bot.place, time, text),
                    // [S3] The few nav lines without `nav: ` (`NavLog::push_as`): hashed as before.
                    NoteKind::Decision => Note::decision(bot.place, time, text),
                });
            }
        }
    }

    /// The note of `index`'s walk over a zone's floors, if its tick began or ended one (said once, at the change).
    pub(crate) fn zone_walk_note(&mut self, index: usize, now: u32, notes: &mut Vec<Note>) {
        if let Some(bot) = self.bots[index].as_mut()
            && let Some(text) = bot.zone_note.take()
        {
            bot.note(notes, now, text);
        }
    }

    /// [sliced load] The tactics the clock and the worlds reach: the bots', or the map's while its load runs.
    pub(crate) fn clocked_tactics(&mut self) -> Option<&mut Tactics> {
        self.tactics.as_mut().or(self.loading.as_mut().map(|l| &mut l.tactics))
    }

    /// A trusted world's objects section: the anomalies' states put right.
    /// Returns (cores read, cores missed).
    pub fn anomalies_from_world(&mut self, objects: &[u8], time: u32) -> (usize, usize) {
        // What the simulation said of the cores' artefacts, to count against the world
        // (`artefact_know`; none while it is off).
        let predicted = self.features.artefacts.as_ref().and_then(|_| {
            let anomalies = self.tactics.as_ref().or(self.loading.as_ref().map(|l| &l.tactics))?.hazards.anomalies()?;
            Some(artefact_know::ArtefactKnow::predicted(anomalies))
        });
        let mut synced: Vec<usize> = Vec::new();
        let read = self.clocked_tactics().map_or((0, 0), |tactics| {
            let report = tactics.hazards.sync_from_world(objects, time);
            synced = report.synced.iter().map(|s| s.core).collect();
            (report.synced.len(), report.missed.len())
        });
        if let (Some(predicted), Some(know), Some(anomalies)) = (
            predicted,
            self.features.artefacts.as_mut(),
            self.tactics.as_ref().or(self.loading.as_ref().map(|l| &l.tactics)).and_then(|t| t.hazards.anomalies()),
        ) {
            know.observe(&predicted, anomalies, &synced, time);
        }
        // The same world, as the live zones (the timed cores' states).
        self.fields_from_world(time);
        read
    }

    /// The artefact places of the map and how well the cores' artefacts are known
    /// (`tuning.hazard.artefact_know`; none while it is off or before the map is ready).
    pub fn artefact_know(&self) -> Option<&artefact_know::ArtefactKnow> {
        self.features.artefacts.as_ref()
    }

    /// The anomaly fields the cores show after a trusted world (`field_source::v1`) at match time `time`: the live
    /// zones of this match (`Tuning::live_zones`; off: nothing is read and nothing changes). Returns the fields the
    /// board holds.
    pub fn fields_from_world(&mut self, time: u32) -> usize {
        self.clocked_tactics().map_or(0, |tactics| {
            let fields = tactics
                .hazards
                .anomalies()
                .map(|anomalies| field_source::v1(anomalies, &tactics.world.map))
                .unwrap_or_default();
            tactics.hazards.set_fields(&fields, &tactics.world.grid, time);
            tactics.hazards.live.fields().len()
        })
    }

    /// The bench's source (`standin_fields`): the fields of a world as the generator lists them, with no world bytes.
    #[cfg(test)]
    pub fn fields_given(&mut self, fields: &[live_zones::WorldField], time: u32) -> usize {
        self.clocked_tactics().map_or(0, |tactics| {
            tactics.hazards.set_fields(fields, &tactics.world.grid, time);
            tactics.hazards.live.fields().len()
        })
    }

    /// The launched grenades of a trusted world's objects section (`match_msgs::grenades`): each smoke cloud whose
    /// grenade it shows is put where the grenade really is ([`view::Tracker::grenade_bodies`]). Returns how many it
    /// held.
    pub fn grenades_from_world(&mut self, objects: &[u8], time: u32) -> usize {
        let found = survarium::v026g::match_msgs::grenades::find(objects, time);
        if !found.is_empty() {
            let world = self.tactics.as_ref().map(|t| t.world.clone());
            self.tracker.grenade_bodies(&found, world.as_deref(), time);
        }
        found.len()
    }

    /// The bench's stand-in human put a trap down (`SRP_BENCH_HUMAN_TRAPS_KNOWN=on`): his team knows it from that tick, which is more
    /// than a live team has (it learns a human mate's trap once seen, A168); the same entry a bot's release makes, confirmed by the next
    /// world that shows it.
    #[cfg(test)]
    pub(crate) fn bench_team_knows_trap(&mut self, team: u8, by: Place, at: Vec3, released: u32) {
        let (ring_m, keep_off) = (self.tuning_of(team).traps.ring_m, self.tuning_of(team).traps.keep_off);
        let state = &mut self.teams[usize::from(team)];
        state.knowledge.traps.promise(by, at, released);
        if let Some(tactics) = self.tactics.as_ref() {
            state.refresh_traps(&tactics.world.grid, ring_m, Some(keep_off));
        }
    }

    /// [G61] The bench's stand-in human at `place` put a trap down that his team is not told of (`SRP_BENCH_HUMAN_TRAPS_KNOWN=off`, the
    /// live way): he knows it, as a live player knows the trap he laid, so he keeps off it and does not take it for another's
    /// (`traps::BotState::mine`); his field is built again at once, as a bot's own release makes it at its next think.
    #[cfg(test)]
    pub(crate) fn bench_placer_knows_trap(&mut self, place: Place, at: Vec3, released: u32) {
        let Some(Some(bot)) = self.bots.get_mut(place) else {
            return;
        };
        bot.features.traps.mine.promise(place, at, released);
        let tuning = self.tunings.of(bot.team).clone();
        if let Some(tactics) = self.tactics.as_ref() {
            traps::take_fields(bot, &self.teams[usize::from(bot.team)], &tactics.world.grid, tuning.traps.ring_m, Some(tuning.traps.keep_off));
        }
    }

    /// A trusted world's objects section: the bear traps the teams' bots
    /// promised confirmed, followed and dropped (`trap_know.rs`), and newly
    /// appeared armed traps within deploy reach of a live human attributed to
    /// that human's team. Returns the traps the world shows (0 while no bot or
    /// human trap tracking is active).
    pub fn traps_from_world(&mut self, objects: &[u8], time: u32) -> usize {
        let own = self.teams.iter().any(|team| !team.knowledge.traps.all().is_empty());
        // [G61] A bot that put down traps only it knows (the bench's stand-in human).
        let mine = self.bots.iter().flatten().any(|bot| !bot.features.traps.mine.all().is_empty());
        let found = survarium::v026g::match_msgs::traps::find(objects, time);
        let human_armed = self.tracker.has_humans() && found.iter().any(|t| t.state == TrapState::Armed);
        // Save the previous world's armed positions before `log_went_off` updates `trap_log.armed`,
        // so only newly appeared armed traps are candidates for human placer attribution.
        let prev_armed = if human_armed {
            self.features.trap_log.armed.clone()
        } else {
            Vec::new()
        };
        // [A302] For the match log, whatever the tuning, before the teams drop what went off.
        self.log_went_off(&found, time);
        self.hear_snaps(&found, time);
        // The armed traps of the world, for the bots' notice.
        let armed = Arc::new(trap_react::armed_of(&found));
        let mut went_off: Vec<(u8, Vec3)> = Vec::new();
        let match_m = 2.0 * trap_know::DEPLOY_M;
        let rings = [
            (self.tuning_of(0).traps.ring_m, Some(self.tuning_of(0).traps.keep_off)),
            (self.tuning_of(1).traps.ring_m, Some(self.tuning_of(1).traps.keep_off)),
        ];
        for (team, state) in self.teams.iter_mut().enumerate() {
            if own {
                let fired = state.knowledge.traps.sync(time, &found, match_m);
                went_off.extend(fired.into_iter().map(|at| (team as u8, at)));
                if let Some(tactics) = self.tactics.as_ref() {
                    state.refresh_traps(&tactics.world.grid, rings[team & 1].0, rings[team & 1].1);
                }
            }
            state.features.traps.world_traps = armed.clone();
        }
        // [#2081] Every bot's guard takes a promised trap's real place from the world at once (`traps::guard_discs`).
        let standing: Arc<Vec<Vec3>> = Arc::new(
            found.iter().filter(|t| t.state == TrapState::Armed).map(|t| Vec3::from_array(t.position)).collect(),
        );
        for bot in self.bots.iter_mut().flatten() {
            bot.features.traps.world_armed = standing.clone();
        }
        // [G61] The traps only their placer knows, followed as the team's are; what became of them is the bench's to count (no own-trap
        // count: they are not the bots').
        if mine {
            for bot in self.bots.iter_mut().flatten().filter(|bot| !bot.features.traps.mine.all().is_empty()) {
                bot.features.traps.mine.sync(time, &found, match_m);
            }
        }
        // Attribute newly appeared armed traps not promised by any bot to a nearby alive human's team
        // so allied bots avoid them without treating their human teammate's bear trap as an enemy trap.
        if human_armed {
            /// Same-trap distance threshold matching `trap_know::SAME_M`.
            const SAME_TRAP_M: f32 = 0.3;
            /// Maximum age of a newly appeared trap in a world (covers 1-5 s world intervals).
            const NEW_TRAP_MAX_AGE_MS: u32 = 6_000;
            let mut attributed = [false; 2];
            for trap in found.iter().filter(|t| t.state == TrapState::Armed) {
                let at = Vec3::from_array(trap.position);
                if time.saturating_sub(trap.placed_ms) > NEW_TRAP_MAX_AGE_MS {
                    continue;
                }
                if prev_armed.iter().any(|p| p.distance_xz(at) < SAME_TRAP_M && (p.y - at.y).abs() < 1.5) {
                    continue;
                }
                let known_team = self.teams.iter().any(|team| {
                    team.knowledge
                        .traps
                        .all()
                        .iter()
                        .any(|k| k.placed_ms == trap.placed_ms && k.at.distance_xz(at) < SAME_TRAP_M)
                });
                let known_mine = self.bots.iter().flatten().any(|bot| {
                    bot.features
                        .traps
                        .mine
                        .all()
                        .iter()
                        .any(|k| k.placed_ms == trap.placed_ms && k.at.distance_xz(at) < SAME_TRAP_M)
                });
                if known_team || known_mine {
                    continue;
                }
                if let Some((placer, team)) = self.tracker.nearest_human(at, trap_know::DEPLOY_M) {
                    let slot = usize::from(team & 1);
                    self.teams[slot].knowledge.traps.promise(placer, at, trap.placed_ms);
                    attributed[slot] = true;
                    log::debug!(
                        "traps: attributed human bear trap at ({:.1}, {:.1}, {:.1}) (placed {} ms) to player {placer} (team {team})",
                        at.x, at.y, at.z, trap.placed_ms
                    );
                }
            }
            for (team, did) in attributed.into_iter().enumerate() {
                if !did {
                    continue;
                }
                let state = &mut self.teams[team];
                let _ = state.knowledge.traps.sync(time, &found, match_m);
                if let Some(tactics) = self.tactics.as_ref() {
                    state.refresh_traps(&tactics.world.grid, rings[team].0, rings[team].1);
                }
            }
        }
        if !went_off.is_empty() {
            self.count_own_traps(time, &went_off);
        }
        found.len()
    }

    /// A trap the last world showed armed that this one shows fired went off
    /// under the body nearest it: a sound of that body, heard like its steps
    /// (`SoundKind::Trap`, `traps.react.hear`). A disarmed trap makes none.
    fn hear_snaps(&mut self, found: &[PlacedTrap], time: u32) {
        let at = |trap: &PlacedTrap| Vec3::new(trap.position[0], trap.position[1], trap.position[2]);
        let near = self.tunings.match_wide().traps.react.snap_near_m;
        for fired in found.iter().filter(|trap| trap.state == TrapState::Fired) {
            let spot = at(fired);
            if !self.features.snaps.armed.iter().any(|armed| armed.distance_xz(spot) < trap_know::MATCH_M)
            {
                continue;
            }
            if let Some(victim) = self.tracker.nearest_body(spot, near) {
                self.tracker.snap(victim, spot, time);
                self.features.snaps.heard += 1;
            }
        }
        self.features.snaps.armed = found
            .iter()
            .filter(|trap| trap.state == TrapState::Armed)
            .map(at)
            .collect();
    }

    /// [A302] A trap the last world showed armed that this one shows fired: kept for the match log with the body nearest it and,
    /// if a team of bots knows it, whose it was. No bot reads it.
    fn log_went_off(&mut self, found: &[PlacedTrap], time: u32) {
        let at = |trap: &PlacedTrap| Vec3::new(trap.position[0], trap.position[1], trap.position[2]);
        let mut went_off = Vec::new();
        for fired in found.iter().filter(|trap| trap.state == TrapState::Fired) {
            let spot = at(fired);
            if !self.features.trap_log.armed.iter().any(|armed| armed.distance_xz(spot) < trap_know::MATCH_M) {
                continue;
            }
            let by = self.teams.iter().enumerate().find_map(|(team, state)| {
                state
                    .knowledge
                    .traps
                    .all()
                    .iter()
                    .find(|known| known.at.distance_xz(spot) < trap_know::MATCH_M)
                    .map(|known| (team as u8, known.by))
            });
            went_off.push(trap_know::WentOff {
                time,
                at: spot,
                placed_ms: fired.placed_ms,
                under: self.tracker.nearest_body(spot, 3.0),
                by,
            });
        }
        let log = &mut self.features.trap_log;
        log.went_off.extend(went_off);
        log.armed = found.iter().filter(|trap| trap.state == TrapState::Armed).map(at).collect();
    }

    /// [A302] The traps that went off since the last call, for the match log.
    pub fn take_traps_went_off(&mut self) -> Vec<trap_know::WentOff> {
        std::mem::take(&mut self.features.trap_log.went_off)
    }

    /// Snaps given to the bots' ears, for the bench.
    pub fn snaps_heard(&self) -> u32 {
        self.features.snaps.heard
    }

    /// A team's trap went off: counted, and whether the body it caught is of the team: the alive body nearest it within the
    /// sensor's reach ([`traps::OWN_TRAP_CONTACT_M`], 0.67 m: the sensor's radius, the capsule's and the move margin; `booby_trap_core::on_enter`
    /// 0x304BD0 sets it off on the nearest body in the sensor, any team) as the world shows it. [#2081] Was any broken-legged body
    /// of the team within 8 m, which counted a mate hit in the legs near an enemy's catch.
    fn count_own_traps(&mut self, time: u32, went_off: &[(u8, Vec3)]) {
        let world = self.tactics.as_ref().map(|t| t.world.clone());
        let clock = Clock {
            clock: time,
            time_left_s: 0.0,
            total_s: 0.0,
            playing: true,
        };
        let view = self
            .tracker
            .view(&clock, &self.tunings.match_wide().kin, world.as_deref());
        for &(team, at) in went_off {
            self.features.own_traps.fired += 1;
            let caught = self
                .tracker
                .nearest_body(at, traps::OWN_TRAP_CONTACT_M)
                .and_then(|p| view.place(p))
                .is_some_and(|p| p.team == team);
            self.features.own_traps.own_team_caught += u32::from(caught);
            // [A309] The bench's line per trap of the bots that went off: whose, who stood nearest it (the catch), how long after
            // its press.
            #[cfg(test)]
            {
                let by = self.teams[usize::from(team)].knowledge.traps.all().iter().find(|known| known.at.distance_xz(at) < 1.0).map(|known| known.by);
                let pressed = by
                    .and_then(|by| self.bots.iter().flatten().find(|b| b.place == by))
                    .and_then(|b| b.features.traps.pressed)
                    .filter(|(landed, _, _)| landed.distance_xz(at) < 1.0)
                    .map(|(_, _, when)| time.saturating_sub(when) as f32 / 1000.0);
                let under = self.tracker.nearest_body(at, traps::OWN_TRAP_CONTACT_M);
                let who = match (under, by) {
                    (None, _) => "nobody".to_string(),
                    (Some(p), Some(b)) if p == b => "placer".to_string(),
                    (Some(p), _) => match self.bots.get(p).and_then(|b| b.as_ref()) {
                        Some(b) if b.team == team => "mate".to_string(),
                        Some(_) => "enemy".to_string(),
                        None => format!("player {p} (not a bot)"),
                    },
                };
                eprintln!(
                    "  trap went off: team {team} at ({:.1}, {:.1}) t {time} placer {} under {who} {} after the press",
                    at.x,
                    at.z,
                    by.map_or("unknown".to_string(), |b| b.to_string()),
                    pressed.map_or("unknown".to_string(), |s| format!("{s:.1} s")),
                );
            }
            // [A292] The bench's line per own-team catch: who, how long after the press, and the catcher's heading against the
            // placer's at the press (0 deg: the same way on, 180: coming back).
            #[cfg(test)]
            for bot in self.bots.iter().flatten().filter(|bot| bot.team == team && bot.hurt.leg_broken) {
                let Some(me) = view.place(bot.place).filter(|p| p.feet.distance_xz(at) <= trap_know::CAUGHT_NEAR_M) else {
                    continue;
                };
                let by = self.teams[usize::from(team)].knowledge.traps.all().iter().find(|known| known.at.distance_xz(at) < 1.0).map(|known| known.by);
                let press = by.and_then(|by| self.bots.iter().flatten().find(|b| b.place == by)).and_then(|b| b.features.traps.pressed).filter(|(landed, _, _)| landed.distance_xz(at) < 1.0);
                let who = if by == Some(bot.place) { "placer" } else { "mate" };
                let (after, heading) = match press {
                    Some((_, v, when)) => {
                        let (a, b) = (me.velocity, v);
                        let n = (a[0].hypot(a[1]) * b[0].hypot(b[1])).max(1e-6);
                        let deg = ((a[0] * b[0] + a[1] * b[1]) / n).clamp(-1.0, 1.0).acos().to_degrees();
                        let moving = a[0].hypot(a[1]) > 0.5 && b[0].hypot(b[1]) > 0.5;
                        (format!("{:.1} s", time.saturating_sub(when) as f32 / 1000.0), if moving { format!("{deg:.0} deg") } else { "none (standing)".into() })
                    }
                    None => ("unknown".into(), "unknown".into()),
                };
                // [A309] What moved it: its last order to the legs, whether it had a route, and its own fresh-trap guard.
                let go = match bot.intent.go {
                    plays::Go::Stay => "stay".to_string(),
                    plays::Go::To { at: to, .. } => format!("to {:.1} m off (target {:.1} m from the trap)", to.distance_xz(me.feet), to.distance_xz(at)),
                };
                // [#2081 FIX 1] The team's known traps within 3 m of the one that fired: promised or confirmed, and how far off.
                let known_near: Vec<String> = self.teams[usize::from(team)]
                    .knowledge
                    .traps
                    .all()
                    .iter()
                    .filter(|k| k.at.distance_xz(at) < 3.0)
                    .map(|k| format!("{:?} {:.2} m", k.phase, k.at.distance_xz(at)))
                    .collect();
                eprintln!("  trap own catch known: [{}]", known_near.join("; "));
                eprintln!(
                    "  trap own catch: {who}, {after} after the press, heading {heading} off the placer's at the press, speed {:.1}, play {:?}, go {go}, route {}, fresh guard {} ({} floors shut); thinks near it [{}]",
                    me.speed(),
                    bot.assignment.as_ref().map(|a| a.kind),
                    bot.route.is_some(),
                    bot.features.traps.fresh.is_some(),
                    bot.features.traps.fresh_shut.len(),
                    traps::NearMove::line(&bot.features.traps.near_moves, time)
                );
            }
            #[cfg(test)]
            for bot in self.bots.iter().flatten().filter(|bot| bot.team == team && bot.hurt.leg_broken) {
                if view
                    .place(bot.place)
                    .is_some_and(|p| p.feet.distance_xz(at) <= trap_know::CAUGHT_NEAR_M)
                    && bot.features.traps.near.is_some_and(|(trap, _, _)| trap.distance_xz(at) < 1.0)
                {
                    let placer = self.teams[usize::from(team)]
                        .knowledge
                        .traps
                        .all()
                        .iter()
                        .any(|known| known.at.distance_xz(at) < 1.0 && known.by == bot.place);
                    traps::passes::caught(bot, at, placer, view.place(bot.place).map_or(at, |p| p.feet));
                }
            }
        }
    }

    /// How the teams' own traps went off (`trap_know.rs`).
    pub fn own_trap_counts(&self) -> trap_know::OwnTrapCounts {
        self.features.own_traps
    }

    /// Whether the other team's bodies all count as humans for `team`'s lanes (the bench's model; never in the game).
    pub(crate) fn bench_enemy_human_lanes(&self, team: u8) -> bool {
        #[cfg(test)]
        {
            self.bench_enemy_lanes.applies_to(team)
        }
        #[cfg(not(test))]
        {
            let _ = team;
            false
        }
    }

    /// What the bots' habit did, over all the bots and lives: traps placed, lives ended while placing
    /// (`traps.rs`).
    pub fn place_counts(&self) -> traps::PlaceCounts {
        let mut sum = traps::PlaceCounts::default();
        for bot in self.bots.iter().flatten() {
            sum.add(&bot.features.traps.habit.counts());
        }
        sum
    }

    /// The counts of the bots' notice of traps and passes by them, over all
    /// the bots (`trap_react.rs`).
    pub fn react_counts(&self) -> trap_react::ReactCounts {
        let mut sum = trap_react::ReactCounts::default();
        for bot in self.bots.iter().flatten() {
            sum.add(&bot.features.traps.react.counts());
        }
        sum
    }

    /// What the game data's weapon class changes for the bots now holding a
    /// weapon ([`ClassCounts`]): the same count with the switch off or on.
    pub fn class_counts(&self) -> guns::ClassCounts {
        let mut counts = guns::ClassCounts::default();
        for bot in self.bots.iter().flatten() {
            let Some(arms) = bot.reflex.arms() else {
                continue;
            };
            let weapons = &self.features.weapons;
            let tuning = self.tunings.of(bot.team);
            let kind = |by_data| bot.weapon_by(weapons, tuning, by_data);
            counts.add(arms.primary.0, kind(false) != kind(true));
        }
        counts
    }

    /// What the weapon mods did to the bots' reloads, over all the bots and
    /// lives (`guns.rs`), and which bots now hold a modded weapon, by what is
    /// modded and whether past what a player can have.
    pub fn mod_counts(&self) -> (guns::ModCounts, guns::HeldMods) {
        let mut sum = guns::ModCounts::default();
        let mut held = guns::HeldMods::default();
        for bot in self.bots.iter().flatten() {
            sum.add(&bot.features.weapon_mods.0);
            sum.add(&bot.reflex.mod_counts());
            if let Some(arms) = bot.reflex.arms() {
                held.add(arms.primary.0);
            }
        }
        (sum, held)
    }

    /// The inputs due with the clock at `clock`.
    /// What each bot's kit can throw now, told to its reflex: the frags it holds (`CombatTuning::grenade_kit_cap`) and the
    /// quick-use key of its smoke (`smoke`). At the start of every poll (`poll`, and the bench's `timed_poll`).
    pub(crate) fn tell_kit(&mut self) {
        for bot in self.bots.iter_mut().flatten() {
            bot.reflex.set_frags_left(self.tracker.frags_left(bot.place));
            bot.reflex.set_smoke_key(self.tracker.smoke_key(bot.place));
        }
    }

    /// [A334] The per-poll budgets a poll starts with: the pulled legs' client walks share [`path::PULL_WALK_TICKS_A_POLL`]
    /// walk ticks (the worst poll's walk work is bounded). Called by [`Self::poll`] and by the bench's timed copy of it, so
    /// the bench measures the server's budget.
    /// [entry slices] And the routed crossings' entry searches share [`plays::memo::ENTRY_POPS_A_POLL`] floor pops; the searches
    /// under way run first with them, so an answer comes in while no commander pass asks. [core ways] The energy cores' way-in
    /// searches have as many of their own ([`plays::memo::WAY_POPS_A_POLL`]), run the same way.
    pub(super) fn poll_budgets(&self) {
        mapdata::grid::controlled::set_pull_walk_budget(path::PULL_WALK_TICKS_A_POLL);
        self.memo.new_poll(self.tactics.as_ref(), plays::memo::ENTRY_POPS_A_POLL);
        self.memo.new_poll_ways(self.tactics.as_ref(), plays::memo::WAY_POPS_A_POLL);
    }

    pub fn poll(&mut self, clock: Clock) -> (Vec<Made>, Vec<Note>) {
        self.poll_lab(clock, None)
    }

    /// [`Self::poll`] of a match with its weapon lab, if it is a lab match: each bot's weapons follow the table in
    /// force at each of its ticks ([`Bot::follow_lab`]).
    pub fn poll_lab(&mut self, clock: Clock, lab: Option<&crate::v026g::weapon_lab::Lab>) -> (Vec<Made>, Vec<Note>) {
        #[cfg(test)]
        bench_work::set(bench_work::Who::Shared);
        self.poll_budgets();
        let (mut made, mut notes) = (Vec::new(), Vec::new());
        let now = clock.clock;
        if !std::mem::take(&mut self.load_stepped) {
            self.load_poll(now, &mut notes);
        }
        let world = self.tactics.as_ref().map(|t| t.world.clone());
        self.tracker.held_sounds(now, self.tunings.match_wide().sense.sprint_body_mps);
        self.tracker.note_listings(true);
        self.tell_kit();
        self.tracker.launch_grenades(now, world.as_deref());
        if let Some(tactics) = self.clocked_tactics() {
            tactics.hazards.advance(now);
        }
        let view = self
            .tracker
            .view(&clock, &self.tunings.match_wide().kin, world.as_deref());
        if self.tactics.is_some() {
            for team in 0..2u8 {
                if self.commander_due(team, &clock, &view) {
                    #[cfg(test)]
                    bench_work::set(bench_work::Who::Team(team));
                    self.commander(team, &view, &mut notes);
                    #[cfg(test)]
                    bench_work::set(bench_work::Who::Shared);
                }
            }
        }
        let mut rays = RayBudget::new(self.tunings.match_wide().think.rays_per_poll);
        rays.thinks_left = self.thinks_due(&view);
        let claims_on = [true, true];
        self.each_bot(&view, |bots, index| {
            // Before play begins: no plays, no routes, only rest.
            if clock.playing {
                bots.think(index, &view, &mut rays, &mut notes);
            }
            bots.sync_route_claim(index, now, claims_on);
            bots.ticks(index, &clock, &view, lab, &mut made);
            if let Some(bot) = bots.bots[index].as_mut()
                && let Some(text) = bot.dropped.take()
            {
                bot.note(&mut notes, now, text);
            }
            bots.zone_walk_note(index, now, &mut notes);
            bots.nav_notes(index, &mut notes);
            // A kit picked before play begins would respawn the bot where
            // it stands at once (the games' patch 31), not at its next
            // life: the bot picks once play has begun, for its next life.
            if clock.playing
                && let Some(bot) = bots.bots[index].as_mut()
                && bot.entered.is_some()
                && let Some((kit, left, other)) = bot.pick_kit()
            {
                bot.note(
                    &mut notes,
                    now,
                    format!(
                        "picks kit {} for its next life: kit {} has {left} rounds left, kit {} {other}",
                        kit + 1,
                        bot.kit + 1,
                        kit + 1
                    ),
                );
                bots.features.kit_choices.push((bot.place, kit as u8));
            }
        });
        #[cfg(test)]
        bench_work::set(bench_work::Who::Idle);
        self.polls.record(now, &rays);
        #[cfg(any(test, feature = "client-test"))]
        self.client_tests_tick(&clock, &view, &notes);
        (made, notes)
    }

    /// A poll's bots, each given to `each` in the route-search queue's order
    /// (`search::Searching`): the poll's searches and floors first, the
    /// searches under way going on, each team done once its last bot went
    /// (its rest the other's), and the searches under way going on again at
    /// the poll's end on what both teams left (`SearchQueue::Fair`). The one
    /// loop of [`Self::poll`] and of the bench's timed copy of it.
    pub(super) fn each_bot(&mut self, view: &MatchView, mut each: impl FnMut(&mut Bots, usize)) {
        let floors = self.tunings.match_wide().think.search_floors_per_poll as usize;
        self.features.searching.new_poll(floors, search::living(&self.bots, view));
        // [CPU] The bench's split of a poll (`bench_cpu`): the queue's slices. Timing only.
        #[cfg(test)]
        let queue_span = bench_cpu::Span::begin();
        self.go_on_searching();
        #[cfg(test)]
        queue_span.end(bench_cpu::Part::Queue);
        let mut to_go = [0usize; 2];
        for bot in self.bots.iter().flatten() {
            to_go[usize::from(bot.team & 1)] += 1;
        }
        for index in self.features.searching.order(&self.bots) {
            let Some(team) = self.bots[index].as_ref().map(|b| b.team) else {
                continue;
            };
            #[cfg(test)]
            bench_work::set(bench_work::Who::Team(team));
            each(self, index);
            let left = &mut to_go[usize::from(team & 1)];
            *left = left.saturating_sub(1);
            if *left == 0 {
                self.features.searching.team_done(team);
            }
        }
        #[cfg(test)]
        bench_work::set(bench_work::Who::Shared);
        if self.features.searching.goes_on_at_poll_end() {
            #[cfg(test)]
            let queue_span = bench_cpu::Span::begin();
            self.go_on_searching();
            #[cfg(test)]
            queue_span.end(bench_cpu::Part::Queue);
        }
        #[cfg(test)]
        self.features.searching.count_idle();
    }

    /// Whether `team`'s commander runs in this poll: when its time has come and play has begun; and, with `roam.fresh_claims` on, once
    /// in the start countdown, so the opening plays are chosen (and their routes drawn, each seeing the picks before it) before go,
    /// while the bots rest (no think runs before play begins).
    pub(super) fn commander_due(&mut self, team: u8, clock: &Clock, view: &MatchView) -> bool {
        if clock.clock < self.teams[usize::from(team)].next_commander {
            return false;
        }
        self.opening_pass = !clock.playing;
        if clock.playing {
            // Avoid running both teams' commanders on the exact same poll after a simultaneous
            // wake-up (`next_commander = time`) when both teams share a cadence (> 1 tick), while
            // keeping the match-start opening pass symmetric (team 1 has not run yet).
            if team == 1
                && self.teams[0].last_commander == Some(clock.clock)
                && self.teams[1].last_commander.is_some()
                && self.teams[1].commander_deferred < 2
            {
                let tick_ms = survarium::v026g::match_msgs::TICK_MS;
                let c0 = self.tuning_of(0).think.commander_ms;
                let c1 = self.tuning_of(1).think.commander_ms;
                if c0 == c1 && c0 > tick_ms {
                    let deferred_to = clock.clock.saturating_add(tick_ms);
                    self.teams[1].next_commander = deferred_to;
                    self.teams[1].commander_deferred += 1;
                    log::trace!(
                        "commander: team 1 deferred from {} ms to {} ms (team 0 ran on this tick, deferred={})",
                        clock.clock,
                        deferred_to,
                        self.teams[1].commander_deferred
                    );
                    return false;
                }
            }
            return true;
        }
        // Once, when the team's bots are in the match (alive in the view), not before.
        let opening = !self.opened[usize::from(team)]
            && self
                .bots
                .iter()
                .flatten()
                .any(|b| b.team == team && b.entered.is_some() && view.place(b.place).is_some_and(|p| p.alive));
        self.opened[usize::from(team)] |= opening;
        opening
    }

    /// A bot's drawn route is the team's to count while its run is on it, and not a moment after (`roam.fresh_claims`): the run
    /// ended for any reason (a new play, death, arrival, a replan), the claim goes in the same poll.
    fn sync_route_claim(&mut self, index: usize, now: u32, on: [bool; 2]) {
        let Some(bot) = self.bots[index].as_ref() else {
            return;
        };
        if !on.get(usize::from(bot.team)).copied().unwrap_or(false) {
            return;
        }
        let knowledge = &mut self.teams[usize::from(bot.team)].knowledge;
        match (bot.running.as_ref().and_then(Running::route_claim), bot.side) {
            (Some((route, drawn)), Some(side)) => knowledge.claim_route(bot.place, side, route, drawn, now),
            _ => knowledge.release_route(bot.place),
        }
    }

    /// The thinks that run in a poll at `view`: the bots that have entered,
    /// are alive and whose next think has come, counted before any ray is
    /// cast (`sense::fair_share`). None before play begins or the map is
    /// ready.
    pub(super) fn thinks_due(&self, view: &MatchView) -> u32 {
        if self.tactics.is_none() {
            return 0;
        }
        let due = self.bots.iter().flatten().filter(|bot| {
            bot.entered.is_some()
                && view.clock >= bot.next_think
                && view.place(bot.place).is_some_and(|p| p.alive)
        });
        due.count() as u32
    }

    /// The tuning team `team` plays by: the match's (the bench's one-sided
    /// runs give team 1 another).
    /// [A318] The bench only: the stand-in camper's place reckoned by his own kin and world (`Tracker::place_override`).
    #[cfg(test)]
    pub(crate) fn bench_pin_place(&mut self, place: Place, kin: kin::Kinematics, world: Arc<World>) {
        self.tracker.place_override = Some((place, kin, world));
    }

    fn tuning_of(&self, team: u8) -> Arc<Tuning> {
        self.tunings.of(team).clone()
    }

    /// The tuning the bot at `place` of `team` plays by: its team's, except the bench's stand-in camper, who plays by a fixed one
    /// (`BenchCamper::tuning`) so that the two runs of a head-to-head bench face the same opponent.
    #[cfg_attr(not(test), allow(unused_variables))]
    fn tuning_for(&self, place: Place, team: u8) -> Arc<Tuning> {
        #[cfg(test)]
        if let Some(camper) = self.bench_camper.as_ref().filter(|camper| camper.place() == place) {
            return camper.tuning().clone();
        }
        self.tuning_of(team)
    }

    /// The tuning of what exists once for both teams (see [`tuning::TeamTunings::match_wide`]): for the server's map
    /// build and the bench's per-poll setup, never for a decision of a bot or a team ([`Self::tuning_of`]).
    pub fn match_wide_tuning(&self) -> &Tuning {
        self.tunings.match_wide()
    }

}

/// The bench's motives of a bot's tick (`Bot::bench_why`), a mask: what
/// moved it into a zone or kept it there (tests.rs `ZoneSpell`).
#[cfg(test)]
pub(crate) mod why {
    /// Its route: a plain one, a zone's way out (`Tactics::escape`), a
    /// crossing, a ring's walk out (`crossing.rs`); none.
    pub const PLAIN: u16 = 1;
    pub const ESCAPE: u16 = 2;
    pub const CROSS: u16 = 4;
    pub const RING: u16 = 8;
    pub const NONE: u16 = 16;
    /// A crossing walked on with its goal moved.
    pub const WALK_ON: u16 = 32;
    /// The reflex's legs (a fight).
    pub const LEGS: u16 = 64;
    /// No goal, out of a zone (`zone_way_out`).
    pub const ZONE_OUT: u16 = 128;
    /// The play's own leave to be in zones (`Intent::zone_ok`).
    pub const ZONE_OK: u16 = 256;
    /// Keys in a line, no route (`Intent::straight`).
    pub const STRAIGHT: u16 = 512;
    /// A pocket's way out (`escape.rs`).
    pub const POCKET: u16 = 1024;
}

/// The goal of the crossing (or a ring's walk out) a bot's motor walks now:
/// `Bot::crossing` while it has a route. The plays' `BotFacts::crossing`:
/// a carrier's line way out yields to it (`collect.rs`). A crossing left
/// with no route (the unstick's back-off and the other places that drop the
/// route, a search that found none) holds nothing back.
fn walks_crossing(bot: &Bot) -> Option<Vec3> {
    bot.features.crossing.goal.filter(|_| bot.route.is_some())
}

impl Bot {
    /// Puts `intent` in place, made for the play it has now.
    pub(super) fn set_intent(&mut self, intent: Intent) {
        self.intent = intent;
        self.intent_for = self.plays_given;
    }

    /// Whether its intent was made for the play it has now: not when the commander has given it a play since.
    pub(super) fn intent_is_current(&self) -> bool {
        self.intent_for == self.plays_given
    }
}

/// [stale intent] The bench's counts of drive ticks run on an intent made for the play before the one the commander gave last:
/// plays given, such ticks, those of them going to a point, the route searches and routes put in place in them, the thinks
/// that put a new intent in place of such a one, and of those the ones whose goal was another (over 1 m, or stay against go).
#[cfg(test)]
pub mod intent_counts {
    use std::cell::Cell;
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

    pub const GIVEN: usize = 0;
    pub const TICKS: usize = 1;
    pub const MOVING: usize = 2;
    pub const SEARCHES: usize = 3;
    pub const ROUTES: usize = 4;
    pub const REFRESHED: usize = 5;
    pub const OTHER_GOAL: usize = 6;
    const N: usize = 7;
    // The drive holds a tick on an old intent in place (`drive_tick_inner`): `TICKS` counts those it held.
    static COUNTS: [AtomicU64; N] = [const { AtomicU64::new(0) }; N];
    thread_local! {
        static STALE: Cell<bool> = const { Cell::new(false) };
    }

    pub fn count(what: usize) {
        COUNTS[what].fetch_add(1, Relaxed);
    }

    pub fn counts() -> [u64; N] {
        std::array::from_fn(|k| COUNTS[k].load(Relaxed))
    }

    /// A drive tick begins (`stale`: its intent is not its play's) or ends (false): the searches in it are counted.
    pub fn set_stale(stale: bool) {
        STALE.with(|s| s.set(stale));
    }

    pub fn stale() -> bool {
        STALE.with(Cell::get)
    }

    pub fn line() -> String {
        let c = counts();
        format!(
            "plays given {} drive ticks on the old intent (held in place) {} of them going {} searches {} routes {} thinks refreshing it {} to another goal {}",
            c[GIVEN], c[TICKS], c[MOVING], c[SEARCHES], c[ROUTES], c[REFRESHED], c[OTHER_GOAL]
        )
    }
}

/// [A362] The bench's measure of a respawn's pause: from the world that starts a life to its first think, its first think with a
/// play, its first drive tick,
/// its first goal (a drive tick that asks for a way), its first route and its first move key, ms, in 100 ms bins up to 3 s (the
/// last bin: 3 s or more); and its drive ticks before the first route by why it had none ([`path::NoRoute`], then no goal). Live
/// (owner-5): the world to the first move key a median 1.05 s, against the owner's 0.95 s from the spawn.
#[cfg(test)]
pub mod life_start {
    use std::sync::atomic::{AtomicU64, Ordering};

    pub const BINS: usize = 31;
    /// The rows: think, play (its first think with a play), drive, goal, route, move.
    pub const ROWS: usize = 6;
    /// The why counts: the six [`super::path::NoRoute`] in order, then no goal.
    pub const WHYS: usize = 7;
    static BIN: [[AtomicU64; BINS]; ROWS] = [const { [const { AtomicU64::new(0) }; BINS] }; ROWS];
    static WHY: [AtomicU64; WHYS] = [const { AtomicU64::new(0) }; WHYS];

    #[derive(Clone, Copy, Debug)]
    pub struct Life {
        pub start: u32,
        pub think: Option<u32>,
        pub play: Option<u32>,
        pub drive: Option<u32>,
        pub goal: Option<u32>,
        pub route: Option<u32>,
        pub why: [u32; WHYS],
    }

    impl Life {
        pub fn new(start: u32) -> Self {
            Self { start, think: None, play: None, drive: None, goal: None, route: None, why: [0; WHYS] }
        }

        /// A drive tick at `now` before the life's first route: `asked` is why it had none, if it asked for a way.
        pub fn drove(&mut self, now: u32, asked: Option<super::path::NoRoute>) {
            if self.route.is_some() {
                return;
            }
            self.drive.get_or_insert(now);
            match asked {
                Some(why) => {
                    self.goal.get_or_insert(now);
                    self.why[why as usize] += 1;
                }
                None => self.why[WHYS - 1] += 1,
            }
        }
    }

    fn bin(ms: u32) -> usize {
        ((ms / 100) as usize).min(BINS - 1)
    }

    /// The life's first move key at `now`: its times and whys are counted and the life's measure ends.
    pub fn moved(life: Life, now: u32) {
        let since = |at: Option<u32>| at.map(|at| at.saturating_sub(life.start));
        let rows = [since(life.think), since(life.play), since(life.drive), since(life.goal.or(life.route)), since(life.route), Some(now.saturating_sub(life.start))];
        for (k, ms) in rows.into_iter().enumerate() {
            if let Some(ms) = ms {
                BIN[k][bin(ms)].fetch_add(1, Ordering::Relaxed);
            }
        }
        for (k, n) in life.why.iter().enumerate() {
            WHY[k].fetch_add(u64::from(*n), Ordering::Relaxed);
        }
    }

    pub fn bins() -> Vec<u64> {
        BIN.iter()
            .flat_map(|row| row.iter().map(|b| b.load(Ordering::Relaxed)))
            .chain(WHY.iter().map(|w| w.load(Ordering::Relaxed)))
            .collect()
    }

    /// The `share` quantile of one row of [`bins`], ms (the bin's upper end).
    pub fn quantile(row: &[u64], share: f64) -> Option<u32> {
        let total: u64 = row.iter().sum();
        if total == 0 {
            return None;
        }
        let mut seen = 0;
        for (k, &n) in row.iter().enumerate() {
            seen += n;
            if seen as f64 >= share * total as f64 {
                return Some(((k + 1) * 100) as u32);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod live_vision_tests {
    use super::*;

    fn objects_with_trap(at: Vec3, state: u8, placed_ms: u32) -> Vec<u8> {
        let mut b = vec![0u8; 12];
        b.push(state);
        b.extend_from_slice(&u32::MAX.to_le_bytes());
        let rows: [f32; 16] = [
            1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, at.x, at.y, at.z, 1.0,
        ];
        for f in rows {
            b.extend_from_slice(&f.to_le_bytes());
        }
        b.extend_from_slice(&0u32.to_le_bytes());
        b.extend_from_slice(&placed_ms.to_le_bytes());
        b.extend_from_slice(&[0u8; 9]);
        b
    }

    fn alive_fix(time: u32, feet: Vec3) -> body::Fix {
        body::Fix {
            time,
            alive: true,
            inserted: 10,
            feet: Some(feet),
            yaw: 0.0,
            pitch: 0.0,
            keys: 0,
            speed: Some(0.0),
            fall: None,
            controller: None,
            gates: None,
            jump: None,
            carrying: None,
        }
    }

    #[test]
    fn bots_stamina_propagates_low_stamina_to_human_tracker() {
        let tuning = Tuning::default();
        let run = |low: bool| {
            let mut bots = Bots::new(
                0x9001,
                survarium::v026g::maps::RuleMode::Batteries,
                0,
                &[0, 1],
                &[true, false],
                &[Some("flanker"), None],
                Arc::new(tuning.clone()),
                Trace::none(0),
            );
            bots.entered(1, true, 0);
            bots.stamina(1, stamina::Saved::of(1_000, if low { 0.0 } else { 100.0 }, low, 1_000, 950, 0.0));
            bots.fixed(1, alive_fix(1_000, Vec3::ZERO), Some(1.0));
            bots.tracker
                .input(1, 1_050, key::FORWARD | key::SPRINT, (0.0, 0.0), 0.0, &tuning.kin, None);
            let clock = view::Clock {
                clock: 2_550,
                time_left_s: 600.0,
                total_s: 900.0,
                playing: true,
            };
            bots.tracker.view(&clock, &tuning.kin, None).place(1).unwrap().feet.z
        };
        let sprinting_z = run(false);
        let low_z = run(true);
        assert!(
            sprinting_z > low_z + 1.0,
            "Bots::stamina should propagate human low stamina into tracker: sprinting={sprinting_z}, low={low_z}"
        );
    }

    #[test]
    fn human_teammate_bear_trap_is_attributed_to_human_team() {
        let mut bots = Bots::new(
            0x9002,
            survarium::v026g::maps::RuleMode::TeamDeathmatch,
            0,
            &[0, 0, 1],
            &[true, false, true],
            &[Some("flanker"), None, Some("flanker")],
            Arc::new(Tuning::default()),
            Trace::none(0),
        );
        // Place 1 is an alive human on team 0 at (10, 0, 10).
        bots.entered(1, true, 0);
        bots.fixed(1, alive_fix(5_000, Vec3::new(10.0, 0.0, 10.0)), Some(1.0));
        // Newly appeared armed trap 1.2 m from the human on the same floor: attributed to team 0.
        let trap_pos = Vec3::new(11.2, 0.0, 10.0);
        bots.traps_from_world(&objects_with_trap(trap_pos, 1, 4_800), 5_200);
        let team0 = bots.teams[0].knowledge.traps.all();
        assert_eq!(team0.len(), 1, "expected trap recorded on human's team: {team0:?}");
        assert_eq!((team0[0].by, team0[0].phase, team0[0].placed_ms), (1, trap_know::Phase::Armed, 4_800));
        assert!(bots.teams[1].knowledge.traps.all().is_empty(), "enemy team must not claim human's trap");

        // An armed trap far away (> DEPLOY_M) or on a different floor is NOT attributed.
        let far_pos = Vec3::new(30.0, 0.0, 10.0);
        bots.traps_from_world(&objects_with_trap(far_pos, 1, 5_500), 6_000);
        assert!(bots.teams[0].knowledge.traps.all().is_empty(), "old trap gone, far trap not attributed");
        assert!(bots.teams[1].knowledge.traps.all().is_empty());

        // An armed trap on another floor (|dy| >= 1.5 m) is NOT attributed.
        let upper_pos = Vec3::new(10.5, 2.0, 10.0);
        bots.traps_from_world(&objects_with_trap(upper_pos, 1, 6_500), 7_000);
        assert!(bots.teams[0].knowledge.traps.all().is_empty(), "different floor trap must not be attributed");
    }

    #[test]
    fn worn_kit_syncs_pantry_to_new_kit() {
        let mut bots = Bots::new(
            0x9003,
            survarium::v026g::maps::RuleMode::Batteries,
            0,
            &[0],
            &[true],
            &[Some("flanker")],
            Arc::new(Tuning::default()),
            Trace::none(0),
        );
        // Build a profile with kit 0 having a medkit and kit 1 having bandages so the active pantry differs per kit.
        let dictionary = survarium::v026g::dictionary::Dictionary::shared();
        let k0 = survarium::v026g::loadouts::Loadout::from_names(
            dictionary,
            [(survarium::v026g::loadouts::POCKET_SLOTS[0], "medkit")],
        )
        .expect("kit 0");
        let k1 = survarium::v026g::loadouts::Loadout::from_names(
            dictionary,
            [(survarium::v026g::loadouts::POCKET_SLOTS[0], "bandages")],
        )
        .expect("kit 1");
        let profile = survarium::v026g::match_msgs::static_info::MatchProfile::from_loadouts(
            "bot",
            0,
            &[&k0, &k1],
            [0.0; survarium::v026g::skills::MODIFIERS],
            dictionary,
            1,
        );
        bots.set_pantries(vec![stock::Pantry::of_profile(&profile)]);
        assert!(bots.pantry_of(0).unwrap().in_hand(stock::Drug::Medkit) > 0);
        assert_eq!(bots.pantry_of(0).unwrap().in_hand(stock::Drug::Bandages), 0);

        let notes = bots.worn_kit(0, 1, 1_000);
        assert_eq!(notes.len(), 1, "{notes:?}");
        let pantry = bots.pantry_of(0).unwrap();
        assert_eq!(pantry.in_hand(stock::Drug::Medkit), 0);
        assert!(pantry.in_hand(stock::Drug::Bandages) > 0);
    }
}
