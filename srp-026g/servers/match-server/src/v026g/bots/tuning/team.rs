use super::*;

/// The team modifiers (`signals::Mods`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ModTuning {
    /// Aggression from the score gap (behind is high) and the match's
    /// progress.
    pub aggression_gap: Consideration,
    pub aggression_time: Consideration,
    /// Risk from the share of the team alive against the enemy's.
    pub risk_alive: Consideration,
    /// Objective urgency from the time left.
    pub urgency_time: Consideration,
    /// How far a modifier moves toward its target each commander tick.
    pub smoothing: f32,
    pub min: f32,
    pub max: f32,
    /// [A296 item 5] A raider waits for a teammate near before it goes in ([`RaidRegroup`]). Off: it goes in alone. On by default
    /// with [fix-team 4] as the comeback's gather (its own bench never ran alone: #1272 turned it on with `team_plan` and
    /// `behind_open`, #1284 took all three off together).
    pub raid_regroup: Option<RaidRegroup>,
    /// [fix-team] A raider takes the approach the team's knowledge covers least, and gathers on it ([`RaidApproach`],
    /// `raid::approach`). Off: the straight way to the container, the regroup on its ring.
    pub raid_approach: Option<RaidApproach>,
    /// [fix-team raid re-plan] A raider on its approach prices it again on the way and takes a clearly better one, or a better
    /// one at once when its lane turns bad ([`RaidReplan`]; read only with `raid_approach`). Off: the approach chosen at the
    /// play's start is walked to its end.
    pub raid_replan: Option<RaidReplan>,
    /// [fix-team 4] A comeback that gathers, then commits ([`Comeback`]): attacks only while the team is not outnumbered, and
    /// no container holder behind late. The gather is `raid_regroup`, the commit `commit.hold_started`. Not `team_plan`: no
    /// play is weighed up. Off: attacks at any strength, the holder at any score.
    pub comeback: Option<Comeback>,
    /// [fix-team push] A team behind on points pushes: its attackers' gates count both sides at the target ([`PushRule`]).
    /// Off: the gates count the defenders alone (the sneak raid into a thin guard), whatever the score.
    pub push: Option<PushRule>,
}

/// [fix-team 4] The comeback's rules (Days Gone's squad confidence, Killzone 3's decimated attack reported up). The confidence
/// is local to each attack (`team::local_confidence`): the team's players on or near it (within `group_m` of the bot or of a
/// mate attacking the same container), with the team's kills there, against the enemies the team knows by its own senses
/// there (within `enemy_m` of the container or of a raider's straight way to it), with the team's losses there; kills and
/// losses fade with `fade_s`. Not the team-wide alive count, which moves with every death and respawn anywhere.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Comeback {
    /// No new attack on the enemy's container (raid, sneak, late denial) while its local confidence is under this: 1,
    /// outnumbered there. A start value: Days Gone presses from "confident" and falls back below "neutral", and no source
    /// gives a number.
    pub start_confidence: f32,
    /// A running attack is let go only under this: 0.67, its group decimated or the target held by clearly more known enemies
    /// (Killzone 3's squads report a decimated attack). A start value. Between the two a started attack goes on.
    pub drop_confidence: f32,
    /// A kill or a loss at the attack counts `exp(-age / fade_s)`, s: 20, a start value (Days Gone's outcomes that fade).
    pub fade_s: f32,
    /// The team's players within this of the bot or of a mate attacking the same container are on the attack, m: 25, a start
    /// value.
    pub group_m: f32,
    /// Known enemies, kills and losses within this of the container or of a raider's straight way to it count there, m: 30,
    /// a start value.
    pub enemy_m: f32,
    /// The container holder is not offered from this `behind_late` on: 0.5, where the raid sends its second raider
    /// (`raid.rs` `pair_behind`), so the team that pairs its raids keeps no bot at home.
    pub holder_off_behind_late: f32,
}

impl Default for Comeback {
    fn default() -> Self {
        Self { start_confidence: 1.0, drop_confidence: 0.67, fade_s: 20.0, group_m: 25.0, enemy_m: 30.0, holder_off_behind_late: 0.5 }
    }
}

impl Comeback {
    pub fn check(&self) -> Result<(), String> {
        if !((0.25..=4.0).contains(&self.start_confidence)
            && (0.1..=self.start_confidence).contains(&self.drop_confidence)
            && (0.5..=120.0).contains(&self.fade_s)
            && (5.0..=100.0).contains(&self.group_m)
            && (5.0..=100.0).contains(&self.enemy_m)
            && (0.0..=1.0).contains(&self.holder_off_behind_late))
        {
            return Err("mods.comeback".into());
        }
        Ok(())
    }

    /// What an attack may do at its local `confidence` (`team::local_confidence`).
    pub fn gate(&self, confidence: f32) -> AttackGate {
        if confidence < self.drop_confidence {
            AttackGate::Drop
        } else if confidence < self.start_confidence {
            AttackGate::NoStart
        } else {
            AttackGate::Open
        }
    }
}

/// [fix-team push] A team `behind_by` points or more behind pushes (the owner's local matches of 2026-11-19: "pushing alone in
/// battery matches when they are behind is not enough"; `owner-final3/PUSH-DESIGN.md` P1): the gates of its Raid and Late
/// Denial count the known enemies within 25 m of the target net of the bot's teammates within `group_m` of it, never below 0
/// (the raid's own `EnemiesNearTarget` and its `guarded` test counted the defenders alone, so a group that brought 3-4 of them
/// to the container had its raid scored 0 by the second: all 21 Raid / Late Denial drops in the pushes of those matches were
/// `EnemiesNearTarget` 3-4). The comeback's local-strength gate (`mods.comeback`) still drops an outnumbered attack.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PushRule {
    /// Points behind (the HUD's score, `MatchSignals::score_gap`) from which the team pushes.
    pub behind_by: f32,
    /// A member this near the bot is in its group, metres (the comeback's `group_m`).
    pub group_m: f32,
    /// [fix-team push state, `push.rs`] A push needs at least this many bots, or as many as the defenders known near its
    /// target, whichever is more; it takes one more.
    pub min_group: u8,
    /// The taker is the member nearest the target with health over this (the raid's own `health_above`).
    pub taker_health: f32,
    /// The group commits once this many metres of the taker hold as many escorts as the known defenders, ...
    pub gather_m: f32,
    /// ... or after this long gathering, seconds.
    pub gather_s: f32,
    /// Committed, it ends once the known defenders outnumber the group (within `group_m` of the taker) this long, seconds.
    pub short_s: f32,
    /// After a push, the next one waits this long (the respawns), seconds.
    pub rest_s: f32,
    /// A carrier that lets go this near our container brought it home, metres.
    pub home_m: f32,
    /// [fix-team push, second taker] One escort may take a second battery of the push's target ([`SecondTaker`]). Off: one
    /// taker a push.
    pub second: Option<SecondTaker>,
}

/// [fix-team push, second taker] When an escort of a committed push also takes a battery: the target holds another (their
/// container two or more, or a second lying battery within 25 m of it) and the second carrier's chance of getting away
/// (`push::Escape::chance`) is at least `escape_min` (the owner, 2026-11-19: the escape alone decides).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SecondTaker {
    /// The chance at least this: the escorts left at least two for each who can stop the carrier (2/3; 0.66 for the float's
    /// rounding). Measured on the 51 carries of the owner's 3 matches of 2026-11-19: scored 0.66 or more, 26 of 36 came home;
    /// under it, 5 of 15 (under 0.5, 1 of 8).
    pub escape_min: f32,
}

impl Default for SecondTaker {
    fn default() -> Self {
        Self { escape_min: 0.66 }
    }
}

impl Default for PushRule {
    fn default() -> Self {
        Self {
            behind_by: 1.0,
            group_m: 25.0,
            min_group: 3,
            taker_health: 0.5,
            gather_m: 15.0,
            gather_s: 20.0,
            short_s: 8.0,
            rest_s: 15.0,
            home_m: 6.0,
            second: Some(SecondTaker::default()),
        }
    }
}

impl PushRule {
    /// Late-clock threshold (s) below which trailing push `rest_s` and `gather_s` compress smoothly.
    pub const LATE_URGENCY_S: f32 = 120.0;
    /// Late-clock threshold (s) inside which trailing `min_group` relaxes `3 -> 2`.
    pub const LATE_MIN_GROUP_S: f32 = 90.0;
    /// Compressed late-clock floor for `rest_s`, seconds.
    pub const LATE_REST_MIN_S: f32 = 5.0;
    /// Compressed late-clock floor for `gather_s`, seconds.
    pub const LATE_GATHER_MIN_S: f32 = 10.0;
    /// Fair HUD dead-enemy share (`MatchSignals::enemies_dead`, 3+ enemies on respawn) that cuts
    /// remaining `Push::Resting` cooldown in half while trailing.
    pub const WIPE_DEAD_SHARE: f32 = 0.35;
    /// Cooldown multiplier applied to `Push::Resting` during an enemy wipe window.
    pub const WIPE_REST_FACTOR: f32 = 0.5;

    pub fn check(&self) -> Result<(), String> {
        let ok = self.behind_by > 0.0
            && (5.0..=100.0).contains(&self.group_m)
            && (2..=10).contains(&self.min_group)
            && (0.0..1.0).contains(&self.taker_health)
            && (2.0..=60.0).contains(&self.gather_m)
            && (1.0..=120.0).contains(&self.gather_s)
            && (1.0..=60.0).contains(&self.short_s)
            && (0.0..=120.0).contains(&self.rest_s)
            && (1.0..=20.0).contains(&self.home_m)
            && self.second.is_none_or(|s| (0.0..=1.0).contains(&s.escape_min));
        if !ok {
            return Err("mods.push".into());
        }
        Ok(())
    }

    /// Whether a team `score_gap` points ahead (negative: behind) pushes.
    pub fn behind(&self, score_gap: f32) -> bool {
        score_gap <= -self.behind_by
    }

    /// Smooth `[0, 1]` late-clock urgency while trailing inside [`Self::LATE_URGENCY_S`].
    fn late_urgency(behind: bool, time_left_s: f32) -> f32 {
        if !behind || time_left_s >= Self::LATE_URGENCY_S {
            0.0
        } else {
            ((Self::LATE_URGENCY_S - time_left_s) / Self::LATE_URGENCY_S).clamp(0.0, 1.0)
        }
    }

    /// Effective rest cooldown, seconds: smoothly compresses `rest_s` (`15 -> 5 s`) when trailing
    /// with under 120 s left.
    pub fn effective_rest_s(&self, behind: bool, time_left_s: f32) -> f32 {
        let u = Self::late_urgency(behind, time_left_s);
        let floor = self.rest_s.min(Self::LATE_REST_MIN_S);
        self.rest_s - (self.rest_s - floor) * u
    }

    /// Effective gather timeout, seconds: smoothly compresses `gather_s` (`20 -> 10 s`) when
    /// trailing with under 120 s left.
    pub fn effective_gather_s(&self, behind: bool, time_left_s: f32) -> f32 {
        let u = Self::late_urgency(behind, time_left_s);
        let floor = self.gather_s.min(Self::LATE_GATHER_MIN_S);
        self.gather_s - (self.gather_s - floor) * u
    }

    /// Effective minimum group size: drops `3 -> 2` while trailing inside the final 90 s.
    pub fn effective_min_group(&self, behind: bool, time_left_s: f32) -> u8 {
        if behind && time_left_s <= Self::LATE_MIN_GROUP_S {
            self.min_group.min(2)
        } else {
            self.min_group
        }
    }

    /// Whether the fair match HUD shows an enemy wipe window (`enemies_dead_share >= 0.35`) while
    /// trailing.
    pub fn wipe_window(&self, behind: bool, enemies_dead_share: f32) -> bool {
        behind && enemies_dead_share >= Self::WIPE_DEAD_SHARE
    }
}

/// [fix-team 4] What a team's attacks on the enemy's container may do at its confidence ([`Comeback::gate`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttackGate {
    /// Started and kept.
    Open,
    /// None started; a running one goes on.
    NoStart,
    /// None at all: a running one is let go.
    Drop,
}

/// [A296 item 5] Regroup before a raid: a raider first within `stage_m` of their container, with a teammate alive within
/// `call_m` of it and none within `mate_m`, stops there (crouched, looking at the container) up to `wait_s` for one to come
/// within `mate_m`, then goes in. A lone raider, or one with a mate already by him, goes in at once. With `call` a team behind
/// (`behind_open.by`, else one point) offers the raid's second slot, so a mate is sent to the same container: the first build's
/// stops rarely saw one come (#1236: 4-7 stops a log, almost none joined).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RaidRegroup {
    pub stage_m: f32,
    pub call_m: f32,
    pub mate_m: f32,
    pub wait_s: f32,
    pub call: bool,
}

impl Default for RaidRegroup {
    fn default() -> Self {
        // GUESS, by bench: out of the container's 25 m guard ring with room; a mate in sight and in reach of a trade.
        Self { stage_m: 40.0, call_m: 50.0, mate_m: 12.0, wait_s: 10.0, call: true }
    }
}

/// [fix-team] The raid's approach by a threat map of what the team knows (Mark's modular influence maps; Killzone 3's
/// squads path round danger and gather before an attack): the side's human routes that pass within `route_near_m` of the
/// container, else `bearings` points round it at `stage_m`, each priced by its length plus `risk_m` times its risk: per
/// `sample_m` of the way, the known enemies within `enemy_m` (fading over `known_s`), the team's recent deaths within
/// `death_m`, and the enemy humans' recent lanes within `lane_m`. Every number a start value for the bench, none measured.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RaidApproach {
    pub route_near_m: f32,
    pub bearings: u8,
    pub stage_m: f32,
    pub sample_m: f32,
    pub enemy_m: f32,
    pub known_s: f32,
    pub death_m: f32,
    pub lane_m: f32,
    /// Metres of way one metre in full risk is worth.
    pub risk_m: f32,
}

impl Default for RaidApproach {
    fn default() -> Self {
        Self {
            route_near_m: 60.0,
            bearings: 8,
            stage_m: 40.0,
            sample_m: 5.0,
            enemy_m: 30.0,
            known_s: 20.0,
            death_m: 20.0,
            lane_m: 12.0,
            risk_m: 3.0,
        }
    }
}

/// [fix-team raid re-plan] The approach priced again on the way in (Killzone 3's bots rerun their planner at a fixed rate and
/// take only a better plan; its squads path on an influence map of bots and deaths; Mark's tactical maps are fresh at 0.5-2 s;
/// Halo 2's running choice keeps a bonus over the others). Every `every_s` the remaining approach and every approach from where
/// the bot is now are priced alike (`raid::price`); another is taken when it costs at most `1 - margin` of the remaining one.
/// An enemy newly sensed within `raid_approach.enemy_m` of the remaining way, or a team death within its `death_m`, since the
/// last pricing makes the pricing due at once and drops the margin (any cheaper approach). No switch within `lock_m` of the
/// gather point. Start values from the sources' ranges, none measured.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RaidReplan {
    pub every_s: f32,
    pub margin: f32,
    pub lock_m: f32,
}

impl Default for RaidReplan {
    fn default() -> Self {
        Self { every_s: 2.0, margin: 0.25, lock_m: 15.0 }
    }
}

impl RaidReplan {
    pub fn check(&self) -> Result<(), String> {
        if !(self.every_s > 0.0 && (0.0..1.0).contains(&self.margin) && self.lock_m >= 0.0) {
            return Err("mods.raid_replan".into());
        }
        Ok(())
    }
}

impl RaidApproach {
    pub fn check(&self) -> Result<(), String> {
        let positive = [self.route_near_m, self.stage_m, self.sample_m, self.enemy_m, self.known_s, self.death_m, self.lane_m];
        if !(positive.iter().all(|&v| v > 0.0) && (2..=32).contains(&self.bearings) && (0.0..=50.0).contains(&self.risk_m)) {
            return Err("mods.raid_approach".into());
        }
        Ok(())
    }
}

impl RaidRegroup {
    pub fn check(&self) -> Result<(), String> {
        if !(self.stage_m > 25.0 && self.call_m >= self.mate_m && self.mate_m > 0.0 && self.wait_s >= 0.0 && self.wait_s <= 30.0) {
            return Err("mods.raid_regroup".into());
        }
        Ok(())
    }
}

impl Default for ModTuning {
    fn default() -> Self {
        use super::super::curve::{Curve, Input};
        Self {
            aggression_gap: Consideration::new(
                Input::ScoreGap,
                -3.0,
                3.0,
                Curve::Logistic { k: 8.0, mid: 0.4 },
            )
            .inverted(),
            aggression_time: Consideration::new(
                Input::TimeLeft,
                0.0,
                900.0,
                Curve::Poly { k: 0.5 },
            )
            .inverted(),
            risk_alive: Consideration::new(Input::EnemiesDead, 0.0, 1.0, Curve::Linear),
            urgency_time: Consideration::new(Input::TimeLeft, 0.0, 600.0, Curve::Poly { k: 2.0 })
                .inverted(),
            smoothing: 0.2,
            min: 0.1,
            max: 1.0,
            raid_regroup: Some(RaidRegroup::default()),
            raid_approach: Some(RaidApproach::default()),
            raid_replan: Some(RaidReplan::default()),
            comeback: Some(Comeback::default()),
            push: Some(PushRule::default()),
        }
    }
}

/// #25b, the owner's remembered sniper (2026-10-30 quiz: "Yes, 2 minutes"): a sniper the team senses (seen, heard or told)
/// is a threat spot with lanes all round him (`threat::ThreatSpots::sniper_sensed`), held `memory_s` after the last sense
/// by the spots' decay, at the place he was last sensed (never his live one; `threat::area_m` says how far he may be from
/// it by then), let go at his death or a teammate's clear look. The routes keep out of his lanes like any held spot's, and
/// the objective plays (Collect, Escort, Intercept, not a carrier going home) weigh a way through them: a cost, never a
/// block.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SniperMemory {
    /// How long a sensed sniper's spot is held after the last sense, s: the human snipers' area stays as dangerous for
    /// 120 s and more after a kill (kill share per crossing within 20 m of an earlier kill spot 7-10 % in every bin up to
    /// 120 s, `human25/reveal_decay.txt`, 145 live recordings of 12+ players). LIKELY.
    pub memory_s: f32,
    /// An objective play's score falls by this share for each 10 m of the straight way to its target that lies in the
    /// sniper spots' lanes. GUESS.
    pub way_cut_per_10m: Share,
    /// ... but to no less than this share of it (a cost, never a block: humans do not avoid a revealed sniper's lane,
    /// `human25`). GUESS.
    pub way_floor: Share,
    /// The routes (the detours, A3's replans) keep out of the sensed snipers' lanes, as of a held spot of kills
    /// (`threat::Covered`). Off: they keep out of kill spots alone.
    pub routes: bool,
    /// K1: a walking bot in a sensed sniper's lanes runs (`threat.sprint`), as in a kill spot's. Off: kill spots alone.
    pub sprint: bool,
    /// A smoke across a sensed sniper's lanes (`smoke.cross_lane`), as across a kill spot's. Off: kill spots alone.
    pub smoke: bool,
}

impl Default for SniperMemory {
    fn default() -> Self {
        Self { memory_s: 120.0, way_cut_per_10m: Share::of(0.1), way_floor: Share::of(0.5), routes: true, sprint: true, smoke: true }
    }
}

impl SniperMemory {
    /// An objective play's share of its score for `exposed_m` of its way in the lanes.
    pub fn way_weight(&self, exposed_m: f32) -> f32 {
        (1.0 - self.way_cut_per_10m.get() * exposed_m.max(0.0) / 10.0).max(self.way_floor.get())
    }
}

/// design-p1c §3 "no feeding" (`concede.rs`): the team's tries on a shooter's area are remembered per area, and after
/// `fails` failed ones the area is conceded for `concede_s` (no job or Breach on it, the plays aimed into it refused or,
/// the objective's, weighed down; the routes keep their cost). A retry must differ from the last try by kind, by
/// `retry_deg` of approach, or by `retry_s`. The numbers are from the live recordings (`fx-threat-obj-human-note.md`):
/// a human team's next man into a camper's lane comes a median 12 s after a death (p75 32 s), its next death to him a
/// median 29 s after it; the old bots went in after 4 s and died again after 5.5 s.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Concede {
    /// Counted failures (a role holder down, a death at the spot nobody traded) that concede the area. design-p1c §3.
    pub fails: u8,
    /// How long a conceded area stays conceded, s: past the p90 of a camper's stay after a kill against the old bots
    /// (51-62 s); 86 % of humans' re-entries come by 60 s. LIKELY.
    pub concede_s: f32,
    /// A retry this many degrees or more off the last try's approach differs from it: out of the old +-20 deg lane. GUESS.
    pub retry_deg: f32,
    /// A retry this long after the last try differs from it, s: humans' re-entry p75 32 s, next death median 29 s. LIKELY.
    pub retry_s: f32,
    /// An objective play aimed into a conceded area: its score times this, so another objective goes first; never 0
    /// (design-p1c item 13: a conceded spot over the only battery does not stall the objective). GUESS.
    pub objective_weight: f32,
    /// A shooter's death keeps the tries on his areas for a while ([`KeepAfterDeath`]); none: his death opens them.
    pub keep_after_death: Option<KeepAfterDeath>,
}

impl Default for Concede {
    fn default() -> Self {
        Self {
            fails: 2,
            concede_s: 60.0,
            retry_deg: 45.0,
            retry_s: 30.0,
            objective_weight: 0.5,
            keep_after_death: Some(KeepAfterDeath::default()),
        }
    }
}

/// No feeding, look 2 (`concede::SpotState::Down`): a camper killed at his spot comes back to it. Live, within 180 s of
/// his death he is back within 10 m in 69 % of the PvB runs (median 41 s, p75 66 s; humans' matches 59 %, 48 s, p75 89 s)
/// and kills from it again in 53 % (`traces-20261028/fx-threat-obj-same-spot-note.md`). His death keeps the team's tries
/// on his areas for `keep_s`: anything is offered while he is down, and they are taken up when the team senses him back in
/// one or a try fails on it again.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct KeepAfterDeath {
    /// How long, s: Valve's nav-area danger, "one kill == 1.0, which we will forget about in two minutes"; covers the p75
    /// of his return. LIKELY.
    pub keep_s: f32,
}

impl Default for KeepAfterDeath {
    fn default() -> Self {
        Self { keep_s: 120.0 }
    }
}

impl KeepAfterDeath {
    /// [`Self::keep_s`] in ms.
    pub fn keep_ms(&self) -> u32 {
        (self.keep_s.max(0.0) * 1000.0) as u32
    }
}

impl Concede {
    /// The rules, parsed once (`concede::ConcedeRules`).
    pub fn rules(&self) -> crate::v026g::bots::concede::ConcedeRules {
        crate::v026g::bots::concede::ConcedeRules {
            fails: self.fails.max(1),
            concede_ms: (self.concede_s.max(0.0) * 1000.0) as u32,
            retry_deg: self.retry_deg.clamp(0.0, 180.0),
            retry_ms: (self.retry_s.max(0.0) * 1000.0) as u32,
            keep_ms: self.keep_after_death.map(|k| k.keep_ms()),
        }
    }

    /// [`Self::objective_weight`] kept in (0, 1]: an objective play is weighed, never refused.
    pub fn objective_weight(&self) -> f32 {
        self.objective_weight.clamp(0.01, 1.0)
    }
}

/// design-p1c §1, items 13, 14, 16, 18 (`breach.rs`): when a held spot's Flank failed or found no flank spot, two crossers
/// gather out of his lanes and out of his sight, go on one tick to two cover points that see his spot from two bearings out
/// of his lanes, and the second trades the first; a pinner holds him meanwhile when one is free. The numbers are the live
/// humans' (`fx-gear-breach-human-note.md`: 478 campers ended by the victims' team in 402 recordings of 12+ players; counts
/// PROVEN, timings LIKELY to the worlds' 5 s).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Breach {
    /// The crossers wait for each other this long at most after the longer walk to the gather points at the walk cap, s:
    /// the camper's median life after his last kill (8 s); a group not there by then fails (`GatherTimedOut`), it does not
    /// trickle.
    pub gather_s: f32,
    /// A crosser walks this far to its gather point at most, m; a farther mate is no crosser. Humans' comers stood within
    /// 35 m of his spot at his death and made their last 8 m inside the 30 s before (the note's comer rule); the first
    /// bench's crossers walked 13-127 m (median ~55) and half the Breaches lost one on the way. GUESS from that window.
    pub walk_max_m: f32,
    /// The walk from the gather points to the cover points, s at most (half of the humans' 2+ comers go within 5 s of
    /// each other).
    pub go_s: f32,
    /// At the cover points the job holds this long for him, s, then ends (`Time`). GUESS.
    pub hold_s: f32,
    /// A crosser's death is traded when he dies within this, s (humans' median 4 s, the stat tools' 5 s window).
    pub trade_s: f32,
    /// The two cover points lie this far apart, m at least and at most (humans' nearest pair at his death: P25 7 m,
    /// median 12 m).
    pub apart_min_m: f32,
    pub apart_max_m: f32,
    /// Seen from his spot, the cover points' bearings differ by this at least, degrees (84 % of humans' pushes came from
    /// two or more 45-degree sectors, median spread 68 degrees).
    pub bearing_min_deg: f32,
    /// The cover points lie this far from his spot, m (the killer of a camper stood P25 9.6 / median 18.7 m off).
    pub cover_min_m: f32,
    pub cover_max_m: f32,
    /// A gather point lies this far from its cover point, m, out of his lanes and out of his sight. GUESS.
    pub gather_min_m: f32,
    pub gather_max_m: f32,
}

impl Default for Breach {
    fn default() -> Self {
        Self {
            gather_s: 8.0,
            walk_max_m: 40.0,
            go_s: 6.0,
            hold_s: 10.0,
            trade_s: 5.0,
            apart_min_m: 6.0,
            apart_max_m: 12.0,
            bearing_min_deg: 30.0,
            cover_min_m: 8.0,
            cover_max_m: 22.0,
            gather_min_m: 5.0,
            gather_max_m: 15.0,
        }
    }
}

impl Breach {
    /// The rules, parsed once (`breach::BreachRules`).
    pub fn rules(&self) -> crate::v026g::bots::breach::BreachRules {
        let ms = |s: f32| (s.max(0.0) * 1000.0) as u32;
        let band = |lo: f32, hi: f32| (lo.max(0.0), hi.max(lo.max(0.0)));
        crate::v026g::bots::breach::BreachRules {
            gather_ms: ms(self.gather_s),
            walk_max_m: self.walk_max_m.max(0.0),
            go_ms: ms(self.go_s),
            hold_ms: ms(self.hold_s),
            trade_ms: ms(self.trade_s),
            apart_m: band(self.apart_min_m, self.apart_max_m),
            bearing_min_deg: self.bearing_min_deg.clamp(0.0, 180.0),
            cover_m: band(self.cover_min_m, self.cover_max_m),
            gather_m: band(self.gather_min_m, self.gather_max_m),
        }
    }
}

/// The gang-up cap (PR C item 20, `team::gang_factor`): a play aimed at an enemy that teammates' plays are already
/// aimed at is scored lower when the commander hands the plays out, so the third bot takes its next best. The trade
/// partner never counts and the first `free` mates are free (a pair on one enemy stays); the next ones pile.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GangUp {
    /// This many teammates (the partner not counted) aimed at an enemy are free. GUESS.
    pub free: u32,
    /// The play's score falls by this share for each teammate past `free`. GUESS.
    pub step: Share,
    /// ... but to no less than this share of its score. GUESS.
    pub floor: Share,
}

impl Default for GangUp {
    fn default() -> Self {
        Self { free: 1, step: Share::of(0.5), floor: Share::of(0.25) }
    }
}

/// [`GangUp`] parsed once for the commander.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GangRule {
    pub free: u32,
    pub step: f32,
    pub floor: f32,
}

/// The team's threat spots (K1, `threat.rs`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ThreatTuning {
    /// The team remembers where a shooter kills from and its routes keep
    /// out of his line (a soft preference); off, none of it runs.
    pub spots: bool,
    /// A bot walking to a goal in a held shooter's lane runs: it crosses
    /// fast when there is no good way round, and keeps its task.
    pub sprint: bool,
    /// A route through a lane gets a local detour round it where there is a
    /// short one (the search is capped, `search_floors`).
    pub detour: bool,
    /// Floors of a poll's search budget one search round the covered
    /// regions may take (the poll's is `ThinkTuning::search_floors_per_poll`).
    pub search_floors: u32,
    /// A2 (`an-anticamper.md` §3b): the way round a lane is planned on the
    /// whole route, the regions' search costing a covered region's walk
    /// `lane_cost` times more, and the floors searched inside that corridor
    /// (off: a local detour round the first lane with the lane shut, which
    /// ran out of floors in 79-81 % of exposed routes in the bench).
    pub whole_route: bool,
    /// What a metre walked in a covered region costs more than a plain one
    /// (the whole-route search): 3 makes a lane metre cost 4. GUESS, the order
    /// of Killzone's links under fire and Valve's danger cost; the length cap
    /// (`stuck::worth_round`) bounds what any detour may add.
    pub lane_cost: f32,
    /// Floors the whole-route search round the lanes may expand, its own
    /// (not what the poll's other searches left; taken off the poll's after).
    /// The local detour's `search_floors` (3,000) was sized for a stretch of
    /// 30-40 m; the whole route is 100-200 m on a 0.25 m grid. Default a
    /// poll's budget (`SEARCH_FLOORS_PER_POLL`): it runs only on an exposed
    /// route, 1-5 % of the routes planned; the bench's poll tail decides.
    pub whole_route_floors: u32,
    /// A2's fine pass: inside the costed corridor's room the floors are
    /// searched with the same cost (a covered floor's link costs
    /// `1 + lane_cost` times its length, the route's ends free; Detour's area
    /// costs), not with the covered floors shut (off: shut, the room's
    /// uncovered regions only, `RouteFilter::keeping_to`).
    pub lane_weighted: bool,
    /// A4: a held spot casts its lanes again when a kill comes from a
    /// bearing outside every lane cast (or the reach grows, or its centre
    /// moves), keeping the old cover until the new cast ends (off: cast
    /// again only when the reach grows, covering nothing meanwhile).
    pub recast: bool,
    /// §8.4: a spot is the shooter's area, kills within `threat::AREA_M`
    /// merged and its centre their middle, and he is on it while sensed in
    /// it (off: the first kill's point and `threat::MERGE_M`).
    pub area: bool,
    /// K2: a held spot starts a team job: a flanker (Flank from the side
    /// off his death lanes) and a pinner (Crossfire at the edge of his
    /// reach, out of his lanes); the crouch-and-aim gate stays a second
    /// trigger of Flank.
    pub job: bool,
    /// The job's plays compete in the objective band (off: the fight band,
    /// where any objective cuts them, RC3).
    pub job_objective: bool,
    /// A job play's score: the team gave the role, so it is scored by the
    /// role (this, times the play's health gate), not by the bot's
    /// personality, push or cooldown, which kept 80 of 129 roles from being
    /// taken (p1-bench, 2026-10-29). GUESS: 0.7, about a battery take next
    /// to the bot (Collect 0.54-0.66 by Vector Laboratory's battery 0).
    pub job_score: f32,
    /// A job opens only on a spot with this many kills or more (K2): a hold.
    /// One kill and a sighting already hold a spot for the routes (K1), and
    /// a job on each of those sent bots to every fight: a job began a median
    /// 0.6 s after its spot was made and ended 10 s later, unheld (1,273 of
    /// 1,457 jobs, 30 a match), with flips +38 %, U-turns +22 % and floors
    /// +27 % (p1-bench 5504b7a4). PROVEN: a hold is a run of 2+ kills
    /// within 10 m in one life (`an-anticamper.md` §8.4, 8,474 live holds).
    pub job_kills: u32,
    /// K1: a held spot's lanes are cast by the team's bullets (#705's cover
    /// rule, `threat::FireEyes`): a crate, a car or a thin wall the bullets
    /// pierce does not hide a lane (off: by sight, as it was).
    pub lanes_pierce: bool,
    /// K3: Trade does not go to a partner's death in a held spot's lanes.
    pub trade_out_of_lines: bool,
    /// [threat.clear_by_look] A held spot (and a held battery's man's spot, `take.clear_first`) is seen empty only by a
    /// teammate who faces it, within the bots' own sight cone (`sense.view_deg` about his yaw, `sense::in_view`), with a
    /// clear line (`threat::seen_empty_now`): a player facing away sees nothing there. Off: any teammate within
    /// `CLEAR_LINE_M` with a clear line sees it, whichever way he faces, as it was.
    pub clear_by_look: bool,
    /// [A396] A trade is walked to only where the bot can reach the killer: the death within `plays::trade::TRADE_REACH_M`
    /// (25 m, the A396 finding's cut) by the straight ground distance, as the finding measured it; from
    /// farther it goes to a spot that sees his known place (the trade cover's rules: `trade_cover`, else
    /// [`GroupUp::default`]; no such spot: it holds where it is, its view on him), and with the killer not known it does
    /// not trade. 120 of 243 trades started over 25 m away and 2 of them reached the killer (A396). Off: as before.
    pub trade_reach: bool,
    /// [fix-team 3] A mate's fight is answered in every mode: the commander gives
    /// each fight (a teammate whose reflex holds a target) the nearest free bot within `answer_m` not holding an angle
    /// and not on an objective or alarm play, and play 21's cover takes it to a spot round the mate with a line
    /// on the mate's enemy from a second bearing, its view on him (the shared target), in the fight band.
    /// `None`: off, the trade after the mate's death only (16 local matches at 9694ea576: at 73 % of the human's kills no
    /// other enemy bot fired at or hit him; 67 % of a victim's mates within 15 m had no line to him in the 3 s before;
    /// `LOSING-TEAM-ROOT-CAUSE.md` L6).
    pub support: Option<GroupUp>,
    /// [fix-team, multi-attacker support] With `support`, every enemy attacking a mate is a fight of its own, each answered by
    /// its own helper ([`SupportAttackers`], `group::attackers`). `None`: the mate's reflex target only, one helper.
    pub support_attackers: Option<SupportAttackers>,
    /// K3: PairUp does not join a teammate standing in a held spot's lanes,
    /// and its join and wait spots are out of the top player's sight and the
    /// held lanes (F3).
    pub pair_up_hidden: bool,
    /// K3's other half (`an-anticamper.md` §4.1): a Crossfire spot is never
    /// in a held spot's lanes.
    pub crossfire_out_of_lines: bool,
    /// K1: the floors the whole-route search spends past its grant
    /// (`whole_route_floors` is its own) are booked to the poll, so the
    /// searches after it wait and the poll's cap holds (off: taken off the
    /// grant only, the rest unbooked; verify-703 should-fix 1).
    pub whole_route_booked: bool,
    /// K2: a job opens only when a role of it can be given at once, so a
    /// spot no free bot can take keeps no slot nor its shooter's one job
    /// (off: opened, then dropped at the tick's end, holding the slot that
    /// tick, every tick; verify-703 should-fix 2).
    pub job_open_staffed: bool,
    /// [A391] A job role whose play its bot was asked for and not offered (no spot, set aside, dry, low health) is let go
    /// at once, not after `threat::JOB_START_MS`, so it goes to a mate that can take it (`threat::Mate::offer`). Off: the
    /// window alone.
    pub job_role_offer: bool,
    /// [A391] New jobs try the held spots with the most kills first, so a shooter's job opens on his strongest spot and falls
    /// back to the next when that one rests or cannot be staffed (`threat::opening_order`). Off: in the held spots' order.
    pub job_strongest_first: bool,
    /// [fix-team 1] A job role goes only to a mate that has a spot for it now (the role play's own test, asked of each free mate
    /// nearest first; `threat::JobTeam::spot`); a held spot none of whose free mates in reach has one reports it and rests
    /// (`threat::JobEvent::NoSpot`). Off: the nearest free mate, whose role then fails as "no spot" one poll later and goes
    /// to the next (owner-16, 16 matches at 9694ea576: 719 of 750 roles on the human's spots were dropped so, 0.5 s after
    /// they were given; `LOSING-TEAM-ROOT-CAUSE.md` L3).
    pub job_role_needs_spot: bool,
    /// K2: a Crossfire finds its job's held line by the spot's id, its
    /// `TargetRef::ThreatSpot` (off: by the choke's point, so a plain
    /// Crossfire on an enemy's last place that is a held spot's centre was
    /// taken for the job's pin; verify-703 should-fix 5).
    pub job_line_by_id: bool,
    /// [fix-team D5] A job's flank and pin spot queries take, for a probe with no floor at the held spot's height (the grid's
    /// window: 1.5 m under to 2 m over it), the floor of the probe's column nearest that height within `JOB_LEVELS_M` (8 m)
    /// (`SpotQuery::column_m`). Round 135 real held spots of the 16 own-play matches (Opus's D5 `none_sampled` lines), the
    /// job flank query on Rudnya came back empty 57 times in 96, 51.5 % of its samples lost to that window, every one with a
    /// floor within 8 m in its column (the probe `tests/job_spot_stages.rs`). Off: the window alone.
    pub job_spot_column: bool,
    /// PR C item 20: the gang-up cap on the plays aimed at one enemy (the commander's assignment). `None` (off): the
    /// plays are handed out as before. On by default.
    pub gang_up: Option<GangUp>,
    /// #25b: a sensed sniper's spot remembered for about two minutes as his area ([`SniperMemory`]).
    /// ON by default (the coordinator's rule, 2026-10-31: TDM's deaths to snipers settled, no
    /// cost in batteries or by the stand-in sniper; by side, memory with all its consumers vs off): TDM deaths to snipers
    /// -6 % (120 pairs, z -2.4; score +3.0 % z +2.0 on the 84 fresh), batteries score +0.2 % (120 pairs, z +0.2), the
    /// stand-in cell -0.4 % (384 pairs over both camper placements and two seed sets). An earlier -1.6 % on one seed set
    /// did not replicate. Its detours (+46-59 %) pass known enemies no more than the ways they replace, and die no more.
    pub sniper_memory: Option<SniperMemory>,
    /// design-p1c §3 "no feeding" and items 11, 15 ([`Concede`], `concede.rs`): a team's failed tries on a shooter's area
    /// counted per area; after enough, the area is conceded for a while; a retry must differ from the last. ON by default:
    /// an objective play aimed into a
    /// conceded area, or like the last failed try there (the same lane within 30 s of a mate's death), is weighed down,
    /// never refused. By side against the live-like camper (`camper-cell-live.env`, 256 pairs, 512 matches): collectors
    /// dying with their battery in a held lane of their team 198 vs 263 (-24.7 %, paired z -2.65),
    /// deliveries 853 vs 856, score -0.1 % (z -0.2), no guard flagged, stood with a goal and
    /// no route +4.7 % (z +1.5); the camper's kills 364 vs 368 (z -0.23).
    pub concede: Option<Concede>,
    /// design-p1c §1, items 13, 14, 16, 18 ([`Breach`], `breach.rs`): the group push on a held spot whose Flank failed or
    /// found no flank spot. ON by default since A391 (its by-side bench, A252, found no harm: the camper's kills a life
    /// 1.31 vs 1.27, z +0.13; whole-match kill share z -0.11; it was nearly dormant). `None`: off.
    pub breach: Option<Breach>,
    /// [A391] A held spot with `job_kills` kills or more whose lanes cover one of the team's own spawn points (the way out of
    /// its spawn: the two 9-kill farms of the A391 ground lay 38-43 m from the spawn they shot into) is due a Breach at once,
    /// not only after a failed Flank; at the go the first crosser with a frag throws first at the spot (A170's held-spot
    /// throw, its roll not paced). Only with `breach` on. Off: as before.
    pub spawn_exit_breach: bool,
    /// `threat.spot_follows_m` [A320 F7]: a kill spot whose shooter the team senses afresh (its own senses and callouts,
    /// `Track::own`) farther than this from it moves to him: its place and kept kills' place become his, its lanes are cast
    /// again (as a sensed sniper's spot follows him). Off: a kill spot stays where he killed from, held by its kills' strength
    /// after he moved (B3f14: sensed 3-5 m from his true place, the held spot 40-50 m behind him, the job re-cued to it).
    pub spot_follows_m: Option<f32>,
    /// `threat.lane_goal_weight` [A342a]: a Collect, Raid, LateDenial, HoldExit, Cut or Crossfire whose goal lies in a cued
    /// held spot's lanes (`job_kills` kills or more; `HeldLine::covers`) is scored times this from the cue, not after two
    /// failed tries (fx-review A342 §4: 11 of the owner's 22 after-cue victims had their post or objective in his lanes, 3 more
    /// a fight place there). A Crossfire on the camper himself is A342b's. None: as before.
    pub lane_goal_weight: Option<f32>,
    /// `threat.no_lone_m` [A342b]: a new PairUp, Crossfire, Trade or Flank aimed at a cued camper or into his lanes starts
    /// only with a teammate who is no more than this farther from its goal than the bot (one who arrives within ~2 s); else
    /// it is not offered and the bot holds (A342 §4: 8 of 22 went in one at a time). A running play is not touched. None: as
    /// before.
    pub no_lone_m: Option<f32>,
    /// `threat.cue_merge_m` [A342d]: a held spot is cued for the jobs (`job_kills`) by the kills of every held spot of its
    /// shooter within this many metres of it (fx-review A342 §5: 5 of 47 after-cue kills had no cue, his kills split into spots
    /// 4 m apart). None: its own kills, as before.
    pub cue_merge_m: Option<f32>,
    /// `threat.replan_on_cue` [A342c]: when a held spot is first cued for the jobs, each of the team's bots looks once at its
    /// route ahead against the team's cover (A3's test: more than `EXPOSED_M` of it exposed) and re-plans it out of his lanes
    /// to the same goal (the owner's rule: change the approach, not the objective). fx-review A342 §5: 30 of 47 after-cue kills
    /// were bots already in his lane when the cue came, who stayed (route costs apply only to a route drawn). A bot holding a post with no route
    /// is not moved. Off: as before.
    pub replan_on_cue: bool,
}

/// How a bot commits to a play it has started (the commander's keep rule,
/// `team.rs`). Every switch is off until a bench turns it on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CommitTuning {
    /// A hold (Crossfire, HoldExit, Cut) still walking to its spot is kept
    /// against any play of its own band, whatever the score; a higher band
    /// (an objective, an alarm) still takes the bot, and so does the play's
    /// own end.
    pub hold_to_arrival: bool,
    /// [A394 (b)] A Collect take within reach of its battery (`hold_near_m`, 3 m), in no enemy's sight (`exposed_m`, the
    /// take's rule for fighting first) and before its first press is kept against every play but a heal or a retreat, of
    /// any band, and while it is no longer a candidate (`team::Commit::Finish`, `collect::finishing`). Off: kept only by its
    /// band and the margin while it is a free candidate; the live recordings had 21 plays replaced within 3 m of their
    /// battery, 20 of those bots killed there, where players finish every take they start (the batteries findings of
    /// 2026-11-14, C2).
    pub finish_take: bool,
    /// [fix-team 2] A started raid, late denial, job or Breach role, cover of a human or Collect run is held: kept against
    /// every play but a named interrupter (a survival play that is the bot's best, or an alarm-band play over a play below
    /// it), while it is a free candidate; the interrupter suspends it, and it is taken back once the interrupter is no longer
    /// kept, if it is still a free candidate (`team::Commit::Held`, `team::Commit::Resumes`). Off: a running play is kept
    /// only by its band and the margin, so any higher band took it (16 local matches at 9694ea576: 58-65 play changes per
    /// 100 alive bot-minutes, 97 % by a higher band or a play dropping out; 1,028 raids, 10 within 10 m of the container;
    /// CoverHuman held a median 6.2 s, 235 of 239 higher-band winners scoring lower; `LOSING-TEAM-ROOT-CAUSE.md` L4).
    pub hold_started: bool,
    /// A running Cut is scored without the crowd at its cut point
    /// (`Input::FriendsNearTarget` taken as 0): the crowd is a reason not to
    /// start a Cut where friends already are, not to leave one the bot is
    /// walking to.
    pub cut_given_crowd: bool,
    /// A Crossfire on an enemy's last known place keeps its choke where it
    /// was when it began, after the bot's memory has forgotten the enemy,
    /// for `crossfire_point_s` at most (the choke is a position; it ended
    /// with the memory's timer).
    pub crossfire_point: bool,
    /// How long that frozen choke stays valid from the play's start, s: the
    /// walk (about 15 s) plus how long players keep covering a spot after
    /// the enemy left their line (live 12+ matches, 144 of them: of the
    /// episodes that cover it at all, median 5 s, P75 9-10 s, P90 15-20 s;
    /// `push-record/scripts/human_cover_lastseen.py`).
    pub crossfire_point_s: f32,
    /// [A192] A Crossfire's other half is a teammate running Crossfire on
    /// the same choke (the commander's, `TeamKnowledge::crossfiring`), at
    /// the point it means to be at; and a running one checks it is apart
    /// only within `sneak_m` of its spot. Off: every teammate within
    /// `partner_m` of the choke, where it stands, every `repick_every_s`
    /// (the bench: 92 of 789 takes ended "no spot apart" on a mate passing by).
    /// And a new Crossfire on a known enemy's last place only when the team's
    /// own senses gave it within 15 s (`fairness::UNSEEN_MS`, the owner's
    /// rule): with spots no longer blocked by passers-by, more offers were
    /// scored on older places (the bench's stale reads +13-15 %, their share
    /// unchanged); a running one keeps its choke (`crossfire_point`).
    /// On with `held_in_pass` (`fresh-a192-20261031T0312`, by side, 96 pairs):
    /// Crossfire arrivals 385 vs 206, kills while holding 67 vs 33, "no spot
    /// apart" ends 9 vs 341, stale enemy reads -62 %, score +3.0 %, delivered
    /// +4.3 %; the drop-one arms put the gain on this switch.
    pub crossfire_apart_mates: bool,
    /// [A192] The commander's slots held by the bots kept on them are
    /// rebuilt as each bot of the pass is given up: a slot freed earlier in
    /// the same pass is free for the rest of it. Off: the held slots are
    /// found once before the pass (a bot that lost its Collect slot took a
    /// filler for one pass, then the Collect back: 35 flips within 3 s).
    /// On with `crossfire_apart_mates` (its bench): those flips 21 vs 38.
    pub held_in_pass: bool,
}

/// [fix-team, multi-attacker support] A mate's attackers: the enemy his reflex fights, the one his last hit came from (the
/// nearest of his own fresh tracks to where the hit put the shooter), and any he saw fire with his aim on him (within
/// `aim.combat.hit_match_deg`), each within the last `window_s`. All from the mate's own senses.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SupportAttackers {
    /// How recent a hit or a shot is, s: Trade's `fresh_s` (3 s, "a death this recent is traded"), a design value.
    pub window_s: super::limits::Positive,
}

impl Default for SupportAttackers {
    fn default() -> Self {
        Self { window_s: super::limits::Positive::of(3.0) }
    }
}

impl ThreatTuning {
    /// The gang-up cap's rule, or none (off).
    pub fn gang_rule(&self) -> Option<GangRule> {
        self.gang_up.map(|g| GangRule { free: g.free, step: g.step.get(), floor: g.floor.get() })
    }
}

impl Default for CommitTuning {
    fn default() -> Self {
        Self {
            hold_to_arrival: true,
            finish_take: true,
            hold_started: true,
            cut_given_crowd: true,
            crossfire_point: true,
            crossfire_point_s: 30.0,
            crossfire_apart_mates: true,
            held_in_pass: true,
        }
    }
}

impl Default for ThreatTuning {
    fn default() -> Self {
        Self {
            spots: true,
            sprint: true,
            detour: true,
            search_floors: 3_000,
            whole_route: true,
            lane_cost: 3.0,
            whole_route_floors: SEARCH_FLOORS_PER_POLL,
            lane_weighted: true,
            recast: true,
            area: true,
            job: true,
            job_objective: true,
            job_score: 0.7,
            job_kills: 2,
            lanes_pierce: true,
            clear_by_look: true,
            trade_out_of_lines: true,
            trade_reach: true,
            support: Some(GroupUp::default()),
            support_attackers: Some(SupportAttackers::default()),
            pair_up_hidden: true,
            crossfire_out_of_lines: true,
            whole_route_booked: true,
            job_open_staffed: true,
            job_role_offer: true,
            job_strongest_first: true,
            job_role_needs_spot: true,
            job_line_by_id: true,
            job_spot_column: true,
            gang_up: Some(GangUp::default()),
            sniper_memory: Some(SniperMemory::default()),
            concede: Some(Concede::default()),
            breach: Some(Breach::default()),
            spawn_exit_breach: true,
            spot_follows_m: None,
            lane_goal_weight: None,
            no_lone_m: None,
            cue_merge_m: None,
            replan_on_cue: false,
        }
    }
}

/// How a poll's route searches are shared out among the match's bots
/// (`search::Searching`): the searches and floors of a poll
/// (`SEARCHES_PER_POLL`, [`ThinkTuning::search_floors_per_poll`]) and the
/// searches left under way (the match's one, or one a team).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SearchQueue {
    /// The poll's searches stay the match's, the bots going in turn by team
    /// (the team that did not get the last search first, each team round
    /// robin from the bot after its last served one); the floors are each
    /// team's by its living bots, a done team's rest lent to the other; each
    /// team has its own search under way, which goes on again at the poll's
    /// end on what both left. One team's long searches cannot starve the
    /// other's bots, and no place comes first.
    #[default]
    Fair,
    /// As it was: one pool and one search under way for the match, by place
    /// order (the first places, team 0 on the bench and the first to join
    /// live, claim first each poll).
    FirstCome,
}

/// The humans' perches in the hold plays (V-S2b, `plays::goals::perch_first`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PerchTuning {
    /// A hold's spot pick may take a perch of the routes table; off, none.
    pub on: bool,
    /// The holds' share of a bot's time, GUESS from the live play mix
    /// (27-63 %): the humans' share of time on perches over this is the
    /// share of the holds' picks that take one.
    pub hold_share: f32,
    /// A multiplier on that share, for the bench to sweep (1: as designed).
    pub p_scale: f32,
    /// The most that share of picks may be.
    pub p_max: f32,
    /// A perch is taken at least this far from the anchor it holds, m, and at
    /// most this far.
    pub min_m: f32,
    pub max_m: f32,
}

impl Default for PerchTuning {
    fn default() -> Self {
        Self { on: true, hold_share: 0.4, p_scale: 1.0, p_max: 0.5, min_m: 10.0, max_m: 45.0 }
    }
}

/// [`ThinkTuning::search_floors_per_poll`] by default: a floor expanded
/// costs about 0.2 µs on a fast desktop core and 0.5 µs on the host's, so
/// a poll searches for at most about 2 ms here and 5 ms there. Measured on
/// six maps, ten seeds each (`docs/notes/player_bots_mapdata.md` §6): the
/// bots play as with no bound, and the worst poll fell from up to 81 ms to
/// 3-10 ms.
pub const SEARCH_FLOORS_PER_POLL: u32 = 10_000;

/// Stepping out of a live grenade (`grenade_threat.rs`, `grenades-record/avoid-design.md`).
///
/// Every number but the switch is a GUESS and a sweep arm: the live matches show no human reaction to a
/// landed grenade at all (mates and enemies leave the radius as often as they do 20 s earlier or later,
/// `docs/notes/grenade_visibility.md`), so no delay can be copied from them; the defaults are the
/// published reaction times (Rabin, Game AI Pro 2 ch. 5: 0.16-0.22 s simple, 0.38 s recognition).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AvoidTuning {
    /// A bot steps out of the blast of every grenade it knows of (below). Off: no bot knows of one, the
    /// list is not read.
    pub grenade_avoid: bool,
    /// The server's live list always reads a server bot's pockets from its profile, as a human's; this decides whether a team
    /// dodges a grenade the list holds from a bot's throw key with its pockets read and empty (the client throws nothing).
    /// Off: the team dodges it as a frag, so mates stepped out of blasts that never came (155 of 204 bot throws in the owner's
    /// matches of 2026-10-28 had empty pockets). A key of a bot whose pockets were not read (the bench's) may throw a frag:
    /// every team dodges it.
    pub bot_pockets: bool,
    /// The server's live list takes a player's pockets from the kit a world says he is in (`players::Supplies::kit`),
    /// not always the profile's first kit: a throw from kit 2 or 3 is then listed. Off: kit 1 whatever a world says,
    /// as before. Read where the profiles are read (`game/driven.rs`), once a match, and **not per team** on purpose: it
    /// decides what the server's one list of grenades holds for every throw of a player (which kit's pockets a human's
    /// key acts on), not what a team's bots do with the list, so two teams would see different lists for the same human
    /// throw, which has no meaning in the game. The match-wide tuning's value is the one used (a one-sided head-to-head
    /// bench leaves it the same on both sides; `bot_pockets` and `grenade_avoid` are the per-team switches).
    pub kit_in_use: bool,
    /// The thrower's teammates know the landing from the launch (the owner's rule, a justified cheat: a
    /// human team can call it, few do); they step out after this long, ms, drawn.
    pub told_ms: (u32, u32),
    /// The other team's bots know of a grenade once it lies on the ground and they hear or see it; they
    /// step out after this long, ms, drawn.
    pub notice_ms: (u32, u32),
    /// An enemy sees a grenade on the ground within this, metres, in its view cone, with a line to it.
    /// The client's draw distance for the 0.05 x 0.10 m model is not known.
    pub see_m: f32,
    /// The view cone of that, degrees (the whole angle).
    pub cone_deg: f32,
    /// An enemy within this of a landing hears the first bounce, metres (the live bounce sound is silent
    /// from 20 m; at 8 m it is 0.07 of full).
    pub hear_m: f32,
    /// A bot is out of the blast this far past its radius, metres.
    pub margin_m: f32,
    /// A bot whose walk would take it into the blast within this, ms, counts as in it.
    pub ahead_ms: u32,
    /// How often a bot that is not stepping looks again at the grenades, ms.
    pub look_ms: u32,
}

impl Default for AvoidTuning {
    fn default() -> Self {
        Self {
            grenade_avoid: true,
            bot_pockets: true,
            kit_in_use: true,
            told_ms: (200, 400),
            notice_ms: (400, 900),
            see_m: 30.0,
            cone_deg: 100.0,
            hear_m: 8.0,
            margin_m: 0.5,
            ahead_ms: 1_000,
            look_ms: 200,
        }
    }
}

/// How often what runs (research B5).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ThinkTuning {
    /// A bot's think (senses, play step), ms: drawn per think.
    pub think_ms: (u32, u32),
    /// The commander's tick, ms.
    pub commander_ms: u32,
    /// Sight rays a poll may cast, all bots together.
    pub rays_per_poll: u32,
    /// Floors a poll's route searches may expand, all bots together, as
    /// Detour's crowd shares its path queue's iterations: a search that
    /// runs past them goes on at the next polls (`Bots::poll`).
    pub search_floors_per_poll: u32,
    /// How the poll's route searches are shared out ([`SearchQueue`]):
    /// fairly by team (the default), or first come by place, as it was.
    pub search_queue: SearchQueue,
    /// A trace line at least this often per bot, ms.
    pub trace_every_ms: u32,
    /// A bot that gave up the tries to leave its pocket (`escape::Trapped::gave_up`)
    /// asks no search and takes no goal outside the pocket (`Ctx::reachable`,
    /// `drive`): it is the escape's, and `stuck::SelfKill`'s at the end. Off: it asks again for every goal the plays give it, every
    /// 0.5 s, as it did.
    pub shut_in_gate: bool,
    /// [A362] A bot's new life wakes its team's commander at once (as an ended play does, `think.rs`): the life starts with no
    /// play (`Bot::new_life`), and its first goal comes from the commander's choice. Off: the life waits for the commander's own
    /// tick (`commander_ms`, 0-500 ms) before the play's first step (the bench: first goal a median 0.5-0.7 s after the first
    /// think, no search starved in between).
    pub life_wakes_commander: bool,
    /// [Gap 13] A dead place whose respawn time (the world's respawn rule, `m_player_respawn_times`, absolute match ms:
    /// `player_respawn_rule_core` 0x316F10) has come counts as back for the commander's signals (the alive counts, the
    /// enemies' dead share), before a world shows its new life. Off: dead until a world shows it alive (up to a world
    /// interval and its upload late). That old value is wrong by the client, so it is on by default and the all-off patch
    /// keeps it (`KEPT_RIGHT`).
    pub respawn_times: bool,
    /// [Gap 9] A death the kill feed pairs with one killer (one place's kills and one place's deaths rose since the
    /// world before) is dated at that killer's `last_killed_enemy_ms` (+1E8h, set to the kill's time by
    /// `on_player_killed` 0x2F52A4), not at the world that shows it (up to a world interval and its upload later). The
    /// kill feed shows a kill when it happens. Off: the world's time. That old value is wrong by the client, so it is on
    /// by default and the all-off patch keeps it (`KEPT_RIGHT`).
    pub kill_time: bool,
    /// A rest point (the goal of a walk) on a lip or near one is moved inward to the nearest floor off the edge
    /// ([`super::super::path::off_lip`]): the owner's rule, a body at rest keeps its centre on the floor (the sniper that
    /// stood with its feet half over a drop). Off: the goal as the play gave it.
    pub rest_off_lip: bool,
    /// A body that stands on no floor of the grid (on the top of an object, 2.5 m or more above the
    /// floors) plans from the nearest floor it drops to, up to 5 m below ([`super::super::path::stranded_floor`]):
    /// the first leg of its route is the drop off the edge. Off: it has
    /// no start floor, so no route, and it stands (`no_way`).
    pub stranded_start: bool,
    /// A goal on no floor near it (none within `path::GOAL_REACH_M` across and `path::GOAL_RISE_M` up or down: no search
    /// can reach it) is learned as no way, from a start floor, as a goal whose search found none (`Bot::no_way_to`): its
    /// play is asked again (`goal_shut`). A251, PROVEN by the route search's checks: Chemical Plant TDM, goals 3.4 m
    /// from the nearest floor (at the height of the floors round them) ran no search, were never learned, and held one body
    /// 20-35 s at a time. On by default (A251's bench, both switches, 64 matches: no-way ticks 4,311 -> 2,970, Chemical
    /// Plant TDM 690 -> 106); the all-off arm keeps it (its old value is the proven hold). Off: such a goal is asked every
    /// 0.5 s while the play keeps it.
    pub goal_off_floor_no_way: bool,
    /// A pulled route's corners are kept where the capsule fits (`Route::wall_cleared`, A191b): a corner on a floor under 0.41 m
    /// from a wall moves to a floor within 0.5 m with room, and a leg that passes a wall under the capsule's 0.38 m gets a corner
    /// at a floor with room beside the dip. The grid keeps its floors 0.3175 m from walls, where a live capsule does not fit, and
    /// the stuck notes under the capsule stand-in are 13 % at a waypoint with no room, 8 % steering into a wall, 3 % in a gap
    /// narrower than the body. Off: the route as the planner pulled it (and after the door gates, if those are on).
    pub wall_clear_corners: bool,
    /// The bot's reckoned stamina bar (`stamina::Reckoning`) steers its legs: it lets go of the sprint at an empty bar
    /// (a lockout lasts as long as the sprint keys are held), stops sprinting early enough to arrive at a jump with the
    /// bar to pay it (the sprint to it, the run-up and the jump), and presses no jump the bar cannot pay. Off: the sprint and the jumps as before; the reckoning is counted.
    pub stamina: bool,
    /// The rates the bar is reckoned at ([`StaminaRates`]).
    pub stamina_rates: StaminaRates,
    /// A body that landed from a fall of 6 m or more cannot move for about 8 s (the J0 worlds, `stuck::HARD_FALL_M`):
    /// the stuck watch keeps quiet that long, as it cannot tell it from a wall. Off: the watch backs the body off and sidesteps, and cuts its play ("stuck twice there").
    pub fall_lock: bool,
}

impl Default for ThinkTuning {
    fn default() -> Self {
        Self {
            think_ms: (200, 400),
            commander_ms: 500,
            rays_per_poll: 400,
            search_floors_per_poll: SEARCH_FLOORS_PER_POLL,
            search_queue: SearchQueue::Fair,
            trace_every_ms: 5_000,
            shut_in_gate: true,
            life_wakes_commander: true,
            respawn_times: true,
            kill_time: true,
            rest_off_lip: true,
            stranded_start: true,
            goal_off_floor_no_way: true,
            wall_clear_corners: true,
            stamina: true,
            stamina_rates: StaminaRates::Kit,
            fall_lock: true,
        }
    }
}

/// The rates the bot reckons its stamina bar at (`stamina::Rates`): a heavy kit's bar empties up to 2.5 times as fast
/// as the light kit's, so at the light rates a sprint that is long for the kit runs its real bar to 0 with the reckoning
/// still over the reserve (A207: the stand-in's lockouts rose 41 to 198 with the sprint on short legs). The bar is the
/// player's HUD, so the bot knowing its kit's is no cheat.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StaminaRates {
    /// As it was: every kit at the light kit's (spend 5 a second, regain 10, a jump 10).
    Light,
    /// Each life at its kit's: the weight's cost against the kit's capacity and the skills (`stamina::Rates::of_kit`). The
    /// default (A207 ON's by-side bench, 288 matches, `feel.sprint_turns` off: lockouts 2 vs 26, z -4.5, falls off the route
    /// 839 vs 897, outcomes level).
    #[default]
    Kit,
}

/// A personality (play 14): weights per play family and motor habits.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Personality {
    pub name: String,
    /// Its share of the bots.
    pub share: f32,
    /// Weights, about 1 (`curve::Input::Personality` reads them).
    pub hold: f32,
    pub push: f32,
    pub sneak: f32,
    pub support: f32,
    /// How readily it sprints, `[0, 1]`.
    pub sprint: f32,
}

impl Default for Personality {
    fn default() -> Self {
        Self {
            name: "steady".into(),
            share: 1.0,
            hold: 1.0,
            push: 1.0,
            sneak: 1.0,
            support: 1.0,
            sprint: 0.5,
        }
    }
}

impl Personality {
    /// The mix of how humans play (saved worlds, per life): about 55 %
    /// steady, 30 % mostly sprinting, 10-15 % holding still; so mostly
    /// flankers and support, a third rushers, few campers.
    pub fn defaults() -> Vec<Self> {
        let p = |name: &str, share, hold, push, sneak, support, sprint| Self {
            name: name.into(),
            share,
            hold,
            push,
            sneak,
            support,
            sprint,
        };
        vec![
            p("flanker", 0.3, 0.8, 1.0, 1.6, 0.9, 0.5),
            p("support", 0.25, 0.9, 0.8, 0.7, 1.6, 0.4),
            p("rusher", 0.3, 0.5, 1.6, 0.9, 0.8, 0.9),
            p("camper", 0.15, 1.8, 0.6, 0.8, 1.0, 0.2),
        ]
    }
}

/// The personalities and their share of the bots (play 14). In a file, a list of them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Personalities(pub Vec<Personality>);

impl Default for Personalities {
    fn default() -> Self {
        Self(Personality::defaults())
    }
}

impl std::ops::Deref for Personalities {
    type Target = Vec<Personality>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl std::ops::DerefMut for Personalities {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl Check for Personalities {
    /// At least one, their shares summing to about 1.
    fn check(&self) -> Result<(), String> {
        let shares: f32 = self.0.iter().map(|p| p.share).sum();
        check(
            !self.0.is_empty() && (shares - 1.0).abs() < 0.05,
            "personalities: shares must sum to 1",
        )
    }
}

impl Check for AvoidTuning {
    /// The avoidance's ranges in order.
    fn check(&self) -> Result<(), String> {
        check(self.told_ms.0 <= self.told_ms.1, "avoid.told_ms")?;
        check(self.notice_ms.0 <= self.notice_ms.1, "avoid.notice_ms")?;
        check(self.see_m >= 0.0 && self.hear_m >= 0.0, "avoid.see_m, hear_m")?;
        check((0.0..=360.0).contains(&self.cone_deg), "avoid.cone_deg")?;
        check(self.margin_m >= 0.0, "avoid.margin_m")?;
        check(self.look_ms >= 20, "avoid.look_ms")?;
        Ok(())
    }
}

impl Check for ThinkTuning {
    /// The think rates' ranges in order.
    fn check(&self) -> Result<(), String> {
        check(
            self.think_ms.0 > 0 && self.think_ms.0 <= self.think_ms.1,
            "think.think_ms",
        )?;
        check(self.commander_ms >= 50, "think.commander_ms")?;
        Ok(())
    }
}
