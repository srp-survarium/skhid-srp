//! The bear-trap habit's numbers (`bots/traps.rs`). Each is a GUESS marked so
//! unless it is the game's (`docs/notes/bear_traps.md`); the bench decides.

use super::{Check, Deserialize, Serialize, check};
use crate::v026g::bots::side::Side;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct TrapTuning {
    /// Traps a bot puts down in one life (the owner's, 2026-10-30: one a life).
    pub(crate) per_life: u8,
    /// Traps a crew's bots keep standing at once, promised or armed: four a team (2026-10-30), and the same four in a room where
    /// every player is alone, whose bots are one crew. (A bench room with two arms has two crews: each arm's tuning halves it.)
    pub(crate) cap_crew: u8,
    /// Where every player is alone: how near a point they spawn at counts as at it, metres across; no trap goes there, and no
    /// goal (`match_spawns::MatchSpawns::area_holds`). Match-wide: the match's one map has it.
    pub(crate) lone_clear_m: f32,
    /// How far ahead of the feet the floor point is, metres: the head ray
    /// is 2.0 m (PROVEN) and the view looks down at most 1.0 rad
    /// (`body::MAX_PITCH`), so at the eye's 1.6 m the floor is hit 1.0 m out.
    pub(crate) reach_m: f32,
    /// The trap lands at least this far from the placer's feet, metres.
    pub(crate) press_landing_m: f32,
    /// The least the trap lies off the bot's own route ahead, metres: the
    /// placer was the victim in 4.2 % of catches, 3 s after placing (PROVEN).
    pub(crate) lateral_m: f32,
    /// How far ahead the route is kept clear of it, metres.
    pub(crate) route_ahead_m: f32,
    /// Place on the pass (A169): look along the carrier's route ahead for a richer enemy lane cell.
    pub(crate) on_the_pass: PassTuning,
    /// [keep_off] How far the team's searches keep off every known trap of the team.
    pub(crate) keep_off: KeepOff,
    /// [A324] The camper trap job: send a bot with a trap to put one on a holder's way in.
    pub(crate) camper_job: Option<CamperJob>,
    /// The ring round a standing own trap the team's searches keep out as a preference, metres.
    pub(crate) ring_m: f32,
    /// A mate's place, or where it is in 2 and 4 s, this near the spot
    /// forbids it, metres.
    pub(crate) friend_m: f32,
    /// Another own trap this near forbids it, metres.
    pub(crate) near_own_m: f32,
    /// Open floor needed round the spot, outside its 0.9 m disc, within
    /// 2 m (floors of the grid): a trap never shuts a doorway.
    pub(crate) open_floors: u32,
    /// No enemy sensed this lately, seconds, and none known this near,
    /// metres.
    pub(crate) enemy_quiet_s: f32,
    /// ... 20 m (was 40, A169): of 1.02 M thinks the gate refused 59 % for an enemy known within 40 m, so a trap was placed
    /// only where no enemy was about, away from the enemy's lanes (60 % of the traps in the own third, the players' 29 %);
    /// at 20 m the traps placed rose 40-53 % and the enemy catches 53-137 % (bench, v5, 56 pairs on each of two seed sets).
    pub(crate) enemy_near_m: f32,
    /// No hit taken this lately, seconds.
    pub(crate) hit_quiet_s: f32,
    /// Health at least.
    pub(crate) min_health: f32,
    /// A jump of the route this near ahead forbids it, metres.
    pub(crate) jump_ahead_m: f32,
    /// The spot's score at least (`traps::score`): enemy presence at it
    /// minus friend flow.
    pub(crate) min_score: f32,
    /// Weight of the friend term in the score.
    pub(crate) w_friend: f32,
    /// Enemy lane count at which the presence term is 63 %.
    pub(crate) presence_scale: f32,
    /// The chance a think that passes the gate takes the best spot.
    pub(crate) chance: f32,
    /// The view must be this near the spot's (radians) to press.
    pub(crate) tolerance_rad: f32,
    /// A look that has not found the spot after this long is given up, ms.
    pub(crate) look_ms: u32,
    /// Seconds before another try after a placement or a give-up.
    pub(crate) cooldown_s: f32,
    /// The response to a trap that is not the team's (`bots/trap_react.rs`).
    pub(crate) react: ReactTuning,
    /// [A292 S2] The enemy-near gate's "sensed lately" part only for an enemy sensed this near.
    pub(crate) sensed_near: SensedNear,
    /// [A309] For `for_ms` after its press the placer's routes come no nearer its fresh trap than its feet are.
    pub(crate) fresh_ring: FreshRing,
    /// [A324] The press waits until the landing clears the placer's own path over the next moment.
    pub(crate) press_clear: PressClear,
}

/// [keep_off] How far the team keeps off its own known traps (`TrapTuning::keep_off`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct KeepOff {
    /// The hard disc round each known trap of the team, metres: where the body touches the trap's sensor plus the body's walk off
    /// its route. [A324] Contact 0.67 m = the sensor cylinder's radius 0.25 m (`docs/notes/bear_traps.md`) + the body capsule's
    /// radius 0.38 m (`mapdata` `grid/controlled.rs`: startup.cfg's stand size 0.76 x 1.8) + the controller's 0.04 m move margin
    /// (`mapdata` `controller/tick.rs`, the exe's under Unicorn); the live trigger, 0.6 m from a foot point, agrees. Walk 0.80 m =
    /// the 90th percentile of the feet off the route of the bots walking one (261,076 samples, farming-camper cell seed 5, tip
    /// dab73194; median 0.25, p95 1.25). [#2081] The default is `traps::OWN_TRAP_CLEAR_M` (1.47 m: the contact + that P90), the one
    /// clearance the searches, their route check, keep_off and the side step read (the field's reach).
    pub(crate) hard_m: f32,
}

impl Default for KeepOff {
    fn default() -> Self {
        Self { hard_m: crate::v026g::bots::traps::OWN_TRAP_CLEAR_M }
    }
}

/// [fix-team PvB traps] The lanes a side's trap spot score reads ([`LaneSource::of`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LaneSource {
    /// The enemy humans' lanes (`know::HumanLanes`).
    Humans,
    /// Every enemy the side sensed (`trap_know::TeamTraps::lanes`).
    Enemies,
}

impl LaneSource {
    /// The lanes `side` reads. A team: the enemy humans' while one is in the match (`enemy_human`), else every enemy's. A party and a
    /// player alone: every enemy's always, a bot's as a human's (nobody is trapped before another).
    pub(crate) fn of(side: Side, enemy_human: bool) -> Self {
        match side {
            Side::Team(_) if enemy_human => Self::Humans,
            Side::Team(_) | Side::Party(_) | Side::Lone(_) => Self::Enemies,
        }
    }
}

/// [A292 S2] How near an enemy sensed lately must be to keep a bot from placing (`TrapTuning::sensed_near`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct SensedNear {
    /// Metres: a GUESS, about the reach a rifle fight starts at (the bots' engage range).
    pub(crate) within_m: f32,
}

impl Default for SensedNear {
    fn default() -> Self {
        Self { within_m: 40.0 }
    }
}

/// [A309] How long the placer keeps off its fresh trap (`TrapTuning::fresh_ring`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct FreshRing {
    /// From the press, ms: the A309 self-catches came 0.6-14 s after it (median 2.5 s).
    pub(crate) for_ms: u32,
}

impl Default for FreshRing {
    fn default() -> Self {
        Self { for_ms: 8_000 }
    }
}

/// [A324] How far the landing must lie from the placer's own path at the press (`TrapTuning::press_clear`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct PressClear {
    /// Metres from the swept path: the client's trigger reaches 0.6 m from a foot point (565 of 566 live samples,
    /// `bear_traps.md`); the rest is a placement margin for the feet's spread and the body's drift (fx-gear-2's A292 value).
    pub(crate) clear_m: f32,
    /// How far ahead the path is swept, seconds: past the next think (at most 400 ms) and the legs' turn away (a placement choice).
    pub(crate) sweep_s: f32,
}

impl Default for PressClear {
    fn default() -> Self {
        Self { clear_m: 1.0, sweep_s: 1.0 }
    }
}

/// [A324] The camper trap job's rule (`TrapTuning::camper_job`). The numbers are placement choices (the owner: only where to trap
/// is tuned on benches); the trap's own values are the client's (`bear_traps.md`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CamperJob {
    /// The way in: points every `step_m` from `near_m` to `far_m` before the place along the way from his side's spawns; the
    /// first his eye there does not see (for the placer's crouched eye) is the one trapped. Live, the human traps on a killing
    /// holder's way in lay a median 15.6 m from his place (P25 5.8, P75 22.1, n 83; `docs/notes/bear_traps.md`): the 6-20 m
    /// range holds that median and the middle half's near end. [bot traps T4] `far_m` 27 m, the human traps' P90 (26.9 m): of
    /// 2,083 benched places with a way, a point out of his sight both ways lay within 18 m for 59.9 %, within 27 m for 78.5 %
    /// (+31 % points). DATA-SOURCED (the live human traps record), not from a game value: no game value sets how far back along
    /// his way a trap should lie.
    pub(crate) near_m: f32,
    pub(crate) far_m: f32,
    pub(crate) step_m: f32,
    /// The job's bot is the nearest with a trap within this of the point, metres on the ground. [#2081] The walk must fit the
    /// hold's typical remaining time: 6.5 s (the bench's held places, 16 plain matches m6: of 139 battery holds noted, half of those
    /// still held at 2 s / 4 s lasted 6.7 s / 6.5 s more; of 115 job holds, 6.3 s / 7.2 s) at the body's forward walk, 3.5 m/s
    /// (`kin.rs`, PROVEN): 22.75 m on the ground at most (a route is longer). Was 30 m: of 27 sends 3 arrived, 17 ended with
    /// the hold first.
    pub(crate) max_walk_m: f32,
    /// A bot sent and not done in this long is let go (another may be sent), seconds.
    pub(crate) give_up_s: f32,
    /// The trap lies within this of the point, metres.
    pub(crate) within_m: f32,
    /// No mate within this of the trap's cell now, in 2 s or in 4 s, metres (the habit's `friend_m` is 2.5 m): the clearing team
    /// crosses a cleared camper's point in 38 % of the live cases, and a job's first trap on the bench caught a mate 0.1 s after.
    pub(crate) friend_m: f32,
}

impl Default for CamperJob {
    fn default() -> Self {
        Self { near_m: 6.0, far_m: 27.0, step_m: 3.0, max_walk_m: 22.75, give_up_s: 45.0, within_m: 1.5, friend_m: 4.0 }
    }
}

/// The look along the route of the habit's place-on-the-pass rule (`TrapTuning::on_the_pass`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct PassTuning {
    /// How far ahead along the route the richer cell is looked for, metres (at most `route_ahead_m`).
    pub(crate) route_ahead_m: f32,
    /// A cell ahead is worth waiting for when its lane presence exceeds the spot at the feet by this (the units of
    /// `traps::presence`: lane counts within 6 m).
    pub(crate) gain: f32,
}

impl Default for PassTuning {
    fn default() -> Self {
        Self {
            route_ahead_m: 12.0,
            gain: 1.0,
        }
    }
}

/// How a bot notices a trap of the other team or a human's (C18), and what is
/// done about it. **Off** (`on` false) the bots are as before, bit for bit;
/// on by default (`traps.react.on`). Every number is
/// a GUESS: the recordings show no measurable reaction of the players to an
/// armed trap, so the chance and the distances are tuned by the bench against
/// the players' numbers (about 10 % of traps end disarmed; a walk-through
/// share of passers of 28-35 %).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct ReactTuning {
    /// The chance of noticing a trap within `near_m` (once a roll).
    pub(crate) p0: f32,
    /// Within this the chance is `p0`, metres.
    pub(crate) near_m: f32,
    /// Beyond this a trap is not rolled for, metres; the chance falls
    /// linearly from `near_m` to it.
    pub(crate) far_m: f32,
    /// The view the trap must lie in, degrees wide (`sense::in_view`).
    pub(crate) cone_deg: f32,
    /// Seconds before a missed trap is rolled for again.
    pub(crate) roll_s: f32,
    /// The chance is divided by this while the bot is in a fight.
    pub(crate) fight_div: f32,
    /// A trap farther than this is not shot at, metres.
    pub(crate) shoot_m: f32,
    /// The view must be this near the trap's centre to fire, radians.
    pub(crate) aim_ok_rad: f32,
    /// The aim is held this long before the first shot, ms (the sights come
    /// up in 0.2-0.35 s).
    pub(crate) aim_settle_ms: u32,
    /// The aim not on after this long is given up, ms.
    pub(crate) aim_timeout_ms: u32,
    /// Ms between single shots.
    pub(crate) shot_gap_ms: u32,
    /// Shots at one trap at most, and seconds of shooting at most.
    pub(crate) max_shots: u8,
    pub(crate) max_shoot_s: f32,
    /// A mate seen shooting at the trap: the bot holds for it this long, ms
    /// (then leaves the trap to it); the mate counts if its shot was this
    /// recent (ms), it stands within `claim_m` of the bot or the trap
    /// (metres) and looks at the trap within `claim_yaw_deg` (the view's
    /// whole width, degrees).
    pub(crate) hold_ms: u32,
    pub(crate) claim_ms: u32,
    pub(crate) claim_m: f32,
    pub(crate) claim_yaw_deg: f32,
    /// The jump is pressed this far before the trap, metres along the route
    /// (a GUESS: the body clears 0.22 m for about 0.6 m beyond the trap at a
    /// run).
    pub(crate) jump_before_m: f32,
    /// The body nearest a trap that went off, within this, is the one that
    /// set it off, metres (the worlds show no name).
    pub(crate) snap_near_m: f32,
    /// The chance a noticing bot decides to defuse, rolled once a trap and a
    /// life (a GUESS: the players' hand defuses are about 3 % of traps).
    pub(crate) defuse_p: f32,
    /// A trap farther than this (metres) or longer to walk to than
    /// `defuse_walk_s` is not defused.
    pub(crate) defuse_walk_m: f32,
    pub(crate) defuse_walk_s: f32,
    /// The bot stands this far from the trap's centre, metres: outside the
    /// foot's 0.6 m reach, inside the use ray's 2.0 m from the eye.
    pub(crate) defuse_stand_m: f32,
    /// The trap's defuse time, seconds (`defuse_time` 5, PROVEN); the hold is
    /// given up 1.5 s after it.
    pub(crate) defuse_s: f32,
    /// The view must be this near the trap's centre to press USE, radians,
    /// and is held `use_settle_ms` first.
    pub(crate) use_ok_rad: f32,
    pub(crate) use_settle_ms: u32,
}

impl Default for ReactTuning {
    fn default() -> Self {
        Self {
            p0: 0.05,
            near_m: 3.0,
            far_m: 8.0,
            cone_deg: 140.0,
            roll_s: 20.0,
            fight_div: 3.0,
            shoot_m: 14.0,
            aim_ok_rad: 0.012,
            aim_settle_ms: 250,
            aim_timeout_ms: 2500,
            shot_gap_ms: 400,
            max_shots: 4,
            max_shoot_s: 4.0,
            hold_ms: 2000,
            claim_ms: 1500,
            claim_m: 6.0,
            claim_yaw_deg: 40.0,
            jump_before_m: 1.1,
            snap_near_m: 3.0,
            defuse_p: 0.3,
            defuse_walk_m: 10.0,
            defuse_walk_s: 8.0,
            defuse_stand_m: 0.85,
            defuse_s: 5.0,
            use_ok_rad: 0.05,
            use_settle_ms: 250,
        }
    }
}

impl Default for TrapTuning {
    fn default() -> Self {
        Self {
            per_life: 1,
            cap_crew: 4,
            lone_clear_m: super::super::match_spawns::LONE_CLEAR_M,
            reach_m: 1.0,
            press_landing_m: 1.0,
            lateral_m: 0.9,
            route_ahead_m: 12.0,
            on_the_pass: PassTuning::default(),
            keep_off: KeepOff::default(),
            camper_job: Some(CamperJob::default()),
            ring_m: 1.3,
            friend_m: 2.5,
            near_own_m: 4.0,
            open_floors: 12,
            enemy_quiet_s: 2.0,
            enemy_near_m: 20.0,
            hit_quiet_s: 6.0,
            min_health: 0.5,
            jump_ahead_m: 6.0,
            min_score: 0.05,
            w_friend: 1.0,
            presence_scale: 3.0,
            chance: 0.7,
            tolerance_rad: 0.07,
            look_ms: 900,
            cooldown_s: 20.0,
            react: ReactTuning::default(),
            sensed_near: SensedNear { within_m: 40.0 },
            fresh_ring: FreshRing::default(),
            press_clear: PressClear::default(),
        }
    }
}

impl Check for TrapTuning {
    fn check(&self) -> Result<(), String> {
        check(
            self.reach_m > 0.0 && self.reach_m <= 1.2 && self.lateral_m >= 0.0 && self.route_ahead_m >= 0.0,
            "traps.reach_m",
        )?;
        check(
            self.press_landing_m >= super::super::traps::TRIGGER_M
                && super::super::traps::press_reachable(self),
            "traps.press_landing_m",
        )?;
        check(
            self.on_the_pass.route_ahead_m >= 2.0
                && self.on_the_pass.route_ahead_m <= self.route_ahead_m
                && self.on_the_pass.gain >= 0.0,
            "traps.on_the_pass",
        )?;
        check(
            self.camper_job.is_none_or(|j| {
                j.step_m > 0.0
                    && j.near_m >= 1.0
                    && j.far_m >= j.near_m
                    && j.max_walk_m > 0.0
                    && j.give_up_s > 0.0
                    && (1.0..=6.0).contains(&j.within_m)
                    && j.friend_m >= self.friend_m
            }),
            "traps.camper_job",
        )?;
        check(
            self.friend_m >= 0.0
                && self.near_own_m >= 0.0
                && self.jump_ahead_m >= 0.0
                && (self.ring_m == 0.0 || (super::super::traps::FIELD_M..=4.0).contains(&self.ring_m)),
            "traps.*_m",
        )?;
        check((0.0..=super::super::tactics::SPAWN_AREA_M).contains(&self.lone_clear_m), "traps.lone_clear_m")?;
        check(
            self.presence_scale > 0.0 && self.w_friend >= 0.0,
            "traps.presence_scale",
        )?;
        check(
            (0.0..=1.0).contains(&self.chance) && (0.0..=1.0).contains(&self.min_health),
            "traps.chance",
        )?;
        check(self.tolerance_rad > 0.0 && self.look_ms > 0, "traps.look")?;
        check(
            // Under `enemy_near_m` it is harmless: an enemy sensed that near is also known that near.
            self.sensed_near.within_m > 0.0 && self.sensed_near.within_m <= 200.0,
            "traps.sensed_near",
        )?;
        check((0.75..=4.0).contains(&self.keep_off.hard_m), "traps.keep_off")?;
        check(self.fresh_ring.for_ms <= 60_000, "traps.fresh_ring")?;
        check(
            (0.6..=3.0).contains(&self.press_clear.clear_m) && (0.0..=3.0).contains(&self.press_clear.sweep_s),
            "traps.press_clear",
        )?;
        let r = &self.react;
        check(
            (0.0..=1.0).contains(&r.p0)
                && r.near_m >= 0.0
                && r.far_m > r.near_m
                && r.cone_deg > 0.0
                && r.cone_deg <= 360.0
                && r.roll_s >= 0.0
                && r.fight_div >= 1.0
                && r.shoot_m > 0.0
                && r.aim_ok_rad > 0.0
                && r.max_shots >= 1
                && r.max_shoot_s > 0.0
                && r.claim_m >= 0.0
                && r.claim_yaw_deg > 0.0
                && r.jump_before_m > 0.4
                && r.snap_near_m > 0.0
                && (0.0..=1.0).contains(&r.defuse_p)
                && r.defuse_walk_m > 0.0
                && r.defuse_walk_s > 0.0
                && r.defuse_stand_m > 0.6
                && r.defuse_s > 0.0
                && r.use_ok_rad > 0.0,
            "traps.react",
        )?;
        Ok(())
    }
}
