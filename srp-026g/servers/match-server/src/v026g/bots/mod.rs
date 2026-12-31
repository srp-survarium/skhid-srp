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

#![warn(unreachable_pub)]

/// A line of the bench's inside production code: a call that only watches ([`bench_probe::Probe`], the tallies). A build without
/// `cfg(test)` has nothing of it, its arguments included. A line that changes what a bot does is never one: it stands under a
/// `#[cfg(test)]` of its own.
#[cfg(test)]
macro_rules! bench {
    ($hook:expr) => {
        $hook;
    };
}
#[cfg(not(test))]
macro_rules! bench {
    ($hook:expr) => {};
}

pub(super) mod accuracy;
mod aim_settle;
mod aimpoint;
pub mod anomalies;
mod apart;
mod arc;
mod artefact_know;
pub(super) mod body;
mod breach;
mod carrier_ahead;
mod carrier_home;
mod carrier_strike;
mod cheats;
#[cfg(any(test, feature = "client-test"))]
#[cfg_attr(not(feature = "client-test"), allow(dead_code, reason = "a test build without the feature runs no client test"))]
pub mod client_tests;
mod client_walker;
pub(super) mod clip_tree;
mod concede;
mod contact;
mod control;
#[cfg(test)]
mod cpu_time;
mod crossing;
mod curve;
mod dead_links;
mod death_log;
mod encode;
mod escape;
mod field_source;
mod friends;
pub mod grass;
mod grenade_threat;
mod group;
pub mod guns;
pub(super) mod hands;
pub(super) mod hazards;
mod hit_kind;
mod hit_share;
mod holds;
pub mod hunt_spots;
pub(super) mod jump_arc;
mod jump_carry;
#[cfg(feature = "jump-test")]
mod jump_test;
mod key_sources;
pub(super) mod kin;
mod know;
mod lane_ahead;
mod lane_draw;
pub(super) mod legs;
#[cfg(test)]
mod link_time;
pub(super) mod live_grenades;
mod live_zones;
pub mod maps;
pub mod maps_cache;
mod match_spawns;
pub(super) mod motor;
mod nav_drift;
mod nav_log;
pub(super) mod objective;
pub mod path;
mod pincer;
mod pitch;
mod plays;
pub(super) mod pockets;
pub(super) mod pools;
mod precise;
mod press_plan;
mod protection;
mod push;
pub(super) mod recoil;
pub(super) mod reflex;
mod research_plan;
mod rest;
mod rng;
mod route_end;
pub mod route_filter;
pub mod routes;
mod score_skill;
mod sense;
pub(super) mod shot_reach;
pub(super) mod side;
mod side_states;
mod signals;
mod smoke;
mod spawn_check;
pub(super) mod sprint_gates;
pub(super) mod stamina;
pub(super) mod stock;
mod stuck;
pub(super) mod switch_log;
mod switch_take;
pub mod tactics;
mod tdm_strike;
mod team;
mod threat;
pub(super) mod trace;
mod trap_clear;
mod trap_know;
mod trap_react;
pub mod traps;
pub mod tuning;
mod unit_answers;
// Research's units on the map: stands and watch spots, made at the map's load (`unit_spots.rs`).
pub mod unit_spots;
mod unreachable;
pub(super) mod view;
mod view_schedule;
mod walk_off;
mod worth;
pub(super) mod zone_cost;
mod zone_errand;
mod zone_search;

#[cfg(test)]
mod bench_cpu;
#[cfg(test)]
mod bench_probe;
#[cfg(test)]
mod bench_work;
mod bot_state;
mod commander;
mod counters;
mod drive;
mod facts;
mod fairness;
mod features;
mod fixed;
mod geom;
#[cfg(test)]
mod hold_trace;
mod layers;
pub mod leaves;
mod pace;
#[cfg(test)]
mod pair_counts;
mod polls;
mod rays;
mod root;
#[cfg(test)]
mod route_twins;
mod search;
mod think;

use std::sync::Arc;

use mapdata::NodeId;
use mapdata::Vec3;
use mapdata::World;
use survarium::v026g::arms_race::Gun as RungGun;
use survarium::v026g::loadouts::BotRole;
use survarium::v026g::maps::Sides;
use survarium::v026g::match_msgs::PlayerInput;
use survarium::v026g::match_msgs::static_info::MatchProfile;

use crate::v026g::drive::half_value;
use crate::v026g::drive::key;
use body::Fix;
use control::Driver;
pub(super) use counters::MatchCounts;
#[cfg(test)]
use drive::JUMP_HOLD_MS;
use drive::JumpWatch;
use drive::Landed;
use drive::REPLAN_ERROR_M;
#[cfg(test)]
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
use features::MatchFeatures;
use guns::ArmError;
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
use objective::ModeRules;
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
use reflex::Reflex;
use rng::Rng;
use root::maker::BotMaker;
use route_end::RouteEnd;
use route_filter::RouteFilter;
use search::NO_WAY_KEEP_MS;
use search::Pending;
use search::SearchMemory;
use search::Searching;
#[cfg(test)]
use search::TEAM_NO_WAY_KEEP_MS;
use search::long_kept;
use sense::RayBudget;
use side::Crew;
use side::Side;
#[cfg(test)]
use side::column;
use side_states::SideSlot;
use side_states::SideState;
use side_states::SideStates;
use signals::Duel;
use signals::MatchSignals;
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
use view::PlayNow;
use view::Tracker;
use view::WorldFacts;

/// From a bot's entry to its first move, ms.
const START_AFTER_MS: u32 = 2_000;
/// An input a bot made.
#[derive(Clone, Debug)]
pub(super) struct Made {
    pub(super) place: usize,
    /// Its tick's time on the match clock.
    pub(super) time: u32,
    pub(super) input: PlayerInput,
}

/// [S3] What a [`Note`] is to the bench's decision digest (`tests/tallies/decisions.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NoteKind {
    /// A note that records what a bot decided: hashed into the decision digest.
    Decision,
    /// A line for the log only, made from what was already decided: never hashed.
    Log,
}

/// Something worth a line in the log.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Note {
    pub(super) place: usize,
    pub(super) time: u32,
    pub(super) text: String,
    /// [S3] Whether the decision digest hashes it.
    kind: NoteKind,
}

impl Note {
    /// A note of what a bot decided ([`NoteKind::Decision`]).
    fn decision(place: usize, time: u32, text: String) -> Self {
        Self { place, time, text, kind: NoteKind::Decision }
    }

    /// A line for the log only ([`NoteKind::Log`]).
    fn log(place: usize, time: u32, text: String) -> Self {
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
enum FallSave {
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
enum UnstickKind {
    /// Normal escape on flat or known floor: guarded by `lip_guard` so it cannot walk off a ledge.
    Floor,
    /// Intentional harmless drop off a lip (`Tactics::drop_free_step` on `Recovery::GiveUp`):
    /// skips `lip_guard` because dropping off the ledge is the escape.
    LedgeDrop,
}

/// When an armed unstick's keys go out.
#[derive(Clone, Copy, Debug, PartialEq)]
enum UnstickPress {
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
struct Unstick {
    keys: u32,
    ticks: u32,
    start: Vec3,
    kind: UnstickKind,
    press: UnstickPress,
}

/// One bot.
struct Bot {
    place: Place,
    side: Side,
    rng: Rng,
    encoder: Encoder,
    motor: Motor,
    reflex: Reflex,
    memory: Memory,
    stuck: Stuck,
    personality: usize,
    /// The skill it took at its last spawn, as its aim and its reactions read it (`signals::LifeSkill::aim`): the hit rate, the
    /// noticing, the turn. No tactic reads it: that is [`Self::tactics_skill`].
    skill: f32,
    /// The same life's skill as its tactics read it (`signals::LifeSkill::tactics`).
    tactics_skill: signals::TacticsSkill,
    /// Its map side (the spawns' team it first came out of).
    map_side: Option<i32>,
    /// Who has the body: its play, the bench's stand-in camper or a client test's script (`control.rs`).
    control: Driver,
    /// Its role, read from its gear (`Bots::new`'s `roles`).
    role: Option<BotRole>,
    /// The smoke clouds it knows of, and the plans it refused.
    smokes: bot_state::BotSmokes,
    /// What it looked at, heard and was shot at by lately.
    sensing: bot_state::BotSensing,
    /// Its stamina bar as it reckons it, and the sprint gate.
    effort: bot_state::BotEffort,
    /// The keys it sent and where they came from, and the keys it is to press.
    keying: bot_state::BotKeys,
    /// The lip guard: its hold, its watch and its last forecast.
    lips: bot_state::BotLips,
    /// How it walks: its rest, what it presses against, its lane and queue, its view, a hold or a creep under way.
    walking: bot_state::BotWalking,
    /// What gets it unstuck: the replay under way, and its last resort.
    freeing: bot_state::BotFreeing,
    /// What the team told it of the held threat spots, and the jobs it was offered on them.
    dangers: bot_state::BotDangers,
    /// This life: its key, where the first one began, when it came in.
    life: bot_state::BotLife,
    /// Its hurts and hits as the worlds showed them, and what a fall does to it.
    hits: bot_state::BotHits,
    /// The play it runs, what it means to do for it, and whom it runs it with.
    playing: bot_state::BotPlaying,
    /// Its route and what ended the last one, the goals with no way, and the zone floors it walks over.
    routing: bot_state::BotRouting,
    /// Its own reckoned body, set before each drive.
    reckoning: bot_state::BotReckoning,
    /// The jump under way: the key held, the riser, the carry, the flight and its watch.
    jumping: bot_state::BotJumping,
    /// Its kits, the one in hand and the next, and what each has left.
    gear: bot_state::BotGear,
    /// What it counts over the match, for the report.
    measured: bot_state::BotMeasured,
    /// Its log and trace lines.
    logs: bot_state::BotLogs,
    /// When it thinks next, and what it waits for.
    clocks: bot_state::BotClocks,
    /// The bench's probe of it.
    #[cfg(test)]
    bench: bench_probe::Probe,
    /// Why the reflex wished for the legs at the last motor tick, a use in hand aside, for a client test's `Mind` and the falls
    /// probe. The next tick writes it again.
    #[cfg(any(test, feature = "client-test"))]
    legs_seen: Option<reflex::LegsWhy>,
    /// What each feature keeps of it ([`features`]).
    features: BotFeatures,
}

thread_local! {
    /// This thread's matches with bots ([`SearchMemory`]).
    static MATCHES_WITH_BOTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// [sliced load] A map's tactics and their load under way.
struct Loading {
    tactics: Tactics,
    work: plays::memo::MapLoad,
}

/// A match's bots.
pub(super) struct Bots {
    level: u8,
    /// The match's mode with its map's numbers.
    rules: ModeRules,
    /// Whose the battery containers are, by id, as the server's game
    /// data has the map (`MapMode::container_teams`); without it, as the
    /// built map has them ([`Self::with_container_teams`]).
    container_teams: Option<[u8; 2]>,
    /// Research's units as the match's map has them (`MapMode::research`), whose spots the map's load makes
    /// ([`Self::set_research_units`]); none in another mode.
    research_units: Option<research_rule::Params>,
    /// The rule of the mode's artefact on the match's map, at whose places the map's load makes the stands ([`Self::set_artefact_of`]); none in a
    /// mode without one.
    artefact: Option<view::TakeRule>,
    /// The static info's seed (`registry::static_id`): every anomaly's
    /// random stream starts from it (`anomalies.rs`).
    static_seed: u32,
    /// The real-map bench's human stand-in (`SRP_BENCH_HUMAN`, CG-12):
    /// the plays take this bot for a human, and its commander gives it
    /// [`Self::bench_human_takes`] whenever that is a candidate.
    #[cfg(test)]
    bench_human: Option<Place>,
    /// The play the stand-in human takes whenever it is a candidate: Raid, or Capture (`SRP_BENCH_HUMAN_PLAY=capture`).
    #[cfg(test)]
    bench_human_takes: plays::PlayKind,
    /// [A244] The self-balancing counts the stand-in human's duels as a human's (`SRP_BENCH_HUMAN_DIAL=on`): the tracker
    /// takes his place for a bot, so without it the bench's dial never moves.
    #[cfg(test)]
    bench_human_dial: bool,
    /// The real-map bench's model of Player vs Bots for the team's lanes of enemy humans (`SRP_BENCH_ENEMY_HUMAN_LANES`,
    /// **model**): every body of the other team counts as a human in [`know::HumanLanes`]; nothing else reads it.
    #[cfg(test)]
    bench_enemy_lanes: tests::EnemyLanes,
    /// The commander's pass in progress is the start countdown's (for its notes).
    opening_pass: bool,
    /// The real-map bench's stand-in camper (`SRP_BENCH_CAMPER`, `campers.md` K1 §4, `tests/camper_move.rs`): one bot holds a
    /// spot (or works an area), and plays by a tuning of its own.
    #[cfg(test)]
    bench_camper: Option<tests::BenchCamper>,
    /// [A318] The route points of the stand-in camper [0] and of the bots [1], folded each decided tick (the bench's line).
    #[cfg(test)]
    bench_route_hash: [u64; 2],
    tracker: Tracker,
    /// TEST ONLY: the jump test for the real client (`jump_test.rs`).
    #[cfg(feature = "jump-test")]
    pub(super) jump_test: Option<jump_test::JumpTest>,
    /// TEST ONLY: the client-test runner of this match (`client_tests`), when `SRP_CLIENT_TEST` has steps for it.
    #[cfg(any(test, feature = "client-test"))]
    client_tests: Option<client_tests::Link>,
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
    /// asked with all match. Those of the bots of the start are made at map load ([`Self::crossing_asks`]).
    kit_armours: Vec<Vec<std::sync::Arc<zone_cost::ZoneArmour>>>,
    /// [crossing prewarm] In a match that starts without a bot, the armours of the bots it may get, by their side
    /// ([`Self::set_coming_armours`]): made at map load in the place of those of bots that are not there.
    coming_armours: Vec<(Side, std::sync::Arc<zone_cost::ZoneArmour>)>,
    /// What each side's bots share, and each crew's, with the tuning each plays by ([`SideStates`]).
    sides: SideStates,
    /// What the match knows of every bot it makes.
    maker: BotMaker,
    /// The profiles the match armed its bots by, by place ([`Self::with_issued_kits`]); none: they hold their roles' kits.
    issued: Option<Vec<MatchProfile>>,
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
    /// What the report at the match's end counts ([`counters`]).
    counts: MatchCounts,
    /// Last, so a search left under way is dropped before it.
    _search_memory: SearchMemory,
}

impl Bots {
    /// The kit choices the bots made since the last call: each place and
    /// the index of the kit for its next life, to be relayed as a
    /// player's 0xDE is (0xF3).
    pub(super) fn take_kit_choices(&mut self) -> Vec<(Place, u8)> {
        std::mem::take(&mut self.features.kit_choices)
    }

    #[cfg(test)]
    fn tracker(&self) -> &Tracker {
        &self.tracker
    }

    #[cfg(test)]
    fn tactics(&self) -> Option<&Tactics> {
        self.tactics.as_ref()
    }

    pub(super) fn has_map(&self) -> bool {
        self.tactics.is_some()
    }

    fn is_bot(&self, place: Place) -> bool {
        self.bots.get(place).is_some_and(Option::is_some)
    }

    /// TEST ONLY: [`Self::is_bot`], for the match server's tests.
    #[cfg(test)]
    pub(super) fn has_bot(&self, place: Place) -> bool {
        self.is_bot(place)
    }

    pub(super) fn any(&self) -> bool {
        self.bots.iter().any(Option::is_some)
    }

    /// The place entered (`time` its 0xE9) or left.
    ///
    /// A bot that left gave its place up to a human (`game/late_join`): it is
    /// forgotten, so it makes no input, holds no play, is nobody's partner and
    /// is in no commander's count; if it comes back it is made anew
    /// ([`Self::come_back`]), before its entry is told here. Whoever leaves, a
    /// bot's memory of it and its team's callouts about it go: nobody is to be
    /// hunted where it stood.
    pub(super) fn entered(&mut self, place: Place, entered: bool, time: u32) {
        self.tracker.entered(place, entered);
        if entered {
            if let Some(Some(bot)) = self.bots.get_mut(place) {
                bot.life.entered = Some(time);
            }
            return;
        }
        if let Some(slot) = self.bots.get_mut(place)
            && let Some(bot) = slot.take()
        {
            self.trace.line(serde_json::json!({
                "t": time, "bot": place, "team": bot.side.byte(), "left": true,
            }));
        }
        for bot in self.bots.iter_mut().flatten() {
            bot.memory.forget(place);
            if bot.playing.partner == Some(place) {
                bot.playing.partner = None;
            }
        }
        for state in self.sides.iter_mut() {
            state.knowledge.forget(place);
        }
    }

    /// The bot of `place`, which left the match and enters it again at `time`, made again of `role` and armed as the match
    /// armed it: in kit `kit`, the one it left in (the games give its place that kit back, patch 425), with the gun of rung
    /// `rung` of Arms Race's ladder where it held one, and with its crew's present skill; no dial is made anew. What the match
    /// tells the bots by place has stayed through its absence. Where every player is alone its side is its own, which plays
    /// as from a round's start. Made before its entry is told ([`Self::entered`]).
    pub(super) fn come_back(
        &mut self,
        place: Place,
        role: Option<BotRole>,
        kit: u8,
        rung: Option<RungGun>,
        time: u32,
    ) -> Result<Vec<Note>, ArmError> {
        let (mut bot, profile) = self.made_for(place, role)?;
        let slot = self.sides.slot_of(bot.side);
        bot.features.crossing.armour = Arc::new(zone_cost::ZoneArmour::of_profile(profile, usize::from(kit)));
        self.trace.line(serde_json::json!({
            "t": time, "bot": place, "team": bot.side.byte(), "back": true,
        }));
        self.bots[place] = Some(bot);
        let mut notes = self.worn_kit(place, kit, time);
        if let Some(rung) = rung {
            notes.extend(self.hold_rung(place, rung, None, time));
        }
        if self.sides.shape() == Sides::Own {
            self.sides.side_mut(slot).round_began();
        }
        Ok(notes)
    }

    /// TEST ONLY: how many armours of bots to come the match told ([`Self::set_coming_armours`]).
    #[cfg(test)]
    pub(crate) fn coming_armours_count(&self) -> usize {
        self.coming_armours.len()
    }

    /// The new bot of `place`, a place added to the match, of `role`, made before its entry is told ([`Self::entered`]) as
    /// the match armed it, with its crew's present skill; no dial is made anew. Where every player is alone its side gets
    /// its state.
    pub(super) fn join(&mut self, place: Place, role: Option<BotRole>, time: u32) -> Result<(), ArmError> {
        let side = self.tracker.side_of(place).ok_or(ArmError::NoProfile)?;
        self.sides.add_lone(side);
        let (bot, _) = self.made_for(place, role)?;
        self.trace.line(serde_json::json!({
            "t": time, "bot": place, "team": bot.side.byte(), "new": true,
        }));
        self.bots[place] = Some(bot);
        Ok(())
    }

    /// A bot for `place` of `role`, armed by the kits the match issued the place, and those kits.
    fn made_for(&self, place: Place, role: Option<BotRole>) -> Result<(Bot, &MatchProfile), ArmError> {
        let (Some(side), Some(profile)) = (self.tracker.side_of(place), self.issued.as_ref().and_then(|all| all.get(place))) else {
            return Err(ArmError::NoProfile);
        };
        let bot = self.maker.make_armed(place, self.sides.slot_of(side), role, profile, &self.sides)?;
        Ok((bot, profile))
    }

    /// Whether a bot waits to see its body in a world (just entered, or
    /// dead).
    pub(super) fn need_world(&self) -> bool {
        self.bots.iter().flatten().any(|bot| {
            bot.life.entered.is_some()
                && self
                    .tracker
                    .body(bot.place)
                    .is_none_or(|body| body.estimate().is_none())
        })
    }

    /// A human's input as relayed, which reached the server `late_ms` after
    /// its tick.
    pub(super) fn input(&mut self, place: Place, time: u32, late_ms: u32, input: &PlayerInput) {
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
            &self.sides.match_wide().kin,
            world.as_deref(),
        );
    }

    /// A human's profile input as relayed for `time`: client patch 180's Dead Man's Switch is one
    /// ([`view::Tracker::profile_input`]).
    pub(super) fn profile_input(&mut self, place: Place, time: u32, value: u8) {
        if self.is_bot(place) {
            return;
        }
        let world = self.tactics.as_ref().map(|t| t.world.clone());
        self.tracker.profile_input(place, time, value, world.as_deref());
    }

    /// TEST ONLY: the bot at `place`'s turn cap now, radians a second: its motor's `max_turn_speed` raised by its skill
    /// toward `max_turn_speed_top` (A416d, as `Motor::turn_fed` caps it).
    #[cfg(test)]
    pub(super) fn turn_cap_of(&self, place: Place) -> Option<f32> {
        let motor = &self.bots.get(place)?.as_ref()?.motor;
        let feel = &motor.feel;
        Some(feel.max_turn_speed + motor.view.skill.clamp(0.0, 1.0) * (feel.max_turn_speed_top - feel.max_turn_speed).max(0.0))
    }

    /// What the bot at `place` counts of its drugs, for the tests.
    #[cfg(test)]
    pub(super) fn pantry_of(&self, place: Place) -> Option<&stock::Pantry> {
        self.bots.get(place)?.as_ref().map(|bot| &bot.features.stock.pantry)
    }

    /// The bodies of the jump test's last asked world as the reckoning's worlds: the game passes an asked world on to
    /// nobody, and with the test asking all the time the bots would get none.
    #[cfg(feature = "jump-test")]
    pub(super) fn fix_from_burst(&mut self) -> Vec<Note> {
        let rows = self.jump_test.as_mut().map(jump_test::JumpTest::take_fresh).unwrap_or_default();
        let mut notes = Vec::new();
        for row in rows {
            let fix = Fix { fall: None, controller: None, gates: None, jump: None, carried: None,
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
    pub(super) fn fixed(&mut self, place: Place, fix: Fix, health: Option<f32>) -> Vec<Note> {
        let mut ctx = self.fix_read(place, fix, health);
        for stage in fixed::STAGES {
            if stage(self, &mut ctx).is_break() {
                break;
            }
        }
        ctx.notes
    }

    /// The match's counts, to count for this match while its [`counters::Scope`] is open ([`MatchCounts::enter`]).
    pub(super) fn counts(&self) -> MatchCounts {
        self.counts.clone()
    }

    /// The match-end lines: every counter's, in the order of [`counters::REGISTRY`].
    pub(super) fn drift_report(&self) -> Vec<String> {
        let _counting = self.counts.enter();
        let mut lines = Vec::new();
        for (_, read) in counters::REGISTRY {
            read(self, &mut lines);
        }
        lines
    }

    /// A285: `index`'s falls and route jumps since the last poll, as its notes (`nav_log.rs`). Called by [`Self::poll`] and the
    /// bench's own poll.
    fn nav_notes(&mut self, index: usize, notes: &mut Vec<Note>) {
        if let Some(bot) = self.bots[index].as_mut() {
            for (time, text, kind) in bot.logs.nav_log.take() {
                notes.push(match kind {
                    NoteKind::Log => nav_log::note(bot.place, time, text),
                    // [S3] The few nav lines without `nav: ` (`NavLog::push_as`): hashed as before.
                    NoteKind::Decision => Note::decision(bot.place, time, text),
                });
            }
        }
    }

    /// The note of `index`'s walk over a zone's floors, if its tick began or ended one (said once, at the change).
    fn zone_walk_note(&mut self, index: usize, now: u32, notes: &mut Vec<Note>) {
        if let Some(bot) = self.bots[index].as_mut()
            && let Some(text) = bot.routing.zone_note.take()
        {
            bot.note(notes, now, text);
        }
    }

    /// [sliced load] The tactics the clock and the worlds reach: the bots', or the map's while its load runs.
    fn clocked_tactics(&mut self) -> Option<&mut Tactics> {
        self.tactics.as_mut().or(self.loading.as_mut().map(|l| &mut l.tactics))
    }

    /// Whether the enemies' bodies all count as humans for `side`'s lanes (the bench's model; never in the game).
    fn bench_enemy_human_lanes(&self, side: Side) -> bool {
        #[cfg(test)]
        {
            self.bench_enemy_lanes.applies_to(side)
        }
        #[cfg(not(test))]
        {
            let _ = side;
            false
        }
    }

    /// What each bot's kit can throw now, told to its reflex: the frags it holds (`CombatTuning::grenade_kit_cap`) and the
    /// quick-use key of its smoke (`smoke`). At the start of every poll (`poll`, and the bench's `timed_poll`).
    fn tell_kit(&mut self) {
        for bot in self.bots.iter_mut().flatten() {
            bot.reflex.set_frags_left(self.tracker.frags_left(bot.place));
            bot.reflex.set_smoke_key(self.tracker.smoke_key(bot.place));
            bot.reflex.set_throw_power(self.tracker.throw_power(bot.place));
        }
    }

    /// [A334] The per-poll budgets a poll starts with: the pulled legs' client walks share [`path::PULL_WALK_TICKS_A_POLL`]
    /// walk ticks (the worst poll's walk work is bounded). Called by [`Self::poll`] and by the bench's timed copy of it, so
    /// the bench measures the server's budget.
    /// [entry slices] And the routed crossings' entry searches share [`plays::memo::ENTRY_POPS_A_POLL`] floor pops; the searches
    /// under way run first with them, so an answer comes in while no commander pass asks. [core ways] The energy cores' way-in
    /// searches have as many of their own ([`plays::memo::WAY_POPS_A_POLL`]), run the same way.
    fn poll_budgets(&self) {
        mapdata::grid::controlled::set_pull_walk_budget(path::PULL_WALK_TICKS_A_POLL);
        self.memo.new_poll(self.tactics.as_ref(), plays::memo::ENTRY_POPS_A_POLL);
        self.memo.new_poll_ways(self.tactics.as_ref(), plays::memo::WAY_POPS_A_POLL);
    }

    /// The inputs due with the clock at `clock`.
    pub(super) fn poll(&mut self, clock: Clock) -> (Vec<Made>, Vec<Note>) {
        bench!(bench_work::set(bench_work::Who::Shared));
        self.poll_budgets();
        let (mut made, mut notes) = (Vec::new(), Vec::new());
        let now = clock.clock;
        if !std::mem::take(&mut self.load_stepped) {
            self.load_poll(now, &mut notes);
        }
        let world = self.tactics.as_ref().map(|t| t.world.clone());
        self.tracker.held_sounds(now, self.sides.match_wide().sense.sprint_body_mps);
        self.tracker.note_listings(true);
        self.tell_kit();
        self.tracker.launch_grenades(now, world.as_deref());
        if let Some(tactics) = self.clocked_tactics() {
            tactics.hazards.advance(now);
        }
        let view = self
            .tracker
            .view(&clock, &self.sides.match_wide().kin, world.as_deref());
        let play = view.play_now(clock.match_runs);
        self.commanders(play, &view, |bots, slot| {
            bench!(bench_work::set(bench_work::Who::Side(bots.sides.side(slot).side)));
            bots.commander(slot, &view, &mut notes);
            bench!(bench_work::set(bench_work::Who::Shared));
        });
        let mut rays = RayBudget::new(self.sides.match_wide().think.rays_per_poll);
        rays.thinks_left = self.thinks_due(&view);
        self.each_bot(&view, |bots, index| {
            // While play is off or held: no plays, no routes, only rest.
            if bots.bots[index].as_ref().is_some_and(|bot| bot.may_act(play)) {
                bots.think(index, &view, &mut rays, &mut notes);
            }
            bots.sync_route_claim(index, now);
            bots.ticks(index, play, &view, &mut made);
            if let Some(bot) = bots.bots[index].as_mut()
                && let Some(text) = bot.routing.dropped.take()
            {
                bot.note(&mut notes, now, text);
            }
            bots.zone_walk_note(index, now, &mut notes);
            bots.nav_notes(index, &mut notes);
            bots.next_kit(index, play, now, &mut notes);
        });
        bench!(bench_work::set(bench_work::Who::Idle));
        self.polls.record(now, &rays);
        #[cfg(any(test, feature = "client-test"))]
        self.client_tests_tick(play, &view, &notes);
        (made, notes)
    }

    /// The poll's commander passes, each given to `each` (which runs it) in the order they run; none before the map is the bots'.
    /// Which sides, and in what order, is the commanders' clock's, by the match's shape (`commander/clock.rs`). The one loop of
    /// [`Self::poll`] and of the bench's timed copy of it.
    fn commanders(&mut self, play: PlayNow, view: &MatchView, mut each: impl FnMut(&mut Bots, SideSlot)) {
        if self.tactics.is_none() {
            return;
        }
        match self.sides.shape() {
            // In slot order, each asked right before its own pass: team 1's turn reads team 0's pass of this poll.
            Sides::Teams => {
                for slot in self.sides.slots() {
                    if self.team_due(slot, play, view) {
                        each(self, slot);
                    }
                }
            }
            // Chosen before the first runs: a lone pass writes no other side's clock.
            Sides::Own => {
                for slot in self.lone_due(play, view) {
                    each(self, slot);
                }
            }
        }
    }

    /// A poll's bots, each given to `each` in the route-search queue's order
    /// (`search::Searching`, a lane a crew): the poll's searches and floors
    /// first, the searches under way going on, each crew done once its last bot
    /// went (its rest the other lanes'), and the searches under way going on
    /// again at the poll's end on what the lanes left. The one loop of
    /// [`Self::poll`] and of the bench's timed copy of it.
    fn each_bot(&mut self, view: &MatchView, mut each: impl FnMut(&mut Bots, usize)) {
        let floors = self.sides.match_wide().think.search_floors_per_poll as usize;
        self.features.searching.new_poll(floors, &search::living(&self.bots, &self.sides, view));
        // [CPU] The bench's split of a poll (`bench_cpu`): the queue's slices. Timing only.
        #[cfg(test)]
        let queue_span = bench_cpu::Span::begin();
        self.go_on_searching();
        #[cfg(test)]
        queue_span.end(bench_cpu::Part::Queue);
        let crew_of = |bots: &Bots, side: Side| bots.sides.of(side).crew;
        let mut to_go = [0usize; Crew::MOST];
        for bot in self.bots.iter().flatten() {
            to_go[crew_of(self, bot.side).index()] += 1;
        }
        for index in self.features.searching.order(&self.bots, &self.sides) {
            let Some(side) = self.bots[index].as_ref().map(|b| b.side) else {
                continue;
            };
            bench!(bench_work::set(bench_work::Who::Side(side)));
            each(self, index);
            let crew = crew_of(self, side);
            let left = &mut to_go[crew.index()];
            *left = left.saturating_sub(1);
            if *left == 0 {
                self.features.searching.crew_done(crew);
            }
        }
        bench!(bench_work::set(bench_work::Who::Shared));
        if self.features.searching.goes_on_at_poll_end() {
            #[cfg(test)]
            let queue_span = bench_cpu::Span::begin();
            self.go_on_searching();
            #[cfg(test)]
            queue_span.end(bench_cpu::Part::Queue);
        }
        bench!(self.features.searching.count_idle());
    }

    /// A bot's drawn route is the side's to count while its run is on it, and not a moment after (`roam.fresh_claims`): the run
    /// ended for any reason (a new play, death, arrival, a replan), the claim goes in the same poll.
    fn sync_route_claim(&mut self, index: usize, now: u32) {
        let Some(bot) = self.bots[index].as_ref() else {
            return;
        };
        let knowledge = &mut self.sides.of_mut(bot.side).knowledge;
        match (bot.playing.running.as_ref().and_then(Running::route_claim), bot.map_side) {
            (Some((route, drawn)), Some(map_side)) => knowledge.claim_route(bot.place, map_side, route, drawn, now),
            _ => knowledge.release_route(bot.place),
        }
    }

    /// The thinks that run in a poll at `view`: the bots that have entered,
    /// are alive and whose next think has come, counted before any ray is
    /// cast (`sense::fair_share`). None before play begins or the map is
    /// ready.
    fn thinks_due(&self, view: &MatchView) -> u32 {
        if self.tactics.is_none() {
            return 0;
        }
        let due = self.bots.iter().flatten().filter(|bot| {
            bot.life.entered.is_some()
                && view.clock >= bot.clocks.next_think
                && view.place(bot.place).is_some_and(|p| p.alive)
        });
        due.count() as u32
    }

    /// [A318] The bench only: the stand-in camper's place reckoned by his own kin and world (`Tracker::place_override`).
    #[cfg(test)]
    fn bench_pin_place(&mut self, place: Place, kin: kin::Kinematics, world: Arc<World>) {
        self.tracker.place_override = Some((place, kin, world));
    }

    /// The tuning `side` plays by: its crew's (the bench's one-sided
    /// runs give team 1 another).
    fn tuning_of(&self, side: Side) -> Arc<Tuning> {
        self.sides.tuning_of(side).clone()
    }

    /// The tuning the bot at `place` of `side` plays by: its side's, except the bench's stand-in camper, who plays by a fixed one
    /// (`BenchCamper::tuning`) so that the two runs of a head-to-head bench face the same opponent.
    #[cfg_attr(not(test), allow(unused_variables))]
    fn tuning_for(&self, place: Place, side: Side) -> Arc<Tuning> {
        #[cfg(test)]
        if let Some(camper) = self.bench_camper.as_ref().filter(|camper| camper.place() == place) {
            return camper.tuning().clone();
        }
        self.tuning_of(side)
    }

    /// The tuning of what exists once for the match (see [`SideStates::match_wide`]): for the server's map
    /// build and the bench's per-poll setup, never for a decision of a bot or a side ([`Self::tuning_of`]).
    pub(super) fn match_wide_tuning(&self) -> &Tuning {
        self.sides.match_wide()
    }

}

/// The goal of the crossing (or a ring's walk out) a bot's motor walks now:
/// `Bot::crossing` while it has a route. The plays' `BotFacts::crossing`:
/// a carrier's line way out yields to it (`collect.rs`). A crossing left
/// with no route (the unstick's back-off and the other places that drop the
/// route, a search that found none) holds nothing back.
fn walks_crossing(bot: &Bot) -> Option<Vec3> {
    bot.features.crossing.goal.filter(|_| bot.routing.route.is_some())
}

/// [stale intent] The bench's counts of drive ticks run on an intent made for the play before the one the commander gave last:
/// plays given, such ticks, those of them going to a point, the route searches and routes put in place in them, the thinks
/// that put a new intent in place of such a one, and of those the ones whose goal was another (over 1 m, or stay against go).
#[cfg(test)]
mod intent_counts {
    use std::cell::Cell;
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

    pub(super) const GIVEN: usize = 0;
    pub(super) const TICKS: usize = 1;
    pub(super) const MOVING: usize = 2;
    pub(super) const SEARCHES: usize = 3;
    pub(super) const ROUTES: usize = 4;
    pub(super) const REFRESHED: usize = 5;
    pub(super) const OTHER_GOAL: usize = 6;
    const N: usize = 7;
    // The drive holds a tick on an old intent in place (`drive_tick_inner`): `TICKS` counts those it held.
    static COUNTS: [AtomicU64; N] = [const { AtomicU64::new(0) }; N];
    thread_local! {
        static STALE: Cell<bool> = const { Cell::new(false) };
    }

    pub(super) fn count(what: usize) {
        COUNTS[what].fetch_add(1, Relaxed);
    }

    fn counts() -> [u64; N] {
        std::array::from_fn(|k| COUNTS[k].load(Relaxed))
    }

    /// A drive tick begins (`stale`: its intent is not its play's) or ends (false): the searches in it are counted.
    pub(super) fn set_stale(stale: bool) {
        STALE.with(|s| s.set(stale));
    }

    pub(super) fn stale() -> bool {
        STALE.with(Cell::get)
    }

    pub(super) fn line() -> String {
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
mod life_start {
    use std::sync::atomic::{AtomicU64, Ordering};

    pub(super) const BINS: usize = 31;
    /// The rows: think, play (its first think with a play), drive, goal, route, move.
    pub(super) const ROWS: usize = 6;
    /// The why counts: the six [`super::path::NoRoute`] in order, then no goal.
    pub(super) const WHYS: usize = 7;
    static BIN: [[AtomicU64; BINS]; ROWS] = [const { [const { AtomicU64::new(0) }; BINS] }; ROWS];
    static WHY: [AtomicU64; WHYS] = [const { AtomicU64::new(0) }; WHYS];

    #[derive(Clone, Copy, Debug)]
    pub(super) struct Life {
        start: u32,
        pub(super) think: Option<u32>,
        pub(super) play: Option<u32>,
        drive: Option<u32>,
        goal: Option<u32>,
        pub(super) route: Option<u32>,
        why: [u32; WHYS],
    }

    impl Life {
        pub(super) fn new(start: u32) -> Self {
            Self { start, think: None, play: None, drive: None, goal: None, route: None, why: [0; WHYS] }
        }

        /// A drive tick at `now` before the life's first route: `asked` is why it had none, if it asked for a way.
        pub(super) fn drove(&mut self, now: u32, asked: Option<super::path::NoRoute>) {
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
    pub(super) fn moved(life: Life, now: u32) {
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

    pub(super) fn bins() -> Vec<u64> {
        BIN.iter()
            .flat_map(|row| row.iter().map(|b| b.load(Ordering::Relaxed)))
            .chain(WHY.iter().map(|w| w.load(Ordering::Relaxed)))
            .collect()
    }

    /// The `share` quantile of one row of [`bins`], ms (the bin's upper end).
    pub(super) fn quantile(row: &[u64], share: f64) -> Option<u32> {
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

