//! One bot's body between worlds ([`BodyTrack`]): the fixes it starts from, its inputs since, played again from each world, and
//! what a world says against the reckoning.

use std::collections::VecDeque;
use std::sync::Arc;

use mapdata::{NodeId, RayTree, Vec3, WalkGrid};
use survarium::v026g::match_msgs::TICK_MS;

use super::super::jump_arc::JumpArc;
use super::super::kin::{Blend, FIX_ABOVE_M, Kinematics, LEVEL_REACH, LEVEL_SNAP, SpeedBonuses, TICK_S, to_world, wrap};
use super::super::legs::{LegDamage, LegGate};
use super::super::reflex::WeaponKind;
use super::super::sprint_gates::{OwnGates, Stagger};
use super::{Carried, ClientPress, Enemy, EnemyFeet, Estimate, Fall, Fix, GridExtra, JumpGate, LOCATE_M, MOVE_KEYS, Role, Tick, Walls};
use super::advance::{CLIENT_FALLING_MS, StepWorld, advance, advance_held, capsule_crouched, put_down};
use super::calm::{Calm, Told};
use super::counters::{carrier_levels, creep_steps};
use super::kept::{Creep, Jump, KeptBody, WALK_CAP_MS};
use crate::v026g::drive::key;
#[cfg(test)]
use super::counters::counts;

/// [F42] How far the stagger's value moves to be a selector event: `update_stagger`'s threshold [0x9CBA48] (PROVEN, the review of
/// #1960).
const STAGGER_EVENT: f32 = 1e-5;

/// [A318] The keys that set the desired speed ([`Kinematics::target_local`]): a [`LevelRead::Settled`] read needs them unchanged.
const LEVEL_KEYS: u32 = MOVE_KEYS | key::CROUCH | key::AIM | key::FIRE;

/// Ticks kept to be played again from a world: worlds come at most a few
/// seconds behind (a world older than this has no use).
const KEPT_MS: u32 = 20_000;

/// A body is reckoned on this far past its last known tick at most, ms.
const PROJECT_MS: u32 = 3_000;

/// A jump pressed keeps the reckoned body in the air this long, ms
/// ([`jumped_to`]). The worlds of the owner's matches of 2026-10-23 show a
/// body that pressed jump rising from about 200 ms after the press, at the
/// height of a 0.9-1 m ledge by 500 ms, and the jump over by 800 ms
/// (`player_bots_stuck.md` §8.9; worlds a second apart).
pub(crate) const JUMP_AIR_MS: u32 = 800;

/// The ticks forward is held for the body to move at the walk cap at a press (0.25 s).
const MOVING_TICKS: u32 = 5;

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
    /// The calm walk after the tick ([`Estimate::calm`]).
    calm: Calm,
}

/// The decided ticks from the world before to the last one of a life (A302: what the drift line reports of them).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Interval {
    /// The decided ticks after the world before, up to the last world's tick.
    pub(crate) ticks: u32,
    /// Those with a walk key held ([`WALK_KEYS`]).
    pub(crate) walk_ticks: u32,
    /// Those the walk grid held ([`Reckoned::held`]).
    pub(crate) held_ticks: u32,
}

/// [held watch] The decided ticks in a row the walk grid held the body on, up to the last one ([`BodyTrack::held_run`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct HeldRun {
    pub(crate) ticks: u32,
    /// The reckoned feet on the last held tick; none when the last tick was not held.
    pub(crate) feet: Option<Vec3>,
}

/// The walk keys, for [`Interval::walk_ticks`].
const WALK_KEYS: u32 = key::FORWARD | key::BACK | key::LEFT | key::RIGHT;

#[derive(Clone, Debug, Default)]
pub(crate) struct BodyTrack {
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
    /// The active kit's empty-hands speed factor (`KitSpeeds::none`), used by [`Self::carrier_level`].
    pub(super) none_level: Option<f32>,
    /// Per-place rev 76-78 movement bonuses (`aim_sum`, `crouch_speed`, `backpedal_speed`) of the active kit.
    speed_bonuses: SpeedBonuses,
    /// [A388 (e) gap 18] What the body has taken up, for its speed level.
    carried: Carried,
    /// What that adds to the kit's own speed factor, whichever weapon the body holds: the artefact's term, which the level
    /// ([`Self::level`]) has and the kept one of a world ([`Self::read_level`]) has not. A battery adds nothing here: it takes the weapon out
    /// of the hands ([`Self::carrier_level`]).
    carried_term: f32,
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
    /// When a mission's rule called him calm ([`Self::tell_calm`]).
    told_calm: Told,
    /// The lives the worlds showed, the present one counted.
    lives: u32,
    /// Where the body was last reckoned alive, and which life that was:
    /// kept past its death, as a world shows a dead body without feet.
    last_alive: Option<(u32, Vec3)>,
    /// [TR1] Its ground speed when it was last alive ([`Self::alive_speed`]): kept past its death like [`Self::last_alive`], as the
    /// world that shows it dead drops the reckoning.
    last_alive_speed: Option<AliveSpeed>,
}

/// [TR1] A body's ground speed for the death record (logging only): the world's own (`m_linear_horizontal_speed`, [`Fix::speed`])
/// where the world had it, else the reckoning's velocity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct AliveSpeed {
    /// m/s.
    pub(crate) speed: f32,
    /// The world said it; false: the reckoning's.
    pub(crate) from_world: bool,
}

impl AliveSpeed {
    /// The speed of a body reckoned at `estimate` whose last world is `fix` (its own when that world showed it alive and read
    /// the speed).
    fn of(fix: Option<&Fix>, estimate: &Estimate) -> AliveSpeed {
        match fix.filter(|fix| fix.alive).and_then(|fix| fix.speed).filter(|speed| speed.is_finite()) {
            Some(speed) => AliveSpeed { speed, from_world: true },
            None => AliveSpeed { speed: estimate.velocity[0].hypot(estimate.velocity[1]), from_world: false },
        }
    }
}

impl BodyTrack {
    /// The body now (at the last decided tick), if it is alive and was seen.
    pub(crate) fn estimate(&self) -> Option<&Estimate> {
        self.estimate.as_ref()
    }

    pub(crate) fn fix(&self) -> Option<&Fix> {
        self.fix.as_ref()
    }

    /// Whether the body's physical capsule or leg-damage state forces crouch at `estimate` even if
    /// the crouch key is not currently held (low ceiling / incomplete stand-up / both legs broken).
    pub(crate) fn capsule_or_legs_crouched(&self, estimate: &Estimate, grid: Option<&WalkGrid>) -> bool {
        self.leg_damage.at(estimate.time) == LegGate::Stand || capsule_crouched(estimate, grid)
    }

    /// Whether the body is actually crouched at `estimate` with `keys` (crouch key held, capsule
    /// crouched under low cover, or both legs broken forcing crouch).
    pub(crate) fn is_crouched(&self, estimate: &Estimate, keys: u32, grid: Option<&WalkGrid>) -> bool {
        keys & key::CROUCH != 0 || self.capsule_or_legs_crouched(estimate, grid)
    }

    /// The bench only: `estimate` as a human's body is seen, known `late`
    /// ms before `clock` (his ping) and reckoned on to the clock: the feet
    /// of its last decided tick by then and its speed between that tick and
    /// the one before, on in a line. With no trail that old, `estimate`.
    #[cfg(test)]
    pub(crate) fn seen_late(&self, estimate: Estimate, clock: u32, late: u32) -> Estimate {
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

    pub(crate) fn last_error(&self) -> Option<f32> {
        self.last_error
    }

    /// [fix-lip] The last world's standing body kept at its height ([`StillKept`]), if that world was the last one seen.
    pub(crate) fn still_kept(&self) -> Option<StillKept> {
        self.still_kept.filter(|kept| self.fix.as_ref().is_some_and(|last| last.time == kept.time))
    }

    /// The reckoned feet at the decided tick `time`, if the trail still has it (A285: the model's place for a world's tick).
    pub(crate) fn reckoned_at(&self, time: u32) -> Option<Vec3> {
        self.trail.iter().find(|r| r.time == time).map(|r| r.feet)
    }

    /// The bench only (A325 first divergence): the reckoned ticks after `after` up to and with `until`, ms: their time, feet and
    /// whether the walk grid held the body on them.
    #[cfg(test)]
    pub(crate) fn trail_between(&self, after: u32, until: u32) -> Vec<(u32, Vec3, bool)> {
        self.trail.iter().filter(|r| r.time > after && r.time <= until).map(|r| (r.time, r.feet, r.held)).collect()
    }

    /// [held watch] The decided ticks at the end of the trail the walk grid held the body on, in a row ([`Reckoned::held`]: the keys
    /// meant a move and the reckoning ended the tick at rest), and the reckoned feet on the last of them. A slide along a wall moves,
    /// so it is no held tick.
    pub(crate) fn held_run(&self) -> HeldRun {
        let ticks = self.trail.iter().rev().take_while(|r| r.held).count() as u32;
        HeldRun { ticks, feet: self.trail.back().filter(|r| r.held).map(|r| r.feet) }
    }

    /// The decided ticks between the last two worlds of this life ([`Interval`]); none where [`Self::last_meant`] is none.
    pub(crate) fn last_interval(&self) -> Option<Interval> {
        self.last_interval
    }

    /// The speed level its profile gives, until a world shows the life's
    /// own (see `prior_level`).
    pub(crate) fn set_prior_level(&mut self, level: Option<f32>) {
        self.prior_level = level.filter(|level| level.is_finite() && *level > 0.0);
    }

    /// [A331] The kit in use's computed speed factors (`survarium::v026g::bot_skills::profile_movement_candidates`: for each weapon
    /// it could have in hands, the primary's first): the primary's is the level until a world's reading picks one
    /// ([`LevelSource::Computed`]). A new kit drops the reading taken on the old one.
    pub(crate) fn set_speed_candidates(&mut self, candidates: Vec<f32>) {
        let candidates: Vec<f32> = candidates.into_iter().filter(|level| level.is_finite() && *level > 0.0).collect();
        if candidates != self.candidates {
            self.prior_level = candidates.first().copied().or(self.prior_level);
            if !self.candidates.is_empty() {
                self.level = None;
            }
            self.candidates = candidates;
        }
    }

    /// Sets the active kit's empty-hands speed factor (`KitSpeeds::none`), used by [`Self::carrier_level`].
    pub(crate) fn set_none_speed_level(&mut self, level: Option<f32>) {
        self.none_level = level.filter(|level| level.is_finite() && *level > 0.0);
    }

    /// Per-place rev 76-78 movement bonuses (`aim_sum`, `crouch_speed`, `backpedal_speed`) of the active kit.
    pub(crate) fn set_speed_bonuses(&mut self, bonuses: SpeedBonuses) {
        self.speed_bonuses = bonuses;
    }

    /// [A388 (e) gap 18] What the body has taken up, from the bots' word on who carries a battery (the world's
    /// `m_carried_item`, #1896) or the artefact, and what it adds to the kit's speed factor (`term`).
    pub(crate) fn set_carried(&mut self, carried: Carried, term: f32) {
        (self.carried, self.carried_term) = (carried, term);
    }

    /// [A388 (e) gap 18] A carrier's speed factor: the kit's with empty hands ([`Self::set_none_speed_level`], falling back to
    /// the last of [`Self::set_speed_candidates`]'s) with the battery's term (`bot_skills::carried_battery_term`), never under
    /// 0: the gun's own term is unlinked (`deactivate` 0x2E2DB0 removes the gun's node, 0x2E2E9F, when `tick_active_object`
    /// 0x2D7650 switches to the carried battery; exactness notes-reckoning-inputs §2, PROVEN). None while the body holds its
    /// kit's own (a gun's term, or none, read from the worlds against the kit's values), or without the kit's values or the term.
    fn carrier_level(&self) -> Option<f32> {
        match self.carried {
            Carried::Battery(_) => {
                let none = self.none_level.or_else(|| self.candidates.last().copied())?;
                let term = survarium::v026g::bot_skills::carried_battery_term()?;
                Some((none + term).max(0.0))
            }
            Carried::Nothing | Carried::Artefact => None,
        }
    }

    /// [A331] A world's speed level (`raw`, the speed over the keys' desired one, the legs' term out) as the body takes it: by
    /// [`Kinematics::level_source`] and the kit's computed values. [A388 (e) gap 18] A carrier's is its computed level
    /// ([`Self::carrier_level`]). Artifact Hunt's carrier's is read without the artefact's term: it is his kit's own, which he keeps
    /// when he has it no more.
    pub(super) fn read_level(&self, kin: &Kinematics, keys: u32, speed: f32) -> Option<f32> {
        if let Some(level) = self.carrier_level() {
            carrier_levels::count();
            return Some(level);
        }
        if !self.candidates.is_empty() {
            let raw = kin.level_raw_with(keys, speed, self.speed_bonuses)? - self.carried_term;
            let (lo, hi) = self.candidates.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), &c| (lo.min(c), hi.max(c)));
            if raw < lo - LEVEL_REACH || raw > hi + LEVEL_REACH {
                return None;
            }
            let nearest = self.candidates.iter().copied().min_by(|a, b| (a - raw).abs().total_cmp(&(b - raw).abs()))?;
            Some(if (nearest - raw).abs() <= LEVEL_SNAP { nearest } else { raw })
        } else {
            kin.level_of_with(keys, speed, self.speed_bonuses, self.carried_term)
        }
    }

    /// [A313] The legs' term of the speed factor the body moves by from now (`Kinematics::speed_terms`): 1 or none for none.
    pub(crate) fn set_legs(&mut self, factor: Option<f32>) {
        self.legs = factor.filter(|f| f.is_finite() && *f > 0.0 && *f != 1.0);
    }

    /// [A325f] The legs' `leg_damage` affects a world showed (`kin.leg_damage`; [`LegDamage::Sound`] ignores them).
    pub(crate) fn set_leg_damage(&mut self, legs: LegDamage) {
        self.leg_damage = legs;
    }

    /// [2e] A world's `m_recent_hits` for this body (the world's ms, each hit's stopping speed).
    pub(crate) fn set_hits(&mut self, hits: &[(u32, f32)]) {
        self.stagger.seen(hits);
    }

    /// [F42] The crouch selector's state the world made at `at` shows ([`Creep::of_selector`]), before its [`Self::fixed`].
    pub(crate) fn set_creep(&mut self, at: u32, creep: Creep) {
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
    pub(crate) fn note_reload(&mut self, from: u32, until: u32) {
        self.own.reload(from, until);
    }

    /// [A388 (e) gap 5] A world's word on this body's reload: under way at `at`, its clip ending at `until` (any body, not
    /// only a bot's own: [`super::sprint_gates::OwnGates::world_reload`]). Returns whether the gates changed.
    pub(crate) fn world_reload(&mut self, at: u32, until: u32) -> bool {
        self.own.world_reload(at, until)
    }

    /// [A388 (e)] A world's word on this body's tube reload loop ([`super::sprint_gates::OwnGates::world_tube_reload`]).
    pub(crate) fn world_tube_reload(&mut self, at: u32, under_way: bool) -> bool {
        self.own.world_tube_reload(at, under_way)
    }

    /// [2e] The bot's gun in hands' `aim_time`, ms.
    pub(crate) fn set_aim_out_ms(&mut self, ms: u32) {
        self.own.set_aim_out_ms(ms);
    }

    /// [A364 P10] The bot's reckoned bar's low flag: `can_sprint` takes no sprint under it.
    pub(crate) fn set_low_stamina(&mut self, low: bool) {
        self.own.set_low_stamina(low);
    }

    /// [A325f] The tick as the client takes it: its keys without what the legs refuse at its time ([`super::legs`]). [2e] With
    /// [`SprintGates::Client`] also without what `can_sprint` refuses: no sights and no sprint in a reload, no sprint in a stagger
    /// or for the gun's `aim_time` after AIM went up ([`super::sprint_gates`]).
    pub(super) fn as_taken(&self, tick: Tick) -> Tick {
        let legs = self.leg_damage.at(tick.time);
        let legs_broken = legs == LegGate::Stand;
        let mut keys = self.own.taken(tick.time, legs.keys(tick.keys));
        // [register #24] The aimed class is the hands' aim state: never for a battery carrier (its hands put in 0,
        // 0x30130C), and not while a world showed the gun not aimed under AIM. AIM held refuses the sprint in
        // the client either way, so the sprint goes with it and nothing else reads AIM here.
        if keys & key::AIM != 0 && (self.carried.hands_full() || self.own.aim_refused(tick.time)) {
            keys &= !(key::AIM | key::SPRINT);
        }
        // Artifact Hunt's carrier gets no sprint for the key he holds (people hold it: one world in six of the recorded ones). A battery's
        // carrier loses it from the worlds' keys alone (`Tracker::fixed`).
        if self.carried == Carried::Artefact {
            keys &= !key::SPRINT;
        }
        if keys & key::SPRINT != 0 {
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

    /// The speed level the body moves by at `time`: [`Self::level`], less a hit's stagger.
    fn level_at(&self, time: u32) -> f32 {
        (self.level() - self.stagger.share(time)).max(0.0)
    }

    /// A mission's rule calls him calm, or no more, from the tick at `from` on, with `holds` in his hands: to be said before that
    /// tick is decided. Whether he is calm then, and what the games are to be told: never with a pistol, for the calm clips' arms are
    /// a rifle's, and his left arm would fold back at the elbow.
    #[cfg_attr(not(test), expect(dead_code, reason = "nobody calls a man calm yet"))]
    #[must_use = "the games have to be told the same"]
    pub(crate) fn tell_calm(&mut self, from: u32, calm: bool, holds: WeaponKind) -> bool {
        let calm = calm && holds != WeaponKind::Pistol;
        self.told_calm.tell(from, calm);
        calm
    }

    /// [A318] Whether a jump the body presses next would go ([`JumpGate`]): a bot's own reckoning sets it before each tick.
    pub(crate) fn set_may_jump(&mut self, may: bool) {
        self.jump_gate = JumpGate::of(may);
    }

    /// [A318] The map's walls a jump in the air is held by (`kin.jump_arc`): its walker mesh's rays, kept from the first world on.
    pub(crate) fn set_walls(&mut self, walls: Option<Arc<RayTree>>) {
        if self.walls.is_none() {
            self.walls = walls.map(Walls);
        }
    }

    /// The speed level the body is moved at: this life's from a world, else
    /// its profile's, else the nominal 1, with the term of what it carries; times the legs' term.
    pub(crate) fn level(&self) -> f32 {
        let own = self.carrier_level().or(self.level).or(self.prior_level).unwrap_or(1.0);
        (own + self.carried_term).max(0.0) * self.legs.unwrap_or(1.0)
    }

    /// How far the body was reckoned to move between the last two worlds
    /// of this life ([`Self::fixed`]); none at a life's first world or
    /// when the world's tick has no reckoning.
    pub(crate) fn last_meant(&self) -> Option<f32> {
        self.last_meant
    }

    /// [A318] How far the grid's steps up alone would have taken the reckoning past where the client's walk tick held it, since
    /// the last world (the trail's [`GridExtra::up_m`]): what a world would have put the grid's reckoning
    /// back by. Zero without the grid's walker.
    pub(crate) fn held_short_since_fix(&self) -> f32 {
        self.trail.iter().map(|r| r.grid_extra.up_m).sum()
    }

    /// Where the body was reckoned to move between the last two worlds of this life, net ([`Self::last_meant`]'s way's ends).
    pub(crate) fn last_meant_net(&self) -> Option<Vec3> {
        self.last_meant_net
    }

    /// The time, ms, between the world of tick `time` and the one before it
    /// of the same life, when that is the last world this track took (an
    /// older world than the last is not used, and has none).
    pub(crate) fn gap_of(&self, time: u32) -> Option<u32> {
        self.last_gap.filter(|&(at, _)| at == time).map(|(_, gap)| gap)
    }

    /// The body reckoned on to `time` with the keys it holds (a human's,
    /// between two of its inputs); at most [`PROJECT_MS`] past the last
    /// tick known, as its inputs may have stopped coming.
    pub(crate) fn at(&self, time: u32, kin: &Kinematics, grid: Option<&WalkGrid>) -> Option<Estimate> {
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
        let over = StepWorld { kin, level: self.level_at(tick.time), bonuses: self.speed_bonuses, grid, walls: self.walls.as_ref().map(|w| &*w.0) };
        Some(advance(estimate, self.as_taken(tick), &over, Role::Reckoning, event))
    }

    /// Where the body is, or was last reckoned alive, and in which of its
    /// lives (counted from 1 as the worlds showed them): its feet now while
    /// it lives, else where its last life was reckoned when a world first
    /// showed it dead (that world has no feet for it: the kill feed's spot
    /// of a death the world already shows). None for a body never placed.
    pub(crate) fn last_alive(&self) -> Option<(u32, Vec3)> {
        match self.estimate.as_ref() {
            Some(estimate) => Some((self.lives, estimate.feet)),
            None => self.last_alive,
        }
    }

    /// Where the last of its lives that is over was last reckoned alive, and which one that was: [`Self::last_alive`] of a body
    /// that is dead, or lives again since.
    pub(crate) fn last_ended(&self) -> Option<(u32, Vec3)> {
        self.last_alive
    }

    /// The life the last world showed, if one, was over by `time`: where it fell and its speed then are kept.
    fn life_over_by(&mut self, time: u32) {
        let Some(estimate) = self.estimate.take() else {
            return;
        };
        // As near as is known: the reckoning at that time (it was dead by then), else the last world's feet, else the
        // reckoning now.
        let feet = self
            .trail
            .iter()
            .rev()
            .find(|r| r.time <= time)
            .map(|r| r.feet)
            .or_else(|| self.fix.as_ref().and_then(|last| last.feet))
            .unwrap_or(estimate.feet);
        self.last_alive = Some((self.lives, feet));
        // [TR1] Its speed then, from the last world that showed it alive (still `self.fix`): logging only.
        self.last_alive_speed = Some(AliveSpeed::of(self.fix.as_ref(), &estimate));
    }

    /// [TR1] Its ground speed while it lives (its last world's, else the reckoning's), else the speed its last life had in the
    /// last world that showed it alive (or as last reckoned) when a world first showed it dead. None for a body never placed.
    pub(crate) fn alive_speed(&self) -> Option<AliveSpeed> {
        match self.estimate.as_ref() {
            Some(estimate) => Some(AliveSpeed::of(self.fix.as_ref(), estimate)),
            None => self.last_alive_speed,
        }
    }

    /// Whether the last world showed the body dead.
    #[cfg(test)]
    pub(super) fn dead(&self) -> bool {
        self.fix.as_ref().is_some_and(|fix| !fix.alive)
    }

    /// The bot decided the tick at `time`: its keys, the turn as sent (the
    /// pitch's with the part the kick took) and the kick after it.
    #[cfg(test)]
    pub(crate) fn decided(&mut self, time: u32, keys: u32, turn: (f32, f32), kick: f32, kin: &Kinematics, grid: Option<&WalkGrid>) {
        self.decided_among(time, keys, turn, kick, kin, grid, &[]);
    }

    /// An input decided for the body at `time`: its tick is kept and played, against `enemies`' bodies at that tick (the world's
    /// enemy pair reset, [`super::pairs`]).
    #[allow(clippy::too_many_arguments, reason = "one decided input, the body model and map it moves by, and the enemies it meets")]
    pub(crate) fn decided_among(
        &mut self,
        time: u32,
        keys: u32,
        turn: (f32, f32),
        kick: f32,
        kin: &Kinematics,
        grid: Option<&WalkGrid>,
        enemies: &[Enemy],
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
        let level = self.level_at(time);
        let tick = self.as_taken(tick);
        let staggered = self.estimate.is_some_and(|estimate| self.stagger_edge(estimate.time, time));
        // Counted at the decided tick only: a replay goes over the same span again.
        if staggered {
            creep_steps::stagger();
        }
        let event = word_changed || staggered;
        if let Some(before) = self.estimate {
            let over = StepWorld { kin, level, bonuses: self.speed_bonuses, grid, walls: self.walls.as_ref().map(|w| &*w.0) };
            let (mut estimate, held) = advance_held(before, tick, &over, event);
            estimate.calm.tell(self.told_calm.at(time));
            if super::pairs::put_back(before.feet, estimate.feet, enemies) {
                estimate = self.put_back(before, estimate, level, grid);
            }
            self.estimate = Some(estimate);
            self.trail.push_back(Reckoned { time, feet: estimate.feet, held, grid_extra: estimate.grid_extra, creep: estimate.creep, calm: estimate.calm });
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
    #[cfg(test)]
    pub(crate) fn fixed(&mut self, fix: Fix, kin: &Kinematics, grid: Option<&WalkGrid>) -> bool {
        self.fixed_among(fix, kin, grid, &mut EnemyFeet::default())
    }

    /// A world showed the body ([`Self::fixed`]); the ticks after it are played again against `enemies`' bodies at each (the
    /// world's enemy pair reset, [`super::pairs`]).
    pub(crate) fn fixed_among(&mut self, fix: Fix, kin: &Kinematics, grid: Option<&WalkGrid>, enemies: &mut EnemyFeet) -> bool {
        if self.stale(fix.time) {
            return false;
        }
        // [Gap 5] The hands' sprint refusal the world shows, every body's, bounded for Aim and held for Busy/Melee until a world
        // shows it over; a world whose gates are not read leaves the hold as it was.
        if let Some(gates) = fix.gates {
            let hold = gates.sprint_refusal_hold(fix.time, fix.keys, self.own.aim_out_ms());
            let changed = self.own.world_sprint_refusal(fix.time, hold.map(|(why, _)| why), hold.and_then(|(_, until)| until));
            if let Some(why) = gates.refuses_sprint() {
                super::super::sprint_gates::world_refusals::seen(why, changed);
            }
            // [register #24] The aim the world shows refused (AIM held, the gun not aimed), held to the next world that shows it
            // over; a world without a gun read leaves the hold as it was.
            if let Some(refused) = gates.refuses_aim(fix.keys) {
                let changed = self.own.world_aim_refusal(fix.time, refused);
                super::super::sprint_gates::world_aim_refusals::seen(refused, changed);
                if changed {
                    log::debug!(
                        "{}reckoned body at {} ms: {}",
                        super::super::nav_log::PREFIX,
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
                self.life_over_by(fix.time);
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
            // No world showed the life before dead: it ended, and this one began, since the last one.
            self.life_over_by(fix.inserted);
            self.level = None;
            self.lives += 1;
        }
        // The world's speed with the legs' term taken out: the level is the rest of the factor.
        // [A318] Only once the keys moving the world's last ticks have settled, by those keys.
        let read_keys = {
            let n = kin.blend_ticks as usize;
            // [2e] The keys as the client took them (a refused sprint walks).
            let last: Vec<u32> = self
                .ticks
                .iter()
                .rev()
                .filter(|tick| tick.time < fix.time)
                .take(n)
                .map(|tick| self.as_taken(*tick).keys & LEVEL_KEYS)
                .collect();
            (last.len() == n && last.iter().all(|&k| k == last[0])).then(|| last[0])
        };
        // [2e] A staggered world's speed is not the life's level.
        let read_keys = read_keys.filter(|_| !self.stagger.on(fix.time));
        if let Some(level) = read_keys.zip(fix.speed).and_then(|(keys, speed)| self.read_level(kin, keys, speed / self.legs.unwrap_or(1.0))) {
            self.level = Some(level);
            // [A331] A reading that picked one of the kit's values: the place's prior for its next lives (the weapon it keeps in
            // hands), instead of the primary's.
            if self.candidates.contains(&level) {
                self.prior_level = Some(level);
            }
        }
        let level = self.level_at(fix.time);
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
                self.level_at(fix.time),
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
            } else if let Some(by) = stands
                && let under = column()
                && under.is_none_or(|(_, under_m)| under_m > grid.body().step)
            {
                let under_m = under.map(|(_, under_m)| under_m);
                // [fix-lip] Standing over no floor of its column (a rim the grid lacks): not in the air, kept at its height.
                #[cfg(test)]
                counts::fix_floor_still();
                kept = Some(StillKept { time: fix.time, feet, by, under_m });
                nearest()
            } else if let column = column().map(|(node, _)| node)
                && column.is_none_or(|node| feet.y - grid.position(node).y > grid.body().step)
            {
                // In the air out of its own jump: the floor it comes down on.
                #[cfg(test)]
                counts::fix_floor_in_air(column.is_some() && column != nearest());
                column.or_else(nearest)
            } else {
                nearest()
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
            .map_or(fix.keys, |tick| self.as_taken(*tick).keys);
        let mut local = kin.target_local_with(before, level, self.speed_bonuses);
        if let Some(speed) = fix.speed.filter(|speed| speed.is_finite()) {
            let now = local[0].hypot(local[1]);
            local = if now > 1e-3 {
                [local[0] / now * speed, local[1] / now * speed]
            } else {
                [speed, 0.0]
            };
        }
        let blend = self.replayed_blend(fix.time, kin, level).unwrap_or(Blend::at(local));
        let local = blend.now(kin.blend_ticks);
        let air_until = self.air_at(fix.time);
        // [Gap 10] The jump the world's selector is in picks the clip ([`super::jump_arc::Clip::of_world`]).
        let world_clip = match fix.jump {
            Some(super::super::jump_arc::WorldJump::Jumping { kind, .. }) => super::super::jump_arc::Clip::of_world(kind),
            _ => None,
        };
        let arc = self.arc_at(fix.time, feet, fix.yaw, world_clip, false).map(Jump::Clip);
        // [Gap 10] The world's selector (PROVEN, the exe review of gap 10): the stand jump is entered only by the jump transition,
        // whose test is the client's gate (0x2FBDC0 -> 0x2FC230), by the tick of the input after the press (the key change sets
        // +33Eh at 0x2D8995; saved worlds show it at the press's own tick too, so a tick later is safe); in the normal case it is
        // left only after the landing's
        // substate is finished (0x337330), after the reckoned flight is over. So a world a tick or more after the press that shows
        // the selector out of the jump means the client refused the press, or left the jump early (both legs broken, death): the
        // reckoned jump is dropped. A world before that tick says nothing of it.
        let arc = match (arc, fix.jump) {
            (Some(Jump::Clip(clip)), Some(super::super::jump_arc::WorldJump::NotJumping)) if clip.pressed_at() + TICK_MS <= fix.time => {
                super::super::jump_arc::world_jumps::dropped();
                None
            }
            // [Gap 10 (a)] The world's selector before the landing with no reckoned jump: the client took a press the reckoning's
            // gates held back. The jump is the last press at or before the world (saved worlds show the jump at the press's own
            // tick), on the world's clip, where it is by then. In the landing's substate the selector outlasts the reckoned clip
            // (0x337330: a short jump about a step past its first ground step, a sprint jump 400-500 ms past `end_jump`): no miss.
            (
                None,
                Some(super::super::jump_arc::WorldJump::Jumping {
                    phase: super::super::jump_arc::JumpPhase::Prepare | super::super::jump_arc::JumpPhase::Start | super::super::jump_arc::JumpPhase::ShortStart,
                    ..
                }),
            ) => {
                let started = self.arc_at(fix.time, feet, fix.yaw, world_clip, true).map(Jump::Clip);
                super::super::jump_arc::world_jumps::unseen(started.is_some());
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
            air_until: 0,
            air_cap: f32::INFINITY,
            arc,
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
            step: self.ticks.iter().find(|tick| tick.time + TICK_MS == fix.time).and_then(|prev| {
                let keys = self.as_taken(*prev).keys;
                let turn = self.ticks.iter().find(|tick| tick.time == fix.time)?.turn.0;
                Some((keys, wrap(fix.yaw - turn)))
            }),
            // [F42] The world's selector state is after input W's; the step after the world moves by input W-50's, whose state is
            // the same unless input W's actions word changed, an event that flipped it (then its state before: on site before a
            // run; either before an on-site state, so not known).
            creep: creep_at_fix,
            step_creep: creep_at_fix,
            landing_walk: None,
            client: None,
            client_due: None,
            // A world does not say how far his calm clip is, but the reckoning knows it: his clips go by his keys alone.
            calm: self.trail.iter().find(|r| r.time == fix.time).map(|r| r.calm).unwrap_or_default(),
        };
        estimate.calm.tell(self.told_calm.at(fix.time));
        if estimate.step.is_some()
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
            estimate.client = self.client_at(&fix, feet, level, estimate.step_creep, grid, (&mut estimate.arc, &mut estimate.client_due));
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
            let level = self.level_at(tick.time);
            let over = StepWorld { kin, level, bonuses: self.speed_bonuses, grid, walls: self.walls.as_ref().map(|w| &*w.0) };
            let before = estimate;
            (estimate, held) = advance_held(estimate, self.as_taken(*tick), &over, event);
            estimate.calm.tell(self.told_calm.at(tick.time));
            if super::pairs::put_back(before.feet, estimate.feet, enemies.at(tick.time)) {
                estimate = self.put_back(before, estimate, level, grid);
            }
            self.trail.push_back(Reckoned { time: tick.time, feet: estimate.feet, held, grid_extra: estimate.grid_extra, creep: estimate.creep, calm: estimate.calm });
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
    /// [enemy pair reset] The body the world put back on the tick that played `before` to `after`: at `before`'s feet and controller
    /// (`set_transform` 0x7F6D0), its fall and slide velocity 0 and `m_colliding_with_player` set (0x75811, 0x75848), the tick's
    /// own keys, turn and selector states kept. The client's body is made as a world of that tick showing it so would make it
    /// ([`Self::client_at`]: its walk blend from the inputs), the one way into a client body's controller from here.
    fn put_back(&self, before: Estimate, after: Estimate, level: f32, grid: Option<&WalkGrid>) -> Estimate {
        let still = |mut controller: mapdata::controller::tick::Controller| {
            controller.velocity = Vec3::ZERO;
            controller.colliding_with_player = true;
            controller
        };
        let mut put = Estimate {
            feet: before.feet,
            node: before.node,
            velocity: [0.0; 2],
            fall: before.fall,
            air_until: before.air_until,
            air_cap: before.air_cap,
            arc: before.arc,
            kept: before.kept.map(|kept| KeptBody { controller: still(kept.controller), ..kept }),
            landing_walk: before.landing_walk,
            client: before.client,
            client_due: before.client_due,
            ..after
        };
        if let (Some(grid), Some(body)) = (grid.filter(|grid| grid.has_client_walker()), before.client) {
            let mut saved = body.save();
            saved.velocity = Vec3::ZERO;
            saved.colliding_with_player = true;
            let fix = Fix {
                time: after.time,
                alive: true,
                inserted: 0,
                feet: Some(saved.feet),
                yaw: after.yaw,
                pitch: after.pitch,
                keys: after.keys,
                speed: Some(0.0),
                fall: None,
                controller: Some(saved),
                gates: None,
                jump: None,
                carried: None,
            };
            let (mut arc, mut due) = (before.arc, before.client_due);
            if let Some(client) = self.client_at(&fix, saved.feet, level, after.step_creep, grid, (&mut arc, &mut due)) {
                put.client = Some(client);
                put.arc = arc;
                put.client_due = due;
                put.kept = Some(KeptBody { controller: *client.controller(), feet: client.feet(), airborne: false });
                put.feet = client.feet();
            }
        }
        put
    }

    /// [enemy pair reset] The body's reckoned feet at `time`: its own at that tick, else the last reckoned before it, else the
    /// estimate where it is no newer. None after the time of anything known, or for a body never placed.
    pub(crate) fn feet_by(&self, time: u32) -> Option<Vec3> {
        self.trail
            .iter()
            .rev()
            .find(|reckoned| reckoned.time <= time)
            .map(|reckoned| reckoned.feet)
            .or_else(|| self.estimate.filter(|estimate| estimate.time <= time).map(|estimate| estimate.feet))
    }

    /// Whether a world of `time` is no newer than the last this body took: [`Self::fixed_among`] leaves the body as it is.
    pub(crate) fn stale(&self, time: u32) -> bool {
        self.fix.as_ref().is_some_and(|last| last.time >= time)
    }

    /// [enemy pair reset] The reckoned ticks' feet from `since` on, oldest first (the last at or before `since` and every one
    /// after it), and the estimate's where it is newer: what another body's replay from a world meets this one at
    /// ([`EnemyFeet`]). A replay from a world of time `t` asks ticks after `t`, each with the tick before it, so `since`
    /// `t - TICK_MS` answers every ask as the whole trail would.
    pub(crate) fn feet_track(&self, since: u32) -> Vec<(u32, Vec3)> {
        let from = self.trail.partition_point(|reckoned| reckoned.time <= since).saturating_sub(1);
        let mut track: Vec<(u32, Vec3)> = self.trail.range(from..).map(|reckoned| (reckoned.time, reckoned.feet)).collect();
        if let Some(estimate) = self.estimate.filter(|estimate| track.last().is_none_or(|&(time, _)| estimate.time > time)) {
            track.push((estimate.time, estimate.feet));
        }
        track
    }

    pub(super) fn client_at(
        &self,
        fix: &Fix,
        feet: Vec3,
        level: f32,
        step_creep: Creep,
        grid: &WalkGrid,
        (arc, due): (&mut Option<Jump>, &mut Option<ClientPress>),
    ) -> Option<client_body::ClientBody> {
        let taken: Vec<Tick> = self.ticks.iter().filter(|tick| tick.time <= fix.time).map(|tick| self.as_taken(*tick)).collect();
        let legs_broken = self.leg_damage.at(fix.time) == LegGate::Stand;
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
                    let on_site = if inputs.is_empty() {
                        step_creep == Creep::OnSite
                            || (step_creep == Creep::Unknown
                                && self.trail.iter().rev().find(|r| r.time == tick.time).is_some_and(|r| r.creep == Creep::OnSite))
                    } else {
                        self.trail.iter().rev().find(|r| r.time == tick.time).is_some_and(|r| r.creep == Creep::OnSite)
                    };
                    let keys = if on_site { tick.keys & !MOVE_KEYS } else { tick.keys };
                    inputs.push(client_body::Input { keys, yaw: wrap(yaw) });
                    yaw -= tick.turn.0;
                }
                if inputs.is_empty() {
                    inputs.push(client_body::Input { keys: 0, yaw: wrap(yaw) });
                }
                inputs.reverse();
                client_body::ClientBody::from_saved_with_bonuses(saved, &inputs, ck, self.speed_bonuses)
            }
            None => put_down(grid, feet, wrap(fix.yaw), level, legs_broken),
        };
        if let Some(Jump::Clip(clip)) = *arc {
            let pressed = clip.pressed_at();
            let press = taken.iter().find(|tick| tick.time == pressed).map(|tick| tick.keys)?;
            if super::super::jump_arc::Direction::of(press) != super::super::jump_arc::Direction::Forward {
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
            let walker = super::super::client_walker::GridWalker(grid);
            match fix.time.saturating_sub(pressed) / TICK_MS {
                0 => {
                    *arc = None;
                    *due = Some(ClientPress::of(press));
                }
                ticks => {
                    let leg = (mapdata::controller::jump::Leg::Left, mapdata::controller::jump::SPRINT_FIRST_AIR_FRAMES[0]);
                    body.resume_jump(&walker, (press, speed), ck, leg, ticks - 1).ok()?;
                    *arc = None;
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
    pub(super) fn replayed_blend(&self, time: u32, kin: &Kinematics, level: f32) -> Option<Blend> {
        let n = kin.blend_ticks as usize + 1;
        let before: Vec<&Tick> = self.ticks.iter().rev().filter(|tick| tick.time < time).take(n).collect();
        if before.len() < n || before.windows(2).any(|w| w[0].time != w[1].time + TICK_MS) || before[0].time + TICK_MS != time {
            return None;
        }
        let mut ticks = before.into_iter().rev();
        // [2e] Each tick's keys as the client took them ([`Self::as_taken`]: a refused sprint blends as a walk).
        let mut blend = Blend::at(kin.target_local_with(self.as_taken(*ticks.next()?).keys, level, self.speed_bonuses));
        for tick in ticks {
            blend.tick(kin.target_local_with(self.as_taken(*tick).keys, level, self.speed_bonuses), kin.blend_ticks);
        }
        Some(blend)
    }

    /// Until when a jump pressed at or before `time` keeps the body in the
    /// air ([`JUMP_AIR_MS`]); 0 if none does.
    fn air_at(&self, time: u32) -> u32 {
        let mut held = false;
        let mut pressed = None;
        for tick in self.ticks.iter().take_while(|tick| tick.time <= time) {
            let jump = tick.keys & key::JUMP != 0;
            if jump && !held {
                pressed = Some(tick.time);
            }
            held = jump;
        }
        pressed
            .map(|at| at + JUMP_AIR_MS)
            .filter(|&until| until > time)
            .unwrap_or(0)
    }

    /// [A318] The client's jump a world at `time` with its feet at `feet` and its yaw `yaw` is in ([`Kinematics::jump_arc`]): the last press at
    /// or before it, uncrouched, whose clip has not ended; the press's speed as the ticks show it (forward held long enough for
    /// the walk cap). [Gap 10] `accepted`: the world's selector is in the jump, so the client took the last JUMP hold whatever the
    /// reckoning's own jump gate said. Its gate is level on the key, not an edge (0x2FC230 tests the current actions' JUMP bit), and
    /// the crouch states have no jump test (the crouch tests come first in the still, walk and sprint lists; the crouch lists have
    /// none: the exe review of #1979), so a hold is taken no earlier than its first tick with CROUCH up: that tick starts the jump.
    fn arc_at(&self, time: u32, feet: Vec3, yaw: f32, world: Option<super::super::jump_arc::Clip>, accepted: bool) -> Option<JumpArc> {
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

/// [A318] How far over its floor a world's body going down must be to be taken as falling: a floor's height is
/// its cell centre's, a few centimetres off the feet on a walkable slope's cell (LIKELY, as `FIX_ABOVE_M`).
const FIX_FALL_ABOVE_M: f32 = 0.05;

/// [fix-lip] Two worlds of one life whose feet are this close on every axis show a standing body, m: a body in the air moves
/// more than this between worlds (1-2 s apart; gravity alone takes it 4.9 m down in the first second).
const STILL_M: f32 = 0.05;

/// [fix-lip] How a world shows its body standing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StandsBy {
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

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Controller => "its controller stands",
            Self::Still => "its feet still since the world before",
        }
    }
}

/// [fix-lip] A world whose standing body ([`StandsBy`]) [`FixFloor::UnderInAir`] would have put in the air, the floor under its
/// column more than a step below (or none): kept at its height on the nearest floor, with no fall.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct StillKept {
    time: u32,
    pub(crate) feet: Vec3,
    pub(crate) by: StandsBy,
    /// How far under the feet the column's floor was (none: no floor in the column), m.
    pub(crate) under_m: Option<f32>,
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
