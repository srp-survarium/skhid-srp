//! What the match is, as the bots get it: the `view` layer
//! (`docs/notes/player_bots_research.md` B1, B4 "snapshot in, commands
//! out"). [`Tracker`] keeps it up from what the match hands over: every
//! player's inputs as they are relayed, and the trusted worlds. A
//! [`MatchView`] is an owned copy of it at one moment; the layers above
//! read only that.
//!
//! - **Bodies:** every place's body is carried forward from its inputs
//!   between worlds (`body::BodyTrack`, as a bot's own), so a human's
//!   place is known to within a step or two, not five seconds old. Who may
//!   know it is the senses' business, not the view's.
//! - **Sounds:** from the inputs: shots (fire held), sprinting, a reload,
//!   a weapon switch, a use, a jump; the senses decide who hears them.
//! - **Facts from the worlds:** alive, health, the spawn time, kills,
//!   deaths and streaks, steals and deliveries, the batteries and the
//!   containers' counts, the teams' points. A death seen in the statistics
//!   is an event with its place (the kill feed).
//! - **Carriers:** a world says a battery is carried, not by whom
//!   ([`Carry`]). The carrier is the player whose use's ray passed nearest
//!   it lately (for a battery taken from a container, one of the other
//!   team), else the nearest; a player believed to carry another battery
//!   is none (a player holds one, `m_carried_item`). The others near stay
//!   candidates: when the believed carrier's uses at his own container put
//!   nothing in, or he died and the battery stayed carried, the next one
//!   has it. (Audit of the owner's matches, #2: a bot at its container
//!   pressing to put its battery in won a teammate's take beside it, the
//!   latest use, and tried nine times to put in a battery the teammate
//!   walked off with unaware.)

use std::collections::VecDeque;
use std::sync::Arc;

use mapdata::{RayTree, Vec3, World};

use super::arc::{self, Flight, Grenade, Mesh};
use super::body::{self, BodyTrack, Fix};
use super::kin::{Kinematics, SpeedBonuses};
use super::objective::ObjectiveMap;
use super::live_grenades::{
    LiveGrenade, Phase, Player, Pocketed, SAME_THROW_MS, THROW_KEYS, ThrowCounts, Throws, Whose, played_keys,
};
use super::smoke::{Cloud, CloudKey, Clouds, Flown, MatchMs, SmokeCounts, SmokeGrenade, SmokeThrow};
use survarium::v026g::match_msgs::grenades::{GrenadeBody, Motion};
use crate::v026g::drive::key;

/// A body this far over or under another is not beside it, metres.
const NEAR_FLOOR_M: f32 = 1.5;

/// A roster place.
pub type Place = usize;

/// The body nearest to another ([`Tracker::neighbour_of`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beside {
    pub place: Place,
    pub distance_m: f32,
    /// An enemy of the other body (else a friend).
    pub enemy: bool,
}

/// Where the game's bullet starts, over the feet, metres: the player's head
/// matrix (`player+0x44C`, the Head locator of its animation), which
/// `weapon_core::instant_fire` (0x2E23A0) copies as the bullet's transform
/// and `detect_usable_object` (0x2D84C0) takes the use ray from (PROVEN, the
/// exe). It is an animated bone, so the height depends on the pose. Live
/// bullets of 23 recorded matches (`fact-own-eye.md` 3, 2,591 of them, the
/// body's world position of the same tick):
///
/// - standing: 1.470 m level (sd 0.03), 1.460 + 0.160 sin(pitch) over the
///   2,053 rows (PROVEN); the same running, walking and still;
/// - crouched and moving: 1.14 + 0.22 sin(pitch) over the 385 rows under
///   1.3 m (PROVEN for the height, LIKELY for the pitch term: the sample is
///   small; the 0.30 of all 493 rows holds the 17 % of rows above 1.3 m,
///   the capsule flag flipping before the head follows);
/// - crouched and still: 1.04 m (n = 24, PROVEN for the height; the pitch
///   term is the moving one's, GUESS), 1.11 m at 0.1-0.5 m/s.
///
/// The old 1.6 and 0.95 m (GUESS from the capsule) were 0.13 m too high
/// standing and 0.1-0.19 m too low crouched.
const EYE_STANDING_M: f32 = 1.46;
const EYE_STANDING_PITCH_M: f32 = 0.16;
const EYE_CROUCHED_M: f32 = 1.14;
const EYE_CROUCHED_STILL_M: f32 = 1.04;
const EYE_CROUCHED_PITCH_M: f32 = 0.22;
/// Slower than this a crouched body counts as still, m/s (the data's
/// class: 24 rows under 0.1 m/s sit at 1.04, those at 0.1-0.5 m/s at 1.11).
const EYE_STILL_MPS: f32 = 0.1;

/// The height of the eyes (the bullet's origin) over the feet: `crouched`
/// or standing, at `speed` (m/s, ground) with the view at `pitch` (radians,
/// up is positive). The one place the crate gets an eye from: a body's own
/// ([`PlaceView::eye`]), a target's head in a sight test, a cover spot's.
pub fn eye_height(crouched: bool, speed: f32, pitch: f32) -> f32 {
    let sin = pitch.sin();
    if !crouched {
        EYE_STANDING_M + EYE_STANDING_PITCH_M * sin
    } else if speed < EYE_STILL_MPS {
        EYE_CROUCHED_STILL_M + EYE_CROUCHED_PITCH_M * sin
    } else {
        EYE_CROUCHED_M + EYE_CROUCHED_PITCH_M * sin
    }
}

/// The eye of a body at `feet` that holds still and looks level, standing
/// or `crouched`: a cover spot, a stand, a track (nothing is known of its
/// pose).
pub fn still_eye(feet: Vec3, crouched: bool) -> Vec3 {
    feet + Vec3::new(0.0, eye_height(crouched, 0.0, 0.0), 0.0)
}
/// The chest, where a shot is aimed.
pub const CHEST: f32 = 1.3;

pub use super::objective::Mode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundKind {
    Shot,
    Sprint,
    Reload,
    Switch,
    Use,
    Jump,
    /// A grenade pin pull (`Pocketed::Frag` or `Pocketed::Smoke`).
    PinPull,
    /// A bear trap went off under a body (`Tracker::snap`): the sound is the
    /// body's, heard at the loudness of its steps.
    Trap,
}

/// A sound a player made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sound {
    pub from: Place,
    pub kind: SoundKind,
    pub at: Vec3,
    pub time: u32,
    /// A shot's reach by the weapon that fired it, metres
    /// ([`super::shot_reach`]), where the shooter's weapon 1 is known.
    pub reach_m: Option<f32>,
}

/// A death seen in a world's statistics: who, where last reckoned, when.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Death {
    pub place: Place,
    pub at: Vec3,
    pub time: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BatteryState {
    /// Lying at a place (a spawner, or dropped).
    Free(Vec3),
    /// Carried; by whom, as far as can be told.
    Carried(Option<Place>),
    /// In a container, by its id.
    Home(u8),
}

/// One place of the match.
#[derive(Clone, Debug, PartialEq)]
pub struct PlaceView {
    pub place: Place,
    pub team: u8,
    pub bot: bool,
    /// Entered and not left.
    pub present: bool,
    pub alive: bool,
    pub feet: Vec3,
    pub yaw: f32,
    /// The view's pitch: the base pitch and, for a bot, its weapon's kick
    /// (`body::Estimate::view_pitch`).
    pub pitch: f32,
    pub velocity: [f32; 2],
    /// The keys held now.
    pub keys: u32,
    /// Part 0's health, `[0, 1]` (LIKELY the player's).
    pub health: f32,
    /// When this life began (`m_inserted_time_in_ms`).
    pub spawned: u32,
    pub kills: u32,
    pub deaths: u32,
    pub streak: u32,
    /// The number of a battery it carries.
    pub carrying: Option<usize>,
    /// The time of the world (or input) the body was last put right by.
    pub seen_at: u32,
    /// For a player: how late his inputs reach the server, ms (a running
    /// mean over his last accepted inputs, `Tracker::lateness`); 0 for a
    /// bot and until his first input. Not the world's age (`seen_at`).
    pub late_ms: u32,
    /// The time (ms) `feet` and `velocity` are for: a bot's last decided
    /// tick (up to [`super::encode::LEAD_TICKS`] past the clock), a human's
    /// reckoning to the clock. A bot's input for a tick runs then, so what
    /// it aims at is led from this to that tick (`reflex`, `lead_target`).
    pub known_at: u32,
    /// Active kit's `srp_quiet_steps_modifier` (`#2937`, mods `1410..1414`), clamped `0.0..=0.5`:
    /// shrinks audible footstep and landing range linearly by `(1.0 - quiet_steps)`.
    pub quiet_steps: f32,
    /// Whether the body's physical capsule or broken-legs state forces crouch even when
    /// `key::CROUCH` is not held (`capsule_crouch` under low cover / `LegGate::Stand`).
    pub capsule_crouched: bool,
    /// Feet from the last authoritative alive world snapshot (`BodyTrack::fix`), at [`Self::seen_at`].
    pub fix_feet: Option<Vec3>,
    /// Whether the last world snapshot's controller reported overlapping an enemy body
    /// (`m_colliding_with_player`).
    pub colliding_with_player: bool,
}

/// Maximum age of an authoritative world fix for point-blank smoke/collision drift recovery, ms.
pub const CLOSE_FIX_MAX_AGE_MS: u32 = 1_200;
/// Maximum timestamp skew between two players' world fixes for [`close_fix_contact`], ms.
const CLOSE_FIX_SKEW_MS: u32 = 1_000;
/// Maximum physical chest-to-chest capsule contact separation (two standing capsules ~0.8 m diameter).
const CLOSE_FIX_BODY_M: f32 = 1.25;

/// Detects when two living enemies were physically colliding chest-to-chest (`<= min(max_m, 1.25 m)`)
/// in their fresh authoritative world fixes (`fix_feet`), while dead-reckoning drifted them past
/// `max_m` because of enemy-to-enemy body collision (which `BodyTrack` does not simulate between
/// worlds). Intended strictly for smoke-vision fallback (`Miss::Smoke` / `PartsLook::Smoke`).
pub fn close_fix_contact(
    me: &PlaceView,
    enemy: &PlaceView,
    clock: u32,
    max_m: f32,
) -> Option<(Vec3, Vec3)> {
    if !(me.colliding_with_player || enemy.colliding_with_player) {
        return None;
    }
    let (my_fix, their_fix) = (me.fix_feet?, enemy.fix_feet?);
    if clock.saturating_sub(me.seen_at) > CLOSE_FIX_MAX_AGE_MS
        || clock.saturating_sub(enemy.seen_at) > CLOSE_FIX_MAX_AGE_MS
        || me.seen_at.abs_diff(enemy.seen_at) > CLOSE_FIX_SKEW_MS
    {
        return None;
    }
    let fix_dist = (my_fix - their_fix).length();
    if fix_dist > max_m.min(CLOSE_FIX_BODY_M) {
        return None;
    }
    let est_dist = (me.feet - enemy.feet).length();
    if est_dist <= max_m {
        return None;
    }
    let delta = their_fix - my_fix;
    let my_drift = me.feet - my_fix;
    let their_drift = enemy.feet - their_fix;
    let pushed_into = my_drift.x * delta.x + my_drift.z * delta.z > 0.0
        || their_drift.x * (-delta.x) + their_drift.z * (-delta.z) > 0.0;
    pushed_into.then_some((my_fix, their_fix))
}

impl PlaceView {
    pub fn crouched(&self) -> bool {
        self.keys & key::CROUCH != 0
    }

    /// Actual stance for grenade/smoke release height: crouched when either the crouch key is
    /// held or the body's capsule / broken-legs state forces crouch. Kept separate from
    /// [`Self::crouched`] so friendly-fire height checks and standing-stance checks keep using
    /// the key stance.
    pub fn throw_crouched(&self) -> bool {
        self.keys & key::CROUCH != 0 || self.capsule_crouched
    }

    /// Hypothetical standing copy of this view (clearing both crouch key and capsule crouch),
    /// used when evaluating whether standing up clears an obstacle for a throw.
    pub fn as_standing(&self) -> Self {
        Self {
            keys: self.keys & !key::CROUCH,
            capsule_crouched: false,
            ..self.clone()
        }
    }

    pub fn eye(&self) -> Vec3 {
        let up = eye_height(self.crouched(), self.speed(), self.pitch);
        self.feet + Vec3::new(0.0, up, 0.0)
    }

    pub fn chest(&self) -> Vec3 {
        let up = if self.crouched() { CHEST * 0.6 } else { CHEST };
        self.feet + Vec3::new(0.0, up, 0.0)
    }

    pub fn speed(&self) -> f32 {
        self.velocity[0].hypot(self.velocity[1])
    }
}

/// Timed batteries: what a player sees of the rule (`HUD-LEDGER.md`, `NextBattery`): the match's start (the clock), the
/// period and its give (the mode's config: `vi_spawn_time`, `vi_spawn_variation`), the batteries the mode has, and how many
/// came so far (a message to everyone at each). Not the rule's due time, which no HUD shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BatteryClock {
    /// The rule's start (`m_match_start_time_ms`), match ms.
    pub start: u32,
    pub every_ms: u32,
    pub give_ms: u32,
    /// The batteries announced so far (`m_available_victory_items_count`), and all the mode has.
    pub placed: u32,
    pub total: u32,
}

impl BatteryClock {
    /// The clock a player reads off the Timed rule's fields (`timed`) once the rule started, `total` the batteries the
    /// mode has: the map's `victory_items_count` (the server's map data), so a world with no statistics section still
    /// gives the clock.
    pub fn of_rule(timed: &survarium::v026g::match_msgs::snapshot::Timed, total: u32) -> Option<Self> {
        timed.started.then_some(Self {
            start: timed.match_start,
            every_ms: timed.spawn_time,
            give_ms: timed.spawn_variation,
            placed: timed.available,
            total,
        })
    }

    /// The next battery's mark: it comes within `give_ms` of `placed + 1` periods after the start (the rule's tick:
    /// `docs/notes/rules_and_score.md`, the stations); `None` once all came.
    pub fn next_mark(self) -> Option<u32> {
        (self.placed < self.total).then(|| self.start.saturating_add(self.every_ms.saturating_mul(self.placed + 1)))
    }
}

/// Timed batteries: the charging stations in play, by station in the map's order (`MapData::stations`): the minimap's
/// station icons, which every player sees from the match's start (`HUD-LEDGER.md`, `Minimap`). The game shows at most 5.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StationsInPlay(u8);

impl StationsInPlay {
    /// `in_play` by station; a station past the eighth is never in play (no map has more than 5).
    pub fn of(in_play: &[bool]) -> Self {
        debug_assert!(in_play.len() <= 8, "more stations than the mask holds: {}", in_play.len());
        Self(in_play.iter().take(8).enumerate().filter(|&(_, &on)| on).fold(0, |mask, (i, _)| mask | 1 << i))
    }

    pub fn has(self, station: usize) -> bool {
        station < 8 && self.0 & (1 << station) != 0
    }
}

/// A container and its count.
#[derive(Clone, Debug, PartialEq)]
pub struct ContainerView {
    pub id: u8,
    /// The team it belongs to.
    pub team: u8,
    pub at: Vec3,
    pub batteries: usize,
}

/// The match at one moment.
#[derive(Clone, Debug, PartialEq)]
pub struct MatchView {
    pub clock: u32,
    pub mode: Mode,
    /// Seconds left in play; the whole play time.
    pub time_left_s: f32,
    pub total_s: f32,
    /// Batteries home, or tickets in Team Deathmatch, by team.
    pub points: [u32; 2],
    pub places: Vec<PlaceView>,
    pub batteries: Vec<BatteryState>,
    /// By battery number: the HUD masks that came with the batteries
    /// (`WorldFacts::marks`); empty when that world gave none.
    pub marks: Vec<u32>,
    pub containers: Vec<ContainerView>,
    /// The sounds of the last few seconds.
    pub sounds: Vec<Sound>,
    /// The deaths of the last half minute.
    pub deaths: Vec<Death>,
    /// The time of the newest world.
    pub world_time: u32,
    /// Whether each team may still respawn.
    pub can_respawn: [bool; 2],
    /// Timed batteries: what the HUD and the messages show of the rule; `None` before the rule started.
    pub battery_clock: Option<BatteryClock>,
    /// Timed batteries: the stations in play (the minimap); `None` when the server could not draw them (map data older
    /// than version 9), so every station may be.
    pub stations_in_play: Option<StationsInPlay>,
    /// The fragmentation grenades thrown and not yet gone off, from the
    /// throw keys the server saw ([`super::live_grenades`]).
    pub grenades: Vec<LiveGrenade>,
    /// The smoke clouds thrown and not yet gone, from the same keys ([`super::smoke`]): those still in the air
    /// have a cloud to come, with no smoke yet.
    pub smoke: Clouds,
}

impl MatchView {
    pub fn place(&self, place: Place) -> Option<&PlaceView> {
        self.places.get(place)
    }

    /// The questions about what this match is won by.
    pub fn objective(&self) -> ObjectiveMap {
        self.mode.objective()
    }

    /// The living players of `team` (or not of it).
    pub fn team(&self, team: u8) -> impl Iterator<Item = &PlaceView> {
        self.places
            .iter()
            .filter(move |p| p.present && p.alive && p.team == team)
    }

    pub fn enemies_of(&self, team: u8) -> impl Iterator<Item = &PlaceView> {
        self.places
            .iter()
            .filter(move |p| p.present && p.alive && p.team != team)
    }

    pub fn container_of(&self, team: u8) -> Option<&ContainerView> {
        self.containers.iter().find(|c| c.team == team)
    }
}

/// What the match hands over each poll besides inputs and worlds.
#[derive(Clone, Debug, PartialEq)]
pub struct Clock {
    pub clock: u32,
    pub time_left_s: f32,
    pub total_s: f32,
    /// Play has begun: the start countdown is over. Before it the game
    /// holds the players where they stand, and the bots rest (the owner's
    /// word, 2026-10-16: the bots ran off while he waited the countdown).
    pub playing: bool,
}

/// What a trusted world says beyond the bodies (from the decoded
/// statistics and rules).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WorldFacts {
    pub time: u32,
    /// By place: (kills, deaths, streak).
    pub stats: Vec<(u32, u32, u32)>,
    pub points: Option<[u32; 2]>,
    /// By battery number.
    pub batteries: Vec<BatteryState>,
    /// By battery number: a lying battery's `m_spotted_mask`, the client's
    /// HUD (team `t`'s HUD shows it when bit `1 << t` is set); 0 for one
    /// carried or home. Empty when the world did not say.
    pub marks: Vec<u32>,
    /// By container id: the batteries in it.
    pub container_counts: Vec<usize>,
    /// Whether each team may still respawn (Team Deathmatch clears a
    /// team's when its tickets are out).
    pub can_respawn: Option<[bool; 2]>,
    /// Timed batteries: what the world says a player sees of the rule, once it started.
    pub battery_clock: Option<BatteryClock>,
    /// [Gap 13] The respawn rule's waiting places and when each respawns (`m_player_respawn_times`, absolute match ms);
    /// `None` when the world has no respawn rule.
    pub respawns: Option<Vec<(Place, u32)>>,
    /// [Gap 9] By place, its statistics' `last_killed_enemy_ms` (the time of its last kill; 0 none); empty: not used
    /// (`think.kill_time` off).
    pub kill_times: Vec<u32>,
    /// [Gap 2] By place, what the world says it carries (its inventory's `m_carried_item`, srp-validate's
    /// `InventoryHeader::carried`); empty: the world did not say.
    pub holders: Vec<Holding>,
    /// [fix-team logging] By place, its statistics' kills of the kinds the death record reads (`death_log::KillCounts`:
    /// headshot, melee, grenade, silent); empty: the world had no statistics.
    pub kill_kinds: Vec<super::death_log::KillCounts>,
}

/// [Gap 2] What a world says a place carries ([`WorldFacts::holders`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Holding {
    /// Its state was not read.
    #[default]
    Unread,
    /// No battery.
    Nothing,
    /// The battery whose carried id this is: an entry of the 255-entry active-objects table, which the battery rule fills
    /// first and in its own order, so the id is the rule's battery number (the exe read of `inventory::serialize`
    /// 0x2FE360, the rule's push 0x313F80..0x313F9D, attached before any player 0x2D3B40; checked on every world,
    /// [`ViewTracker::carriers_seen`]).
    Battery(u8),
}

impl Holding {
    /// Whether it carries a battery; `None`: not read.
    pub fn carries(self) -> Option<bool> {
        match self {
            Self::Unread => None,
            Self::Nothing => Some(false),
            Self::Battery(_) => Some(true),
        }
    }
}

/// Sounds are kept this long, ms.
const SOUNDS_KEPT_MS: u32 = 3_000;
/// Deaths are kept this long, ms.
const DEATHS_KEPT_MS: u32 = 30_000;
/// The carriers' numbers. Each is a GUESS unless it says otherwise;
/// measured on the battery bench (`real_bot_cost`) and the whole-match
/// soaks, which check the belief against the stand-in's truth (`carry:`
/// lines), and on the audit's match 0x4da3b51d.
///
/// A use this near a battery (feet, metres), this recently (ms), makes the
/// user a candidate for its carrier.
const CARRIER_USE_M: f32 = 4.0;
const CARRIER_USE_MS: u32 = 6_000;
/// The uses kept of each place.
const USES_KEPT: usize = 4;
/// A container's use box's middle over its place (`plays::Look::use_box`), metres. A lying battery's place is its box's
/// centre already (`docs/notes/using_the_world.md`): its use point is the place itself.
const USE_BOX_UP_M: f32 = 1.0;
/// A candidate's cost, metres: how far its use's ray passed the battery,
/// and this share of how far its feet were from it (the ray tells most:
/// a take passes within a fifth of a metre, a put-in at a container a
/// metre or more off a battery lying beside it)...
const CARRIER_FEET_SHARE: f32 = 0.25;
/// ... this more for a use pressed this long before the last world that
/// showed the battery lying (a take is instant on the key)...
const CARRIER_STALE_MS: u32 = 1_000;
const CARRIER_STALE_COST: f32 = 1.0;
/// ... and for a player who pressed no use within this of it, this more
/// than his distance (the old rule's nearest within 6 m).
const CARRIER_NEAR_M: f32 = 6.0;
const CARRIER_UNPRESSED_COST: f32 = 3.0;
/// The other candidates kept, likeliest first.
const CARRIER_OTHERS: usize = 4;
/// The believed carrier's uses at his own container (feet within this of
/// it, metres): after this many, each followed by a world this long after
/// it still showing the battery carried, he does not carry it, if another
/// candidate whose own use met the battery may (a put-in is a use on the
/// key; the PutIn play presses two a play, and is taken again).
/// The wait covers the put (`states[2].put_time` 0.6 s; the battery goes
/// in at its end) and the world's lag: at 1.5 s, in the owner's Cologne
/// match of 2026-10-24 the belief moved off the real carrier 1 s before
/// each of 3 put-ins went in, once to a bot 8 m off that had pressed
/// nothing (GUESS, 0.6 s + 2 s + slack).
const PUT_IN_NEAR_M: f32 = 2.5;
const PUT_IN_FAILS: usize = 3;
const PUT_IN_SEEN_MS: u32 = 3_000;
/// A believed carrier died, and the battery stayed carried this long
/// after: another candidate has it (the drop shows in the world after the
/// death's, about a second on).
const DEAD_CARRY_MS: u32 = 2_500;
/// A battery that fell this far from its believed carrier was not his
/// (a note), metres.
const FELL_OFF_M: f32 = 4.0;

/// A use pressed: when, where the feet were, and its ray (the eye and the
/// view's way).
#[derive(Clone, Copy, Debug, PartialEq)]
struct UsePress {
    time: u32,
    feet: Vec3,
    eye: Vec3,
    dir: Vec3,
}

impl UsePress {
    /// How far the use's ray, `ray_m` long, passes `point`, metres.
    fn miss(&self, point: Vec3, ray_m: f32) -> f32 {
        let along = (point - self.eye).dot(self.dir).clamp(0.0, ray_m);
        (self.eye + self.dir * along - point).length()
    }

    /// Whether `point` lies past the end of the use's ray: its length (`ray_m`) decides the miss.
    fn ends_short_of(&self, point: Vec3, ray_m: f32) -> bool {
        (point - self.eye).dot(self.dir) > ray_m
    }
}

/// What two features of the senses did in the match, by the team of the body concerned (A122: `sense.sprint_body_mps` and
/// `sense.use_ray_m` have no effect to see in a score, so these say whether they ran at all).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SenseActivity {
    /// Sprint sounds made, and the polls in which SPRINT and FORWARD were held and the body's speed or the key rule kept the
    /// sound from being made (`sense.sprint_body_mps`; always 0 with it off, where the keys alone make the sound).
    pub sprint_sounds: u64,
    pub sprint_quiet: u64,
    /// The carrier guesses of a battery that read one of this team's use presses, and those whose ray ended short of the
    /// battery (`sense.use_ray_m` decided the miss).
    pub use_judged: u64,
    pub use_short: u64,
}

/// What the view believes of a carried battery's carrier.
#[derive(Clone, Debug, Default, PartialEq)]
struct Carry {
    carrier: Option<Place>,
    /// Who else may have it, likeliest first, and whether their own use
    /// met it (else only near it).
    others: Vec<(Place, bool)>,
    /// Who it is not with: their put-ins failed, or they died and it
    /// stayed carried.
    not_with: Vec<Place>,
    /// The believed carrier's uses at his own container, ms.
    put_ins: Vec<u32>,
    /// Its believed carrier died, at the world's time.
    died: Option<u32>,
}

/// A candidate for a carrier: its cost, and its use's ray's miss and its
/// distance.
#[derive(Clone, Copy, Debug)]
struct Candidate {
    place: Place,
    cost: f32,
    miss: Option<f32>,
    distance: f32,
}

/// Cached per-tick projection of a human body (`BodyTrack::at`) so repeated
/// `Server::poll` calls within the same 50 ms tick reuse the result without
/// running BVH physics sweeps again.
#[derive(Clone, Debug)]
struct HumanProjection {
    estimate_time: u32,
    estimate_keys: u32,
    estimate_yaw_bits: u32,
    ticks_ahead: u32,
    grid_ptr: usize,
    kin: Kinematics,
    projected: Option<body::Estimate>,
}

#[derive(Clone, Debug, Default)]
struct PlaceState {
    team: u8,
    bot: bool,
    present: bool,
    body: BodyTrack,
    /// Profile speed settings kept on `PlaceState` so resetting `body` on
    /// disconnect preserves them when the player reconnects.
    prior_level: Option<f32>,
    speed_candidates: Vec<f32>,
    none_speed_level: Option<f32>,
    speed_bonuses: SpeedBonuses,
    /// Active kit's `srp_quiet_steps_modifier` (`#2937`), clamped `0.0..=0.5`.
    quiet_steps: f32,
    /// Cached `BodyTrack::at` for human places within the same 50 ms tick.
    projected: std::cell::RefCell<Option<HumanProjection>>,
    keys: u32,
    /// The last input's tick.
    last_input: Option<u32>,
    /// A running mean of how late his inputs came, ms.
    late: Option<f32>,
    alive: bool,
    health: f32,
    spawned: u32,
    stats: (u32, u32, u32),
    /// The last few uses pressed.
    uses: VecDeque<UsePress>,
    /// What its throw keys throw (`live_grenades::Throws`).
    throws: Throws,
    /// The press of its last throw ([`SAME_THROW_MS`]).
    last_throw: Option<u32>,
    last_shot: Option<u32>,
    /// The body's life (`BodyTrack::last_alive`) whose death the kill feed
    /// has a spot for: one spot a life.
    death_spotted: Option<u32>,
}

impl PlaceState {
    /// Mutable access to `body`, invalidating any cached human projection.
    fn body_mut(&mut self) -> &mut BodyTrack {
        *self.projected.borrow_mut() = None;
        &mut self.body
    }
}

/// A player's lateness is the mean of about this many of his last inputs
/// (a second or so of play).
const LATE_MEAN_INPUTS: f32 = 16.0;

/// The view's keeper.
pub struct Tracker {
    places: Vec<PlaceState>,
    mode: Mode,
    /// Container id → (team, place on the map).
    containers: Vec<(u8, Vec3)>,
    batteries: Vec<BatteryState>,
    marks: Vec<u32>,
    carries: Vec<Carry>,
    /// The time of the last world that said where the batteries are.
    batteries_time: u32,
    /// What the carriers' belief came to, for the log ([`Tracker::take_notes`]).
    notes: Vec<String>,
    container_counts: Vec<usize>,
    points: [u32; 2],
    can_respawn: [bool; 2],
    battery_clock: Option<BatteryClock>,
    stations_in_play: Option<StationsInPlay>,
    grenades: Vec<LiveGrenade>,
    throws: ThrowCounts,
    /// Smoke grenades in the hand, and the clouds they made ([`super::smoke`]): the clouds' one owner.
    smoke_throws: Vec<SmokeThrow>,
    /// Whether the listing of a grenade is noted (`grenade listed`, `throw key found no grenade`): on while one of the live
    /// list's switches is on (`Bots::poll` sets it from `avoid.bot_pockets` / `avoid.kit_in_use`), so a run with both off notes
    /// nothing new and its decisions digest is the old one's.
    listing_notes: bool,
    clouds: Vec<Cloud>,
    /// [smoke.bodies] The clouds the arc placed for a thrown grenade, until a world shows it ([`super::smoke::Flown`]).
    flown: Vec<Flown>,
    /// [smoke.bodies] A human's frags gone from the list ([`LiveGrenade::live_at`]) within [`super::smoke::LATE_BLAST_MS`]
    /// of their predicted blast, with their predicted rest: his frag can go off that late (his press), and its body must
    /// not take a cloud.
    spent_frags: Vec<(u32, Vec3)>,
    /// [smoke.bodies] Whether a world of this match showed a grenade's body: the worlds carry the grenades (the live
    /// server's do; the bench's and most tests' do not), so a cloud whose grenade none showed has none.
    bodies_read: bool,
    smoke_counts: SmokeCounts,
    sounds: VecDeque<Sound>,
    /// By place, the reach of a shot of its weapon 1 ([`super::shot_reach`]),
    /// where known.
    shot_reach: Vec<Option<f32>>,
    /// [Gap 13] By place, when the last world's respawn rule has it respawn ([`WorldFacts::respawns`]).
    respawn_at: Vec<Option<u32>>,
    /// [Gap 8] By place, its damage model's invulnerability end and fade in the last world.
    protection: Vec<(Option<u32>, u32)>,
    /// [Gap 8] By team, the spawn protection of its respawn points, ms.
    spawn_protection_ms: [Option<u32>; 2],
    /// [Gap 13] The mode's plain respawn delay, ms (`gameplay/game_modes/<mode>` `mode.parameters.respawn_time`, seconds:
    /// `survarium::v026g::maps::MapMode::respawn_time`), before a radio's shortening (the respawn rule 0x316AA0 through
    /// the getter 0x2D5AE0); `None` until the match sets it.
    plain_respawn_ms: Option<u32>,
    deaths: VecDeque<Death>,
    world_time: u32,
    /// [A318] The map's walker-mesh walls for the jump arc ([`body::walker_walls`]): the map's tactics' own, handed over with them
    /// ([`Self::set_walker_walls`], `Bots::tactics_ready`), built off the match loop; built here at the first use only for a
    /// tracker given a world without them (tests).
    walker: Option<Arc<RayTree>>,
    /// What the sprint-sound rule and the use ray did, by team (a carrier guess reads them through `&self`).
    activity: std::cell::Cell<[SenseActivity; 2]>,
    /// The length of the client's use ray the carrier guess counts a use press with, metres: the match-wide
    /// `SenseTuning::use_ray_m` ([`Self::with_use_ray_m`], `Bots::new_with`); [`mapdata::stands::USE_RAY_M`] for a
    /// tracker given none (tests).
    use_ray_m: f32,
    /// The bench only: by place, a bot seen as a human is, its body known
    /// this many ms before the clock (his ping and the input's way) and
    /// reckoned on from there to the clock ([`BodyTrack::seen_late`]). The
    /// bench's bots are otherwise known to their decided tick, which no
    /// live human is.
    #[cfg(test)]
    pub seen_late: Option<Vec<u32>>,
    /// [A318] The bench only: one place (the stand-in camper) reckoned by its own kin and world (`tests::standin_aim`'s pinned
    /// tuning, and his own world where the bench built him one), whatever the callers pass, so an A/B arm's kin and grid leave
    /// him alone. Unreachable on the server.
    #[cfg(test)]
    pub(crate) place_override: Option<(Place, Kinematics, std::sync::Arc<World>)>,
    /// The bench only (`SRP_BENCH_PING_JITTER`): each place's `seen_late`
    /// is off by a random walk within this many ms either way, one step a
    /// tick of at most [`JITTER_STEP_MS`] (the live lateness changes by
    /// 14 ms a tick at the 99th percentile), from the seed. Spikes of
    /// 150 ms are the live 90th percentile.
    #[cfg(test)]
    pub seen_jitter: (u32, u32),
    /// The walks: by place, the tick last drawn for and the offset there.
    #[cfg(test)]
    jitter_walks: std::cell::RefCell<Vec<(u32, i32)>>,
    /// The bench only: by place, the lateness above which the relay
    /// discards an input (`Game::late_relay_reach`): a body late by more is
    /// shown as it is, with no error, for the input never came (nor to
    /// the game's other clients).
    #[cfg(test)]
    pub seen_reach: Vec<u32>,
    /// TEST ONLY: number of `BodyTrack::at` evaluations made for human places in `view`.
    #[cfg(test)]
    human_at_calls: std::cell::Cell<u64>,
}

/// The most a bench jitter walk moves in a tick, ms.
#[cfg(test)]
pub const JITTER_STEP_MS: i32 = 14;

impl Tracker {
    /// `teams[place]`, `bots[place]`; `containers[id]` = (team, place).
    pub fn new(mode: Mode, teams: &[u8], bots: &[bool], containers: Vec<(u8, Vec3)>) -> Self {
        Self {
            places: teams
                .iter()
                .zip(bots)
                .map(|(&team, &bot)| PlaceState {
                    team,
                    bot,
                    health: 1.0,
                    throws: Throws::unread(Player::of(bot)),
                    ..PlaceState::default()
                })
                .collect(),
            mode,
            container_counts: vec![0; containers.len()],
            containers,
            batteries: Vec::new(),
            marks: Vec::new(),
            carries: Vec::new(),
            batteries_time: 0,
            notes: Vec::new(),
            points: [0, 0],
            can_respawn: [true, true],
            battery_clock: None,
            stations_in_play: None,
            grenades: Vec::new(),
            throws: ThrowCounts::default(),
            smoke_throws: Vec::new(),
            listing_notes: false,
            clouds: Vec::new(),
            flown: Vec::new(),
            spent_frags: Vec::new(),
            bodies_read: false,
            smoke_counts: SmokeCounts::default(),
            sounds: VecDeque::new(),
            shot_reach: Vec::new(),
            respawn_at: Vec::new(),
            protection: Vec::new(),
            spawn_protection_ms: [None, None],
            plain_respawn_ms: None,
            deaths: VecDeque::new(),
            world_time: 0,
            activity: Default::default(),
            #[cfg(test)]
            seen_late: None,
            #[cfg(test)]
            place_override: None,
            #[cfg(test)]
            seen_jitter: (0, 0),
            #[cfg(test)]
            jitter_walks: Default::default(),
            #[cfg(test)]
            seen_reach: Vec::new(),
            #[cfg(test)]
            human_at_calls: Default::default(),
            walker: None,
            use_ray_m: mapdata::stands::USE_RAY_M,
        }
    }

    /// The tracker with the use ray `m` metres long for its carrier guess (the match-wide `SenseTuning::use_ray_m`).
    pub fn with_use_ray_m(mut self, m: f32) -> Self {
        self.use_ray_m = m;
        self
    }

    /// TEST ONLY: number of `BodyTrack::at` evaluations made for human places in [`Self::view`].
    #[cfg(test)]
    pub fn human_at_calls(&self) -> u64 {
        self.human_at_calls.get()
    }

    /// [A318] The map's walker walls, built with its tactics (`TacticsBase`), so no tick or world builds them.
    pub fn set_walker_walls(&mut self, walls: Arc<RayTree>) {
        self.walker = Some(walls);
    }

    /// [A318] The jump arc's walls for `world`.
    fn arc_walls(&mut self, world: Option<&World>) -> Option<Arc<RayTree>> {
        let world = world?;
        Some(self.walker.get_or_insert_with(|| body::walker_walls(world)).clone())
    }

    /// The map's containers: by id, (team, place).
    pub fn containers(&self) -> &[(u8, Vec3)] {
        &self.containers
    }

    /// [carrier ahead] The batteries as the match has them (true places: what the carriers' ways made ahead are for, never what a
    /// bot knows).
    pub fn batteries(&self) -> &[BatteryState] {
        &self.batteries
    }

    /// The map's containers: by id, (team, place).
    pub fn set_containers(&mut self, containers: Vec<(u8, Vec3)>) {
        self.container_counts.resize(containers.len(), 0);
        self.containers = containers;
    }

    /// The jitter of a place's ping at `clock`, ms: a random walk within
    /// `seen_jitter`, a step at most [`JITTER_STEP_MS`] each tick, the same
    /// for a place and a seed, advanced to the tick of `clock` (asking again
    /// for it gives the same).
    #[cfg(test)]
    fn jitter(&self, place: usize, clock: u32) -> i32 {
        let (ms, seed) = self.seen_jitter;
        if ms == 0 {
            return 0;
        }
        let bound = ms as i32;
        let tick = clock / 50;
        let mut walks = self.jitter_walks.borrow_mut();
        if walks.len() <= place {
            walks.resize(place + 1, (tick, 0));
        }
        let (mut at, mut offset) = walks[place];
        while at < tick {
            at += 1;
            let mut z = u64::from(seed) << 32 | u64::from(at);
            z = z.wrapping_add((place as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^= z >> 31;
            let step = (z % (2 * JITTER_STEP_MS as u64 + 1)) as i32 - JITTER_STEP_MS;
            offset = (offset + step).clamp(-bound, bound);
        }
        walks[place] = (at, offset);
        offset
    }

    /// A player's input reached the server `late_ms` after its tick: his
    /// running mean of that (each input weighs 1/[`LATE_MEAN_INPUTS`]),
    /// which the view gives as [`PlaceView::late_ms`]. Called for an input
    /// the server accepted, not one it discarded for being later than
    /// the relay's reach.
    pub fn lateness(&mut self, place: Place, late_ms: u32) {
        if let Some(state) = self.places.get_mut(place) {
            let late = late_ms as f32;
            state.late = Some(state.late.map_or(late, |mean| {
                mean + (late - mean) / LATE_MEAN_INPUTS
            }));
        }
    }

    /// TEST ONLY: the tick of the last input taken for `place`.
    #[cfg(test)]
    pub fn last_input(&self, place: Place) -> Option<u32> {
        self.places.get(place).and_then(|state| state.last_input)
    }

    /// A place added (a late joiner).
    pub fn push_place(&mut self, team: u8) {
        self.places.push(PlaceState {
            team,
            health: 1.0,
            ..PlaceState::default()
        });
    }

    pub fn entered(&mut self, place: Place, entered: bool) {
        if let Some(state) = self.places.get_mut(place) {
            state.present = entered;
            if !entered {
                if state.alive || state.body.estimate().is_some() {
                    log::debug!("tracker: place {place} left; clearing body and alive state");
                }
                state.alive = false;
                state.keys = 0;
                let prior_level = state.prior_level;
                let candidates = state.speed_candidates.clone();
                let none_speed_level = state.none_speed_level;
                let speed_bonuses = state.speed_bonuses;
                let body = state.body_mut();
                *body = BodyTrack::default();
                body.set_prior_level(prior_level);
                body.set_speed_bonuses(speed_bonuses);
                if !candidates.is_empty() {
                    body.set_speed_candidates(candidates);
                }
                body.set_none_speed_level(none_speed_level);
            }
        }
    }

    pub fn body(&self, place: Place) -> Option<&BodyTrack> {
        self.places.get(place).map(|state| &state.body)
    }

    /// The other place whose last world shows it alive nearest to `feet` on the same floor (within a storey's
    /// step): how far in the plane, metres, and whether it is a friend of `place` or an enemy. Enemies block a
    /// body in the game, friends pass through it (the J0 bodies files).
    pub fn neighbour_of(&self, place: Place, feet: Vec3) -> Option<Beside> {
        let mine = self.places.get(place)?.team;
        self.places
            .iter()
            .enumerate()
            .filter(|&(other, _)| other != place)
            .filter_map(|(other, state)| {
                let at = state.body.fix().filter(|fix| fix.alive).and_then(|fix| fix.feet)?;
                ((at.y - feet.y).abs() < NEAR_FLOOR_M).then(|| Beside {
                    place: other,
                    distance_m: at.distance_xz(feet),
                    enemy: state.team != mine,
                })
            })
            .min_by(|a, b| a.distance_m.total_cmp(&b.distance_m))
    }

    /// Every place's shot reach, metres ([`super::shot_reach`]), by place.
    pub fn set_shot_reach(&mut self, reach: Vec<Option<f32>>) {
        self.shot_reach = reach;
    }

    /// [Gap 6] One place's shot reach, metres: its weapon in hands changed.
    /// [A393] The reach `place`'s shots are heard at (its weapon in hands), m; `None`: not known.
    pub fn shot_reach_of(&self, place: Place) -> Option<f32> {
        self.shot_reach.get(place).copied().flatten()
    }

    pub fn set_shot_reach_of(&mut self, place: Place, reach: Option<f32>) {
        if self.shot_reach.len() <= place {
            self.shot_reach.resize(place + 1, None);
        }
        self.shot_reach[place] = reach;
    }

    /// The speed level each place's profile gives (by place), taken for a
    /// body until a world shows its own (`BodyTrack::set_prior_level`).
    pub fn set_prior_levels(&mut self, levels: &[Option<f32>]) {
        for (state, &level) in self.places.iter_mut().zip(levels) {
            state.prior_level = level;
            state.body_mut().set_prior_level(level);
        }
    }

    /// [A331] `place`'s kit in use's computed speed factors ([`BodyTrack::set_speed_candidates`]).
    pub fn set_speed_candidates(&mut self, place: Place, candidates: Vec<f32>) {
        if let Some(state) = self.places.get_mut(place) {
            state.speed_candidates = candidates.clone();
            state.body_mut().set_speed_candidates(candidates);
        }
    }

    /// `place`'s active kit empty-hands speed factor (`KitSpeeds::none`; [`BodyTrack::set_none_speed_level`]).
    pub fn set_none_speed_level(&mut self, place: Place, level: Option<f32>) {
        if let Some(state) = self.places.get_mut(place) {
            state.none_speed_level = level;
            state.body_mut().set_none_speed_level(level);
        }
    }

    /// Per-place rev 76-78 movement bonuses (`aim_sum`, `crouch_speed`, `backpedal_speed`) of `place`'s active kit.
    pub fn set_speed_bonuses(&mut self, place: Place, bonuses: SpeedBonuses) {
        if let Some(state) = self.places.get_mut(place) {
            state.speed_bonuses = bonuses;
            state.body_mut().set_speed_bonuses(bonuses);
        }
    }

    /// Active kit's `srp_quiet_steps_modifier` (`#2937`), clamped `0.0..=0.5`.
    pub fn set_quiet_steps(&mut self, place: Place, quiet_steps: f32) {
        if let Some(state) = self.places.get_mut(place) {
            state.quiet_steps = if quiet_steps.is_finite() { quiet_steps.clamp(0.0, 0.5) } else { 0.0 };
        }
    }

    /// [A313] The legs' term of the speed factor `place`'s body moves by ([`BodyTrack::set_legs`]).
    pub fn set_legs(&mut self, place: Place, factor: Option<f32>) {
        if let Some(state) = self.places.get_mut(place) {
            state.body_mut().set_legs(factor);
        }
    }

    /// [A325f] The legs' `leg_damage` gate on `place`'s body's moves ([`BodyTrack::set_leg_damage`]).
    pub fn set_leg_damage(&mut self, place: Place, legs: super::legs::LegDamage) {
        if let Some(state) = self.places.get_mut(place) {
            state.body_mut().set_leg_damage(legs);
        }
    }

    /// [F42] A world's crouch selector state for `place`'s body ([`BodyTrack::set_creep`]).
    pub fn set_creep(&mut self, place: Place, at: u32, creep: super::body::Creep) {
        if let Some(state) = self.places.get_mut(place) {
            state.body_mut().set_creep(at, creep);
        }
    }

    /// [2e] A world's recent hits on `place`'s body ([`BodyTrack::set_hits`]).
    pub fn set_hits(&mut self, place: Place, hits: &[(u32, f32)]) {
        if let Some(state) = self.places.get_mut(place) {
            state.body_mut().set_hits(hits);
        }
    }

    /// [A388 (e) gap 5] A world's word on `place`'s reload ([`BodyTrack::world_reload`]). Returns whether its gates changed.
    pub fn world_reload(&mut self, place: Place, at: u32, until: u32) -> bool {
        self.places.get_mut(place).is_some_and(|state| state.body_mut().world_reload(at, until))
    }

    /// [A388 (e)] A world's word on `place`'s tube reload loop ([`BodyTrack::world_tube_reload`]).
    pub fn world_tube_reload(&mut self, place: Place, at: u32, under_way: bool) -> bool {
        self.places.get_mut(place).is_some_and(|state| state.body_mut().world_tube_reload(at, under_way))
    }

    /// [2e] A bot's own sprint gates for its body: its last reload (from, until), its gun's `aim_time`, ms, and its reckoned bar's
    /// low flag ([`BodyTrack::note_reload`], [`BodyTrack::set_aim_out_ms`], [`BodyTrack::set_low_stamina`]).
    pub fn set_own_gates(&mut self, place: Place, reload: Option<(u32, u32)>, aim_out_ms: u32, low_stamina: bool) {
        if let Some(state) = self.places.get_mut(place) {
            let body = state.body_mut();
            if let Some((from, until)) = reload {
                body.note_reload(from, until);
            }
            body.set_aim_out_ms(aim_out_ms);
            body.set_low_stamina(low_stamina);
        }
    }

    /// A world's low-stamina flag for `place`'s body ([`BodyTrack::set_low_stamina`]):
    /// propagates a human player's exhausted stamina into its reckoned sprint gate between worlds.
    pub fn set_low_stamina(&mut self, place: Place, low_stamina: bool) {
        if let Some(state) = self.places.get_mut(place) {
            state.body_mut().set_low_stamina(low_stamina);
        }
    }

    /// [A318] Whether a jump `place`'s body presses next would go ([`BodyTrack::set_may_jump`]).
    pub fn set_may_jump(&mut self, place: Place, may: bool) {
        if let Some(state) = self.places.get_mut(place) {
            state.body_mut().set_may_jump(may);
        }
    }

    /// What each place's throw keys throw, by place (decided where the profiles are read).
    pub fn set_throws(&mut self, throws: Vec<Throws>) {
        for (state, throws) in self.places.iter_mut().zip(throws) {
            state.throws = throws;
        }
    }

    /// A world says `place` is in its kit `kit` (`players::Supplies::kit`): its throw keys act on that kit's
    /// pockets. A kit the profile does not have is counted and the kit in use stays.
    pub fn kit_in_use(&mut self, place: Place, kit: usize) {
        let Some(pockets) = self.places.get_mut(place).and_then(|state| state.throws.pockets_mut()) else {
            return;
        };
        match pockets.kit(kit) {
            Some(kit) => pockets.use_kit(kit),
            None => self.throws.unknown_kit += 1,
        }
    }

    /// [Gap 11] A world made at `time` shows a server bot's pockets of its kit `kit` holding `stacks`: its pockets hold
    /// the world's units ([`KitPockets::read`]). Only a bot's own (`Throws::Bot`): what another body carries is not shown
    /// to a player, so a human's pockets stay counted from the presses.
    pub fn own_stacks(&mut self, place: Place, kit: usize, time: u32, stacks: [Option<super::pockets::WorldStack>; 6]) {
        let Some(Throws::Bot(pockets)) = self.places.get_mut(place).map(|state| &mut state.throws) else {
            return;
        };
        let Some(kit) = pockets.kit(kit) else {
            return;
        };
        let read = pockets.read(kit, time, stacks);
        self.throws.stacks.read += read.read;
        self.throws.stacks.changed += read.changed;
        self.throws.stacks.held += read.held;
    }

    /// The fragmentation grenades in the match now.
    pub fn live_grenades(&self) -> &[LiveGrenade] {
        &self.grenades
    }

    /// What the throw keys came to so far.
    pub fn throw_counts(&self) -> ThrowCounts {
        self.throws
    }

    /// What the sprint-sound rule and the use ray did so far, by team.
    pub fn sense_activity(&self) -> [SenseActivity; 2] {
        self.activity.get()
    }

    fn count_activity(&self, team: u8, count: impl FnOnce(&mut SenseActivity)) {
        let mut all = self.activity.get();
        count(&mut all[usize::from(team & 1)]);
        self.activity.set(all);
    }

    /// Notes the listing decisions from now on, or stops.
    pub fn note_listings(&mut self, on: bool) {
        self.listing_notes = on;
    }

    /// The fragmentation grenades `place` holds now in its kit in use, where its pockets are known ([`Throws::frags_left`]).
    pub fn frags_left(&self, place: Place) -> Option<u16> {
        self.places.get(place)?.throws.frags_left()
    }

    /// [smoke] The quick-use key that throws a smoke from `place`'s kit in use now ([`Throws::smoke_key`]).
    pub fn smoke_key(&self, place: Place) -> Option<u32> {
        self.places.get(place)?.throws.smoke_key()
    }

    /// The smoke clouds in the match now, those still in the air included ([`super::smoke`]).
    pub fn clouds(&self) -> &[Cloud] {
        &self.clouds
    }

    /// What the smoke throw keys came to so far, by the thrower's team.
    pub fn smoke_counts(&self) -> SmokeCounts {
        self.smoke_counts
    }

    /// The launched grenades a trusted world made at `time` shows (`match_msgs::grenades`): a smoke's cloud is put where its
    /// grenade goes off (on the floor under it), in place of the arc's prediction.
    ///
    /// - **Which throw a body is** ([`Self::pair_body`]): the cloud already placed on it by its id; else the throw (a cloud
    ///   still on the arc, or a frag) whose blast is the body's within [`super::smoke::BLAST_MATCH_MS`]; else, for a body
    ///   no throw takes so, a human's cloud still on the arc whose grenade went off later by up to
    ///   [`super::smoke::LATE_BLAST_MS`] (his press). In each pass the best match goes first ([`Self::assign`]). The
    ///   world's blast is the press plus the fuse on the 50 ms grid (PROVEN, `match_msgs::grenades`), so a cloud paired
    ///   takes it as its pour time.
    /// - **Where** ([`Self::place_cloud`]): a body at rest ([`Motion::Resting`]) where it lies ([`Placed::Seen`]); a
    ///   moving one carried on to its blast ([`super::smoke::carried_on`], [`Placed::LastSeen`]). A later sighting wins,
    ///   but a moving one never moves a cloud a sighting at rest placed.
    /// - A cloud still on the arc with a body in its own or its late window this world, paired or not and whoever threw
    ///   it, is not proven absent ([`Flown::shown`]): a bot's blast came 150 ms late once in the live matches (1 of about
    ///   370 clouds with a grenade), and such a cloud stays on the arc as before rather than being dropped.
    ///
    /// One note for the first placing of each cloud, and for any later one that moves it
    /// [`super::smoke::BODY_NOTE_M`] or more.
    ///
    /// [`Placed::Seen`]: super::smoke::Placed::Seen
    /// [`Placed::LastSeen`]: super::smoke::Placed::LastSeen
    pub fn grenade_bodies(&mut self, bodies: &[GrenadeBody], world: Option<&World>, time: u32) {
        use super::smoke::Placed;
        self.bodies_read = true;
        let shown: Vec<CloudKey> = self
            .clouds
            .iter()
            .filter(|c| c.placed == Placed::Arc)
            .filter(|c| bodies.iter().any(|b| [Window::Own, Window::Late].iter().any(|w| w.takes(c.pours.0, b.blast.0))))
            .map(Cloud::key)
            .collect();
        for flown in self.flown.iter_mut().filter(|f| shown.contains(&f.key)) {
            flown.shown += 1;
        }
        // By id or in the blast's own window first, for every body: a late pairing never takes a cloud whose own body
        // this world shows too.
        let late = self.assign(bodies.iter().collect(), Window::Own, world, time);
        self.assign(late, Window::Late, world, time);
    }

    /// Pairs `bodies` with the clouds `window` takes them for ([`Self::pair_body`]), the best match first, each body and
    /// each cloud once, and places them ([`Self::place_cloud`]). Returns the bodies no throw in the window was for.
    fn assign<'b>(
        &mut self,
        bodies: Vec<&'b GrenadeBody>,
        window: Window,
        world: Option<&World>,
        time: u32,
    ) -> Vec<&'b GrenadeBody> {
        let mut offers: Vec<(f32, usize, usize)> = Vec::new();
        let mut none = Vec::new();
        for (b, body) in bodies.iter().enumerate() {
            match self.pair_body(body, window) {
                Pairing::Clouds(clouds) if clouds.is_empty() => none.push(*body),
                Pairing::Clouds(clouds) => offers.extend(clouds.into_iter().map(|(index, match_m)| (match_m, b, index))),
                Pairing::NotCloud => {}
            }
        }
        offers.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut bodies_taken, mut clouds_taken) = (Vec::new(), Vec::new());
        for (_, b, index) in offers {
            if bodies_taken.contains(&b) || clouds_taken.contains(&index) {
                continue;
            }
            bodies_taken.push(b);
            clouds_taken.push(index);
            self.place_cloud(index, bodies[b], world, time, window == Window::Late);
        }
        none
    }

    /// Whether a grenade going off at `blast` may be `cloud`'s by the late window: a human's cloud only (a bot's press is
    /// the server's own input, its blast on time).
    fn late_for(&self, cloud: &Cloud, blast: u32) -> bool {
        self.places.get(cloud.by).is_some_and(|state| !state.bot) && Window::Late.takes(cloud.pours.0, blast)
    }

    /// Which throws `body` may be ([`Self::grenade_bodies`]): the cloud already placed on it by its id; else the clouds
    /// still on the arc whose predicted blast `window` takes (by [`Window::Late`] a human's only), each with how well it
    /// matches, unless a frag may be it: a listed one whose predicted blast is within [`super::smoke::BLAST_MATCH_MS`],
    /// or a human's (listed, or spent within [`super::smoke::LATE_BLAST_MS`]) whose blast either window takes, in both
    /// passes (his frag goes off as late as his smoke; a bot's frag, like its smoke, on time):
    /// - a body at rest: by the clouds' predicted rests; a frag's predicted rest nearer than the nearest cloud's takes it;
    /// - a moving body: by the throw's path ([`Flown::path_m`]; a cloud with no launch record, by its rest); any such frag
    ///   takes it (a body in flight is between its thrower and its rest, and a frag thrown back along a smoke's line is
    ///   not told from it there; the drop waits, [`Flown::shown`]).
    fn pair_body(&self, body: &GrenadeBody, window: Window) -> Pairing {
        use super::smoke::Placed;
        let at = Vec3::from_array(body.place.0);
        let blast = body.blast.0;
        let by_id = self.clouds.iter().position(
            |c| matches!(c.placed, Placed::Seen { id, .. } | Placed::LastSeen { id, .. } if id == body.id),
        );
        if let Some(index) = by_id {
            return Pairing::Clouds(vec![(index, 0.0)]);
        }
        let frag_m = self
            .grenades
            .iter()
            .filter_map(|g| match g.phase {
                Phase::Flying { rest, .. } | Phase::InDeadHand { at: rest, .. } => {
                    Some((g.blast_at(), rest, g.whose == Whose::Human))
                }
                Phase::Pressed { .. } => None,
            })
            .chain(self.spent_frags.iter().map(|&(predicted, rest)| (predicted, rest, true)))
            .filter(|&(predicted, _, human)| {
                Window::Own.takes(predicted, blast) || (human && Window::Late.takes(predicted, blast))
            })
            .map(|(_, rest, _)| rest.distance_xz(at))
            .min_by(f32::total_cmp);
        let moving = matches!(body.motion, Motion::Moving(_));
        if moving && frag_m.is_some() {
            return Pairing::NotCloud;
        }
        let clouds: Vec<(usize, f32, f32)> = self
            .clouds
            .iter()
            .enumerate()
            .filter(|(_, c)| c.placed == Placed::Arc)
            .filter(|(_, c)| match window {
                Window::Own => window.takes(c.pours.0, blast),
                Window::Late => self.late_for(c, blast),
            })
            .map(|(index, c)| {
                let rest_m = c.centre.distance_xz(at);
                let path_m = self.flown.iter().find(|f| f.key == c.key()).map_or(rest_m, |f| f.path_m(c.centre, at));
                (index, if moving { path_m } else { rest_m }, rest_m)
            })
            .collect();
        let nearest_rest_m = clouds.iter().map(|c| c.2).min_by(f32::total_cmp);
        match (nearest_rest_m, frag_m) {
            (Some(rest_m), Some(frag_m)) if frag_m < rest_m => Pairing::NotCloud,
            (None, Some(_)) => Pairing::NotCloud,
            _ => Pairing::Clouds(clouds.into_iter().map(|(index, match_m, _)| (index, match_m)).collect()),
        }
    }

    /// Puts cloud `index` where `body`, as the world made at `time` shows it, goes off ([`Self::grenade_bodies`]), its
    /// blast the cloud's pour time; `late`: paired by a blast later than the predicted pour.
    fn place_cloud(&mut self, index: usize, body: &GrenadeBody, world: Option<&World>, time: u32, late: bool) {
        use super::smoke::{BODY_NOTE_M, Carried, Placed};
        let Some(cloud) = self.clouds.get_mut(index) else {
            return;
        };
        let seen = Vec3::from_array(body.place.0);
        let left_ms = body.blast.0.saturating_sub(time);
        let (rest, moving) = match body.motion {
            Motion::Resting => (seen, None),
            // A sighting at rest stands: the body was where it goes off.
            Motion::Moving(_) if matches!(cloud.placed, Placed::Seen { .. }) => return,
            Motion::Moving(velocity) => {
                let mesh = world.map(|world| &*world.sight);
                let (rest, carried) = super::smoke::carried_on(seen, Vec3::from_array(velocity.0), left_ms, mesh);
                (rest, Some((velocity.speed(), carried)))
            }
        };
        let floor = world.and_then(|world| super::smoke::floor_under(&world.sight, rest));
        let centre = floor.map_or(rest, |y| Vec3::new(rest.x, y, rest.z));
        let moved = cloud.centre.distance_xz(centre);
        let was = cloud.placed;
        let predicted = cloud.pours;
        let team = usize::from(cloud.team & 1);
        let dm = (moved * 10.0).round() as u32;
        let counts = &mut self.smoke_counts;
        match (was, moving) {
            // The arc's error, against the first sighting.
            (Placed::Arc, None) => {
                counts.bodies_seen[team] += 1;
                counts.moved_dm[team] += dm;
            }
            (Placed::Arc, Some(_)) => {
                counts.last_seen[team] += 1;
                counts.last_seen_dm[team] += dm;
            }
            (Placed::LastSeen { .. }, None) => counts.last_rested[team] += 1,
            _ => {}
        }
        if late {
            counts.late_paired[team] += 1;
        }
        if was == Placed::Arc || moved >= BODY_NOTE_M {
            let from = match was {
                Placed::Arc => "the arc's rest",
                Placed::DeadHand => "the dead thrower's body",
                Placed::Switch => "the dead thrower's body (Dead Man's Switch)",
                Placed::Seen { .. } | Placed::LastSeen { .. } => "its last sighting",
            };
            let paired = if late {
                format!(
                    "; paired by the body (blast {} ms after the predicted pour at {} ms)",
                    body.blast.0.saturating_sub(predicted.0),
                    predicted.0
                )
            } else {
                String::new()
            };
            let (id, by) = (body.id.0, cloud.by);
            self.notes.push(match moving {
                None => format!(
                    "smoke cloud by player {by} put on its grenade {id} at rest at ({:.1}, {:.1}, {:.1}) in the world at {time} ms: {moved:.1} m from {from}{paired}",
                    seen.x, seen.y, seen.z
                ),
                Some((speed, carried)) => format!(
                    "smoke cloud by player {by} put on its grenade {id} last seen moving at {speed:.1} m/s at ({:.1}, {:.1}, {:.1}) in the world at {time} ms, {left_ms} ms before its blast: {} ({:.1}, {:.1}, {:.1}), {moved:.1} m from {from}{paired}",
                    seen.x,
                    seen.y,
                    seen.z,
                    match carried {
                        Carried::AsSeen => "goes off there,",
                        Carried::Flown => "flown on to",
                    },
                    centre.x,
                    centre.y,
                    centre.z
                ),
            });
        }
        cloud.centre = centre;
        cloud.pours = MatchMs(body.blast.0);
        cloud.placed = match moving {
            None => Placed::Seen { world_ms: time, id: body.id },
            Some(_) => Placed::LastSeen { world_ms: time, id: body.id },
        };
    }

    /// [smoke.bodies] The launch record of `cloud`, launched at `launched` from the release point `from`: its body is
    /// looked for from the launch, a human's from [`super::smoke::LATE_BLAST_MS`] later (his press, and so his launch,
    /// can come that much after the server's).
    fn flown_of(&self, cloud: &Cloud, launched: MatchMs, from: Vec3) -> Flown {
        let human = self.places.get(cloud.by).is_some_and(|state| !state.bot);
        let body_from = if human { launched.plus(super::smoke::LATE_BLAST_MS) } else { launched };
        Flown { key: cloud.key(), launched, body_from, from, pours: cloud.pours, worlds: 0, shown: 0 }
    }

    /// [smoke.bodies] Drops each thrown cloud whose grenade no world of its flight showed, once its pour time comes
    /// ([`Flown::unseen`]): its thrower died between the press and the launch (the world that shows the death came after
    /// the launch's poll), or the game took no throw. In the 13 logged live matches 17 thrown clouds had no grenade in any
    /// world, each hiding for 26 s at 7.2-25.9 m from the thrower, behind 192 "lost to smoke" notes, while every real smoke
    /// grenade was seen; replayed through this rule, 15 of them are dropped, no real cloud is, and 2 stay as before (a
    /// body of another grenade in the window; worlds 2 s apart around a human's throw). Keeps the launch records of the
    /// clouds still on the arc only.
    fn drop_unseen(&mut self, now: MatchMs) {
        use super::smoke::Placed;
        let clouds = &self.clouds;
        self.flown
            .retain(|flown| clouds.iter().any(|c| c.key() == flown.key && c.placed == Placed::Arc));
        let bodies_read = self.bodies_read;
        let unseen: Vec<Flown> = self.flown.iter().filter(|f| f.unseen(now, bodies_read)).copied().collect();
        if unseen.is_empty() {
            return;
        }
        self.flown.retain(|flown| !flown.unseen(now, bodies_read));
        for flown in unseen {
            let Some(index) = self.clouds.iter().position(|c| c.key() == flown.key) else {
                continue;
            };
            let cloud = self.clouds.remove(index);
            self.smoke_counts.no_grenade[usize::from(cloud.team & 1)] += 1;
            let thrower = match self.places.get(cloud.by).map(|state| state.alive) {
                Some(false) => match self.deaths.iter().rev().find(|death| death.place == cloud.by) {
                    Some(death) => format!("thrower dead since {} ms", death.time),
                    None => "thrower dead".to_string(),
                },
                _ => "thrower alive".to_string(),
            };
            self.notes.push(format!(
                "smoke cloud by player {} (team {}) at ({:.1}, {:.1}, {:.1}) dropped at its blast at {} ms: no grenade in any world ({} worlds since the launch at {} ms; {thrower})",
                cloud.by, cloud.team, cloud.centre.x, cloud.centre.y, cloud.centre.z, cloud.pours.0, flown.worlds, flown.launched.0
            ));
        }
    }

    /// A cloud put in the match as if thrown (tests: a bench or a probe with no human thrower).
    #[cfg(test)]
    pub fn add_cloud(&mut self, cloud: Cloud) {
        self.clouds.push(cloud);
    }

    /// A frag listed as thrown (tests: a replay of a match's listings).
    #[cfg(test)]
    pub fn add_listed_frag(&mut self, grenade: LiveGrenade) {
        self.grenades.push(grenade);
    }

    /// A cloud put in the match as thrown at `launched` from the release point `from` (tests: its launch record,
    /// [`Flown`]).
    #[cfg(test)]
    pub fn add_thrown_cloud(&mut self, cloud: Cloud, launched: u32, from: Vec3) {
        let flown = self.flown_of(&cloud, MatchMs(launched), from);
        self.flown.push(flown);
        self.clouds.push(cloud);
    }

    /// The clouds, to change one (tests).
    #[cfg(test)]
    pub fn clouds_mut_for_test(&mut self) -> &mut [Cloud] {
        &mut self.clouds
    }

    /// An input of `place` for the tick `time` (a human's as relayed, a
    /// bot's as made, its pitch turn with the part its kick took and the
    /// kick after it: `body::BodyTrack::decided`): its body moves on, and
    /// its sounds are heard.
    #[allow(clippy::too_many_arguments)]
    pub fn input(
        &mut self,
        place: Place,
        time: u32,
        keys: u32,
        turn: (f32, f32),
        kick: f32,
        kin: &Kinematics,
        world: Option<&World>,
    ) {
        #[cfg(test)]
        let over = self.override_of(place);
        #[cfg(test)]
        let (kin, world) = match &over {
            Some((kin, own)) => (kin, Some(&**own)),
            None => (kin, world),
        };
        let walls = self.arc_walls(world);
        let Some(state) = self.places.get_mut(place) else {
            return;
        };
        if state.last_input.is_some_and(|last| time <= last) {
            return;
        }
        state.last_input = Some(time);
        // A command in the quick bits (bit 29) is no quick-use key: the game plays the input without them.
        let played = played_keys(keys);
        if played != keys && keys & key::QUICK_ALL != 0 {
            self.throws.chord_commands += 1;
            if self.listing_notes {
                self.notes.push(format!("bit-29 command read as no quick key: place {place} actions {keys:#x} at {time}"));
            }
        }
        let keys = played;
        let pressed = keys & !state.keys;
        let released = state.keys & !keys;
        state.keys = keys;
        // A throw key let go: the release of the throws it began (the client's launch follows it, `arc::launch_at`).
        // A late release arriving at or after the fuse end is ignored so it cannot turn a hand-cooked throw into a post-fuse launch.
        if released & THROW_KEYS != 0 {
            for grenade in self.grenades.iter_mut().filter(|g| g.by == place) {
                let blast = grenade.blast_at();
                if let Phase::Pressed { keys: began, release: release @ None } = &mut grenade.phase
                    && released & *began != 0
                    && time < blast
                {
                    *release = Some(time);
                }
            }
            for throw in self.smoke_throws.iter_mut().filter(|t| t.by == place && t.release.is_none()) {
                let fuse_end = throw.press.0.saturating_add(throw.grenade.cloud.fuse_ms);
                if released & throw.keys != 0 && time < fuse_end {
                    throw.release = Some(MatchMs(time));
                }
            }
        }
        let body = state.body_mut();
        body.set_walls(walls);
        body.decided(time, keys, turn, kick, kin, world.map(|world| &*world.grid));
        let Some(estimate) = state.body.estimate().copied() else {
            return;
        };
        let at = estimate.feet;
        let reach_m = self.shot_reach.get(place).copied().flatten();
        let mut heard = |kind| {
            self.sounds.push_back(Sound {
                from: place,
                kind,
                at,
                time,
                reach_m: (kind == SoundKind::Shot).then_some(reach_m).flatten(),
            });
        };
        if pressed & key::FIRE != 0 {
            heard(SoundKind::Shot);
            state.last_shot = Some(time);
        }
        if pressed & key::RELOAD != 0 {
            heard(SoundKind::Reload);
        }
        if pressed & (key::WEAPON_1 | key::WEAPON_2) != 0 {
            heard(SoundKind::Switch);
        }
        if pressed & key::USE != 0 {
            heard(SoundKind::Use);
        }
        if pressed & key::JUMP != 0 {
            heard(SoundKind::Jump);
        }
        if pressed & THROW_KEYS != 0
            && state.last_throw.is_none_or(|last| time >= last + SAME_THROW_MS)
        {
            let bots_frag = *Grenade::bots();
            let mut kit = 0;
            // The thrower's technical skills (client patch 180): a human's kit in use; a bot takes none.
            let mut technical = technical_skills::Skills::default();
            let thrown = match &mut state.throws {
                Throws::Human(pockets) => {
                    kit = pockets.in_use().get();
                    technical = pockets.technical();
                    self.throws.quick_rules_differ += u32::from(pockets.quick_rules_differ(pressed));
                    match pockets.throw_grenade(pressed, time) {
                        Some((item, grenade)) => Some((item, grenade, Whose::Human)),
                        // The client throws nothing: counted.
                        None => {
                            self.throws.human_empty += 1;
                            if self.listing_notes {
                                self.notes
                                    .push(format!("throw key found no grenade: place {place} pressed {pressed:#x} at {time}, kit {kit}"));
                            }
                            None
                        }
                    }
                }
                Throws::Bot(pockets) => {
                    kit = pockets.in_use().get();
                    self.throws.quick_rules_differ += u32::from(pockets.quick_rules_differ(pressed));
                    match pockets.throw_grenade(pressed, time) {
                        Some((item, grenade)) => Some((item, grenade, Whose::Bot)),
                        // The client throws nothing: the throw key is listed as an assumed grenade.
                        None if pressed & key::GRENADE != 0 => {
                            self.throws.bot_empty += 1;
                            Some((Pocketed::Frag, bots_frag, Whose::Assumed))
                        }
                        None => None,
                    }
                }
                Throws::GrenadeKeyIsFrag => (pressed & key::GRENADE != 0).then_some((Pocketed::Frag, bots_frag, Whose::Unread)),
                Throws::Unknown => {
                    self.throws.no_pockets += 1;
                    None
                }
            };
            match thrown {
                Some((Pocketed::Frag, grenade, whose)) => {
                    heard(SoundKind::PinPull);
                    match whose {
                        Whose::Human => {
                            self.throws.frag += 1;
                            self.throws.human_frag += 1;
                            self.throws.human_quick += u32::from(pressed & key::GRENADE == 0);
                            self.throws.human_other_kit += u32::from(kit != 0);
                        }
                        Whose::Bot => self.throws.frag += 1,
                        Whose::Assumed => self.throws.assumed += 1,
                        Whose::Unread => self.throws.unread += 1,
                    }
                    state.last_throw = Some(time);
                    if self.listing_notes {
                        self.notes.push(format!(
                            "grenade listed: place {place} team {} pressed {pressed:#x} at {time}, kit {kit}, {whose:?}",
                            state.team
                        ));
                    }
                    self.grenades.push(LiveGrenade {
                        by: place,
                        team: state.team,
                        press: time,
                        phase: Phase::Pressed { keys: pressed & THROW_KEYS, release: None },
                        grenade,
                        whose,
                    });
                }
                Some((Pocketed::Smoke, _, _)) => {
                    heard(SoundKind::PinPull);
                    self.throws.smoke += 1;
                    state.last_throw = Some(time);
                    self.smoke_counts.thrown[usize::from(state.team & 1)] += 1;
                    let mut grenade = *SmokeGrenade::of_game_data();
                    grenade.cloud = grenade.cloud.thrown_by(technical);
                    self.smoke_counts.held[usize::from(state.team & 1)] += u32::from(grenade.cloud.held_ms() > 0);
                    self.smoke_counts.toxic[usize::from(state.team & 1)] += u32::from(grenade.cloud.toxic.is_some());
                    if self.listing_notes && (grenade.cloud.held_ms() > 0 || grenade.cloud.toxic.is_some()) {
                        self.notes.push(format!(
                            "smoke of a technical thrower: place {place} at {time}, held {} ms longer, toxic {:?}",
                            grenade.cloud.held_ms(),
                            grenade.cloud.toxic.map(|t| t.per_s)
                        ));
                    }
                    self.smoke_throws.push(SmokeThrow {
                        by: place,
                        team: state.team,
                        press: MatchMs(time),
                        keys: pressed & THROW_KEYS,
                        release: None,
                        grenade,
                    });
                }
                Some((Pocketed::Other | Pocketed::Booster, _, _)) | None => {}
            }
        }
        if pressed & key::USE != 0 {
            let pitch = estimate.view_pitch();
            let speed = estimate.velocity[0].hypot(estimate.velocity[1]);
            let up = eye_height(keys & key::CROUCH != 0, speed, pitch);
            let [fx, fz] = super::kin::forward(estimate.yaw);
            let (sin, cos) = pitch.sin_cos();
            self.used(
                place,
                UsePress {
                    time,
                    feet: at,
                    eye: at + Vec3::new(0.0, up, 0.0),
                    dir: Vec3::new(fx * cos, sin, fz * cos),
                },
            );
        }
    }

    /// A relayed profile input of `place` at `time` (its relayed time): client patch 180's Dead Man's Switch
    /// (`technical_skills::dead_mans_switch`) when it is the switch's value, the place is a human believed dead whose
    /// kit in use has the skill and a smoke, and no smoke of his is in his hand or not yet gone off (the game plays the
    /// switch only then): a cloud at his body, going off at the fuse's end ([`super::smoke::Placed::Switch`]). Every game
    /// plays it from the relayed input and its world, and the smoke is seen when it goes off.
    pub fn profile_input(&mut self, place: Place, time: u32, value: u8, world: Option<&World>) {
        use technical_skills::dead_mans_switch::{ProfileInput, Tick, on_grid};
        if ProfileInput::parse(value) != ProfileInput::Switch {
            return;
        }
        let Some(state) = self.places.get(place) else {
            return;
        };
        let Throws::Human(pockets) = &state.throws else {
            return;
        };
        let skills = pockets.technical();
        let own_smoke_live = self.smoke_throws.iter().any(|t| t.by == place)
            || self.clouds.iter().any(|c| c.by == place && c.pours.0 > time);
        if !skills.dead_mans_switch() || state.alive || pockets.smoke_key().is_none() || own_smoke_live {
            return;
        }
        let Some((_, feet)) = state.body.last_alive() else {
            return;
        };
        let team = state.team;
        let grenade = SmokeGrenade::of_game_data();
        let tick = Tick { now: on_grid(time), length: survarium::v026g::match_msgs::TICK_MS };
        let pours = tick.fuse_end(u16::try_from(grenade.cloud.fuse_ms).unwrap_or(u16::MAX));
        let drop = feet + Vec3::new(0.0, technical_skills::dead_mans_switch::DROP_HEIGHT, 0.0);
        let centre = world
            .and_then(|world| super::smoke::floor_under(&world.sight, drop))
            .map_or(drop, |y| Vec3::new(drop.x, y, drop.z));
        let shape = grenade.cloud.thrown_by(skills);
        self.smoke_counts.switch[usize::from(team & 1)] += 1;
        self.smoke_counts.clouds[usize::from(team & 1)] += 1;
        if self.listing_notes {
            self.notes.push(format!(
                "Dead Man's Switch: place {place} at {time}, a smoke at ({:.1}, {:.1}, {:.1}) going off at {pours}",
                centre.x, centre.y, centre.z
            ));
        }
        self.clouds.push(Cloud {
            by: place,
            team,
            placed: super::smoke::Placed::Switch,
            centre,
            thrown: MatchMs(tick.now),
            pours: MatchMs(pours),
            shape,
        });
    }

    /// A use of `place`: kept, and if he is believed to carry a battery
    /// and stands at his own container, a put-in of it.
    fn used(&mut self, place: Place, press: UsePress) {
        let Some(state) = self.places.get_mut(place) else {
            return;
        };
        if state.uses.len() >= USES_KEPT {
            state.uses.pop_front();
        }
        state.uses.push_back(press);
        let team = state.team;
        let home = self
            .containers
            .iter()
            .any(|&(t, at)| t == team && at.distance_xz(press.feet) <= PUT_IN_NEAR_M);
        if !home {
            return;
        }
        for (carry, battery) in self.carries.iter_mut().zip(&self.batteries) {
            if carry.carrier == Some(place) && matches!(battery, BatteryState::Carried(_)) {
                carry.put_ins.push(press.time);
            }
        }
    }

    /// The grenades due to leave the hand at `clock` (the client's launch, [`arc::launch_at`] of the press and the
    /// release seen) get their landing: the arc model from the thrower's body as reckoned now, from his release point,
    /// over the map's bullet mesh (`arc::Flight::landing`); entries past their blast go. With no map, or the key still
    /// held, a grenade stays pressed.
    pub fn launch_grenades(&mut self, clock: u32, world: Option<&World>) {
        let grenades = std::mem::take(&mut self.grenades);
        let mut kept = Vec::with_capacity(grenades.len());
        self.spent_frags
            .retain(|&(blast, _)| clock <= blast.saturating_add(super::smoke::LATE_BLAST_MS));
        for mut grenade in grenades {
            if !grenade.live_at(clock) {
                if let Phase::Flying { rest, .. } | Phase::InDeadHand { at: rest, .. } = grenade.phase
                    && grenade.whose == Whose::Human
                    && clock <= grenade.blast_at().saturating_add(super::smoke::LATE_BLAST_MS)
                {
                    self.spent_frags.push((grenade.blast_at(), rest));
                }
                continue;
            }
            // A thrower dead with the grenade still in his hand: it goes off there ([`Phase::InDeadHand`]).
            if matches!(grenade.phase, Phase::Pressed { .. }) && !self.places.get(grenade.by).is_some_and(|s| s.alive) {
                self.throws.died_throwing += 1;
                if let Some(at) = self.last_feet(grenade.by) {
                    grenade.phase = Phase::InDeadHand { died: clock, at };
                    kept.push(grenade);
                }
                continue;
            }
            let throw_mod = self.places.get(grenade.by).map_or(0.0, |s| s.throws.throw_time_modifier());
            if let Phase::Pressed { release: Some(release), .. } = grenade.phase
                && let launched = arc::launch_at_with(grenade.press, release, throw_mod)
                && clock >= launched
                && let Some(world) = world
            {
                match self.launch_of(grenade.by, grenade.grenade, launched - grenade.press, world) {
                    Launch::Dead => {
                        self.throws.died_throwing += 1;
                        if let Some(at) = self.last_feet(grenade.by) {
                            grenade.phase = Phase::InDeadHand { died: clock, at };
                            kept.push(grenade);
                        }
                        continue;
                    }
                    Launch::Airburst { t, at, .. } => {
                        log::debug!(
                            "airburst frag by player {} (team {}) at ({:.1}, {:.1}, {:.1}) after {:.2} s flight",
                            grenade.by, grenade.team, at.x, at.y, at.z, t
                        );
                        grenade.phase = Phase::Flying {
                            launched,
                            lands: launched + (t * 1000.0).round() as u32,
                            rest: at,
                        };
                        self.throws.launched += 1;
                    }
                    Launch::Lands { landing, .. } => {
                        grenade.phase = Phase::Flying {
                            launched,
                            lands: launched + (landing.contact.t * 1000.0) as u32,
                            rest: landing.rest,
                        };
                        self.throws.launched += 1;
                    }
                }
            }
            kept.push(grenade);
        }
        self.grenades = kept;
        self.launch_smoke(clock, world);
    }

    /// The smoke grenades due to leave the hand at `clock` become clouds where the arc puts them to rest (as a
    /// frag's landing, with the smoke's throw speed), or at the thrower's feet when cooked in hand until fuse
    /// expiry; clouds past their end go. With no map a released smoke not yet past its fuse stays in the hand.
    fn launch_smoke(&mut self, clock: u32, world: Option<&World>) {
        let now = MatchMs(clock);
        self.clouds.retain(|cloud| cloud.live_at(now));
        self.drop_unseen(now);
        let throws = std::mem::take(&mut self.smoke_throws);
        let mut kept = Vec::with_capacity(throws.len());
        for throw in throws {
            let pours = throw.press.plus(throw.grenade.cloud.fuse_ms);
            let throw_mod = self.places.get(throw.by).map_or(0.0, |s| s.throws.throw_time_modifier());
            let launch = throw
                .release
                .map(|release| arc::launch_at_with(throw.press.0, release.0, throw_mod))
                .filter(|&launch| launch < pours.0);
            let team = usize::from(throw.team & 1);
            // A thrower dead with the pin out: the smoke goes off in his hand ([`super::smoke::Placed::DeadHand`]).
            if !self.places.get(throw.by).is_some_and(|s| s.alive) {
                match self.last_feet(throw.by) {
                    Some(at) => {
                        let mut cloud =
                            throw.cloud_at(at, |rest| world.and_then(|world| super::smoke::floor_under(&world.sight, rest)));
                        cloud.placed = super::smoke::Placed::DeadHand;
                        if cloud.live_at(now) {
                            self.notes.push(format!(
                                "smoke cloud by player {} (team {}) in his dead hand at ({:.1}, {:.1}, {:.1}), pours at {} ms",
                                cloud.by, cloud.team, cloud.centre.x, cloud.centre.y, cloud.centre.z, cloud.pours.0
                            ));
                            self.clouds.push(cloud);
                            self.smoke_counts.clouds[team] += 1;
                            self.smoke_counts.dead_hand[team] += 1;
                        }
                    }
                    None => self.smoke_counts.dropped[team] += 1,
                }
                continue;
            }
            // Cooked in hand until fuse expiry (never released, or released too late to launch before the fuse ends).
            if launch.is_none() && now >= pours {
                match self.last_feet(throw.by) {
                    Some(at) => {
                        let cloud =
                            throw.cloud_at(at, |rest| world.and_then(|world| super::smoke::floor_under(&world.sight, rest)));
                        if cloud.live_at(now) {
                            let c = cloud.centre;
                            log::debug!(
                                "hand-cooked smoke cloud by player {} (team {}) at ({:.1}, {:.1}, {:.1}), pours at {} ms",
                                cloud.by, cloud.team, c.x, c.y, c.z, cloud.pours.0
                            );
                            self.notes.push(format!(
                                "smoke cloud by player {} (team {}) cooked in hand at ({:.1}, {:.1}, {:.1}), pours at {} ms, gone at {} ms",
                                cloud.by, cloud.team, c.x, c.y, c.z, cloud.pours.0, cloud.ends().0
                            ));
                            self.clouds.push(cloud);
                            self.smoke_counts.clouds[team] += 1;
                        }
                    }
                    None => self.smoke_counts.dropped[team] += 1,
                }
                continue;
            }
            let (Some(world), Some(launch)) = (world, launch.filter(|&launch| clock >= launch)) else {
                kept.push(throw);
                continue;
            };
            let launched = MatchMs(launch);
            match self.launch_of(throw.by, throw.grenade.flight, launch - throw.press.0, world) {
                Launch::Lands { from, landing } => {
                    // The floor under the rest: straight down the bullet mesh from just over it.
                    let cloud = throw.cloud_at(landing.rest, |rest| super::smoke::floor_under(&world.sight, rest));
                    if cloud.live_at(now) {
                        let c = cloud.centre;
                        self.notes.push(format!(
                            "smoke cloud by player {} (team {}) at ({:.1}, {:.1}, {:.1}), pours at {} ms, gone at {} ms",
                            cloud.by,
                            cloud.team,
                            c.x,
                            c.y,
                            c.z,
                            cloud.pours.0,
                            cloud.ends().0
                        ));
                        let flown = self.flown_of(&cloud, launched, from);
                        self.flown.push(flown);
                        self.clouds.push(cloud);
                        self.smoke_counts.clouds[team] += 1;
                    }
                }
                Launch::Airburst { from, t, at } => {
                    let cloud = throw.cloud_at(at, |rest| super::smoke::floor_under(&world.sight, rest));
                    if cloud.live_at(now) {
                        let c = cloud.centre;
                        log::debug!(
                            "airburst smoke cloud by player {} (team {}) at ({:.1}, {:.1}, {:.1}) after {:.2} s flight, pours at {} ms",
                            cloud.by, cloud.team, c.x, c.y, c.z, t, cloud.pours.0
                        );
                        self.notes.push(format!(
                            "smoke cloud by player {} (team {}) airburst at ({:.1}, {:.1}, {:.1}), pours at {} ms, gone at {} ms",
                            cloud.by, cloud.team, c.x, c.y, c.z, cloud.pours.0, cloud.ends().0
                        ));
                        let flown = self.flown_of(&cloud, launched, from);
                        self.flown.push(flown);
                        self.clouds.push(cloud);
                        self.smoke_counts.clouds[team] += 1;
                    }
                }
                Launch::Dead => self.smoke_counts.dropped[team] += 1,
            }
        }
        self.smoke_throws = kept;
    }

    /// Where `by`'s body was last placed: its reckoning while alive, where it fell once dead (the body's `last_alive`).
    fn last_feet(&self, by: Place) -> Option<Vec3> {
        self.places.get(by).and_then(|state| state.body.last_alive()).map(|(_, feet)| feet)
    }

    /// Where a grenade `grenade` let go by `by` lands, from its thrower's body now: from his release point, with the
    /// fuse left after a launch `launch_ms` after the press. When the fuse expires in the air before touching geometry,
    /// resolves the mid-air detonation point at `max_s.max(0.0)`.
    fn launch_of(&self, by: Place, grenade: Grenade, launch_ms: u32, world: &World) -> Launch {
        let Some(state) = self.places.get(by).filter(|state| state.alive) else {
            return Launch::Dead;
        };
        let Some(e) = state.body.estimate().copied() else {
            return Launch::Dead;
        };
        let pitch = e.view_pitch();
        let crouched = state.body.is_crouched(&e, e.keys, Some(&world.grid));
        let thrower = arc::Thrower { feet: e.feet, crouched, launch_ms };
        let flight = Flight::thrown_by(grenade, &thrower, e.yaw, pitch);
        let from = flight.start;
        match flight.landing(&Mesh(&world.sight)) {
            Some(landing) => Launch::Lands { from, landing },
            None => {
                let t = flight.max_s.max(0.0);
                Launch::Airburst { from, t, at: flight.position_at(t) }
            }
        }
    }

    /// Whether the roster contains any human (non-bot) place.
    pub fn has_humans(&self) -> bool {
        self.places.iter().any(|state| !state.bot)
    }

    /// The alive human player nearest `at` within `within` metres on the same floor (`|dy| < NEAR_FLOOR_M`),
    /// returning `(place, team)`: used to attribute a newly appeared armed bear trap to its human placer's team.
    pub fn nearest_human(&self, at: Vec3, within: f32) -> Option<(Place, u8)> {
        self.places
            .iter()
            .enumerate()
            .filter(|(_, state)| !state.bot && state.present && state.alive)
            .filter_map(|(place, state)| {
                let feet = state.body.estimate()?.feet;
                let d = feet.distance_xz(at);
                (d <= within && (feet.y - at.y).abs() < NEAR_FLOOR_M).then_some((place, state.team, d))
            })
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map(|(place, team, _)| (place, team))
    }

    /// The sounds of keys held: fire held is a shot every 150 ms, a sprint
    /// is heard while it lasts (a sound a poll, at most every 500 ms).
    /// Sounds the held keys make. `sprint_body_mps` (`SenseTuning::
    /// sprint_body_mps`): `None`, SPRINT and FORWARD held make the sprint
    /// sound; `Some(v)`, only a body that also sprints by the client's key
    /// rule ([`Kinematics::sprints`]) and moves at `v` m/s or more.
    /// The alive body nearest `at` within `within` metres, if any: whose
    /// foot a trap that went off there was under.
    pub fn nearest_body(&self, at: Vec3, within: f32) -> Option<Place> {
        self.places
            .iter()
            .enumerate()
            .filter(|(_, state)| state.present && state.alive)
            .filter_map(|(place, state)| {
                let feet = state.body.estimate()?.feet;
                let d = feet.distance_xz(at);
                (d <= within && (feet.y - at.y).abs() < 2.0).then_some((place, d))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(place, _)| place)
    }

    /// A trap went off under body `victim` at `at`: a sound of its own, heard
    /// by the enemies of the body like its steps.
    pub fn snap(&mut self, victim: Place, at: Vec3, time: u32) {
        self.sounds.push_back(Sound {
            from: victim,
            kind: SoundKind::Trap,
            at,
            time,
            // A trap's snap has no weapon reach.
            reach_m: None,
        });
    }

    pub fn held_sounds(&mut self, clock: u32, sprint_body_mps: f32) {
        for (place, state) in self.places.iter_mut().enumerate() {
            let Some(at) = state.body.estimate().map(|e| e.feet) else {
                continue;
            };
            if state.keys & key::FIRE != 0 && state.last_shot.is_none_or(|last| clock >= last + 150)
            {
                state.last_shot = Some(clock);
                self.sounds.push_back(Sound {
                    from: place,
                    kind: SoundKind::Shot,
                    at,
                    time: clock,
                    reach_m: self.shot_reach.get(place).copied().flatten(),
                });
            }
            let held = state.keys & key::SPRINT != 0 && state.keys & key::FORWARD != 0;
            let [vx, vz] = state.body.estimate().map_or([0.0; 2], |e| e.velocity);
            let sprinting = Kinematics::sprints(state.keys) && vx.hypot(vz) >= sprint_body_mps;
            let heard_lately = self
                .sounds
                .iter()
                .rev()
                .take_while(|sound| sound.time + 500 > clock)
                .any(|sound| sound.from == place && sound.kind == SoundKind::Sprint);
            let team = usize::from(state.team & 1);
            if sprinting && !heard_lately {
                self.sounds.push_back(Sound {
                    from: place,
                    kind: SoundKind::Sprint,
                    at,
                    time: clock,
                    reach_m: None,
                });
                self.activity.get_mut()[team].sprint_sounds += 1;
            } else if held && !sprinting {
                self.activity.get_mut()[team].sprint_quiet += 1;
            }
        }
        while self
            .sounds
            .front()
            .is_some_and(|sound| sound.time + SOUNDS_KEPT_MS < clock)
        {
            self.sounds.pop_front();
        }
        while self
            .deaths
            .front()
            .is_some_and(|death| death.time + DEATHS_KEPT_MS < clock)
        {
            self.deaths.pop_front();
        }
    }

    /// A trusted world's word on one place's body. Returns whether it
    /// starts a new life.
    pub fn fixed(
        &mut self,
        place: Place,
        mut fix: Fix,
        health: Option<f32>,
        kin: &Kinematics,
        world: Option<&World>,
    ) -> bool {
        #[cfg(test)]
        let over = self.override_of(place);
        #[cfg(test)]
        let (kin, world) = match &over {
            Some((kin, own)) => (kin, Some(&**own)),
            None => (kin, world),
        };
        let walls = self.arc_walls(world);
        // [A331] A battery carrier does not sprint (the owner; `can_sprint` 0x2DBF40, LIKELY): the believed carrier's world keys
        // move its body at a run, and its level is read against the run.
        let carrying = fix.carrying.unwrap_or_else(|| self.carries.iter().any(|carry| carry.carrier == Some(place)));
        if carrying {
            fix.keys &= !key::SPRINT;
        }
        let Some(state) = self.places.get_mut(place) else {
            return false;
        };
        // [A388 (e) gap 18] A carrier's level is its kit's with empty hands and the battery's term.
        state.body_mut().set_hands(if carrying { super::body::Hands::Battery } else { super::body::Hands::Kit });
        state.alive = fix.alive;
        let new_life = state.spawned != fix.inserted;
        if new_life && let Some(pockets) = state.throws.pockets_mut() {
            pockets.refill();
        }
        state.spawned = fix.inserted;
        // A new life spawned before a Dead Man's Switch smoke of the last went off: the respawn took it out unexploded.
        if new_life {
            self.clouds.retain(|c| !(c.by == place && c.placed == super::smoke::Placed::Switch && c.pours.0 > fix.inserted));
        }
        let Some(state) = self.places.get_mut(place) else {
            return false;
        };
        if let Some(health) = health {
            state.health = health;
        }
        let body = state.body_mut();
        body.set_walls(walls);
        body.fixed(fix, kin, world.map(|world| &*world.grid))
    }

    /// The rest of a trusted world: statistics (deaths become events),
    /// batteries and containers (carriers worked out). Returns the deaths
    /// it put in the kill feed.
    pub fn facts(&mut self, facts: WorldFacts) -> Vec<Death> {
        let mut new_deaths = Vec::new();
        // [Gap 9] One killer and one victim since the world before: the death at the killer's kill time, if it falls in
        // the interval (a later world's kill of the same place would be another).
        let rose = |by: fn(&(u32, u32, u32)) -> u32| -> Vec<Place> {
            facts
                .stats
                .iter()
                .enumerate()
                .filter(|(place, now)| self.places.get(*place).is_some_and(|state| by(now) > by(&state.stats)))
                .map(|(place, _)| place)
                .collect()
        };
        let killed_at = match (&rose(|s| s.0)[..], &rose(|s| s.1)[..]) {
            ([killer], [_]) => facts
                .kill_times
                .get(*killer)
                .copied()
                .filter(|&at| at > self.world_time && at <= facts.time),
            _ => None,
        };
        self.world_time = self.world_time.max(facts.time);
        for flown in &mut self.flown {
            flown.world(facts.time);
        }
        for (place, stats) in facts.stats.iter().enumerate() {
            let Some(state) = self.places.get_mut(place) else {
                continue;
            };
            if stats.1 > state.stats.1 {
                // Where the body was last reckoned alive: the world that
                // shows the death has the body dead, without feet, and its
                // fixes come first. A death where the body was never placed
                // says nothing of a spot (it was the map's origin, and
                // trades ran there), nor does a second one in a life no
                // world showed (the spot is the life before's).
                if let Some((life, at)) = state.body.last_alive()
                    && state.death_spotted != Some(life)
                {
                    state.death_spotted = Some(life);
                    let death = Death {
                        place,
                        at,
                        time: killed_at.unwrap_or(facts.time),
                    };
                    self.deaths.push_back(death);
                    new_deaths.push(death);
                }
                state.alive = false;
            }
            state.stats = *stats;
        }
        if let Some(points) = facts.points {
            self.points = points;
        }
        if let Some(can_respawn) = facts.can_respawn {
            self.can_respawn = can_respawn;
        }
        if facts.battery_clock.is_some() {
            self.battery_clock = facts.battery_clock;
        }
        if let Some(respawns) = &facts.respawns {
            self.respawn_at.iter_mut().for_each(|at| *at = None);
            for &(place, at) in respawns {
                if self.respawn_at.len() <= place {
                    self.respawn_at.resize(place + 1, None);
                }
                self.respawn_at[place] = Some(at);
            }
        }
        if !facts.container_counts.is_empty() {
            self.container_counts = facts.container_counts;
        }
        if facts.batteries.is_empty() {
            return new_deaths;
        }
        self.carriers_seen(&facts.batteries, &facts.holders, facts.time);
        self.carriers_named(&facts.batteries, &facts.holders);
        self.batteries = facts.batteries;
        self.batteries_time = facts.time;
        self.marks = facts.marks;
        new_deaths
    }

    /// [Gap 13] When the last world's respawn rule has `place` respawn (absolute match ms), if it waits for one.
    pub fn respawn_at(&self, place: Place) -> Option<u32> {
        self.respawn_at.get(place).copied().flatten()
    }

    /// [Gap 8] One place's invulnerability end and fade, as a world shows them.
    pub fn set_protection(&mut self, place: Place, end: Option<u32>, fade: u32) {
        if self.protection.len() <= place {
            self.protection.resize(place + 1, (None, 0));
        }
        self.protection[place] = (end, fade);
    }

    /// [Gap 8] The map's spawn protection by team, ms.
    pub fn set_spawn_protection_ms(&mut self, by_team: [Option<u32>; 2]) {
        self.spawn_protection_ms = by_team;
    }

    /// Timed batteries: the stations in play, what the minimap shows from the match's start.
    pub fn set_stations_in_play(&mut self, in_play: StationsInPlay) {
        self.stations_in_play = Some(in_play);
    }

    /// [item 4] The team of a living place; `None` for a dead or unknown one.
    pub fn living_team(&self, place: Place) -> Option<u8> {
        self.places.get(place).filter(|state| state.alive).map(|state| state.team)
    }

    /// [Gap 8] The living enemies of team `team` that cannot be hurt and until when (exclusive): by their life's start
    /// and their points' time, or with `exact` by their world's end ([`super::protection::fully_until`]).
    pub fn protected_enemies(&self, team: u8, exact: bool) -> Vec<(Place, u32)> {
        self.places
            .iter()
            .enumerate()
            .filter(|(_, state)| state.alive && state.team != team)
            .filter_map(|(place, state)| {
                let (end, _) = self.protection.get(place).copied().unwrap_or((None, 0));
                let spawned = (state.spawned != u32::MAX && state.spawned != 0).then_some(state.spawned);
                let point_ms = self.spawn_protection_ms.get(usize::from(state.team & 1)).copied().flatten();
                super::protection::fully_until(exact, end, spawned, point_ms).map(|until| (place, until))
            })
            .collect()
    }

    /// [patch 179] The start of a living player's life (`None` dead, or no spawn seen), as the fair rule reads it.
    pub fn spawned_at(&self, place: Place) -> Option<u32> {
        self.places
            .get(place)
            .filter(|state| state.alive && state.spawned != u32::MAX && state.spawned != 0)
            .map(|state| state.spawned)
    }

    /// [patch 179] [measure] Whether a living player pressed fire in this life (the bench's count only: true state).
    pub fn fired_this_life(&self, place: Place) -> bool {
        self.spawned_at(place)
            .zip(self.places.get(place).and_then(|state| state.last_shot))
            .is_some_and(|(spawned, shot)| shot >= spawned)
    }

    /// [Gap 13] The mode's plain respawn delay, ms (no radio).
    pub fn set_plain_respawn_ms(&mut self, ms: u32) {
        self.plain_respawn_ms = Some(ms);
    }

    /// [Gap 13] Whether a dead place counts as back at `view.clock` for team `team`: a teammate at the world's respawn
    /// time; an enemy, with `exact` (`cheats.enemy_respawn_exact`) the same, else as a player can know it: his team may
    /// still respawn (the score shows its tickets), and his last death in the kill feed is the mode's plain respawn
    /// delay ago (`plain_respawn_ms`; a death no world placed, or no delay known: not before a world shows him).
    pub fn back(&self, view: &MatchView, team: u8, place: &PlaceView, exact: bool) -> bool {
        if place.alive {
            return false;
        }
        if place.team == team || exact {
            return self.respawn_at(place.place).is_some_and(|at| at <= view.clock);
        }
        let Some(plain) = self.plain_respawn_ms else {
            return false;
        };
        view.can_respawn[usize::from(place.team & 1)]
            && view
                .deaths
                .iter()
                .filter(|death| death.place == place.place)
                .map(|death| death.time)
                .max()
                .is_some_and(|died| died.saturating_add(plain) <= view.clock)
    }

    /// Who is believed to carry `battery` (a soak checks it against its
    /// stand-in's truth).
    pub fn carrier(&self, battery: usize) -> Option<Place> {
        self.carries.get(battery).and_then(|carry| carry.carrier)
    }

    /// What the carriers' belief came to since the last call: lines for
    /// the log.
    pub fn take_notes(&mut self) -> Vec<String> {
        std::mem::take(&mut self.notes)
    }

    /// The carriers, from a world's batteries (`self.batteries` is still
    /// the world before's) and, by place, who the world names carrying one (`holders`, [`WorldFacts::holders`]).
    fn carriers_seen(&mut self, batteries: &[BatteryState], holding: &[Holding], time: u32) {
        let holders: Vec<Option<bool>> = holding.iter().map(|h| h.carries()).collect();
        let holders = &holders[..];
        let holds = |place: Place| holders.get(place).copied().flatten();
        self.carries.resize_with(batteries.len(), Carry::default);
        // Batteries no longer carried; and their carriers' deaths.
        for (battery, state) in batteries.iter().enumerate() {
            let before = self.batteries.get(battery).copied();
            if !matches!(state, BatteryState::Carried(_)) {
                if let (BatteryState::Free(at), Some(BatteryState::Carried(_))) = (state, before)
                    && let Some(carrier) = self.carries[battery].carrier
                    && let Some(feet) = self.feet(carrier)
                    && feet.distance_xz(*at) > FELL_OFF_M
                {
                    self.notes.push(format!(
                        "battery {battery} fell {:.1} m from player {carrier}, believed its carrier",
                        feet.distance_xz(*at)
                    ));
                }
                self.carries[battery] = Carry::default();
                continue;
            }
            let carry = &mut self.carries[battery];
            if let Some(carrier) = carry.carrier
                && !self.places[carrier].alive
            {
                // A carrier who died has dropped it (the next world says
                // where), unless it was not his.
                carry.carrier = None;
                carry.not_with.push(carrier);
                carry.died = Some(time);
            }
        }
        // Batteries picked up since the world before.
        let mut picked = Vec::new();
        for (battery, state) in batteries.iter().enumerate() {
            if !matches!(state, BatteryState::Carried(_)) {
                continue;
            }
            let (point, thieves_of) = match self.batteries.get(battery).copied() {
                Some(BatteryState::Free(at)) => (at, None),
                Some(BatteryState::Home(id)) => match self.containers.get(usize::from(id)) {
                    Some(&(team, at)) => (at + Vec3::new(0.0, USE_BOX_UP_M, 0.0), Some(team)),
                    None => continue,
                },
                _ => continue,
            };
            let mut candidates = self.candidates(point, thieves_of, holders, time);
            let carry = &mut self.carries[battery];
            *carry = Carry::default();
            if candidates.is_empty() {
                self.notes.push(format!(
                    "battery {battery} picked up by nobody known near it"
                ));
                continue;
            }
            let best = candidates.remove(0);
            carry.carrier = Some(best.place);
            picked.push((battery, best.place));
            carry.others = candidates
                .iter()
                .map(|c| (c.place, c.miss.is_some()))
                .take(CARRIER_OTHERS)
                .collect();
            let others: Vec<String> = candidates
                .iter()
                .take(CARRIER_OTHERS)
                .map(|c| format!("{} ({:.1})", c.place, c.cost))
                .collect();
            self.notes.push(format!(
                "battery {battery} picked up by {}: {}, {:.1} m away; the others near: {}",
                best.place,
                best.miss
                    .map_or("pressed no use".to_string(), |miss| format!(
                        "its use's ray {miss:.2} m off it"
                    )),
                best.distance,
                if others.is_empty() {
                    "none".to_string()
                } else {
                    others.join(", ")
                },
            ));
        }
        // One who picked up a battery did not have another (the game
        // gives a battery only to a player carrying nothing:
        // `victory_item_core::can_use` 0x300710): he is no other candidate
        // for any other carry, even once he has put his own in. In
        // 0x1b8ee975 one world showed batteries 6 and 8 picked up by bots
        // 6 and 4 side by side; bot 4 put 8 in, bot 6's put-ins failed, and
        // battery 6 was believed bot 4's for 35 s while bot 6 carried it.
        for &(battery, place) in &picked {
            for (other, carry) in self.carries.iter_mut().enumerate() {
                if other != battery {
                    carry.others.retain(|&(p, _)| p != place);
                }
            }
        }
        // [Gap 2] Beliefs the world rules out: every world names who carries a battery (`m_carried_item`), not which one
        // (the rule writes a carried battery with no carrier). A believed carrier the world shows carrying nothing does
        // not have it: the battery goes to one who carries and is believed to carry nothing, its own candidates first,
        // else the only such place; with two or more and none among its candidates, nobody known.
        for (battery, state) in batteries.iter().enumerate() {
            if !matches!(state, BatteryState::Carried(_)) {
                continue;
            }
            let carry = &self.carries[battery];
            let Some(was) = carry.carrier.filter(|&place| holds(place) == Some(false)) else {
                continue;
            };
            let free = |place: Place| {
                holds(place) == Some(true) && !self.carries.iter().any(|c| c.carrier == Some(place))
            };
            let unclaimed: Vec<Place> = (0..self.places.len()).filter(|&place| free(place)).collect();
            let next = carry
                .others
                .iter()
                .map(|&(place, _)| place)
                .find(|&place| free(place))
                .or_else(|| (unclaimed.len() == 1).then(|| unclaimed[0]));
            let carry = &mut self.carries[battery];
            carry.not_with.push(was);
            carry.carrier = next;
            carry.put_ins.clear();
            self.notes.push(format!(
                "player {was} no longer believed to carry battery {battery} (the world shows him carrying none); now {}",
                next.map_or_else(
                    || format!("nobody known ({} carry and are believed to carry none)", unclaimed.len()),
                    |place| format!("player {place}")
                )
            ));
        }
        // [Gap 2] A carried battery with no believed carrier, and one place the world shows carrying that is believed to
        // carry nothing: he has it.
        let unclaimed: Vec<Place> = (0..self.places.len())
            .filter(|&place| holds(place) == Some(true) && !self.carries.iter().any(|c| c.carrier == Some(place)))
            .collect();
        let orphans: Vec<usize> = batteries
            .iter()
            .enumerate()
            .filter(|(battery, state)| matches!(state, BatteryState::Carried(_)) && self.carries[*battery].carrier.is_none())
            .map(|(battery, _)| battery)
            .collect();
        if let ([battery], [place]) = (&orphans[..], &unclaimed[..]) {
            self.carries[*battery].carrier = Some(*place);
            self.notes.push(format!("battery {battery} carried by player {place}, the only one the world shows carrying"));
        }
        // Beliefs the batteries' staying carried rule out.
        for (battery, state) in batteries.iter().enumerate() {
            if !matches!(state, BatteryState::Carried(_)) {
                continue;
            }
            let carry = &self.carries[battery];
            // Failed put-ins tell only that it is not his: another takes the
            // belief only if his own use met it. A death with it still
            // carried tells someone has it: the likeliest.
            let (why, pressed_only) = match (carry.carrier, carry.died) {
                (Some(_), _)
                    if carry
                        .put_ins
                        .iter()
                        .filter(|&&t| t + PUT_IN_SEEN_MS <= time)
                        .count()
                        >= PUT_IN_FAILS =>
                {
                    (
                        format!(
                            "{} uses at his container put nothing in",
                            carry.put_ins.len()
                        ),
                        true,
                    )
                }
                (None, Some(died)) if died + DEAD_CARRY_MS <= time => {
                    ("he died and it stayed carried".to_string(), false)
                }
                _ => continue,
            };
            let was = carry.carrier.or(carry.not_with.last().copied());
            let next = carry.others.iter().copied().find_map(|(place, pressed)| {
                (!carry.not_with.contains(&place)
                    && (pressed || !pressed_only)
                    && Some(place) != carry.carrier
                    && self.places.get(place).is_some_and(|s| s.alive)
                    && !self.carries.iter().any(|c| c.carrier == Some(place)))
                .then_some(place)
            });
            let carry = &mut self.carries[battery];
            carry.put_ins.clear();
            carry.died = None;
            match (next, carry.carrier) {
                (Some(next), Some(was)) => {
                    carry.not_with.push(was);
                    carry.carrier = Some(next);
                }
                (Some(next), None) => carry.carrier = Some(next),
                // No one else: the belief stays.
                (None, _) => {}
            }
            self.notes.push(format!(
                "player {} no longer believed to carry battery {battery} ({why}); now {}",
                was.map_or("nobody".to_string(), |p| p.to_string()),
                match (next, carry.carrier) {
                    (Some(next), _) => format!("player {next}"),
                    (None, Some(still)) => format!(
                        "still player {still}, no one else {}",
                        if pressed_only {
                            "whose use met it"
                        } else {
                            "near it"
                        }
                    ),
                    (None, None) => "nobody known".to_string(),
                }
            ));
        }
    }

    /// [Gap 2] Each carrier's battery as the world names it: a holder's carried id is the rule's battery number. Checked
    /// on every world first, as a one-to-one match of holders and carried batteries: the holders' numbers distinct, each
    /// under the battery count and that battery carried, and as many carried as holders (a battery in a container has no
    /// carrier). A place whose state was not read names nothing; with the match one-to-one no carried battery is left to
    /// it. Where the check holds the world's carriers replace the beliefs ([`Self::carriers_seen`]'s); where it fails the
    /// beliefs stand, and, with every place read, a note says so.
    fn carriers_named(&mut self, batteries: &[BatteryState], holding: &[Holding]) {
        if holding.is_empty() || batteries.is_empty() {
            return;
        }
        let carried = batteries.iter().filter(|b| matches!(b, BatteryState::Carried(_))).count();
        let named: Vec<(usize, Place)> = holding
            .iter()
            .enumerate()
            .filter_map(|(place, h)| match h {
                Holding::Battery(id) => Some((usize::from(*id), place)),
                Holding::Unread | Holding::Nothing => None,
            })
            .collect();
        let distinct = named.iter().enumerate().all(|(i, &(battery, _))| named[..i].iter().all(|&(other, _)| other != battery));
        let one_to_one = distinct
            && named.len() == carried
            && named.iter().all(|&(battery, _)| matches!(batteries.get(battery), Some(BatteryState::Carried(_))));
        if !one_to_one {
            if holding.iter().all(|h| *h != Holding::Unread) {
                self.notes.push(format!(
                    "the world's carried ids do not name its {carried} carried batteries one to one: the carriers stay believed"
                ));
            }
            return;
        }
        for (battery, place) in named {
            let carry = &mut self.carries[battery];
            if carry.carrier != Some(place) {
                self.notes.push(format!(
                    "battery {battery} carried by player {place}, as the world names it (believed {})",
                    carry.carrier.map_or("nobody".to_string(), |p| format!("player {p}"))
                ));
                carry.carrier = Some(place);
                carry.put_ins.clear();
                carry.died = None;
            }
        }
    }

    /// The feet of `place` as last reckoned.
    fn feet(&self, place: Place) -> Option<Vec3> {
        Some(self.places.get(place)?.body.estimate()?.feet)
    }

    /// Who may have picked up a battery at `point` by the world at `time`,
    /// likeliest first: the living, near it, not believed to carry another
    /// battery, and for one taken from a container of `thieves_of`'s, not
    /// of that team; [Gap 2] never one the world shows carrying nothing (`holders`, [`WorldFacts::holders`]).
    fn candidates(&self, point: Vec3, thieves_of: Option<u8>, holders: &[Option<bool>], time: u32) -> Vec<Candidate> {
        let lying_seen = self.batteries_time;
        let mut candidates: Vec<Candidate> = self
            .places
            .iter()
            .enumerate()
            .filter(|(place, state)| {
                state.alive
                    && thieves_of != Some(state.team)
                    && !self.carries.iter().any(|c| c.carrier == Some(*place))
                    && holders.get(*place).copied().flatten() != Some(false)
            })
            .filter_map(|(place, state)| {
                let used = state
                    .uses
                    .iter()
                    .filter(|u| {
                        u.time + CARRIER_USE_MS >= time && u.feet.distance_xz(point) < CARRIER_USE_M
                    })
                    .map(|u| {
                        let miss = u.miss(point, self.use_ray_m);
                        self.count_activity(state.team, |a| {
                            a.use_judged += 1;
                            a.use_short += u64::from(u.ends_short_of(point, self.use_ray_m));
                        });
                        let distance = u.feet.distance_xz(point);
                        let stale = if u.time + CARRIER_STALE_MS < lying_seen {
                            CARRIER_STALE_COST
                        } else {
                            0.0
                        };
                        Candidate {
                            place,
                            cost: miss + CARRIER_FEET_SHARE * distance + stale,
                            miss: Some(miss),
                            distance,
                        }
                    })
                    .min_by(|a, b| a.cost.total_cmp(&b.cost));
                used.or_else(|| {
                    let distance = state.body.estimate()?.feet.distance_xz(point);
                    (distance < CARRIER_NEAR_M).then_some(Candidate {
                        place,
                        cost: CARRIER_UNPRESSED_COST + distance,
                        miss: None,
                        distance,
                    })
                })
            })
            .collect();
        candidates.sort_by(|a, b| a.cost.total_cmp(&b.cost));
        candidates
    }

    /// The match as it is at `clock`. A human's body is reckoned on from
    /// its last input to the clock; a bot's is where its last decided tick
    /// put it.
    /// [A318] [`Self::place_override`]'s kin and world for `place`, if it is the overridden one.
    #[cfg(test)]
    fn override_of(&self, place: Place) -> Option<(Kinematics, std::sync::Arc<World>)> {
        self.place_override.as_ref().filter(|o| o.0 == place).map(|o| (o.1.clone(), o.2.clone()))
    }

    pub fn view(&self, clock: &Clock, kin: &Kinematics, world: Option<&World>) -> MatchView {
        let places = self
            .places
            .iter()
            .enumerate()
            .map(|(place, state)| {
                let estimate = if state.bot {
                    let own = state.body.estimate().copied();
                    // The bench's bots seen as humans are (`seen_late`).
                    #[cfg(test)]
                    let own = match self.seen_late.as_ref().and_then(|late| late.get(place)) {
                        Some(&late) => {
                            let late = late.saturating_add_signed(self.jitter(place, clock.clock));
                            // Later than the relay takes: never came.
                            let late = if self.seen_reach.get(place).is_some_and(|&r| late > r) {
                                0
                            } else {
                                late
                            };
                            own.map(|e| state.body.seen_late(e, clock.clock, late))
                        }
                        None => own,
                    };
                    own
                } else {
                    match state.body.estimate().copied() {
                        None => None,
                        Some(base) => {
                            // Cap at `BodyTrack::at`'s `PROJECT_MS` (3_000 ms) so a stalled/alt-tabbed
                            // human past 3 s hits the cache with 0 BVH sweeps/sec.
                            let capped_ms = clock.clock.saturating_sub(base.time).min(3_000);
                            let ticks_ahead = capped_ms / survarium::v026g::match_msgs::TICK_MS;
                            if ticks_ahead == 0 {
                                Some(base)
                            } else {
                                let grid_ptr = world.map_or(0, |world| std::ptr::from_ref(&*world.grid) as usize);
                                let yaw_bits = base.yaw.to_bits();
                                if let Some(cached) = state.projected.borrow().as_ref()
                                    && cached.estimate_time == base.time
                                    && cached.estimate_keys == base.keys
                                    && cached.estimate_yaw_bits == yaw_bits
                                    && cached.ticks_ahead == ticks_ahead
                                    && cached.grid_ptr == grid_ptr
                                    && cached.kin == *kin
                                {
                                    cached.projected
                                } else {
                                    #[cfg(test)]
                                    self.human_at_calls.set(self.human_at_calls.get() + 1);
                                    let projected = state
                                        .body
                                        .at(clock.clock, kin, world.map(|world| &*world.grid));
                                    *state.projected.borrow_mut() = Some(HumanProjection {
                                        estimate_time: base.time,
                                        estimate_keys: base.keys,
                                        estimate_yaw_bits: yaw_bits,
                                        ticks_ahead,
                                        grid_ptr,
                                        kin: kin.clone(),
                                        projected,
                                    });
                                    projected
                                }
                            }
                        }
                    }
                };
                let carrying = self
                    .carries
                    .iter()
                    .position(|carry| carry.carrier == Some(place));
                PlaceView {
                    place,
                    team: state.team,
                    bot: state.bot,
                    present: state.present,
                    alive: state.alive && estimate.is_some(),
                    feet: estimate.map_or(Vec3::ZERO, |e| e.feet),
                    yaw: estimate.map_or(0.0, |e| e.yaw),
                    pitch: estimate.map_or(0.0, |e| e.view_pitch()),
                    velocity: estimate.map_or([0.0, 0.0], |e| e.velocity),
                    keys: state.keys,
                    health: state.health,
                    spawned: state.spawned,
                    kills: state.stats.0,
                    deaths: state.stats.1,
                    streak: state.stats.2,
                    carrying,
                    seen_at: state.body.fix().map_or(0, |fix| fix.time),
                    late_ms: state.late.map_or(0, |late| late.round() as u32),
                    known_at: estimate.map_or(clock.clock, |e| e.time),
                    quiet_steps: state.quiet_steps,
                    capsule_crouched: estimate.is_some_and(|e| {
                        state
                            .body
                            .capsule_or_legs_crouched(&e, world.map(|world| &*world.grid))
                    }),
                    fix_feet: state
                        .body
                        .fix()
                        .filter(|fix| fix.alive)
                        .and_then(|fix| fix.feet),
                    colliding_with_player: state
                        .body
                        .fix()
                        .and_then(|fix| fix.controller.as_ref())
                        .is_some_and(|c| c.colliding_with_player),
                }
            })
            .collect();
        let batteries = self
            .batteries
            .iter()
            .enumerate()
            .map(|(battery, state)| match state {
                BatteryState::Carried(_) => BatteryState::Carried(self.carrier(battery)),
                other => *other,
            })
            .collect();
        let containers = self
            .containers
            .iter()
            .enumerate()
            .map(|(id, &(team, at))| ContainerView {
                id: id as u8,
                team,
                at,
                batteries: self.container_counts.get(id).copied().unwrap_or(0),
            })
            .collect();
        MatchView {
            clock: clock.clock,
            mode: self.mode,
            time_left_s: clock.time_left_s,
            total_s: clock.total_s,
            points: self.points,
            places,
            batteries,
            marks: self.marks.clone(),
            containers,
            sounds: self.sounds.iter().copied().collect(),
            deaths: self.deaths.iter().copied().collect(),
            world_time: self.world_time,
            can_respawn: self.can_respawn,
            battery_clock: self.battery_clock,
            stations_in_play: self.stations_in_play,
            grenades: self.grenades.clone(),
            smoke: Clouds::new(self.clouds.clone()),
        }
    }
}

/// What a grenade's launch came to.
enum Launch {
    /// The thrower is dead or not placed: nothing was thrown.
    Dead,
    /// The throw touches ground within the flight's time; `from`: the release point.
    Lands { from: Vec3, landing: arc::Landing },
    /// The fuse expires in the air before touching geometry (cooked airburst or high throw).
    Airburst { from: Vec3, t: f32, at: Vec3 },
}

/// [smoke.bodies] Which throws a world's grenade body may be ([`Tracker::pair_body`]).
#[derive(Clone, Debug, PartialEq)]
enum Pairing {
    /// The clouds of the tracker's at these indexes, each with how far the body is from what it is matched by, metres;
    /// none: no throw's in the window asked.
    Clouds(Vec<(usize, f32)>),
    /// A frag's, or not told from one: it moves no cloud.
    NotCloud,
}

/// [smoke.bodies] Which world's blasts may be a throw's ([`Tracker::pair_body`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Window {
    /// Its predicted blast within [`super::smoke::BLAST_MATCH_MS`].
    Own,
    /// Later than that by up to [`super::smoke::LATE_BLAST_MS`] (a human's press).
    Late,
}

impl Window {
    /// Whether a world's blast at `blast` is in this window of a predicted blast at `predicted`.
    fn takes(self, predicted: u32, blast: u32) -> bool {
        use super::smoke::{BLAST_MATCH_MS, LATE_BLAST_MS};
        match self {
            Self::Own => predicted.abs_diff(blast) <= BLAST_MATCH_MS,
            Self::Late => {
                blast > predicted.saturating_add(BLAST_MATCH_MS) && blast <= predicted.saturating_add(LATE_BLAST_MS)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fix(time: u32, feet: Vec3) -> Fix {
        Fix { fall: None, controller: None, gates: None, jump: None, carrying: None,
            time,
            alive: true,
            inserted: 10,
            feet: Some(feet),
            yaw: 0.0,
            pitch: 0.0,
            keys: 0,
            speed: Some(0.0),
        }
    }

    /// A human's body at place 1 that holds `keys` for `ms` ms from 1.05 s
    /// on, then `held_sounds` at its end with `by_body`: the sprint sounds
    /// made in all.
    fn sprint_sounds(keys: u32, ms: u32, by_body: f32) -> usize {
        sprint_tracker(keys, ms, by_body)
            .sounds
            .iter()
            .filter(|s| s.from == 1 && s.kind == SoundKind::Sprint)
            .count()
    }

    /// The tracker [`sprint_sounds`] counts in.
    fn sprint_tracker(keys: u32, ms: u32, by_body: f32) -> Tracker {
        let kin = Kinematics::default();
        let mut tracker = Tracker::new(Mode::Batteries, &[0, 1], &[true, false], vec![]);
        tracker.entered(1, true);
        assert!(tracker.fixed(1, fix(1_000, Vec3::new(5.0, 0.0, 5.0)), Some(0.8), &kin, None));
        let mut now = 1_000;
        for _ in 0..=ms / 50 {
            now += 50;
            tracker.input(1, now, keys, (0.0, 0.0), 0.0, &kin, None);
        }
        tracker.held_sounds(now, by_body);
        tracker
    }

    /// A122: the sprint sounds made and the held sprint keys kept quiet by the body are counted for the body's team.
    #[test]
    fn the_sprint_rule_counts_the_sounds_made_and_the_keys_it_kept_quiet() {
        let sprint = key::SPRINT | key::FORWARD;
        let by = |keys, ms, least| {
            let activity = sprint_tracker(keys, ms, least).sense_activity();
            assert_eq!(activity[0], SenseActivity::default(), "place 1 is on team 1");
            (activity[1].sprint_sounds, activity[1].sprint_quiet)
        };
        assert_eq!(by(sprint, 0, 4.6), (0, 1), "keys held, the body not moving yet");
        assert_eq!(by(sprint, 800, 4.6), (1, 0));
        assert_eq!(by(key::FORWARD, 800, 4.6), (0, 0), "no sprint key held: nothing to keep quiet");
    }

    /// A122: a carrier guess that reads a use press is counted for the press's team, and again when the press's ray ended
    /// short of the battery (the use ray's length decided the miss).
    #[test]
    fn a_carrier_guess_counts_the_use_presses_it_read_and_those_ended_short() {
        let kin = Kinematics::default();
        let mut tracker = Tracker::new(Mode::Batteries, &[0, 1], &[true, false], vec![]).with_use_ray_m(1.8);
        tracker.entered(1, true);
        assert!(tracker.fixed(1, fix(1_000, Vec3::new(0.0, 0.0, 0.0)), Some(0.8), &kin, None));
        tracker.used(
            1,
            UsePress { time: 1_000, feet: Vec3::ZERO, eye: Vec3::new(0.0, 1.5, 0.0), dir: Vec3::new(0.0, 0.0, 1.0) },
        );
        // A battery 1 m ahead is within the ray, one 2.5 m ahead past its 1.8 m.
        for z in [1.0, 2.5] {
            tracker.candidates(Vec3::new(0.0, 1.5, z), None, &[], 1_100);
        }
        let activity = tracker.sense_activity();
        assert_eq!((activity[1].use_judged, activity[1].use_short), (2, 1));
        assert_eq!(activity[0], SenseActivity::default());
    }

    #[test]
    fn the_sprint_sound_follows_the_body_speed() {
        let sprint = key::SPRINT | key::FORWARD;
        // The key rule and the speed (5.0 m/s sprinting after the blend).
        assert_eq!(sprint_sounds(sprint, 0, 4.6), 0, "not moving yet");
        assert_eq!(sprint_sounds(sprint, 800, 4.6), 1, "sprinting");
        // A body that walks (FORWARD alone, 3.5 m/s) or holds FIRE makes none.
        assert_eq!(sprint_sounds(key::FORWARD, 800, 4.6), 0);
        assert_eq!(sprint_sounds(sprint | key::FIRE, 800, 4.6), 0);
        assert_eq!(sprint_sounds(sprint | key::CROUCH, 800, 4.6), 0);
    }

    #[test]
    fn a_humans_body_is_reckoned_to_the_clock_and_its_keys_are_heard() {
        let kin = Kinematics::default();
        let mut tracker = Tracker::new(Mode::Batteries, &[0, 1], &[true, false], vec![]);
        tracker.entered(1, true);
        assert!(tracker.fixed(
            1,
            fix(1_000, Vec3::new(5.0, 0.0, 5.0)),
            Some(0.8),
            &kin,
            None
        ));
        tracker.input(
            1,
            1_050,
            key::FORWARD | key::FIRE,
            (0.0, 0.0),
            0.0,
            &kin,
            None,
        );
        tracker.held_sounds(1_100, 4.6);
        let clock = Clock {
            clock: 3_000,
            time_left_s: 600.0,
            total_s: 900.0,
            playing: true,
        };
        let view = tracker.view(&clock, &kin, None);
        let human = view.place(1).unwrap();
        assert!(human.alive && human.present);
        // Walking +z from 1.1 s to 3 s: about 6 m on.
        assert!(human.feet.z > 9.0, "{human:?}");
        assert_eq!(human.health, 0.8);
        assert!(
            view.sounds
                .iter()
                .any(|s| s.from == 1 && s.kind == SoundKind::Shot)
        );
        // The bot's place, never seen, is not alive in the view.
        assert!(!view.place(0).unwrap().alive);
    }

    /// [Gap 8] The enemies a team takes as protected: by the fair rule his life's start (inserted at 10 ms) plus his
    /// team's points' time; with the cheat the world's end; teammates and the dead never.
    #[test]
    fn a_fresh_enemy_is_protected_for_his_points_time() {
        let kin = Kinematics::default();
        let mut tracker = Tracker::new(Mode::Batteries, &[0, 1, 1], &[false; 3], vec![(0, Vec3::ZERO); 3]);
        for place in 0..3 {
            tracker.entered(place, true);
            tracker.fixed(place, fix(1_000, Vec3::new(10.0 * place as f32, 0.0, 10.0)), None, &kin, None);
        }
        tracker.set_spawn_protection_ms([Some(6_000), Some(6_000)]);
        tracker.set_protection(1, Some(9_000), 2_000);
        assert_eq!(tracker.protected_enemies(0, false), [(1, 6_011), (2, 6_011)]);
        assert_eq!(tracker.protected_enemies(0, true), [(1, 9_001)]);
        assert_eq!(tracker.protected_enemies(1, false), [(0, 6_011)]);
    }

    /// [Gap 13] A world's respawn rule names the waiting places and their respawn times: the tracker keeps the last
    /// world's, a place the next world does not list waits for none, and a world without the rule leaves them. The
    /// commander's signals count a dead place as back: a teammate at the world's time; an enemy by the kill feed's death
    /// and the mode's plain delay, or at the world's time with the cheat.
    #[test]
    fn the_respawn_times_are_the_last_worlds_and_a_place_due_counts_as_back() {
        let mut tracker = Tracker::new(Mode::Batteries, &[0, 1, 1], &[true, false, false], vec![(0, Vec3::ZERO); 3]);
        assert_eq!(tracker.respawn_at(1), None);
        tracker.facts(WorldFacts { time: 1_000, respawns: Some(vec![(1, 9_000), (2, 12_000)]), ..WorldFacts::default() });
        assert_eq!((tracker.respawn_at(1), tracker.respawn_at(2), tracker.respawn_at(0)), (Some(9_000), Some(12_000), None));
        tracker.facts(WorldFacts { time: 3_000, ..WorldFacts::default() });
        assert_eq!(tracker.respawn_at(2), Some(12_000), "no rule in the world: kept");
        tracker.facts(WorldFacts { time: 5_000, respawns: Some(vec![(2, 12_000)]), ..WorldFacts::default() });
        assert_eq!((tracker.respawn_at(1), tracker.respawn_at(2)), (None, Some(12_000)));
        // Two dead enemies of team 0's (never seen alive): at 13 s the one due at 12 s is back, the other waits for none.
        for place in 0..3 {
            tracker.entered(place, true);
        }
        let clock = Clock { clock: 13_000, time_left_s: 600.0, total_s: 900.0, playing: true };
        let view = tracker.view(&clock, &Kinematics::default(), None);
        let none = super::super::signals::MatchSignals::read(&view, 0, 1e6, |_| false);
        assert_eq!((none.alive_theirs, none.enemies_dead), (0, 1.0));
        // With the cheat (`cheats.enemy_respawn_exact`) the enemies' world times: the one due is back.
        let exact = super::super::signals::MatchSignals::read(&view, 0, 1e6, |p| tracker.back(&view, 0, p, true));
        assert_eq!((exact.alive_theirs, exact.enemies_dead), (1, 0.5));
        // Without it an enemy is back only by his kill-feed death and the plain delay: none known here.
        tracker.set_plain_respawn_ms(8_000);
        let fair = super::super::signals::MatchSignals::read(&view, 0, 1e6, |p| tracker.back(&view, 0, p, false));
        assert_eq!(fair.alive_theirs, 0);
        // To their own team they are teammates: the world's time, cheat or not.
        let mates = super::super::signals::MatchSignals::read(&view, 1, 1e6, |p| tracker.back(&view, 1, p, false));
        assert_eq!(mates.alive_ours, 1);
        // An enemy's death in the kill feed 8 s ago (the plain delay) is back; 7 s ago is not.
        let mut fed = view.clone();
        fed.deaths = vec![Death { place: 1, at: Vec3::ZERO, time: 5_000 }, Death { place: 2, at: Vec3::ZERO, time: 6_000 }];
        let fed_back: Vec<bool> = fed.places.iter().map(|p| tracker.back(&fed, 0, p, false)).collect();
        assert_eq!(fed_back, [false, true, false]);
    }

    /// [Gap 9] One killer and one victim between two worlds: the death is dated at the killer's last kill time; with two
    /// killers, or a kill time outside the interval, at the world's time.
    #[test]
    fn a_death_is_dated_at_its_one_killers_kill_time() {
        let kin = Kinematics::default();
        let run = |stats: Vec<(u32, u32, u32)>, kill_times: Vec<u32>| {
            let mut tracker = Tracker::new(Mode::Batteries, &[0, 1, 0], &[false; 3], vec![(0, Vec3::ZERO); 3]);
            for place in 0..3 {
                tracker.entered(place, true);
                tracker.fixed(place, fix(1_000, Vec3::new(10.0 * place as f32, 0.0, 10.0)), None, &kin, None);
            }
            tracker.facts(WorldFacts { time: 1_000, stats: vec![(0, 0, 0); 3], ..WorldFacts::default() });
            let deaths = tracker.facts(WorldFacts { time: 2_000, stats, kill_times, ..WorldFacts::default() });
            deaths.iter().map(|death| (death.place, death.time)).collect::<Vec<_>>()
        };
        assert_eq!(run(vec![(1, 0, 1), (0, 1, 0), (0, 0, 0)], vec![1_350, 0, 0]), [(1, 1_350)]);
        assert_eq!(run(vec![(1, 0, 1), (0, 1, 0), (0, 0, 0)], vec![900, 0, 0]), [(1, 2_000)], "an older kill");
        assert_eq!(run(vec![(1, 0, 1), (0, 1, 0), (0, 0, 0)], vec![]), [(1, 2_000)], "no kill times");
        assert_eq!(run(vec![(1, 0, 1), (0, 1, 0), (1, 0, 1)], vec![1_350, 0, 1_400]), [(1, 2_000)], "two killers");
    }

    #[test]
    fn a_death_in_the_statistics_is_an_event_and_the_user_near_a_battery_carries_it() {
        let kin = Kinematics::default();
        let mut tracker = Tracker::new(
            Mode::Batteries,
            &[0, 1],
            &[false, false],
            vec![(0, Vec3::ZERO), (1, Vec3::new(50.0, 0.0, 0.0))],
        );
        for place in 0..2 {
            tracker.entered(place, true);
        }
        tracker.fixed(0, fix(1_000, Vec3::new(10.0, 0.0, 10.0)), None, &kin, None);
        tracker.fixed(1, fix(1_000, Vec3::new(30.0, 0.0, 30.0)), None, &kin, None);
        let battery = Vec3::new(30.5, 0.0, 30.0);
        tracker.facts(WorldFacts {
            time: 1_000,
            batteries: vec![BatteryState::Free(battery)],
            stats: vec![(0, 0, 0), (0, 0, 0)],
            ..WorldFacts::default()
        });
        tracker.input(1, 1_100, key::USE, (0.0, 0.0), 0.0, &kin, None);
        tracker.facts(WorldFacts {
            time: 2_000,
            batteries: vec![BatteryState::Carried(None)],
            stats: vec![(1, 0, 1), (0, 1, 0)],
            ..WorldFacts::default()
        });
        let view = tracker.view(
            &Clock {
                clock: 2_000,
                time_left_s: 100.0,
                total_s: 900.0,
                playing: true,
            },
            &kin,
            None,
        );
        assert_eq!(
            view.batteries[0],
            BatteryState::Carried(None),
            "the carrier died"
        );
        assert_eq!(view.deaths.len(), 1);
        assert_eq!(view.deaths[0].place, 1);
        assert_eq!(view.place(0).unwrap().kills, 1);
    }

    /// The client's world shows a dead body without feet, and its fixes
    /// come before its statistics (`game::driven`): the death is still in
    /// the kill feed, at the spot the body was last reckoned alive. One
    /// spot a life; a body never placed gives none.
    #[test]
    fn a_death_the_world_shows_without_feet_is_in_the_feed_where_the_body_fell() {
        let kin = Kinematics::default();
        let mut tracker = Tracker::new(Mode::Batteries, &[0, 0, 1], &[true, true, false], vec![]);
        for place in 0..3 {
            tracker.entered(place, true);
        }
        let dead = |time: u32| Fix { fall: None, controller: None, gates: None, jump: None, carrying: None,
            alive: false,
            feet: None,
            ..fix(time, Vec3::ZERO)
        };
        let fell = Vec3::new(12.0, 0.0, 7.0);
        tracker.fixed(0, fix(1_000, fell), None, &kin, None);
        tracker.fixed(1, fix(1_000, Vec3::new(20.0, 0.0, 7.0)), None, &kin, None);
        let stats = |deaths: [u32; 3]| deaths.map(|d| (0, d, 0)).to_vec();
        tracker.facts(WorldFacts {
            time: 1_000,
            stats: stats([0, 0, 0]),
            ..WorldFacts::default()
        });
        // Place 0 dies; place 2 (never placed) too.
        tracker.fixed(0, dead(2_000), None, &kin, None);
        tracker.fixed(2, dead(2_000), None, &kin, None);
        let new = tracker.facts(WorldFacts {
            time: 2_000,
            stats: stats([1, 0, 1]),
            ..WorldFacts::default()
        });
        let death = Death {
            place: 0,
            at: fell,
            time: 2_000,
        };
        assert_eq!(new, vec![death]);
        let clock = Clock {
            clock: 2_000,
            time_left_s: 100.0,
            total_s: 900.0,
            playing: true,
        };
        let view = tracker.view(&clock, &kin, None);
        assert_eq!(view.deaths, vec![death]);
        assert!(!view.place(0).unwrap().alive);
        // A second death in a life no world showed: no spot (the last one
        // is the life before's).
        tracker.fixed(0, dead(3_000), None, &kin, None);
        let new = tracker.facts(WorldFacts {
            time: 3_000,
            stats: stats([2, 0, 1]),
            ..WorldFacts::default()
        });
        assert!(new.is_empty());
        // A life a world showed, then its death: its own spot.
        let there = Vec3::new(30.0, 0.0, 2.0);
        let respawned = Fix { fall: None, controller: None, gates: None, jump: None, carrying: None,
            inserted: 3_500,
            ..fix(4_000, there)
        };
        tracker.fixed(0, respawned, None, &kin, None);
        tracker.fixed(0, dead(5_000), None, &kin, None);
        let new = tracker.facts(WorldFacts {
            time: 5_000,
            stats: stats([3, 0, 1]),
            ..WorldFacts::default()
        });
        assert_eq!(new.len(), 1);
        assert_eq!(new[0].at, there);
        // Statistics ahead of the body (the world still has it alive):
        // the death is where it stands, and the dead world after it adds
        // none.
        tracker.fixed(1, fix(6_000, Vec3::new(21.0, 0.0, 7.0)), None, &kin, None);
        let new = tracker.facts(WorldFacts {
            time: 6_000,
            stats: stats([3, 1, 1]),
            ..WorldFacts::default()
        });
        assert_eq!(new.len(), 1);
        assert_eq!(new[0].at, Vec3::new(21.0, 0.0, 7.0));
        tracker.fixed(1, dead(7_000), None, &kin, None);
        let new = tracker.facts(WorldFacts {
            time: 7_000,
            stats: stats([3, 1, 1]),
            ..WorldFacts::default()
        });
        assert!(new.is_empty());
    }

    /// The audit's match 0x4da3b51d at 206 s, two bots of team 1 at
    /// their container (57, 44): one at it, pressing use at its use box;
    /// one a metre beside it, crouched, pressing use at a battery lying
    /// there, which a world later is carried.
    struct AtTheContainer {
        kin: Kinematics,
        tracker: Tracker,
    }

    const CONTAINER: Vec3 = Vec3::new(57.0, 0.0, 44.0);
    /// At the container, facing it (-z).
    const AT_IT: Vec3 = Vec3::new(57.0, 0.0, 45.2);
    /// Beside it, facing the battery (+z) a metre on.
    const BESIDE: Vec3 = Vec3::new(58.5, 0.0, 45.0);
    const BATTERY: Vec3 = Vec3::new(58.5, 0.0, 46.0);

    impl AtTheContainer {
        /// Places 0 and 1 the two bots, 2 an enemy far off.
        fn new() -> Self {
            let kin = Kinematics::default();
            let mut tracker = Tracker::new(
                Mode::Batteries,
                &[1, 1, 0],
                &[true, true, true],
                vec![(0, Vec3::new(12.0, 0.0, 30.0)), (1, CONTAINER)],
            );
            for place in 0..3 {
                tracker.entered(place, true);
            }
            let mut at = Self { kin, tracker };
            at.stand(
                0,
                1_000,
                AT_IT,
                std::f32::consts::PI,
                (1.0 - 1.6f32).atan2(1.2),
            );
            at.stand(1, 1_000, BESIDE, 0.0, (0.12 - 0.95f32).atan2(1.0));
            at.stand(2, 1_000, Vec3::new(12.0, 0.0, 30.0), 0.0, 0.0);
            at.world(1_000, vec![BatteryState::Free(BATTERY)]);
            at
        }

        fn stand(&mut self, place: Place, time: u32, feet: Vec3, yaw: f32, pitch: f32) {
            let fix = Fix { fall: None, controller: None, gates: None, jump: None, carrying: None,
                yaw,
                pitch,
                ..fix(time, feet)
            };
            self.tracker.fixed(place, fix, None, &self.kin, None);
        }

        fn press(&mut self, place: Place, time: u32, keys: u32) {
            let kin = &self.kin;
            self.tracker
                .input(place, time, keys | key::USE, (0.0, 0.0), 0.0, kin, None);
            self.tracker
                .input(place, time + 50, keys, (0.0, 0.0), 0.0, kin, None);
        }

        fn world(&mut self, time: u32, batteries: Vec<BatteryState>) {
            self.tracker.facts(WorldFacts {
                time,
                batteries,
                ..WorldFacts::default()
            });
        }

        /// [Gap 2] A world that also names, by place, who carries a battery.
        fn world_holding(&mut self, time: u32, batteries: Vec<BatteryState>, holders: Vec<Holding>) {
            self.tracker.facts(WorldFacts { time, batteries, holders, ..WorldFacts::default() });
        }
    }

    /// [Gap 2] The world names who carries a battery: a belief it shows carrying nothing moves to the one it shows
    /// carrying, at once (no put-ins to wait for); and a pick-up is never believed of one it shows carrying nothing.
    #[test]
    fn the_world_names_the_carrier_a_belief_follows_it() {
        let mut at = AtTheContainer::new();
        at.press(1, 1_100, key::CROUCH);
        at.press(0, 1_600, 0);
        at.world(2_000, vec![BatteryState::Carried(None)]);
        assert_eq!(at.tracker.carrier(0), Some(1), "the use that met it, the world silent on its carrier");
        at.tracker.take_notes();
        at.world_holding(3_000, vec![BatteryState::Carried(None)], vec![Holding::Battery(0), Holding::Nothing]);
        assert_eq!(at.tracker.carrier(0), Some(0));
        let notes = at.tracker.take_notes();
        assert!(
            notes.iter().any(|n| n
                == "player 1 no longer believed to carry battery 0 (the world shows him carrying none); now player 0"),
            "{notes:?}"
        );
        // The same pick-up with the world naming its carrier: never the one it shows carrying nothing.
        let mut at = AtTheContainer::new();
        at.press(1, 1_100, key::CROUCH);
        at.press(0, 1_600, 0);
        at.world_holding(2_000, vec![BatteryState::Carried(None)], vec![Holding::Battery(0), Holding::Nothing]);
        assert_eq!(at.tracker.carrier(0), Some(0));
        // A carried id that names no carried battery fails the world's check: the belief stands, with a note.
        at.tracker.take_notes();
        at.world_holding(3_000, vec![BatteryState::Carried(None)], vec![Holding::Battery(5), Holding::Nothing]);
        assert_eq!(at.tracker.carrier(0), Some(0));
        let notes = at.tracker.take_notes();
        assert!(notes.iter().any(|n| n.starts_with("the world's carried ids do not name")), "{notes:?}");
    }

    /// [Gap 2] The world's carried id is the battery's number: two batteries picked up at once are each its holder's, as
    /// the world names them, whatever the presses made of it.
    #[test]
    fn each_carrier_holds_the_battery_its_carried_id_names() {
        let mut at = AtTheContainer::new();
        at.world(1_000, vec![BatteryState::Free(BATTERY), BatteryState::Free(BATTERY)]);
        at.press(1, 1_100, key::CROUCH);
        at.press(0, 1_600, 0);
        at.world_holding(
            2_000,
            vec![BatteryState::Carried(None), BatteryState::Carried(None)],
            vec![Holding::Battery(1), Holding::Battery(0)],
        );
        assert_eq!((at.tracker.carrier(0), at.tracker.carrier(1)), (Some(1), Some(0)));
    }

    /// The bot beside the battery whose use's ray passed through it takes
    /// it, not the one at the container who pressed later (the old rule:
    /// the latest use within 4 m).
    #[test]
    fn of_two_bots_at_their_container_the_one_whose_use_met_the_battery_carries_it() {
        let mut at = AtTheContainer::new();
        at.press(1, 1_100, key::CROUCH);
        at.press(0, 1_600, 0);
        at.world(2_000, vec![BatteryState::Carried(None)]);
        assert_eq!(at.tracker.carrier(0), Some(1));
        let notes = at.tracker.take_notes();
        assert!(
            notes
                .iter()
                .any(|n| n.starts_with("battery 0 picked up by 1: its use's ray")),
            "{notes:?}"
        );
        let view = at.tracker.view(
            &Clock {
                clock: 2_000,
                time_left_s: 100.0,
                total_s: 900.0,
                playing: true,
            },
            &at.kin,
            None,
        );
        assert_eq!(view.place(1).unwrap().carrying, Some(0));
        assert_eq!(view.place(0).unwrap().carrying, None);
    }

    /// A player carries one battery: the bot at the container already
    /// carrying one is not the taker of a second one beside it, however
    /// its use went.
    #[test]
    fn a_player_believed_to_carry_a_battery_takes_no_second_one() {
        let mut at = AtTheContainer::new();
        // Place 0 brought battery 1 and puts it in: its uses at the
        // container are as near the lying battery as its teammate's.
        at.world(
            1_200,
            vec![BatteryState::Free(BATTERY), BatteryState::Free(AT_IT)],
        );
        at.press(0, 1_300, 0);
        at.world(
            1_400,
            vec![BatteryState::Free(BATTERY), BatteryState::Carried(None)],
        );
        assert_eq!(at.tracker.carrier(1), Some(0));
        // Place 1 presses facing away: its ray misses the battery by more
        // than place 0's, which turned to it.
        at.stand(1, 1_500, BESIDE, std::f32::consts::PI, 0.3);
        at.press(1, 1_600, key::CROUCH);
        let to = BATTERY - AT_IT;
        at.stand(
            0,
            1_650,
            AT_IT,
            (-to.x).atan2(to.z),
            (0.12 - 1.6f32).atan2(to.length()),
        );
        at.press(0, 1_700, 0);
        at.world(
            2_000,
            vec![BatteryState::Carried(None), BatteryState::Carried(None)],
        );
        assert_eq!(at.tracker.carrier(0), Some(1));
        assert_eq!(at.tracker.carrier(1), Some(0));
    }

    /// Two batteries picked up in one world side by side (0x1b8ee975,
    /// 607 s): the one who put his in is no candidate for the other's
    /// carry when the other's put-ins fail (the game gives a battery only
    /// to a player carrying nothing), so the belief stays with its taker.
    #[test]
    fn one_who_picked_up_another_battery_is_not_believed_to_carry_this_one() {
        let mut at = AtTheContainer::new();
        at.world(
            1_200,
            vec![BatteryState::Free(BATTERY), BatteryState::Free(AT_IT)],
        );
        at.press(1, 1_300, key::CROUCH);
        at.press(0, 1_300, 0);
        at.world(
            1_400,
            vec![BatteryState::Carried(None), BatteryState::Carried(None)],
        );
        assert_eq!(at.tracker.carrier(0), Some(1));
        assert_eq!(at.tracker.carrier(1), Some(0));
        // Place 0 puts battery 1 in; place 1's uses there put nothing in.
        at.world(
            2_000,
            vec![BatteryState::Carried(None), BatteryState::Home(1)],
        );
        at.tracker.take_notes();
        for time in [2_400, 3_600, 4_800] {
            at.press(1, time, key::CROUCH);
            at.world(
                time + 1_000,
                vec![BatteryState::Carried(None), BatteryState::Home(1)],
            );
        }
        at.world(
            8_000,
            vec![BatteryState::Carried(None), BatteryState::Home(1)],
        );
        assert_eq!(at.tracker.carrier(0), Some(1));
        let notes = at.tracker.take_notes();
        assert!(
            notes
                .iter()
                .any(|n| n.ends_with("now still player 1, no one else whose use met it")),
            "{notes:?}"
        );
    }

    /// The belief went to the wrong teammate: place 1's use met the battery
    /// a while before the world showed it lying (stale), place 0's later
    /// one too, from nearer. Place 0's uses at its own container put
    /// nothing in, judged after the put and the world's lag, so place 1 has
    /// it; and a believed carrier who died while the battery stayed carried
    /// did not carry it.
    #[test]
    fn a_belief_moves_on_when_put_ins_fail_or_its_carrier_dies_with_it_still_carried() {
        let mut at = AtTheContainer::new();
        at.press(1, 1_050, key::CROUCH);
        at.world(2_100, vec![BatteryState::Free(BATTERY)]);
        // Place 0 turns to the battery, standing at the container.
        at.stand(
            0,
            2_150,
            AT_IT,
            (-1.5f32).atan2(0.8),
            (0.12 - 1.6f32).atan2(1.7),
        );
        at.press(0, 2_200, 0);
        at.world(2_500, vec![BatteryState::Carried(None)]);
        assert_eq!(at.tracker.carrier(0), Some(0), "the fresher, nearer use");
        at.tracker.take_notes();
        for (i, time) in [2_700, 3_900, 5_100].into_iter().enumerate() {
            at.press(0, time, 0);
            at.world(time + 1_000, vec![BatteryState::Carried(None)]);
            assert_eq!(at.tracker.carrier(0), Some(0), "use {i} not yet judged");
        }
        // 2 s after the third use: the put (0.6 s) may still show.
        at.world(7_100, vec![BatteryState::Carried(None)]);
        assert_eq!(
            at.tracker.carrier(0),
            Some(0),
            "the third use not judged yet"
        );
        at.world(8_200, vec![BatteryState::Carried(None)]);
        assert_eq!(at.tracker.carrier(0), Some(1));
        let notes = at.tracker.take_notes();
        assert!(
            notes.iter().any(|n| n
                == "player 0 no longer believed to carry battery 0 (3 uses at his container put nothing in); now player 1"),
            "{notes:?}"
        );
        // Place 1 dies; the battery stays carried: place 0 has it after
        // all (the only other one near, ruled out before, is not taken
        // again), so the belief is nobody.
        let mut dead = fix(9_000, BESIDE);
        dead.alive = false;
        dead.feet = None;
        at.tracker.fixed(1, dead, None, &at.kin, None);
        at.world(9_000, vec![BatteryState::Carried(None)]);
        assert_eq!(at.tracker.carrier(0), None);
        at.world(12_000, vec![BatteryState::Carried(None)]);
        assert_eq!(at.tracker.carrier(0), None);
    }

    /// Cologne 2026-10-24: failed put-ins move the belief only to one whose
    /// own use met the battery; a teammate who was only near it is not
    /// believed the carrier (bot 4, 8 m off, had pressed nothing).
    #[test]
    fn failed_put_ins_move_no_belief_to_a_teammate_who_pressed_nothing() {
        let mut at = AtTheContainer::new();
        at.press(0, 1_600, 0);
        at.world(2_000, vec![BatteryState::Carried(None)]);
        assert_eq!(at.tracker.carrier(0), Some(0), "the only use near it");
        at.tracker.take_notes();
        for time in [2_400, 3_600, 4_800] {
            at.press(0, time, 0);
            at.world(time + 1_000, vec![BatteryState::Carried(None)]);
        }
        at.world(8_000, vec![BatteryState::Carried(None)]);
        assert_eq!(at.tracker.carrier(0), Some(0));
        let notes = at.tracker.take_notes();
        assert!(
            notes
                .iter()
                .any(|n| n.ends_with("now still player 0, no one else whose use met it")),
            "{notes:?}"
        );
    }

    /// The bench's ping jitter is a bounded random walk: within its bound
    /// either way (a spike of 150 ms is the live 90th percentile), a step of
    /// at most the live 99th percentile of the lateness's change a tick, the
    /// same for a place and a seed however it is asked, different from place
    /// to place and seed to seed, and none when it is 0.
    #[test]
    fn the_bench_jitter_is_a_seeded_bounded_walk_with_small_steps() {
        let tracker = |seed| {
            let mut tracker = Tracker::new(Mode::Batteries, &[0, 1], &[true, true], vec![]);
            tracker.seen_jitter = (150, seed);
            tracker
        };
        let walk = |tracker: &Tracker, place| -> Vec<i32> {
            (0..2_000).map(|k| tracker.jitter(place, 1_000 + k * 50)).collect()
        };
        let mut off = Tracker::new(Mode::Batteries, &[0, 1], &[true, true], vec![]);
        assert_eq!(off.jitter(0, 1_000), 0);
        off.seen_jitter = (0, 7);
        assert_eq!(off.jitter(0, 2_000), 0);
        let one = tracker(7);
        let draws = walk(&one, 0);
        assert!(draws.iter().all(|d| d.abs() <= 150));
        assert!(draws.windows(2).all(|w| (w[1] - w[0]).abs() <= JITTER_STEP_MS));
        // It wanders: both sides of the bound are reached in 100 s.
        assert!(draws.iter().any(|&d| d > 100) && draws.iter().any(|&d| d < -100));
        // The same tick asked again, or within it, gives the same.
        assert_eq!(one.jitter(0, 1_000 + 1_999 * 50), draws[1_999]);
        assert_eq!(one.jitter(0, 1_000 + 1_999 * 50 + 49), draws[1_999]);
        assert_eq!(walk(&tracker(7), 0), draws);
        assert_ne!(walk(&one, 1), draws);
        assert_ne!(walk(&tracker(8), 0), draws);
    }

    /// A player's lateness is the running mean of his accepted inputs'; a
    /// bot has none.
    #[test]
    fn a_players_lateness_is_the_running_mean_of_his_inputs() {
        let kin = Kinematics::default();
        let mut tracker = Tracker::new(Mode::Batteries, &[0, 1], &[true, false], vec![]);
        tracker.entered(1, true);
        tracker.fixed(1, fix(1_000, Vec3::ZERO), None, &kin, None);
        let clock = Clock {
            clock: 1_100,
            time_left_s: 600.0,
            total_s: 900.0,
            playing: true,
        };
        assert_eq!(tracker.view(&clock, &kin, None).place(1).unwrap().late_ms, 0);
        for _ in 0..200 {
            tracker.lateness(1, 100);
        }
        let late = |tracker: &Tracker| tracker.view(&clock, &kin, None).place(1).unwrap().late_ms;
        assert_eq!(late(&tracker), 100);
        // A spike moves the mean by a sixteenth of it; a run of them, all.
        tracker.lateness(1, 420);
        assert_eq!(late(&tracker), 120);
        for _ in 0..200 {
            tracker.lateness(1, 20);
        }
        assert_eq!(late(&tracker), 20);
        assert_eq!(tracker.view(&clock, &kin, None).place(0).unwrap().late_ms, 0);
    }

    #[test]
    fn human_projection_reuses_cache_within_a_tick_and_invalidates_on_change() {
        let kin = Kinematics::default();
        let mut tracker = Tracker::new(Mode::Batteries, &[0, 1], &[true, false], vec![]);
        tracker.entered(1, true);
        tracker.fixed(1, fix(1_000, Vec3::new(0.0, 0.0, 0.0)), Some(1.0), &kin, None);
        tracker.input(1, 1_050, key::FORWARD, (0.0, 0.0), 0.0, &kin, None);
        let mk_clock = |ms| Clock {
            clock: ms,
            time_left_s: 600.0,
            total_s: 900.0,
            playing: true,
        };
        // Repeated polls within the same 50 ms tick (1_200..=1_245) evaluate BodyTrack::at only once.
        let first = tracker.view(&mk_clock(1_200), &kin, None).place(1).unwrap().feet;
        assert_eq!(tracker.human_at_calls(), 1);
        for offset in (5..50).step_by(5) {
            let feet = tracker.view(&mk_clock(1_200 + offset), &kin, None).place(1).unwrap().feet;
            assert_eq!(feet, first);
        }
        assert_eq!(tracker.human_at_calls(), 1);
        // Advancing into the next 50 ms tick recomputes.
        let next = tracker.view(&mk_clock(1_250), &kin, None).place(1).unwrap().feet;
        assert_eq!(tracker.human_at_calls(), 2);
        assert!(next.z > first.z, "{next:?} vs {first:?}");
        // Mutating body gates invalidates the cached projection immediately.
        tracker.set_low_stamina(1, true);
        let _ = tracker.view(&mk_clock(1_250), &kin, None);
        assert_eq!(tracker.human_at_calls(), 3);
    }

    #[test]
    fn reconnecting_human_clears_stale_alive_body() {
        let kin = Kinematics::default();
        let mut tracker = Tracker::new(Mode::Batteries, &[0, 1], &[true, false], vec![]);
        tracker.entered(1, true);
        tracker.fixed(1, fix(1_000, Vec3::new(10.0, 0.0, 20.0)), Some(1.0), &kin, None);
        tracker.input(1, 1_050, key::FORWARD | key::FIRE, (0.0, 0.0), 0.0, &kin, None);
        let clock = Clock {
            clock: 1_100,
            time_left_s: 600.0,
            total_s: 900.0,
            playing: true,
        };
        assert!(tracker.view(&clock, &kin, None).place(1).unwrap().alive);
        // Disconnect then reconnect before the next world: no ghost alive body or stuck keys.
        tracker.entered(1, false);
        tracker.entered(1, true);
        let view = tracker.view(&clock, &kin, None);
        let human = view.place(1).unwrap();
        assert!(human.present);
        assert!(!human.alive);
        assert_eq!(human.keys, 0);
        assert!(tracker.body(1).unwrap().estimate().is_none());
    }

    #[test]
    fn human_low_stamina_gates_sprint_projection() {
        let kin = Kinematics::default();
        let run = |low_stamina: bool| {
            let mut tracker = Tracker::new(Mode::Batteries, &[0, 1], &[true, false], vec![]);
            tracker.entered(1, true);
            tracker.set_low_stamina(1, low_stamina);
            tracker.fixed(1, fix(1_000, Vec3::ZERO), Some(1.0), &kin, None);
            tracker.input(1, 1_050, key::FORWARD | key::SPRINT, (0.0, 0.0), 0.0, &kin, None);
            let clock = Clock {
                clock: 2_550,
                time_left_s: 600.0,
                total_s: 900.0,
                playing: true,
            };
            tracker.view(&clock, &kin, None).place(1).unwrap().feet.z
        };
        let sprinting_z = run(false);
        let walking_z = run(true);
        assert!(
            sprinting_z > walking_z + 1.0,
            "low stamina should prevent sprint projection: sprinting={sprinting_z}, walking={walking_z}"
        );
    }

    #[test]
    fn hand_cooked_smoke_creates_cloud_at_fuse_expiry_and_ignores_late_release() {
        use super::super::live_grenades::Pockets;
        let kin = Kinematics::default();
        let pockets = Pockets::new([Some((Pocketed::Smoke, 2)), None, None, None, None, None]);
        let mut tracker = Tracker::new(Mode::Batteries, &[0, 1], &[true, false], vec![]);
        tracker.entered(1, true);
        tracker.fixed(1, fix(500, Vec3::new(8.0, 0.0, 4.0)), Some(1.0), &kin, None);
        tracker.set_throws(vec![Throws::Unknown, Throws::Human(pockets.into())]);
        let fuse_ms = SmokeGrenade::of_game_data().cloud.fuse_ms;

        // First smoke: held past fuse expiry without releasing.
        tracker.input(1, 1_000, key::GRENADE, (0.0, 0.0), 0.0, &kin, None);
        tracker.launch_grenades(1_000 + fuse_ms - 50, None);
        assert!(tracker.clouds().is_empty(), "not expired yet");
        tracker.launch_grenades(1_000 + fuse_ms, None);
        assert_eq!(tracker.clouds().len(), 1);
        assert_eq!(tracker.clouds()[0].pours, MatchMs(1_000 + fuse_ms));
        assert!(tracker.clouds()[0].centre.distance_xz(Vec3::new(8.0, 0.0, 4.0)) < 0.1);
        assert_eq!(tracker.smoke_counts().clouds, [0, 1]);
        // Late release after fuse expiry does not spawn a second cloud.
        tracker.input(1, 1_000 + fuse_ms + 200, 0, (0.0, 0.0), 0.0, &kin, None);
        tracker.launch_grenades(1_000 + fuse_ms + 800, None);
        assert_eq!(tracker.clouds().len(), 1);

        // Second smoke: released too late to launch before fuse expiry (`launch_at >= press + fuse_ms`).
        let t2 = 10_000;
        tracker.input(1, t2, key::GRENADE, (0.0, 0.0), 0.0, &kin, None);
        tracker.input(1, t2 + fuse_ms - 200, 0, (0.0, 0.0), 0.0, &kin, None);
        tracker.launch_grenades(t2 + fuse_ms, None);
        assert_eq!(tracker.clouds().len(), 2);
        assert_eq!(tracker.clouds()[1].pours, MatchMs(t2 + fuse_ms));
        assert_eq!(tracker.smoke_counts().clouds, [0, 2]);
        assert_eq!(tracker.smoke_counts().dropped, [0, 0]);
    }

    #[test]
    fn cooked_airburst_frag_and_smoke_resolve_midair_position() {
        use super::super::live_grenades::Pockets;
        let (a, b) = (Vec3::new(-100.0, 0.0, -100.0), Vec3::new(100.0, 0.0, -100.0));
        let (c, d) = (Vec3::new(100.0, 0.0, 100.0), Vec3::new(-100.0, 0.0, 100.0));
        let world = Arc::new(World {
            map: mapdata::MapData::default(),
            grid: Arc::new(mapdata::WalkGrid::build(&[], [0.0, 0.0, 1.0, 1.0], 0.25, mapdata::Body::default())),
            sight: Arc::new(mapdata::RayTree::from_corners(vec![[a, b, c], [a, c, d]])),
        });
        let kin = Kinematics::default();
        let pockets = Pockets::new([
            Some((Pocketed::Frag, 1)),
            Some((Pocketed::Smoke, 1)),
            None,
            None,
            None,
            None,
        ]);
        let mut tracker = Tracker::new(Mode::Batteries, &[0, 1], &[true, false], vec![]);
        tracker.entered(1, true);
        // Pitch slightly upward (+0.3) so a heavily cooked grenade explodes in mid-air before hitting the floor.
        let mut human_fix = fix(500, Vec3::ZERO);
        human_fix.pitch = 0.3;
        tracker.fixed(1, human_fix, Some(1.0), &kin, Some(&*world));
        tracker.set_throws(vec![Throws::Unknown, Throws::Human(pockets.into())]);

        // Cooked frag: press at 1_000, release at 4_200 -> launch at 4_700 with ~0.3 s fuse left -> mid-air burst.
        tracker.input(1, 1_000, key::QUICK[0], (0.0, 0.0), 0.0, &kin, Some(&*world));
        tracker.input(1, 4_200, 0, (0.0, 0.0), 0.0, &kin, Some(&*world));
        tracker.launch_grenades(4_700, Some(&*world));
        assert_eq!(tracker.throw_counts().launched, 1);
        assert_eq!(tracker.throw_counts().unplaced, 0);
        let Phase::Flying { launched, lands, rest } = tracker.live_grenades()[0].phase else {
            panic!("expected airburst frag in Flying phase, got {:?}", tracker.live_grenades());
        };
        assert_eq!(launched, 4_700);
        assert_eq!(lands, 5_000);
        assert!(rest.z > 3.0 && rest.y > 1.5, "expected mid-air detonation ahead of thrower: {rest:?}");

        // Cooked smoke: press at 10_000, release at 13_200 -> launch at 13_700 with ~0.3 s fuse left -> mid-air burst projected to floor.
        tracker.input(1, 10_000, key::QUICK[1], (0.0, 0.0), 0.0, &kin, Some(&*world));
        tracker.input(1, 13_200, 0, (0.0, 0.0), 0.0, &kin, Some(&*world));
        tracker.launch_grenades(13_700, Some(&*world));
        assert_eq!(tracker.clouds().len(), 1);
        assert!(tracker.clouds()[0].centre.z > 3.0 && tracker.clouds()[0].centre.y.abs() < 0.1, "{:?}", tracker.clouds()[0]);
        assert_eq!(tracker.smoke_counts().clouds, [0, 1]);
        assert_eq!(tracker.smoke_counts().dropped, [0, 0]);
    }

    #[test]
    fn pin_pull_sound_emits_once_for_frag_and_smoke_quick_keys() {
        use super::super::live_grenades::Pockets;
        let kin = Kinematics::default();
        let pockets = Pockets::new([
            Some((Pocketed::Frag, 1)),
            Some((Pocketed::Smoke, 1)),
            None,
            None,
            None,
            None,
        ]);
        let mut tracker = Tracker::new(Mode::Batteries, &[0, 1], &[true, false], vec![]);
        tracker.entered(1, true);
        tracker.fixed(1, fix(500, Vec3::new(5.0, 0.0, 5.0)), Some(1.0), &kin, None);
        tracker.set_throws(vec![Throws::Unknown, Throws::Human(pockets.into())]);

        let clock = Clock { clock: 1_100, time_left_s: 600.0, total_s: 900.0, playing: true };
        tracker.input(1, 1_000, key::QUICK[0], (0.0, 0.0), 0.0, &kin, None);
        let v1 = tracker.view(&clock, &kin, None);
        let pins_after_frag: Vec<_> = v1.sounds.iter().filter(|s| s.kind == SoundKind::PinPull && s.from == 1).collect();
        assert_eq!(pins_after_frag.len(), 1);
        assert_eq!(pins_after_frag[0].time, 1_000);

        // Smoke pull emits PinPull cleanly too.
        tracker.input(1, 2_000, 0, (0.0, 0.0), 0.0, &kin, None);
        tracker.input(1, 3_000, key::QUICK[1], (0.0, 0.0), 0.0, &kin, None);
        let clock2 = Clock { clock: 3_100, ..clock };
        let v2 = tracker.view(&clock2, &kin, None);
        let pins_total: Vec<_> = v2.sounds.iter().filter(|s| s.kind == SoundKind::PinPull && s.from == 1).collect();
        assert_eq!(pins_total.len(), 2);
        assert_eq!(pins_total[1].time, 3_000);
    }

    #[test]
    fn fix_carrying_updates_hands_and_strips_sprint_before_facts_and_entered_preserves_none_level() {
        let kin = Kinematics::default();
        let mut tracker = Tracker::new(Mode::Batteries, &[0, 1], &[true, false], vec![]);
        tracker.entered(0, true);
        tracker.set_speed_candidates(0, vec![1.05]);
        tracker.set_none_speed_level(0, Some(0.986));

        // World reports carrying = Some(true) BEFORE facts() has updated self.carries.
        let mut carrying_fix = fix(1_000, Vec3::new(5.0, 0.0, 5.0));
        carrying_fix.keys = key::FORWARD | key::SPRINT;
        carrying_fix.carrying = Some(true);
        tracker.fixed(0, carrying_fix, Some(1.0), &kin, None);

        let body = tracker.body(0).expect("place 0 body");
        assert_eq!(body.estimate().expect("estimate").keys, key::FORWARD, "SPRINT stripped immediately on carrying world");
        if let Some(term) = survarium::v026g::bot_skills::carried_battery_term() {
            let expected = (0.986 + term).max(0.0);
            assert!((body.level() - expected).abs() < 1e-6, "got {}, expected {expected}", body.level());
        }

        // Disconnect/reconnect resets BodyTrack while preserving none_speed_level.
        tracker.entered(0, false);
        tracker.entered(0, true);
        let mut carrying_again = fix(2_000, Vec3::new(5.0, 0.0, 5.0));
        carrying_again.carrying = Some(true);
        tracker.fixed(0, carrying_again, Some(1.0), &kin, None);
        if let Some(term) = survarium::v026g::bot_skills::carried_battery_term() {
            let expected = (0.986 + term).max(0.0);
            assert!((tracker.body(0).unwrap().level() - expected).abs() < 1e-6);
        }
    }

    /// [Timed clock] The clock a player reads off the rule's fields: its start, period, give and the batteries announced, with
    /// the batteries the mode has from the map; none before the rule started. The marks follow: battery `placed + 1` at
    /// `start + every × (placed + 1)`, none once all came.
    #[test]
    fn the_battery_clock_is_read_off_the_rule_with_the_maps_battery_count() {
        use survarium::v026g::match_msgs::snapshot::Timed;
        let timed = Timed { available: 2, match_start: 5_000, next_spawn: 0, spawn_time: 60_000, spawn_variation: 10_000, started: true };
        let clock = BatteryClock::of_rule(&timed, 10).expect("started");
        assert_eq!(clock, BatteryClock { start: 5_000, every_ms: 60_000, give_ms: 10_000, placed: 2, total: 10 });
        assert_eq!(clock.next_mark(), Some(185_000));
        assert_eq!(BatteryClock::of_rule(&Timed { available: 10, ..timed }, 10).and_then(BatteryClock::next_mark), None);
        assert_eq!(BatteryClock::of_rule(&Timed { started: false, ..timed }, 10), None);
    }
}
