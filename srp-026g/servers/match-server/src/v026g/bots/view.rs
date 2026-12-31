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

mod artefact;
mod carriers;
mod hunt;
mod kill_feed;
mod lone;
mod match_time;
mod moment;
pub(super) mod research;
mod rounds;
mod sounds;
mod things;
mod throws;

use std::collections::VecDeque;
use std::sync::Arc;

use mapdata::{RayTree, Vec3, World};
use mission_rule::CalmPace;
use mission_rule::MapLight;
use srp_validate::world::PlaceDeaths;
use survarium::v026g::maps::SpawnProtection;

use super::night::Night;
use super::arc::Grenade;
use super::body::{self, BodyTrack, Carried, Fix};
use super::kin::{Kinematics, SpeedBonuses};
use super::objective::ModeRules;
#[cfg(test)]
use super::side::{Crew, column};
use super::side::{Part, Relations, Scope, Side, Team, Treated};
use super::live_grenades::{
    LiveGrenade, Phase, Player, Pocketed, SAME_THROW_MS, THROW_KEYS, ThrowCounts, Throws, Whose, played_keys,
};
use super::smoke::{Cloud, Clouds, Flown, MatchMs, SmokeCounts, SmokeGrenade, SmokeThrow};
use crate::v026g::drive::key;

pub(crate) use artefact::{ArtefactOnMap, PutRule, TakeRule};
use carriers::{Carry, UsePress};
pub(crate) use hunt::{HuntArtefact, HuntMap, HuntShown};
pub(super) use kill_feed::{Kill, KillFeed, Killers, killers_of};
pub(crate) use lone::LoneShown;
pub(crate) use match_time::{KnownEnd, MatchTime};
pub(crate) use moment::{Blast,
    BatteryClock, BatteryState, CHEST, ContainerView, Death, Lying, MatchView, PlaceView, Sound, SoundKind, Standing,
    StationsInPlay, TeamPoints, close_fix_contact, eye_height, still_eye,
};
use moment::is_silenced;
pub(crate) use research::{Shown, UnitShown, UnitsShown};
pub(crate) use rounds::{NextRound, PlayNow, RestartShown, RestartStep, RoundClock, RoundShown};
pub(crate) use sounds::{Blasts, Heard, QuietShot, Recent, SHOT_MS, Sounds};
pub(crate) use things::{SparedThing, ThingStrike};

/// A newly darkened lamp or opened closed-by-default mission door (`S-28`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct EnvChange {
    pub(super) id: u32,
    pub(super) at: Vec3,
    /// Side that caused the change, if known (allies of that side ignore their own change).
    pub(super) by_side: Option<Side>,
}

/// A body this far over or under another is not beside it, metres.
const NEAR_FLOOR_M: f32 = 1.5;

/// A roster place.
pub(super) type Place = usize;

/// The body nearest to another ([`Tracker::neighbour_of`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Beside {
    pub(super) place: Place,
    pub(super) distance_m: f32,
    /// An enemy of the other body (else a friend).
    pub(super) enemy: bool,
}

pub(super) use super::objective::Mode;

/// What the match hands over each poll besides inputs and worlds.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Clock {
    pub(crate) clock: u32,
    pub(crate) time: MatchTime,
    /// The game's time rule runs: the start countdown is over and the match has not ended.
    pub(crate) match_runs: bool,
}

impl Clock {
    /// At `clock`, for a view that is asked who is where and never how far the match is.
    pub(super) fn of_bodies(clock: u32) -> Self {
        Self { clock, time: MatchTime { played_s: 0.0, end: None }, match_runs: true }
    }
}

#[cfg(test)]
impl Clock {
    /// At `clock`, `left_s` before the end of a match of `total_s`.
    pub(crate) fn running(clock: u32, left_s: f32, total_s: f32) -> Self {
        Self { clock, time: MatchTime::before_the_end(left_s, total_s), match_runs: true }
    }
}

/// What a trusted world says beyond the bodies (from the decoded
/// statistics and rules).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct WorldFacts {
    pub(crate) time: u32,
    /// By place: (kills, deaths, streak).
    pub(crate) stats: Vec<(u32, u32, u32)>,
    /// By victim, its deaths by the hand that dealt them, over the match (exe patch 165's table); `None`: the world has no such
    /// table. [`KillFeed`] reads the kills since the last world out of it.
    pub(crate) kills: Option<Vec<PlaceDeaths>>,
    /// By team, as the world keeps them: the batteries home, the tickets, Research's points, the rounds won. The tracker reads them and
    /// [`Self::can_respawn`] into the view's [`Standing`].
    pub(crate) points: Option<[u32; 2]>,
    /// By battery number.
    pub(crate) batteries: Vec<BatteryState>,
    /// By battery number: a lying battery's `m_spotted_mask`, the client's
    /// HUD (team `t`'s HUD shows it when bit `1 << t` is set); 0 for one
    /// carried or home. Empty when the world did not say.
    pub(crate) marks: Vec<u32>,
    /// By container id: the batteries in it.
    pub(crate) container_counts: Vec<usize>,
    /// Whether each team may still respawn (Team Deathmatch clears a
    /// team's when its tickets are out).
    pub(crate) can_respawn: Option<[bool; 2]>,
    /// Timed batteries: what the world says a player sees of the rule, once it started.
    pub(crate) battery_clock: Option<BatteryClock>,
    /// Research: what the HUD shows of the units ([`UnitsShown`]); `None` outside Research.
    pub(crate) research: Option<UnitsShown>,
    /// Artifact Hunt: its round and its artefact as the screen shows them; `None` in another mode, or the world did not say.
    pub(crate) hunt: Option<RoundShown<HuntArtefact>>,
    /// What the HUD shows of a lone rule besides the kills; `None`: nothing, a match of two teams, or the world did not say.
    pub(crate) lone: Option<LoneShown>,
    /// [Gap 13] The respawn rule's waiting places and when each respawns (`m_player_respawn_times`, absolute match ms);
    /// `None` when the world has no respawn rule.
    pub(crate) respawns: Option<Vec<(Place, u32)>>,
    /// [Gap 9] By place, its statistics' `last_killed_enemy_ms` (the time of its last kill; 0 none); empty: not used
    /// (`think.kill_time` off).
    pub(crate) kill_times: Vec<u32>,
    /// [Gap 2] By place, what the world says it carries (its inventory's `m_carried_item`, srp-validate's
    /// `InventoryHeader::carried`), none where its state was not read; empty: the world did not say.
    pub(crate) holders: Vec<Option<Carried>>,
    /// [fix-team logging] By place, its statistics' kills of the kinds the death record reads (`death_log::KillCounts`:
    /// headshot, melee, grenade, silent); empty: the world had no statistics.
    pub(crate) kill_kinds: Vec<super::death_log::KillCounts>,
}

/// Sounds are kept this long, ms.
const SOUNDS_KEPT_MS: u32 = 3_000;
/// Deaths are kept this long, ms.
const DEATHS_KEPT_MS: u32 = 30_000;

/// What two features of the senses did in the match, of the place whose body is concerned (A122: `sense.sprint_body_mps` and
/// `sense.use_ray_m` have no effect to see in a score, so these say whether they ran at all).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct SenseActivity {
    /// Sprint sounds made, and the polls in which SPRINT and FORWARD were held and the body's speed or the key rule kept the
    /// sound from being made (`sense.sprint_body_mps`; always 0 with it off, where the keys alone make the sound).
    pub(super) sprint_sounds: u64,
    pub(super) sprint_quiet: u64,
    /// The carrier guesses of a battery that read one of its use presses, and those whose ray ended short of the
    /// battery (`sense.use_ray_m` decided the miss).
    pub(super) use_judged: u64,
    pub(super) use_short: u64,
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

#[derive(Clone, Debug)]
struct PlaceState {
    side: Side,
    part: Part,
    bot: bool,
    present: bool,
    body: BodyTrack,
    /// Where its body lies fallen, while it does.
    lies: Option<Vec3>,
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
    /// The kills and deaths the place's record held when its man came to it: the earlier men's. The record itself is the match's
    /// ledger and counts them all.
    before_him: (u32, u32),
    /// The last few uses pressed.
    uses: VecDeque<UsePress>,
    /// What its throw keys throw (`live_grenades::Throws`).
    throws: Throws,
    /// The press of its last throw ([`SAME_THROW_MS`]).
    last_throw: Option<u32>,
    last_shot: Option<u32>,
    /// The last sound of its sprint.
    last_sprint: Option<u32>,
    /// The body's life (`BodyTrack::last_alive`) whose death the kill feed
    /// has a spot for: one spot a life.
    death_spotted: Option<u32>,
    /// What its smoke throw keys came to, over the match.
    smokes: SmokeCounts,
    /// What the sprint-sound rule and the use ray did (a carrier guess counts through `&self`).
    activity: std::cell::Cell<SenseActivity>,
}

impl PlaceState {
    /// A place nothing is known of yet but whose it is.
    fn new(scope: impl Into<Scope>, bot: bool) -> Self {
        let scope = scope.into();
        Self {
            side: scope.side(),
            part: scope.part(),
            bot,
            present: false,
            body: BodyTrack::default(),
            lies: None,
            prior_level: None,
            speed_candidates: Vec::new(),
            none_speed_level: None,
            speed_bonuses: SpeedBonuses::default(),
            quiet_steps: 0.0,
            projected: std::cell::RefCell::default(),
            keys: 0,
            last_input: None,
            late: None,
            alive: false,
            health: 1.0,
            spawned: 0,
            stats: (0, 0, 0),
            before_him: (0, 0),
            uses: VecDeque::new(),
            throws: Throws::unread(Player::of(bot)),
            last_throw: None,
            last_shot: None,
            last_sprint: None,
            death_spotted: None,
            smokes: SmokeCounts::default(),
            activity: std::cell::Cell::default(),
        }
    }

    /// The start of its life, if it lives and a world showed it.
    fn life_start(&self) -> Option<u32> {
        (self.alive && self.spawned != u32::MAX && self.spawned != 0).then_some(self.spawned)
    }

    /// Whether it lives, and in the life it had at `time`: a body that died and came back since does not.
    fn lives_since(&self, time: u32) -> bool {
        self.alive && self.life_start().is_none_or(|start| start <= time)
    }

    /// Which of its lives a death it is known to have died ended, and where it fell: the last one, or, if it lives again since,
    /// the one before.
    fn fallen(&self) -> Option<(u32, Vec3)> {
        if self.alive { self.body.last_ended() } else { self.body.last_alive() }
    }

    fn count_activity(&self, count: impl FnOnce(&mut SenseActivity)) {
        let mut activity = self.activity.get();
        count(&mut activity);
        self.activity.set(activity);
    }

    /// Mutable access to `body`, invalidating any cached human projection.
    fn body_mut(&mut self) -> &mut BodyTrack {
        *self.projected.borrow_mut() = None;
        &mut self.body
    }
}

/// A player's lateness is the mean of about this many of his last inputs
/// (a second or so of play).
const LATE_MEAN_INPUTS: f32 = 16.0;

/// What a world told that the one before had not.
pub(super) struct News {
    /// The deaths whose spot is known, a victim each.
    pub(super) deaths: Vec<Death>,
    /// Every death, by whose hand.
    pub(super) kills: Vec<Kill>,
}

/// The view's keeper.
pub(super) struct Tracker {
    places: Vec<PlaceState>,
    mode: Mode,
    /// Container id → (team, place on the map).
    containers: Vec<(Team, Vec3)>,
    batteries: Vec<BatteryState>,
    marks: Vec<u32>,
    carries: Vec<Carry>,
    /// The time of the last world that said where the batteries are.
    batteries_time: u32,
    /// What the carriers' belief came to, for the log ([`Tracker::take_notes`]).
    notes: Vec<String>,
    container_counts: Vec<usize>,
    standing: Standing,
    /// Who fights whom, as the match last said.
    relations: Relations,
    battery_clock: Option<BatteryClock>,
    research: Option<UnitsShown>,
    hunt: Option<HuntShown>,
    /// Who has a mission's thing in both hands, by the match's word: no world's list of batteries names it.
    thing_in_hands: Option<Place>,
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
    /// The smokes that a mission pours at places of its map now.
    mission_smokes: Vec<Cloud>,
    /// A mission's night now ([`super::night`]); none by day and in every other match.
    night: Option<Night>,
    /// The lights of a mission's map, lit or not.
    lamps: Vec<MapLight>,
    /// Map lamps shot out by players or bots in this match.
    shot_lamps: Vec<mission_rule::LightSource>,
    /// Environmental signs (shot/switched-off lamps, opened closed-by-default doors) for unalarmed guards (`S-28`).
    env_changes: Vec<EnvChange>,
    /// Previously burning mission lamps so switched-off lamps are detected once (`S-28`).
    prev_burning_lamps: Vec<(u32, Vec3)>,
    /// [smoke.bodies] The clouds the arc placed for a thrown grenade, until a world shows it ([`super::smoke::Flown`]).
    flown: Vec<Flown>,
    /// [smoke.bodies] A human's frags gone from the list ([`LiveGrenade::live_at`]) within [`super::smoke::LATE_BLAST_MS`]
    /// of their predicted blast, with their predicted rest: his frag can go off that late (his press), and its body must
    /// not take a cloud.
    spent_frags: Vec<(u32, Vec3)>,
    /// [smoke.bodies] Whether a world of this match showed a grenade's body: the worlds carry the grenades (the live
    /// server's do; the bench's and most tests' do not), so a cloud whose grenade none showed has none.
    bodies_read: bool,
    sounds: Sounds,
    quiet_shots: Recent<QuietShot>,
    blasts: Blasts,
    /// A mission's, as [`Self::thing_strikes`]: empty in any other match.
    spared_things: Vec<SparedThing>,
    thing_strikes: Recent<ThingStrike>,
    /// By place, the reach of a shot of its weapon 1 ([`super::shot_reach`]),
    /// where known.
    shot_reach: Vec<Option<f32>>,
    /// By place, the shot reach of weapon slots 1 (index 0, slot 7) and 2 (index 1, slot 10) for instant swap updates.
    slot_shot_reach: Vec<[Option<f32>; 2]>,
    /// [Gap 13] By place, when the last world's respawn rule has it respawn ([`WorldFacts::respawns`]).
    respawn_at: Vec<Option<u32>>,
    /// [Gap 8] By place, its damage model's invulnerability end and fade in the last world.
    protection: Vec<(Option<u32>, u32)>,
    /// [Gap 8] The spawn protection the map's respawn points give a side.
    spawn_protection: SpawnProtection,
    /// The places whose lives begin protected by another rule than the map's points, each for how long, ms.
    players_protection: Vec<(Place, u32)>,
    /// [Gap 13] The mode's plain respawn delay, ms (`gameplay/game_modes/<mode>` `mode.parameters.respawn_time`, seconds:
    /// `survarium::v026g::maps::MapMode::respawn_time`), before a radio's shortening (the respawn rule 0x316AA0 through
    /// the getter 0x2D5AE0); `None` until the match sets it.
    plain_respawn_ms: Option<u32>,
    deaths: VecDeque<Death>,
    kill_feed: KillFeed,
    world_time: u32,
    /// [A318] The map's walker-mesh walls for the jump arc ([`body::walker_walls`]): the map's tactics' own, handed over with them
    /// ([`Self::set_walker_walls`], `Bots::tactics_ready`), built off the match loop; built here at the first use only for a
    /// tracker given a world without them (tests).
    walker: Option<Arc<RayTree>>,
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
    pub(super) seen_late: Option<Vec<u32>>,
    /// [A318] The bench only: one place (the stand-in camper) reckoned by its own kin and world (`tests::standin_aim`'s pinned
    /// tuning, and his own world where the bench built him one), whatever the callers pass, so an A/B arm's kin and grid leave
    /// him alone. Unreachable on the server.
    #[cfg(test)]
    pub(super) place_override: Option<(Place, Kinematics, std::sync::Arc<World>)>,
    /// The bench only (`SRP_BENCH_PING_JITTER`): each place's `seen_late`
    /// is off by a random walk within this many ms either way, one step a
    /// tick of at most [`JITTER_STEP_MS`] (the live lateness changes by
    /// 14 ms a tick at the 99th percentile), from the seed. Spikes of
    /// 150 ms are the live 90th percentile.
    #[cfg(test)]
    pub(super) seen_jitter: (u32, u32),
    /// The walks: by place, the tick last drawn for and the offset there.
    #[cfg(test)]
    jitter_walks: std::cell::RefCell<Vec<(u32, i32)>>,
    /// The bench only: by place, the lateness above which the relay
    /// discards an input (`Game::late_relay_reach`): a body late by more is
    /// shown as it is, with no error, for the input never came (nor to
    /// the game's other clients).
    #[cfg(test)]
    pub(super) seen_reach: Vec<u32>,
    /// TEST ONLY: number of `BodyTrack::at` evaluations made for human places in `view`.
    #[cfg(test)]
    human_at_calls: std::cell::Cell<u64>,
}

/// The most a bench jitter walk moves in a tick, ms.
#[cfg(test)]
const JITTER_STEP_MS: i32 = 14;

impl Tracker {
    /// `rules` the match's (a test may give a mode alone); `scopes[place]`, `bots[place]`; `containers[id]` = (team, place).
    pub(super) fn new(rules: impl Into<ModeRules>, scopes: &[impl Into<Scope> + Copy], bots: &[bool], containers: Vec<(Team, Vec3)>) -> Self {
        let rules = rules.into();
        let mode = rules.mode();
        Self {
            places: scopes.iter().zip(bots).map(|(&scope, &bot)| PlaceState::new(scope, bot)).collect(),
            mode,
            container_counts: vec![0; containers.len()],
            containers,
            batteries: Vec::new(),
            marks: Vec::new(),
            carries: Vec::new(),
            batteries_time: 0,
            notes: Vec::new(),
            standing: Standing::start(&rules, scopes.len()),
            relations: Relations::default(),
            battery_clock: None,
            research: None,
            hunt: None,
            thing_in_hands: None,
            stations_in_play: None,
            grenades: Vec::new(),
            throws: ThrowCounts::default(),
            smoke_throws: Vec::new(),
            listing_notes: false,
            clouds: Vec::new(),
            mission_smokes: Vec::new(),
            night: None,
            lamps: Vec::new(),
            shot_lamps: Vec::new(),
            env_changes: Vec::new(),
            prev_burning_lamps: Vec::new(),
            flown: Vec::new(),
            spent_frags: Vec::new(),
            bodies_read: false,
            sounds: Sounds::default(),
            quiet_shots: Recent::default(),
            blasts: Blasts::default(),
            spared_things: Vec::new(),
            thing_strikes: Recent::default(),
            shot_reach: Vec::new(),
            slot_shot_reach: Vec::new(),
            respawn_at: Vec::new(),
            protection: Vec::new(),
            spawn_protection: SpawnProtection::none(mode.rules().sides()),
            players_protection: Vec::new(),
            plain_respawn_ms: None,
            deaths: VecDeque::new(),
            kill_feed: KillFeed::default(),
            world_time: 0,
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
    pub(super) fn with_use_ray_m(mut self, m: f32) -> Self {
        self.use_ray_m = m;
        self
    }

    /// TEST ONLY: number of `BodyTrack::at` evaluations made for human places in [`Self::view`].
    #[cfg(test)]
    fn human_at_calls(&self) -> u64 {
        self.human_at_calls.get()
    }

    pub(super) fn set_lamps(&mut self, lamps: Vec<MapLight>) {
        self.lamps = lamps;
        self.clear_shot_lamps();
    }

    pub(super) fn clear_shot_lamps(&mut self) {
        self.shot_lamps.clear();
        self.env_changes.clear();
        self.prev_burning_lamps.clear();
    }

    pub(super) fn record_env_change(&mut self, change: EnvChange) {
        if !self.env_changes.iter().any(|existing| existing.id == change.id) {
            self.env_changes.push(change);
        }
    }

    pub(super) fn env_changes(&self) -> &[EnvChange] {
        &self.env_changes
    }

    /// Compares currently burning mission lamps against the previous snapshot and records newly darkened ones (`S-28`).
    pub(super) fn sync_burning_lamps(&mut self, now_burning: Vec<(u32, Vec3)>) {
        if !self.prev_burning_lamps.is_empty() {
            let gone: Vec<(u32, Vec3)> = self
                .prev_burning_lamps
                .iter()
                .copied()
                .filter(|(id, _)| !now_burning.iter().any(|(cur, _)| cur == id))
                .collect();
            for (id, at) in gone {
                self.record_env_change(EnvChange { id: 0x1000_0000 | id, at, by_side: None });
            }
        }
        self.prev_burning_lamps = now_burning;
    }

    /// Records a newly opened mission door as a `SoundKind::Door` (`S-14`) and, if closed by default, an `EnvChange` (`S-28`).
    pub(super) fn door_opened(
        &mut self,
        row: mission_rule::DoorRow,
        at: Vec3,
        starts_open: bool,
        by_place: Option<Place>,
        time: u32,
    ) {
        let who = by_place.or_else(|| self.nearest_human(at, 4.0).map(|(place, _)| place));
        let by_side = who.and_then(|place| self.places.get(place).map(|state| state.side));
        if let Some(from) = who {
            self.sounds.push(Sound { from, kind: SoundKind::Door, at, time, reach_m: None });
        }
        if !starts_open {
            self.record_env_change(EnvChange { id: 0x2000_0000 | u32::from(row.get()), at, by_side });
        }
    }

    pub(super) fn lamps(&self) -> &[MapLight] {
        &self.lamps
    }

    pub(super) fn shot_lamps(&self) -> &[mission_rule::LightSource] {
        &self.shot_lamps
    }

    /// The night of the mission from now on.
    pub(super) fn set_night(&mut self, night: Option<Night>) {
        self.night = night;
    }

    /// The mission pours smoke at these points and at no others. One that goes on keeps the time it began.
    pub(super) fn set_mission_smokes(&mut self, at: &[Vec3], now: u32) {
        self.mission_smokes.retain(|cloud| at.contains(&cloud.centre));
        for (nth, &centre) in at.iter().enumerate() {
            if !self.mission_smokes.iter().any(|cloud| cloud.centre == centre) {
                self.mission_smokes.push(Cloud::of_mission(nth, centre, MatchMs(now)));
            }
        }
    }

    /// Forgets every grenade and smoke that it times by itself, thrown or in a hand: a restart takes them all.
    pub(super) fn forget_grenades(&mut self) {
        self.grenades.clear();
        self.smoke_throws.clear();
        self.clouds.clear();
        self.flown.clear();
        self.spent_frags.clear();
    }

    /// [A318] The map's walker walls, built with its tactics (`TacticsBase`), so no tick or world builds them.
    pub(super) fn set_walker_walls(&mut self, walls: Arc<RayTree>) {
        self.walker = Some(walls);
    }

    /// [A318] The jump arc's walls for `world`.
    fn arc_walls(&mut self, world: Option<&World>) -> Option<Arc<RayTree>> {
        let world = world?;
        Some(self.walker.get_or_insert_with(|| body::walker_walls(world)).clone())
    }

    /// The map's containers: by id, (team, place).
    pub(super) fn containers(&self) -> &[(Team, Vec3)] {
        &self.containers
    }

    /// [carrier ahead] The batteries as the match has them (true places: what the carriers' ways made ahead are for, never what a
    /// bot knows).
    pub(super) fn batteries(&self) -> &[BatteryState] {
        &self.batteries
    }

    /// The map's containers: by id, (team, place).
    pub(super) fn set_containers(&mut self, containers: Vec<(Team, Vec3)>) {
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
    pub(super) fn lateness(&mut self, place: Place, late_ms: u32) {
        if let Some(state) = self.places.get_mut(place) {
            let late = late_ms as f32;
            state.late = Some(state.late.map_or(late, |mean| {
                mean + (late - mean) / LATE_MEAN_INPUTS
            }));
        }
    }

    /// TEST ONLY: the tick of the last input taken for `place`.
    #[cfg(test)]
    pub(super) fn last_input(&self, place: Place) -> Option<u32> {
        self.places.get(place).and_then(|state| state.last_input)
    }

    /// A place added (a late joiner).
    pub(super) fn push_place(&mut self, side: Side) {
        self.places.push(PlaceState::new(side, false));
    }

    /// Whoever comes to this place next is a man of `scope`.
    pub(super) fn belongs_to(&mut self, place: Place, scope: Scope) {
        if let Some(state) = self.places.get_mut(place) {
            (state.side, state.part) = (scope.side(), scope.part());
            state.before_him = (state.stats.0, state.stats.1);
        }
    }

    pub(super) fn entered(&mut self, place: Place, entered: bool) {
        if let Some(state) = self.places.get_mut(place) {
            state.present = entered;
            // Whoever left or comes anew does not lie anywhere.
            state.lies = None;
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

    pub(super) fn body(&self, place: Place) -> Option<&BodyTrack> {
        self.places.get(place).map(|state| &state.body)
    }

    /// Whether the last world that showed `place` shows it alive.
    pub(super) fn is_alive(&self, place: Place) -> bool {
        self.places.get(place).is_some_and(|state| state.present && state.alive)
    }

    /// [`BodyTrack::tell_calm`] of the body at `place`; nobody else's is calm.
    pub(super) fn tell_calm(&mut self, place: Place, from: u32, calm: Option<CalmPace>) {
        if let Some(state) = self.places.get_mut(place) {
            state.body_mut().tell_calm(from, calm);
        }
    }

    /// The other place whose last world shows it alive nearest to `feet` on the same floor (within a storey's
    /// step): how far in the plane, metres, and whether it is a friend of `place` or an enemy. Enemies block a
    /// body in the game, friends pass through it (the J0 bodies files).
    pub(super) fn neighbour_of(&self, place: Place, feet: Vec3) -> Option<Beside> {
        let mine = self.places.get(place)?.side;
        self.places
            .iter()
            .enumerate()
            .filter(|&(other, _)| other != place)
            .filter_map(|(other, state)| {
                let at = state.body.fix().filter(|fix| fix.alive).and_then(|fix| fix.feet)?;
                ((at.y - feet.y).abs() < NEAR_FLOOR_M).then(|| Beside {
                    place: other,
                    distance_m: at.distance_xz(feet),
                    enemy: state.side != mine,
                })
            })
            .min_by(|a, b| a.distance_m.total_cmp(&b.distance_m))
    }

    /// Every place's shot reach, metres ([`super::shot_reach`]), by place.
    pub(super) fn set_shot_reach(&mut self, reach: Vec<Option<f32>>) {
        self.shot_reach = reach;
    }

    /// [Gap 6] One place's shot reach, metres: its weapon in hands changed.
    /// [A393] The reach `place`'s shots are heard at (its weapon in hands), m; `None`: not known.
    pub(super) fn shot_reach_of(&self, place: Place) -> Option<f32> {
        self.shot_reach.get(place).copied().flatten()
    }

    pub(super) fn set_shot_reach_of(&mut self, place: Place, reach: Option<f32>) {
        if self.shot_reach.len() <= place {
            self.shot_reach.resize(place + 1, None);
        }
        self.shot_reach[place] = reach;
    }

    /// Stores the active kit's weapon 1 (slot 7) and weapon 2 (slot 10) shot reaches for immediate swap updates.
    pub(super) fn set_slot_shot_reach_of(&mut self, place: Place, primary: Option<f32>, secondary: Option<f32>) {
        if self.slot_shot_reach.len() <= place {
            self.slot_shot_reach.resize(place + 1, [None, None]);
        }
        self.slot_shot_reach[place] = [primary, secondary];
    }

    /// The speed level each place's profile gives (by place), taken for a
    /// body until a world shows its own (`BodyTrack::set_prior_level`).
    pub(super) fn set_prior_levels(&mut self, levels: &[Option<f32>]) {
        for (state, &level) in self.places.iter_mut().zip(levels) {
            state.prior_level = level;
            state.body_mut().set_prior_level(level);
        }
    }

    /// [A331] `place`'s kit in use's computed speed factors ([`BodyTrack::set_speed_candidates`]).
    pub(super) fn set_speed_candidates(&mut self, place: Place, candidates: Vec<f32>) {
        if let Some(state) = self.places.get_mut(place) {
            state.speed_candidates = candidates.clone();
            state.body_mut().set_speed_candidates(candidates);
        }
    }

    /// `place`'s active kit empty-hands speed factor (`KitSpeeds::none`; [`BodyTrack::set_none_speed_level`]).
    pub(super) fn set_none_speed_level(&mut self, place: Place, level: Option<f32>) {
        if let Some(state) = self.places.get_mut(place) {
            state.none_speed_level = level;
            state.body_mut().set_none_speed_level(level);
        }
    }

    /// Per-place rev 76-78 movement bonuses (`aim_sum`, `crouch_speed`, `backpedal_speed`) of `place`'s active kit.
    pub(super) fn set_speed_bonuses(&mut self, place: Place, bonuses: SpeedBonuses) {
        if let Some(state) = self.places.get_mut(place) {
            state.speed_bonuses = bonuses;
            state.body_mut().set_speed_bonuses(bonuses);
        }
    }

    /// Active kit's `srp_quiet_steps_modifier` (`#2937`), clamped `0.0..=0.5`.
    pub(super) fn set_quiet_steps(&mut self, place: Place, quiet_steps: f32) {
        if let Some(state) = self.places.get_mut(place) {
            state.quiet_steps = if quiet_steps.is_finite() { quiet_steps.clamp(0.0, 0.5) } else { 0.0 };
        }
    }

    /// [A313] The legs' term of the speed factor `place`'s body moves by ([`BodyTrack::set_legs`]).
    pub(super) fn set_legs(&mut self, place: Place, factor: Option<f32>) {
        if let Some(state) = self.places.get_mut(place) {
            state.body_mut().set_legs(factor);
        }
    }

    /// [A325f] The legs' `leg_damage` gate on `place`'s body's moves ([`BodyTrack::set_leg_damage`]).
    pub(super) fn set_leg_damage(&mut self, place: Place, legs: super::legs::LegDamage) {
        if let Some(state) = self.places.get_mut(place) {
            state.body_mut().set_leg_damage(legs);
        }
    }

    /// [F42] A world's crouch selector state for `place`'s body ([`BodyTrack::set_creep`]).
    pub(super) fn set_creep(&mut self, place: Place, at: u32, creep: super::body::Creep) {
        if let Some(state) = self.places.get_mut(place) {
            state.body_mut().set_creep(at, creep);
        }
    }

    /// [2e] A world's recent hits on `place`'s body ([`BodyTrack::set_hits`]).
    pub(super) fn set_hits(&mut self, place: Place, hits: &[(u32, f32)]) {
        if let Some(state) = self.places.get_mut(place) {
            state.body_mut().set_hits(hits);
        }
    }

    /// [A388 (e) gap 5] A world's word on `place`'s reload ([`BodyTrack::world_reload`]). Returns whether its gates changed.
    pub(super) fn world_reload(&mut self, place: Place, at: u32, until: u32) -> bool {
        self.places.get_mut(place).is_some_and(|state| state.body_mut().world_reload(at, until))
    }

    /// [A388 (e)] A world's word on `place`'s tube reload loop ([`BodyTrack::world_tube_reload`]).
    pub(super) fn world_tube_reload(&mut self, place: Place, at: u32, under_way: bool) -> bool {
        self.places.get_mut(place).is_some_and(|state| state.body_mut().world_tube_reload(at, under_way))
    }

    /// [2e] A bot's own sprint gates for its body: its last reload (from, until), its gun's `aim_time`, ms, and its reckoned bar's
    /// low flag ([`BodyTrack::note_reload`], [`BodyTrack::set_aim_out_ms`], [`BodyTrack::set_low_stamina`]).
    pub(super) fn set_own_gates(&mut self, place: Place, reload: Option<(u32, u32)>, aim_out_ms: u32, low_stamina: bool) {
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
    pub(super) fn set_low_stamina(&mut self, place: Place, low_stamina: bool) {
        if let Some(state) = self.places.get_mut(place) {
            state.body_mut().set_low_stamina(low_stamina);
        }
    }

    /// [A318] Whether a jump `place`'s body presses next would go ([`BodyTrack::set_may_jump`]).
    pub(super) fn set_may_jump(&mut self, place: Place, may: bool) {
        if let Some(state) = self.places.get_mut(place) {
            state.body_mut().set_may_jump(may);
        }
    }

    /// What each place's throw keys throw, by place (decided where the profiles are read).
    pub(super) fn set_throws(&mut self, throws: Vec<Throws>) {
        for (state, throws) in self.places.iter_mut().zip(throws) {
            state.throws = throws;
        }
    }

    /// A world says `place` is in its kit `kit` (`players::Supplies::kit`): its throw keys act on that kit's
    /// pockets. A kit the profile does not have is counted and the kit in use stays.
    pub(super) fn kit_in_use(&mut self, place: Place, kit: usize) {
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
    pub(super) fn own_stacks(&mut self, place: Place, kit: usize, time: u32, stacks: [Option<super::pockets::WorldStack>; 6]) {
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

    /// What the sprint-sound rule and the use ray did so far, by [`column`].
    #[cfg(test)]
    pub(super) fn sense_activity(&self) -> [SenseActivity; Crew::MOST] {
        let mut all = [SenseActivity::default(); Crew::MOST];
        for state in &self.places {
            let SenseActivity { sprint_sounds, sprint_quiet, use_judged, use_short } = state.activity.get();
            let sum = &mut all[column(state.side)];
            sum.sprint_sounds += sprint_sounds;
            sum.sprint_quiet += sprint_quiet;
            sum.use_judged += use_judged;
            sum.use_short += use_short;
        }
        all
    }

    /// The scope of every place, by place.
    pub(super) fn scopes(&self) -> impl Iterator<Item = Scope> {
        self.places.iter().map(|state| Scope::of(state.side, state.part))
    }

    /// The side of every place, by place.
    pub(super) fn sides(&self) -> impl Iterator<Item = Side> {
        self.places.iter().map(|state| state.side)
    }

    /// An input of `place` for the tick `time` (a human's as relayed, a
    /// bot's as made, its pitch turn with the part its kick took and the
    /// kick after it: `body::BodyTrack::decided`): its body moves on, and
    /// its sounds are heard.
    #[allow(clippy::too_many_arguments, reason = "one relayed input, and the body model and map it moves by")]
    pub(super) fn input(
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
        let enemies = self.enemies_at(place, time);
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
        body.decided_among(time, keys, turn, kick, kin, world.map(|world| &*world.grid), &enemies);
        let Some(estimate) = state.body.estimate().copied() else {
            return;
        };
        let at = estimate.feet;
        let reach_m = self.shot_reach.get(place).copied().flatten();
        let mut heard = |kind| {
            self.sounds.push(Sound {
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
            self.quiet_shots.extend(quiet_shot(place, time, reach_m, &estimate, keys));
            if state.alive
                && let Some(world) = world
            {
                let pitch = estimate.view_pitch();
                let speed = estimate.velocity[0].hypot(estimate.velocity[1]);
                let up = eye_height(keys & key::CROUCH != 0, speed, pitch);
                let eye = at + Vec3::new(0.0, up, 0.0);
                let [fx, fz] = super::kin::forward(estimate.yaw);
                let (sin, cos) = pitch.sin_cos();
                let dir = Vec3::new(fx * cos, sin, fz * cos);
                let before = self.shot_lamps.len();
                mark_shot_lamps(&world.sight, eye, dir, &self.lamps, &mut self.shot_lamps);
                let side = state.side;
                let new_lamps: Vec<(u32, Vec3)> = self.shot_lamps[before..]
                    .iter()
                    .filter_map(|source| match *source {
                        mission_rule::LightSource::Lamp(id) => {
                            let lamp = self.lamps.iter().find(|l| l.source == *source)?;
                            Some((id as u32, Vec3::from_array(lamp.at)))
                        }
                        _ => None,
                    })
                    .collect();
                for (id, lamp_at) in new_lamps {
                    let change_id = 0x1000_0000 | id;
                    if !self.env_changes.iter().any(|existing| existing.id == change_id) {
                        self.env_changes.push(EnvChange { id: change_id, at: lamp_at, by_side: Some(side) });
                    }
                }
            }
        }
        if pressed & key::RELOAD != 0 {
            heard(SoundKind::Reload);
        }
        if pressed & (key::WEAPON_1 | key::WEAPON_2) != 0 {
            heard(SoundKind::Switch);
            if let Some(slots) = self.slot_shot_reach.get(place).copied()
                && (slots[0].is_some() || slots[1].is_some())
            {
                let next = if pressed & key::WEAPON_2 != 0 && pressed & key::WEAPON_1 == 0 { slots[1] } else { slots[0] };
                if self.shot_reach.len() <= place {
                    self.shot_reach.resize(place + 1, None);
                }
                self.shot_reach[place] = next;
            }
        }
        if pressed & key::USE != 0 {
            heard(SoundKind::Use);
        }
        if pressed & key::JUMP != 0 {
            heard(SoundKind::Jump);
        }
        if pressed & key::MELEE != 0 {
            heard(SoundKind::StockBlow);
        }
        if pressed & THROW_KEYS != 0
            && state.last_throw.is_none_or(|last| time >= last + SAME_THROW_MS)
        {
            // Every grenade of this throw flies at the kit's throw power (modifier 27, `Grenade::thrown_with`).
            let power = state.throws.throw_power();
            let bots_frag = Grenade::bots().thrown_with(power);
            let mut kit = 0;
            // The thrower's technical skills (client patch 180): a human's kit in use; no bot has one of a grenade.
            let mut technical = technical_skills::Skills::default();
            let thrown = match &mut state.throws {
                Throws::Human(pockets) => {
                    kit = pockets.in_use().get();
                    technical = pockets.technical();
                    self.throws.quick_rules_differ += u32::from(pockets.quick_rules_differ(pressed));
                    match pockets.throw_grenade(pressed, time) {
                        Some((item, grenade)) => Some((item, grenade.thrown_with(power), Whose::Human)),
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
                        Some((item, grenade)) => Some((item, grenade.thrown_with(power), Whose::Bot)),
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
                            "grenade listed: place {place} {} pressed {pressed:#x} at {time}, kit {kit}, {whose:?}",
                            state.side
                        ));
                    }
                    self.grenades.push(LiveGrenade {
                        by: place,
                        side: state.side,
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
                    state.smokes.thrown += 1;
                    let mut grenade = *SmokeGrenade::of_game_data();
                    grenade.cloud = grenade.cloud.thrown_by(technical);
                    grenade = grenade.thrown_with(power);
                    state.smokes.held += u32::from(grenade.cloud.held_ms() > 0);
                    state.smokes.toxic += u32::from(grenade.cloud.toxic.is_some());
                    if self.listing_notes && (grenade.cloud.held_ms() > 0 || grenade.cloud.toxic.is_some()) {
                        self.notes.push(format!(
                            "smoke of a technical thrower: place {place} at {time}, held {} ms longer, toxic {:?}",
                            grenade.cloud.held_ms(),
                            grenade.cloud.toxic.map(|t| t.per_s)
                        ));
                    }
                    self.smoke_throws.push(SmokeThrow {
                        by: place,
                        side: state.side,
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
    pub(super) fn profile_input(&mut self, place: Place, time: u32, value: u8, world: Option<&World>) {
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
        let side = state.side;
        let grenade = SmokeGrenade::of_game_data();
        let tick = Tick { now: on_grid(time), length: survarium::v026g::match_msgs::TICK_MS };
        let pours = tick.fuse_end(u16::try_from(grenade.cloud.fuse_ms).unwrap_or(u16::MAX));
        let drop = feet + Vec3::new(0.0, technical_skills::dead_mans_switch::DROP_HEIGHT, 0.0);
        let centre = world
            .and_then(|world| super::smoke::floor_under(&world.sight, drop))
            .map_or(drop, |y| Vec3::new(drop.x, y, drop.z));
        let shape = grenade.cloud.thrown_by(skills);
        throws::count_smoke(&mut self.places, place, |counts| {
            counts.switch += 1;
            counts.clouds += 1;
        });
        if self.listing_notes {
            self.notes.push(format!(
                "Dead Man's Switch: place {place} at {time}, a smoke at ({:.1}, {:.1}, {:.1}) going off at {pours}",
                centre.x, centre.y, centre.z
            ));
        }
        self.clouds.push(Cloud {
            by: place,
            side,
            placed: super::smoke::Placed::Switch,
            centre,
            thrown: MatchMs(tick.now),
            pours: MatchMs(pours),
            shape,
        });
    }

    /// Whether the roster contains any human (non-bot) place.
    pub(super) fn has_humans(&self) -> bool {
        self.places.iter().any(|state| !state.bot)
    }

    /// The alive human player nearest `at` within `within` metres on the same floor (`|dy| < NEAR_FLOOR_M`),
    /// returning `(place, scope)`: used to attribute a newly appeared armed bear trap to its human placer's scope.
    pub(super) fn nearest_human(&self, at: Vec3, within: f32) -> Option<(Place, Scope)> {
        self.places
            .iter()
            .enumerate()
            .filter(|(_, state)| !state.bot && state.present && state.alive)
            .filter_map(|(place, state)| {
                let feet = state.body.estimate()?.feet;
                let d = feet.distance_xz(at);
                (d <= within && (feet.y - at.y).abs() < NEAR_FLOOR_M).then_some((place, Scope::of(state.side, state.part), d))
            })
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map(|(place, scope, _)| (place, scope))
    }

    /// The alive body nearest `at` within `within` metres, if any: whose
    /// foot a trap that went off there was under.
    pub(super) fn nearest_body(&self, at: Vec3, within: f32) -> Option<Place> {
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
    pub(super) fn snap(&mut self, victim: Place, at: Vec3, time: u32) {
        self.sounds.push(Sound {
            from: victim,
            kind: SoundKind::Trap,
            at,
            time,
            // A trap's snap has no weapon reach.
            reach_m: None,
        });
    }

    /// The sounds of keys held, made at `clock` where the body is by then ([`Self::body_at`]): fire held is a shot every 150 ms, a sprint
    /// is heard every 500 ms while it lasts, of a body that sprints by the client's key rule ([`Kinematics::sprints`]) and moves at
    /// `sprint_body_mps` (`SenseTuning::sprint_body_mps`) or more.
    pub(super) fn held_sounds(&mut self, clock: u32, sprint_body_mps: f32, kin: &Kinematics, world: Option<&World>) {
        for place in 0..self.places.len() {
            let Some(body) = self.body_at(place, clock, kin, world) else {
                continue;
            };
            let state = &mut self.places[place];
            let mut heard = |kind, reach_m| {
                self.sounds.push(Sound { from: place, kind, at: body.feet, time: clock, reach_m });
            };
            if state.keys & key::FIRE != 0 && state.last_shot.is_none_or(|last| clock >= last + 150)
            {
                state.last_shot = Some(clock);
                let reach_m = self.shot_reach.get(place).copied().flatten();
                heard(SoundKind::Shot, reach_m);
                self.quiet_shots.extend(quiet_shot(place, clock, reach_m, &body, state.keys));
            }
            let held = state.keys & key::SPRINT != 0 && state.keys & key::FORWARD != 0;
            let [vx, vz] = body.velocity;
            let sprinting = Kinematics::sprints(state.keys) && vx.hypot(vz) >= sprint_body_mps;
            if sprinting && state.last_sprint.is_none_or(|last| clock >= last + 500) {
                state.last_sprint = Some(clock);
                heard(SoundKind::Sprint, None);
                state.count_activity(|a| a.sprint_sounds += 1);
            } else if held && !sprinting {
                state.count_activity(|a| a.sprint_quiet += 1);
            }
        }
        self.sounds.forget(clock.saturating_sub(SOUNDS_KEPT_MS));
        self.quiet_shots.forget(clock.saturating_sub(SOUNDS_KEPT_MS));
        self.blasts.forget(clock.saturating_sub(SOUNDS_KEPT_MS));
        self.thing_strikes.forget(clock.saturating_sub(SOUNDS_KEPT_MS));
        while self
            .deaths
            .front()
            .is_some_and(|death| death.time + DEATHS_KEPT_MS < clock)
        {
            self.deaths.pop_front();
        }
    }

    /// Where the body of `place` lies fallen, or that it does not: no enemy to its foes then, and still in their way.
    pub(super) fn lies(&mut self, place: Place, at: Option<Vec3>) {
        if let Some(state) = self.places.get_mut(place) {
            state.lies = at;
        }
    }

    /// A trusted world's word on one place's body. Returns whether it
    /// starts a new life.
    pub(super) fn fixed(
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
        // [enemy pair reset] The enemies' feet for the replay from this world, only where the body takes it (not stale) and
        // only from the world's tick on.
        let mut enemies = match self.places.get(place) {
            Some(state) if !state.body.stale(fix.time) => self.enemy_feet_of(place, fix.time.saturating_sub(survarium::v026g::match_msgs::TICK_MS)),
            _ => super::body::EnemyFeet::default(),
        };
        // [A331] A battery carrier does not sprint (the owner; `can_sprint` 0x2DBF40, LIKELY), nor does the artefact's: the believed
        // carrier's world keys move its body at a run, and its level is read against the run.
        let carried = fix.carried.unwrap_or_else(|| self.carried_by(place));
        if !carried.sprints() {
            fix.keys &= !key::SPRINT;
        }
        let Some(state) = self.places.get_mut(place) else {
            return false;
        };
        // [A388 (e) gap 18] A carrier's level is its kit's with empty hands and the battery's term; the artefact's, his kit's with its own.
        let term = match carried {
            Carried::Artefact => self.hunt.map_or(0.0, |hunt| hunt.map.carrier_term()),
            Carried::Nothing | Carried::Battery(_) => 0.0,
        };
        state.body_mut().set_carried(carried, term);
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
        body.fixed_among(fix, kin, world.map(|world| &*world.grid), &mut enemies)
    }

    /// [enemy pair reset] The live enemies of `place` (another side, alive in the worlds) with their reckoned feet at the start and
    /// the end of the tick ending at `time` ([`BodyTrack::feet_by`]): the bodies the world puts `place`'s back against.
    fn enemies_at(&self, place: Place, time: u32) -> Vec<super::body::Enemy> {
        self.enemies_of(place)
            .filter_map(|state| {
                let now = state.body.feet_by(time)?;
                let before = state.body.feet_by(time.saturating_sub(survarium::v026g::match_msgs::TICK_MS)).unwrap_or(now);
                Some(super::body::Enemy { before, now })
            })
            .chain(self.lying_against(place).map(|at| super::body::Enemy { before: at, now: at }))
            .collect()
    }

    /// [enemy pair reset] The live enemies' reckoned feet by tick from `since` on ([`BodyTrack::feet_track`]), for `place`'s
    /// replay from a world.
    fn enemy_feet_of(&self, place: Place, since: u32) -> super::body::EnemyFeet {
        let walking = self.enemies_of(place).map(|state| state.body.feet_track(since));
        let lying = self.lying_against(place).map(|at| vec![(since, at)]);
        super::body::EnemyFeet::of(walking.chain(lying).collect())
    }

    /// Where the bodies of another side than `place`'s lie fallen: the world holds its body off them as off the living.
    fn lying_against(&self, place: Place) -> impl Iterator<Item = Vec3> + '_ {
        let side = self.places.get(place).map(|state| state.side);
        self.places.iter().filter(move |state| Some(state.side) != side).filter_map(|state| state.lies)
    }

    /// The places of another side than `place`'s that the worlds show alive.
    fn enemies_of(&self, place: Place) -> impl Iterator<Item = &PlaceState> {
        let side = self.places.get(place).map(|state| state.side);
        self.places
            .iter()
            .enumerate()
            .filter(move |&(other, state)| other != place && Some(state.side) != side && state.alive)
            .map(|(_, state)| state)
    }

    /// The rest of a trusted world: statistics (deaths become events),
    /// batteries and containers (carriers worked out).
    pub(super) fn facts(&mut self, facts: WorldFacts) -> News {
        let mut news = News { deaths: Vec::new(), kills: self.kill_feed.read(&facts, &self.places, self.world_time) };
        let last_world = self.world_time;
        self.world_time = last_world.max(facts.time);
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
                // world showed (the spot is the life before's). A body in
                // a life begun since the last world died before that one
                // began: it lives, and the death is the life's before.
                if state.lives_since(last_world) {
                    state.alive = false;
                }
                if let Some((life, at)) = state.fallen()
                    && state.death_spotted != Some(life)
                {
                    state.death_spotted = Some(life);
                    let death = Death {
                        place,
                        at,
                        // [Gap 9] At its killer's kill time, where the feed can tell it.
                        time: news.kills.iter().find(|kill| kill.victim == place).and_then(|kill| kill.time).unwrap_or(facts.time),
                    };
                    self.deaths.push_back(death);
                    news.deaths.push(death);
                }
            }
            state.stats = *stats;
            // A world loaded from a checkpoint can hold less than the place had when he came.
            state.before_him = (state.before_him.0.min(stats.0), state.before_him.1.min(stats.1));
        }
        self.standing.read(facts.points, facts.can_respawn, facts.lone);
        if facts.battery_clock.is_some() {
            self.battery_clock = facts.battery_clock;
        }
        if let Some(research) = &facts.research {
            self.research = Some(research.clone());
        }
        if let (Some(hunt), Some(round)) = (&mut self.hunt, facts.hunt) {
            hunt.round = round;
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
            return news;
        }
        self.carriers_seen(&facts.batteries, &facts.holders, facts.time);
        self.carriers_named(&facts.batteries, &facts.holders);
        self.batteries = facts.batteries;
        self.batteries_time = facts.time;
        self.marks = facts.marks;
        news
    }

    /// [Gap 13] When the last world's respawn rule has `place` respawn (absolute match ms), if it waits for one.
    fn respawn_at(&self, place: Place) -> Option<u32> {
        self.respawn_at.get(place).copied().flatten()
    }

    /// [Gap 8] One place's invulnerability end and fade, as a world shows them.
    pub(super) fn set_protection(&mut self, place: Place, end: Option<u32>, fade: u32) {
        if self.protection.len() <= place {
            self.protection.resize(place + 1, (None, 0));
        }
        self.protection[place] = (end, fade);
    }

    /// The players of a mission, who begin every life safe for `ms` whatever the map's points give.
    pub(super) fn protect_players(&mut self, players: &[Place], ms: u32) {
        self.players_protection = players.iter().map(|&place| (place, ms)).collect();
    }

    /// [Gap 8] The map's spawn protection.
    pub(super) fn set_spawn_protection(&mut self, protection: SpawnProtection) {
        self.spawn_protection = protection;
    }

    /// [Gap 8] How long a spawn of `side` protects, ms; `None` where not known, as for a party, which has no spawn points. A
    /// team and a lone side are made from the same map's `Sides` as its mode, so one in a match of the other shape is an error of the
    /// match's setup, and it stops the match.
    fn point_protection_ms(&self, side: Side) -> Option<u32> {
        match (self.spawn_protection, side) {
            (SpawnProtection::Teams(by_team), Side::Team(team)) => by_team[team.index()],
            (_, Side::Party(_)) => None,
            (SpawnProtection::Own(ms), Side::Lone(_)) => ms,
            (SpawnProtection::Teams(_), Side::Lone(_)) | (SpawnProtection::Own(_), Side::Team(_)) => {
                panic!("{side} came to the spawn protection of a match of the other shape: {:?}", self.spawn_protection)
            }
        }
    }

    /// Timed batteries: the stations in play, what the minimap shows from the match's start.
    pub(super) fn set_stations_in_play(&mut self, in_play: StationsInPlay) {
        self.stations_in_play = Some(in_play);
    }

    /// [item 4] The side of a living place; `None` for a dead or unknown one.
    pub(super) fn living_side(&self, place: Place) -> Option<Side> {
        self.places.get(place).filter(|state| state.alive).map(|state| state.side)
    }

    /// [Gap 8] The living enemies of `side` that cannot be hurt and until when (exclusive): by their life's start
    /// and their points' time, or with `exact` by their world's end ([`super::protection::fully_until`]).
    pub(super) fn protected_enemies(&self, side: Side, exact: bool) -> Vec<(Place, u32)> {
        self.places
            .iter()
            .enumerate()
            .filter(|(_, state)| state.alive && self.relations.foes(side, state.side))
            .filter_map(|(place, state)| {
                let (end, _) = self.protection.get(place).copied().unwrap_or((None, 0));
                let spawned = (state.spawned != u32::MAX && state.spawned != 0).then_some(state.spawned);
                let of_players = self.players_protection.iter().find(|(who, _)| *who == place).map(|&(_, ms)| ms);
                let point_ms = of_players.or_else(|| self.point_protection_ms(state.side));
                super::protection::fully_until(exact, end, spawned, point_ms).map(|until| (place, until))
            })
            .collect()
    }

    /// [patch 179] The start of a living player's life (`None` dead, or no spawn seen), as the fair rule reads it.
    pub(super) fn spawned_at(&self, place: Place) -> Option<u32> {
        self.places.get(place).and_then(PlaceState::life_start)
    }

    /// [patch 179] [measure] Whether a living player pressed fire in this life (the bench's count only: true state).
    #[cfg(test)]
    pub(super) fn fired_this_life(&self, place: Place) -> bool {
        self.spawned_at(place)
            .zip(self.places.get(place).and_then(|state| state.last_shot))
            .is_some_and(|(spawned, shot)| shot >= spawned)
    }

    /// Artifact Hunt: the map's numbers. Before the first world.
    pub(super) fn set_hunt(&mut self, map: HuntMap) {
        self.hunt = Some(HuntShown::before(map));
    }

    /// How the sides stand to each other from now on. Returns how they stood before.
    pub(super) fn set_relations(&mut self, relations: Relations) -> Relations {
        let before = self.relations.clone();
        self.relations.stand_anew(relations);
        before
    }

    pub(super) fn relations(&self) -> &Relations {
        &self.relations
    }

    /// The side of each place of the match.
    pub(super) fn sides_of_places(&self) -> impl Iterator<Item = (Place, Side)> + '_ {
        self.places.iter().enumerate().map(|(place, state)| (place, state.side))
    }

    /// The things that stand now and that their own sides spare.
    pub(super) fn spare_things(&mut self, things: Vec<SparedThing>) {
        self.spared_things = things;
    }

    /// Fire has reached these things since the last call.
    pub(super) fn things_struck(&mut self, strikes: impl IntoIterator<Item = ThingStrike>) {
        self.thing_strikes.extend(strikes);
    }

    pub(super) fn end_the_fight(&mut self) {
        self.relations.end_the_fight();
    }

    /// How his enemies treat the man at `place` from now on.
    pub(super) fn treat(&mut self, place: Place, treated: Treated) {
        self.relations.treat(place, treated);
    }

    #[cfg(test)]
    pub(super) fn is_chosen_last(&self, place: Place) -> bool {
        self.relations.treated(place).chosen_last
    }

    /// Everyone was put at a spawn point for a new round: those who died in the round before are no news any more.
    pub(super) fn round_began(&mut self) {
        self.deaths.clear();
    }

    /// [Gap 13] The mode's plain respawn delay, ms (no radio).
    pub(super) fn set_plain_respawn_ms(&mut self, ms: u32) {
        self.plain_respawn_ms = Some(ms);
    }

    /// [Gap 13] Whether a dead place counts as back at `view.clock` for `scope`: a mate at the world's respawn
    /// time; an enemy, with `exact` (`cheats.enemy_respawn_exact`) the same, else as a player can know it: by his last death
    /// in the kill feed, as the mode has the dead come back ([`super::objective::ObjectiveMap::enemy_back_at`]; a death no
    /// world placed, or no delay known: not before a world shows him).
    pub(super) fn back(&self, view: &MatchView, scope: Scope, place: &PlaceView, exact: bool) -> bool {
        if place.alive {
            return false;
        }
        if place.scope() == scope || exact {
            return self.respawn_at(place.place).is_some_and(|at| at <= view.clock);
        }
        let Some(plain_ms) = self.plain_respawn_ms else {
            return false;
        };
        let died = view.deaths.iter().filter(|death| death.place == place.place).map(|death| death.time).max();
        died.and_then(|died| view.objective().enemy_back_at(view, place.side, died, plain_ms))
            .is_some_and(|at| at <= view.clock)
    }

    /// What the carriers' belief came to since the last call: lines for
    /// the log.
    pub(super) fn take_notes(&mut self) -> Vec<String> {
        std::mem::take(&mut self.notes)
    }

    /// [A318] [`Self::place_override`]'s kin and world for `place`, if it is the overridden one.
    #[cfg(test)]
    fn override_of(&self, place: Place) -> Option<(Kinematics, std::sync::Arc<World>)> {
        self.place_override.as_ref().filter(|o| o.0 == place).map(|o| (o.1.clone(), o.2.clone()))
    }

    /// The body at `place` as it is at `clock`: a human's reckoned on from its last input, a bot's where its last decided tick put it. Where
    /// a player is seen ([`Self::view`]) and where what he does is heard ([`Self::held_sounds`]) is this one place.
    fn body_at(&self, place: Place, clock: u32, kin: &Kinematics, world: Option<&World>) -> Option<body::Estimate> {
        let state = self.places.get(place)?;
        let base = state.body.estimate().copied()?;
        if state.bot {
            // The bench's bots seen as humans are (`seen_late`).
            #[cfg(test)]
            if let Some(&late) = self.seen_late.as_ref().and_then(|late| late.get(place)) {
                let late = late.saturating_add_signed(self.jitter(place, clock));
                // Later than the relay takes: never came.
                let late = if self.seen_reach.get(place).is_some_and(|&r| late > r) { 0 } else { late };
                return Some(state.body.seen_late(base, clock, late));
            }
            return Some(base);
        }
        // Cap at `BodyTrack::at`'s `PROJECT_MS` (3_000 ms) so a stalled/alt-tabbed
        // human past 3 s hits the cache with 0 BVH sweeps/sec.
        let ticks_ahead = clock.saturating_sub(base.time).min(3_000) / survarium::v026g::match_msgs::TICK_MS;
        if ticks_ahead == 0 {
            return Some(base);
        }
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
            return cached.projected;
        }
        #[cfg(test)]
        self.human_at_calls.set(self.human_at_calls.get() + 1);
        let projected = state.body.at(clock, kin, world.map(|world| &*world.grid));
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

    /// The match as it is at `clock`.
    pub(super) fn view(&self, clock: &Clock, kin: &Kinematics, world: Option<&World>) -> MatchView {
        let places = self
            .places
            .iter()
            .enumerate()
            .map(|(place, state)| {
                let estimate = self.body_at(place, clock.clock, kin, world);
                // Arms Race has a battery a place, its own number (`docs/notes/arms-race.md`, "The battery in the hands").
                let own_battery = matches!(&self.standing, Standing::Lone(shown) if shown.battery_in_hands(place)).then_some(place);
                PlaceView {
                    place,
                    side: state.side,
                    part: state.part,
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
                    kills: state.stats.0 - state.before_him.0,
                    deaths: state.stats.1 - state.before_him.1,
                    streak: state.stats.2.min(state.stats.0 - state.before_him.0),
                    carried: match self.carried_by(place) {
                        Carried::Nothing => own_battery.into(),
                        carried => carried,
                    },
                    seen_at: state.body.fix().map_or(0, |fix| fix.time),
                    late_ms: state.late.map_or(0, |late| late.round() as u32),
                    known_at: estimate.map_or(clock.clock, |e| e.time),
                    quiet_steps: state.quiet_steps,
                    capsule_crouched: estimate.is_some_and(|e| {
                        state
                            .body
                            .capsule_or_legs_crouched(&e, world.map(|world| &*world.grid))
                    }),
                    // The play layer says who sits (`Bots::shows_who_sits`).
                    seat_height_m: None,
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
                    by_night: Default::default(),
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
        // The clock on the screen is sudden death's own from the countdown to it on.
        let own_time_left_ms = self.hunt.and_then(|hunt| hunt.round.sudden_death_left_ms(clock.clock));
        let mut view = MatchView {
            clock: clock.clock,
            mode: self.mode,
            time: own_time_left_ms.map_or(clock.time, |ms| clock.time.ending_in(ms as f32 / 1000.0)),
            standing: self.standing.clone(),
            relations: self.relations.clone(),
            places,
            lying: self.places.iter().filter_map(|state| state.lies.map(|at| Lying { side: state.side, at })).collect(),
            batteries,
            marks: self.marks.clone(),
            containers,
            sounds: self.sounds.clone(),
            quiet_shots: self.quiet_shots.clone(),
            blasts: self.blasts.clone(),
            spared_things: self.spared_things.clone(),
            thing_strikes: self.thing_strikes.clone(),
            deaths: self.deaths.iter().copied().collect(),
            world_time: self.world_time,
            battery_clock: self.battery_clock,
            research: self.research.clone(),
            hunt: self.hunt,
            stations_in_play: self.stations_in_play,
            grenades: self.grenades.clone(),
            smoke: Clouds::new(self.clouds.iter().chain(&self.mission_smokes).copied().collect()),
        };
        if let Some(night) = &self.night {
            night.tell(&mut view, world.map(|w| w.sight.as_ref()));
        }
        view
    }
}

/// Marks any map lamp hit by a clear gunshot ray from `(eye, dir)` so server lighting matches shot-out client lamps.
pub(super) fn mark_shot_lamps(
    sight: &mapdata::RayTree,
    eye: Vec3,
    dir: Vec3,
    lamps: &[MapLight],
    shot_lamps: &mut Vec<mission_rule::LightSource>,
) {
    for lamp in lamps {
        if !matches!(lamp.source, mission_rule::LightSource::Lamp(_)) || shot_lamps.contains(&lamp.source) {
            continue;
        }
        let target = Vec3::from_array(lamp.at);
        let to_lamp = target - eye;
        let along = to_lamp.dot(dir);
        if along <= 0.0 || along > 100.0 {
            continue;
        }
        let perp = to_lamp - dir * along;
        if perp.dot(perp) > 0.25 * 0.25 {
            continue;
        }
        let approach = if along > 0.25 {
            target - dir * 0.20
        } else {
            target
        };
        if sight.visible(eye, approach) {
            shot_lamps.push(lamp.source);
        }
    }
}

/// The shot of a man whose body is so and who holds these keys, if his gun, which is heard so far, has a silencer.
fn quiet_shot(by: Place, time: u32, reach_m: Option<f32>, body: &body::Estimate, keys: u32) -> Option<QuietShot> {
    let [vx, vz] = body.velocity;
    let pitch = body.view_pitch();
    let eye = body.feet + Vec3::new(0.0, eye_height(keys & key::CROUCH != 0, vx.hypot(vz), pitch), 0.0);
    is_silenced(reach_m).then_some(QuietShot { by, time, eye, yaw: body.yaw, pitch })
}

#[cfg(test)]
mod tests;
