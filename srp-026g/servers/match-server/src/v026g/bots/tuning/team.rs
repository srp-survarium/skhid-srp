use super::{Check, Consideration, Deserialize, GroupUp, Serialize, Share, check};

/// The team modifiers (`signals::Mods`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct ModTuning {
    /// Aggression from the score gap (behind is high) and the match's
    /// progress.
    pub(crate) aggression_gap: Consideration,
    pub(crate) aggression_time: Consideration,
    /// Risk from the share of the team alive against the enemy's.
    pub(crate) risk_alive: Consideration,
    /// Objective urgency from the time left.
    pub(crate) urgency_time: Consideration,
    /// How far a modifier moves toward its target each commander tick.
    pub(crate) smoothing: f32,
    pub(crate) min: f32,
    pub(crate) max: f32,
    /// [A296 item 5] A raider waits for a teammate near before it goes in ([`RaidRegroup`]). Off: it goes in alone. On by default
    /// with [fix-team 4] as the comeback's gather (its own bench never ran alone: #1272 turned it on with `team_plan` and
    /// `behind_open`, #1284 took all three off together).
    pub(crate) raid_regroup: Option<RaidRegroup>,
    /// [fix-team] A raider takes the approach the team's knowledge covers least, and gathers on it ([`RaidApproach`],
    /// `raid::approach`). Off: the straight way to the container, the regroup on its ring.
    pub(crate) raid_approach: Option<RaidApproach>,
    /// [fix-team raid re-plan] A raider on its approach prices it again on the way and takes a clearly better one, or a better
    /// one at once when its lane turns bad ([`RaidReplan`]; read only with `raid_approach`). Off: the approach chosen at the
    /// play's start is walked to its end.
    pub(crate) raid_replan: Option<RaidReplan>,
    /// [fix-team 4] A comeback that gathers, then commits ([`Comeback`]): attacks only while the team is not outnumbered, and
    /// no container holder behind late. The gather is `raid_regroup`, the commit `commit.hold_started`. Not `team_plan`: no
    /// play is weighed up. Off: attacks at any strength, the holder at any score.
    pub(crate) comeback: Option<Comeback>,
    /// [fix-team push] A team behind on points pushes: its attackers' gates count both sides at the target ([`PushRule`]).
    /// Off: the gates count the defenders alone (the sneak raid into a thin guard), whatever the score.
    pub(crate) push: Option<PushRule>,
}

/// [fix-team 4] The comeback's rules (Days Gone's squad confidence, Killzone 3's decimated attack reported up). The confidence
/// is local to each attack (`team::local_confidence`): the team's players on or near it (within `group_m` of the bot or of a
/// mate attacking the same container), with the team's kills there, against the enemies the team knows by its own senses
/// there (within `enemy_m` of the container or of a raider's straight way to it), with the team's losses there; kills and
/// losses fade with `fade_s`. Not the team-wide alive count, which moves with every death and respawn anywhere.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Comeback {
    /// No new attack on the enemy's container (raid, sneak, late denial) while its local confidence is under this: 1,
    /// outnumbered there. A start value: Days Gone presses from "confident" and falls back below "neutral", and no source
    /// gives a number.
    pub(crate) start_confidence: f32,
    /// A running attack is let go only under this: 0.45, its group decimated or the target held by clearly more known enemies
    /// (Killzone 3's squads report a decimated attack). Between the two a started attack goes on.
    pub(crate) drop_confidence: f32,
    /// A kill or a loss at the attack counts `exp(-age / fade_s)`, s: 20, a start value (Days Gone's outcomes that fade).
    pub(crate) fade_s: f32,
    /// The team's players within this of the bot or of a mate attacking the same container are on the attack, m: 25, a start
    /// value.
    pub(crate) group_m: f32,
    /// Known enemies, kills and losses within this of the container or of a raider's straight way to it count there, m: 20.
    pub(crate) enemy_m: f32,
    /// The container holder is not offered from this `behind_late` on: 0.5, where the raid sends its second raider
    /// (`raid.rs` `pair_behind`), so the team that pairs its raids keeps no bot at home.
    pub(crate) holder_off_behind_late: f32,
}

impl Default for Comeback {
    fn default() -> Self {
        Self { start_confidence: 1.0, drop_confidence: 0.45, fade_s: 20.0, group_m: 25.0, enemy_m: 20.0, holder_off_behind_late: 0.5 }
    }
}

impl Comeback {
    pub(crate) fn check(&self) -> Result<(), String> {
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
    pub(crate) fn gate(&self, confidence: f32) -> AttackGate {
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
pub(crate) struct PushRule {
    /// Points behind (the HUD's score, `MatchSignals::score_gap`) from which the team pushes.
    pub(crate) behind_by: f32,
    /// A member this near the bot is in its group, metres (the comeback's `group_m`).
    pub(crate) group_m: f32,
    /// [fix-team push state, `push.rs`] A push needs at least this many bots, or as many as the defenders known near its
    /// target, whichever is more; it takes one more.
    pub(crate) min_group: u8,
    /// The taker is the member nearest the target with health over this (the raid's own `health_above`).
    pub(crate) taker_health: f32,
    /// The group commits once this many metres of the taker hold as many escorts as the known defenders, ...
    pub(crate) gather_m: f32,
    /// ... or after this long gathering, seconds.
    pub(crate) gather_s: f32,
    /// Committed, it ends once the known defenders outnumber the group (within `group_m` of the taker) this long, seconds.
    pub(crate) short_s: f32,
    /// After a push, the next one waits this long (the respawns), seconds.
    pub(crate) rest_s: f32,
    /// A carrier that lets go this near our container brought it home, metres.
    pub(crate) home_m: f32,
    /// [fix-team push, second taker] One escort may take a second battery of the push's target ([`SecondTaker`]). Off: one
    /// taker a push.
    pub(crate) second: Option<SecondTaker>,
}

/// [fix-team push, second taker] When an escort of a committed push also takes a battery: the target holds another (their
/// container two or more, or a second lying battery within 25 m of it) and the second carrier's chance of getting away
/// (`push::Escape::chance`) is at least `escape_min` (the owner, 2026-11-19: the escape alone decides).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct SecondTaker {
    /// The chance at least this: the escorts left at least two for each who can stop the carrier (2/3; 0.66 for the float's
    /// rounding). Measured on the 51 carries of the owner's 3 matches of 2026-11-19: scored 0.66 or more, 26 of 36 came home;
    /// under it, 5 of 15 (under 0.5, 1 of 8).
    pub(crate) escape_min: f32,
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
            short_s: 12.0,
            rest_s: 15.0,
            home_m: 6.0,
            second: Some(SecondTaker::default()),
        }
    }
}

impl PushRule {
    /// Late-clock threshold (s) below which trailing push `rest_s` and `gather_s` compress smoothly.
    const LATE_URGENCY_S: f32 = 120.0;
    /// Late-clock threshold (s) inside which trailing `min_group` relaxes `3 -> 2`.
    const LATE_MIN_GROUP_S: f32 = 90.0;
    /// Compressed late-clock floor for `rest_s`, seconds.
    const LATE_REST_MIN_S: f32 = 5.0;
    /// Compressed late-clock floor for `gather_s`, seconds.
    const LATE_GATHER_MIN_S: f32 = 10.0;
    /// Deficit-severity compression ratio at full `behind == 1.0` (`15.0 -> 8.0 s` on default `rest_s`).
    const DEFICIT_REST_MIN_FACTOR: f32 = 8.0 / 15.0;
    /// Deficit-severity compression ratio at full `behind == 1.0` (`20.0 -> 12.0 s` on default `gather_s`).
    const DEFICIT_GATHER_MIN_FACTOR: f32 = 12.0 / 20.0;
    /// Fair HUD dead-enemy share (`MatchSignals::enemies_dead`, 3+ enemies on respawn) that cuts
    /// remaining `Push::Resting` cooldown in half while trailing.
    pub(crate) const WIPE_DEAD_SHARE: f32 = 0.35;
    /// Cooldown multiplier applied to `Push::Resting` during an enemy wipe window.
    pub(crate) const WIPE_REST_FACTOR: f32 = 0.5;

    pub(super) fn check(&self) -> Result<(), String> {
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
    pub(crate) fn behind(&self, score_gap: f32) -> bool {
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

    fn effective_scaled_s(
        nominal: f32,
        deficit_factor: f32,
        late_min: f32,
        behind: bool,
        behind_share: f32,
        time_left_s: f32,
    ) -> f32 {
        let b = if behind { behind_share.clamp(0.0, 1.0) } else { 0.0 };
        let base = if b == 0.0 {
            nominal
        } else {
            nominal * (1.0 - (1.0 - deficit_factor) * b)
        };
        let u = Self::late_urgency(behind, time_left_s);
        let floor = base.min(late_min);
        base - (base - floor) * u
    }

    /// Effective rest cooldown, seconds: smoothly compresses `rest_s` (`15 -> 5 s`) when trailing
    /// with under 120 s left.
    #[cfg(test)]
    pub(crate) fn effective_rest_s(&self, behind: bool, time_left_s: f32) -> f32 {
        self.effective_rest_s_for(behind, 0.0, time_left_s)
    }

    /// Effective rest cooldown, seconds, including symmetric deficit-severity compression
    /// (`15 -> 8 s` across `behind_share` `0..1`, and down to `5 s` under 120 s left).
    pub(crate) fn effective_rest_s_for(&self, behind: bool, behind_share: f32, time_left_s: f32) -> f32 {
        Self::effective_scaled_s(
            self.rest_s,
            Self::DEFICIT_REST_MIN_FACTOR,
            Self::LATE_REST_MIN_S,
            behind,
            behind_share,
            time_left_s,
        )
    }

    /// Effective gather timeout, seconds: smoothly compresses `gather_s` (`20 -> 10 s`) when
    /// trailing with under 120 s left.
    #[cfg(test)]
    pub(crate) fn effective_gather_s(&self, behind: bool, time_left_s: f32) -> f32 {
        self.effective_gather_s_for(behind, 0.0, time_left_s)
    }

    /// Effective gather timeout, seconds, including symmetric deficit-severity compression
    /// (`20 -> 12 s` across `behind_share` `0..1`, and down to `10 s` under 120 s left).
    pub(crate) fn effective_gather_s_for(&self, behind: bool, behind_share: f32, time_left_s: f32) -> f32 {
        Self::effective_scaled_s(
            self.gather_s,
            Self::DEFICIT_GATHER_MIN_FACTOR,
            Self::LATE_GATHER_MIN_S,
            behind,
            behind_share,
            time_left_s,
        )
    }

    /// Effective minimum group size: drops `3 -> 2` while trailing inside the final 90 s.
    pub(crate) fn effective_min_group(&self, behind: bool, time_left_s: f32) -> u8 {
        if behind && time_left_s <= Self::LATE_MIN_GROUP_S {
            self.min_group.min(2)
        } else {
            self.min_group
        }
    }

    /// Whether the fair match HUD shows an enemy wipe window (`enemies_dead_share >= 0.35`) while
    /// trailing.
    pub(crate) fn wipe_window(&self, behind: bool, enemies_dead_share: f32) -> bool {
        behind && enemies_dead_share >= Self::WIPE_DEAD_SHARE
    }
}

/// [fix-team 4] What a team's attacks on the enemy's container may do at its confidence ([`Comeback::gate`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AttackGate {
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
pub(crate) struct RaidRegroup {
    pub(crate) stage_m: f32,
    pub(crate) call_m: f32,
    pub(crate) mate_m: f32,
    pub(crate) wait_s: f32,
}

impl Default for RaidRegroup {
    fn default() -> Self {
        // GUESS, by bench: out of the container's 25 m guard ring with room; a mate in sight and in reach of a trade.
        Self { stage_m: 40.0, call_m: 50.0, mate_m: 12.0, wait_s: 10.0 }
    }
}

/// [fix-team] The raid's approach by a threat map of what the team knows (Mark's modular influence maps; Killzone 3's
/// squads path round danger and gather before an attack): the side's human routes that pass within `route_near_m` of the
/// container, else `bearings` points round it at `stage_m`, each priced by its length plus `risk_m` times its risk: per
/// `sample_m` of the way, the known enemies within `enemy_m` (fading over `known_s`), the team's recent deaths within
/// `death_m`, and the enemy humans' recent lanes within `lane_m`. Every number a start value for the bench, none measured.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct RaidApproach {
    pub(crate) route_near_m: f32,
    pub(crate) bearings: u8,
    pub(crate) stage_m: f32,
    pub(crate) sample_m: f32,
    pub(crate) enemy_m: f32,
    pub(crate) known_s: f32,
    pub(crate) death_m: f32,
    pub(crate) lane_m: f32,
    /// Metres of way one metre in full risk is worth.
    pub(crate) risk_m: f32,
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
pub(crate) struct RaidReplan {
    pub(crate) every_s: f32,
    pub(crate) margin: f32,
    pub(crate) lock_m: f32,
}

impl Default for RaidReplan {
    fn default() -> Self {
        Self { every_s: 2.0, margin: 0.25, lock_m: 15.0 }
    }
}

impl RaidReplan {
    pub(super) fn check(&self) -> Result<(), String> {
        if !(self.every_s > 0.0 && (0.0..1.0).contains(&self.margin) && self.lock_m >= 0.0) {
            return Err("mods.raid_replan".into());
        }
        Ok(())
    }
}

impl RaidApproach {
    pub(super) fn check(&self) -> Result<(), String> {
        let positive = [self.route_near_m, self.stage_m, self.sample_m, self.enemy_m, self.known_s, self.death_m, self.lane_m];
        if !(positive.iter().all(|&v| v > 0.0) && (2..=32).contains(&self.bearings) && (0.0..=50.0).contains(&self.risk_m)) {
            return Err("mods.raid_approach".into());
        }
        Ok(())
    }
}

impl RaidRegroup {
    pub(super) fn check(&self) -> Result<(), String> {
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
            raid_replan: None,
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
pub(crate) struct SniperMemory {
    /// How long a sensed sniper's spot is held after the last sense, s.
    pub(crate) memory_s: f32,
    /// An objective play's score falls by this share for each 10 m of the straight way to its target that lies in the
    /// sniper spots' lanes. GUESS.
    way_cut_per_10m: Share,
    /// ... but to no less than this share of it (a cost, never a block). GUESS.
    way_floor: Share,
}

impl Default for SniperMemory {
    fn default() -> Self {
        Self { memory_s: 120.0, way_cut_per_10m: Share::of(0.1), way_floor: Share::of(0.5) }
    }
}

impl SniperMemory {
    /// An objective play's share of its score for `exposed_m` of its way in the lanes.
    pub(crate) fn way_weight(&self, exposed_m: f32) -> f32 {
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
pub(crate) struct Concede {
    /// Counted failures (a role holder down, a death at the spot nobody traded) that concede the area. design-p1c §3.
    pub(super) fails: u8,
    /// How long a conceded area stays conceded, s: past the p90 of a camper's stay after a kill against the old bots
    /// (51-62 s); 86 % of humans' re-entries come by 60 s. LIKELY.
    pub(super) concede_s: f32,
    /// A retry this many degrees or more off the last try's approach differs from it: out of the old +-20 deg lane. GUESS.
    pub(super) retry_deg: f32,
    /// A retry this long after the last try differs from it, s: humans' re-entry p75 32 s, next death median 29 s. LIKELY.
    pub(super) retry_s: f32,
    /// An objective play aimed into a conceded area: its score times this, so another objective goes first; never 0
    /// (design-p1c item 13: a conceded spot over the only battery does not stall the objective). GUESS.
    pub(super) objective_weight: f32,
    /// A shooter's death keeps the tries on his areas for a while ([`KeepAfterDeath`]).
    pub(super) keep_after_death: KeepAfterDeath,
}

impl Default for Concede {
    fn default() -> Self {
        Self {
            fails: 2,
            concede_s: 60.0,
            retry_deg: 45.0,
            retry_s: 30.0,
            objective_weight: 0.5,
            keep_after_death: KeepAfterDeath::default(),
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
pub(super) struct KeepAfterDeath {
    /// How long, s: Valve's nav-area danger, "one kill == 1.0, which we will forget about in two minutes"; covers the p75
    /// of his return. LIKELY.
    keep_s: f32,
}

impl Default for KeepAfterDeath {
    fn default() -> Self {
        Self { keep_s: 120.0 }
    }
}

impl KeepAfterDeath {
    /// [`Self::keep_s`] in ms.
    fn keep_ms(&self) -> u32 {
        (self.keep_s.max(0.0) * 1000.0) as u32
    }
}

impl Concede {
    /// The rules, parsed once (`concede::ConcedeRules`).
    pub(crate) fn rules(&self) -> crate::v026g::bots::concede::ConcedeRules {
        crate::v026g::bots::concede::ConcedeRules {
            fails: self.fails.max(1),
            concede_ms: (self.concede_s.max(0.0) * 1000.0) as u32,
            retry_deg: self.retry_deg.clamp(0.0, 180.0),
            retry_ms: (self.retry_s.max(0.0) * 1000.0) as u32,
            keep_ms: Some(self.keep_after_death.keep_ms()),
        }
    }

    /// [`Self::objective_weight`] kept in (0, 1]: an objective play is weighed, never refused.
    pub(crate) fn objective_weight(&self) -> f32 {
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
pub(crate) struct Breach {
    /// The crossers wait for each other this long at most after the longer walk to the gather points at the walk cap, s:
    /// the camper's median life after his last kill (8 s); a group not there by then fails (`GatherTimedOut`), it does not
    /// trickle.
    gather_s: f32,
    /// A crosser walks this far to its gather point at most, m; a farther mate is no crosser. Humans' comers stood within
    /// 35 m of his spot at his death and made their last 8 m inside the 30 s before (the note's comer rule); the first
    /// bench's crossers walked 13-127 m (median ~55) and half the Breaches lost one on the way. GUESS from that window.
    walk_max_m: f32,
    /// The walk from the gather points to the cover points, s at most (half of the humans' 2+ comers go within 5 s of
    /// each other).
    go_s: f32,
    /// At the cover points the job holds this long for him, s, then ends (`Time`). GUESS.
    hold_s: f32,
    /// A crosser's death is traded when he dies within this, s (humans' median 4 s, the stat tools' 5 s window).
    trade_s: f32,
    /// The two cover points lie this far apart, m at least and at most (humans' nearest pair at his death: P25 7 m,
    /// median 12 m).
    apart_min_m: f32,
    apart_max_m: f32,
    /// Seen from his spot, the cover points' bearings differ by this at least, degrees (84 % of humans' pushes came from
    /// two or more 45-degree sectors, median spread 68 degrees).
    bearing_min_deg: f32,
    /// The cover points lie this far from his spot, m (the killer of a camper stood P25 9.6 / median 18.7 m off).
    cover_min_m: f32,
    cover_max_m: f32,
    /// A gather point lies this far from its cover point, m, out of his lanes and out of his sight. GUESS.
    gather_min_m: f32,
    gather_max_m: f32,
}

impl Default for Breach {
    fn default() -> Self {
        Self {
            gather_s: 8.0,
            walk_max_m: 55.0,
            go_s: 6.0,
            hold_s: 10.0,
            trade_s: 5.0,
            apart_min_m: 5.0,
            apart_max_m: 28.0,
            bearing_min_deg: 30.0,
            cover_min_m: 8.0,
            cover_max_m: 24.0,
            gather_min_m: 5.0,
            gather_max_m: 15.0,
        }
    }
}

impl Breach {
    /// The rules, parsed once (`breach::BreachRules`).
    pub(crate) fn rules(&self) -> crate::v026g::bots::breach::BreachRules {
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
pub(crate) struct GangUp {
    /// This many teammates (the partner not counted) aimed at an enemy are free. GUESS.
    free: u32,
    /// The play's score falls by this share for each teammate past `free`. GUESS.
    step: Share,
    /// ... but to no less than this share of its score. GUESS.
    floor: Share,
}

impl Default for GangUp {
    fn default() -> Self {
        Self { free: 1, step: Share::of(0.5), floor: Share::of(0.25) }
    }
}

/// [`GangUp`] parsed once for the commander.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GangRule {
    pub(crate) free: u32,
    pub(crate) step: f32,
    pub(crate) floor: f32,
}

/// The team's threat spots (K1, `threat.rs`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct ThreatTuning {
    /// Floors of a poll's search budget one search round the covered
    /// regions may take (the poll's is `ThinkTuning::search_floors_per_poll`).
    search_floors: u32,
    /// What a metre walked in a covered region costs more than a plain one
    /// (the whole-route search): 3 makes a lane metre cost 4.
    pub(crate) lane_cost: f32,
    /// Floors the whole-route search round the lanes may expand, its own.
    pub(crate) whole_route_floors: u32,
    /// A job play's score: the team gave the role, so it is scored by the role (this, times the play's health gate).
    pub(crate) job_score: f32,
    /// A job opens only on a spot with this many kills or more (K2): a hold.
    pub(crate) job_kills: u32,
    /// [fix-team 3] A mate's fight is answered in every mode. `None`: off.
    pub(crate) support: Option<GroupUp>,
    /// [fix-team, multi-attacker support] With `support`, every enemy attacking a mate is a fight of its own. `None`: reflex target only.
    pub(crate) support_attackers: Option<SupportAttackers>,
    /// PR C item 20: the gang-up cap on the plays aimed at one enemy (the commander's assignment). `None`: off.
    pub(crate) gang_up: Option<GangUp>,
    /// #25b: a sensed sniper's spot remembered for about two minutes as his area ([`SniperMemory`]). `None`: off.
    pub(crate) sniper_memory: Option<SniperMemory>,
    /// design-p1c §3 "no feeding" ([`Concede`], `concede.rs`). `None`: off.
    pub(crate) concede: Option<Concede>,
    /// design-p1c §1 ([`Breach`], `breach.rs`): the group push on a held spot. `None`: off.
    pub(crate) breach: Option<Breach>,
    /// `threat.spot_follows_m` [A320 F7]: a kill spot whose shooter the team senses afresh farther than this from it moves to him.
    pub(crate) spot_follows_m: Option<f32>,
    /// `threat.lane_goal_weight` [A342a]: a play whose goal lies in a cued held spot's lanes is scored times this from the cue.
    pub(crate) lane_goal_weight: Option<f32>,
    /// `threat.no_lone_m` [A342b]: a new PairUp, Crossfire, Trade or Flank aimed at a cued camper starts only with a teammate within this.
    pub(crate) no_lone_m: Option<f32>,
    /// `threat.cue_merge_m` [A342d]: a held spot is cued for the jobs (`job_kills`) by the kills of every held spot of its shooter within this.
    pub(crate) cue_merge_m: Option<f32>,
    /// `threat.replan_on_cue` [A342c]: when a held spot is first cued for the jobs, re-plan exposed routes out of his lanes. A
    /// player alone never does: the cue is read in the stage of the team's jobs (`commander/threat_jobs.rs`).
    pub(crate) replan_on_cue: bool,
    /// `threat.through_smoke` [smoke: shot through]: who the team's smoke no longer hides from ([`ThroughSmoke`]).
    pub(crate) through_smoke: ThroughSmoke,
}

/// [smoke: shot through] Kills of the team's bots through its own smoke that mark their killer as one smoke does not hide from
/// (`threat::TeamThreat::sees_through`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct ThroughSmoke {
    /// Kills through the team's smoke that mark the killer: two, as a held spot is held from its second kill (`job_kills`).
    pub(crate) kills: u32,
    /// How long such a kill is counted, ms: two minutes, a threat spot's memory of one death.
    pub(crate) keep_ms: u32,
}

impl Default for ThroughSmoke {
    fn default() -> Self {
        Self { kills: 2, keep_ms: 120_000 }
    }
}

/// How a bot commits to a play it has started (the commander's keep rule, `team.rs`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct CommitTuning {
    /// How long a frozen Crossfire choke stays valid from the play's start, s.
    pub(crate) crossfire_point_s: f32,
}

/// [fix-team, multi-attacker support] A mate's attackers: the enemy his reflex fights, the one his last hit came from (the
/// nearest of his own fresh tracks to where the hit put the shooter), and any he saw fire with his aim on him (within
/// `aim.combat.hit_match_deg`), each within the last `window_s`. All from the mate's own senses.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct SupportAttackers {
    /// How recent a hit or a shot is, s: Trade's `fresh_s` (3 s, "a death this recent is traded"), a design value.
    pub(crate) window_s: super::limits::Positive,
}

impl Default for SupportAttackers {
    fn default() -> Self {
        Self { window_s: super::limits::Positive::of(3.0) }
    }
}

impl ThreatTuning {
    /// The gang-up cap's rule, or none (off).
    pub(crate) fn gang_rule(&self) -> Option<GangRule> {
        self.gang_up.map(|g| GangRule { free: g.free, step: g.step.get(), floor: g.floor.get() })
    }
}

impl Default for CommitTuning {
    fn default() -> Self {
        Self {
            crossfire_point_s: 30.0,
        }
    }
}

impl Default for ThreatTuning {
    fn default() -> Self {
        Self {
            search_floors: 3_000,
            lane_cost: 3.0,
            whole_route_floors: SEARCH_FLOORS_PER_POLL,
            job_score: 0.7,
            job_kills: 2,
            support: Some(GroupUp::default()),
            support_attackers: Some(SupportAttackers::default()),
            gang_up: Some(GangUp::default()),
            sniper_memory: Some(SniperMemory::default()),
            concede: Some(Concede::default()),
            breach: Some(Breach::default()),
            spot_follows_m: None,
            lane_goal_weight: None,
            no_lone_m: None,
            cue_merge_m: None,
            replan_on_cue: false,
            through_smoke: ThroughSmoke::default(),
        }
    }
}

/// The humans' perches in the hold plays (V-S2b, `plays::goals::perch_first`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct PerchTuning {
    /// The holds' share of a bot's time, GUESS from the live play mix
    /// (27-63 %): the humans' share of time on perches over this is the
    /// share of the holds' picks that take one.
    pub(crate) hold_share: f32,
    /// A multiplier on that share, for the bench to sweep (1: as designed).
    pub(crate) p_scale: f32,
    /// The most that share of picks may be.
    pub(crate) p_max: f32,
    /// A perch is taken at least this far from the anchor it holds, m, and at
    /// most this far.
    pub(crate) min_m: f32,
    pub(crate) max_m: f32,
}

impl Default for PerchTuning {
    fn default() -> Self {
        Self { hold_share: 0.4, p_scale: 1.0, p_max: 0.5, min_m: 10.0, max_m: 45.0 }
    }
}

/// [`ThinkTuning::search_floors_per_poll`] by default: a floor expanded
/// costs about 0.2 µs on a fast desktop core and 0.5 µs on the host's, so
/// a poll searches for at most about 2 ms here and 5 ms there. Measured on
/// six maps, ten seeds each (`docs/notes/player_bots_mapdata.md` §6): the
/// bots play as with no bound, and the worst poll fell from up to 81 ms to
/// 3-10 ms.
pub(super) const SEARCH_FLOORS_PER_POLL: u32 = 10_000;

/// Stepping out of a live grenade (`grenade_threat.rs`, `grenades-record/avoid-design.md`).
///
/// Every number but the switch is a GUESS and a sweep arm: the live matches show no human reaction to a
/// landed grenade at all (mates and enemies leave the radius as often as they do 20 s earlier or later,
/// `docs/notes/grenade_visibility.md`), so no delay can be copied from them; the defaults are the
/// published reaction times (Rabin, Game AI Pro 2 ch. 5: 0.16-0.22 s simple, 0.38 s recognition).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct AvoidTuning {
    /// The thrower's teammates know the landing from the launch (the owner's rule, a justified cheat: a
    /// human team can call it, few do); they step out after this long, ms, drawn.
    pub(crate) told_ms: (u32, u32),
    /// The other team's bots know of a grenade once it lies on the ground and they hear or see it; they
    /// step out after this long, ms, drawn.
    pub(crate) notice_ms: (u32, u32),
    /// An enemy sees a grenade on the ground within this, metres, in its view cone, with a line to it.
    /// The client's draw distance for the 0.05 x 0.10 m model is not known.
    pub(crate) see_m: f32,
    /// The view cone of that, degrees (the whole angle).
    pub(crate) cone_deg: f32,
    /// An enemy within this of a landing hears the first bounce, metres (the live bounce sound is silent
    /// from 20 m; at 8 m it is 0.07 of full).
    pub(crate) hear_m: f32,
    /// A bot is out of the blast this far past its radius, metres.
    pub(crate) margin_m: f32,
    /// A bot whose walk would take it into the blast within this, ms, counts as in it.
    pub(crate) ahead_ms: u32,
    /// How often a bot that is not stepping looks again at the grenades, ms.
    pub(crate) look_ms: u32,
}

impl Default for AvoidTuning {
    fn default() -> Self {
        Self {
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
pub(crate) struct ThinkTuning {
    /// A bot's think (senses, play step), ms: drawn per think.
    pub(crate) think_ms: (u32, u32),
    /// The commander's tick, ms.
    pub(crate) commander_ms: u32,
    /// Rays a poll may cast from its budget, all bots together; `sense::RayBudget` says which looks take from it.
    pub(crate) rays_per_poll: u32,
    /// Floors a poll's route searches may expand, all bots together.
    pub(crate) search_floors_per_poll: u32,
    /// A trace line at least this often per bot, ms.
    pub(crate) trace_every_ms: u32,
}

impl Default for ThinkTuning {
    fn default() -> Self {
        Self {
            think_ms: (200, 400),
            commander_ms: 500,
            rays_per_poll: 400,
            search_floors_per_poll: SEARCH_FLOORS_PER_POLL,
            trace_every_ms: 5_000,
        }
    }
}

/// A personality (play 14): weights per play family and motor habits.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Personality {
    pub(crate) name: String,
    /// Its share of the bots.
    pub(crate) share: f32,
    /// Weights, about 1 (`curve::Input::Personality` reads them).
    pub(crate) hold: f32,
    pub(crate) push: f32,
    pub(crate) sneak: f32,
    pub(crate) support: f32,
    /// How readily it sprints, `[0, 1]`.
    pub(crate) sprint: f32,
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
    pub(crate) fn defaults() -> Vec<Self> {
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
pub(crate) struct Personalities(pub(crate) Vec<Personality>);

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn threat_1453_switches_default_off() {
        let on = ThreatTuning::default();
        assert_eq!(on.cue_merge_m, None);
        assert_eq!(on.lane_goal_weight, None);
        assert!(!on.replan_on_cue);
        assert_eq!(on.spot_follows_m, None);
        assert_eq!(on.no_lone_m, None);
    }
}
