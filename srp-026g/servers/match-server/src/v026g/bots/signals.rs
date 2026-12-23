//! Adjusting the bots while a match runs (`player_bots_research.md` B2):
//! three tiers.
//! 1. [`MatchSignals`], per team each commander tick: the score gap, the
//!    time left, who is alive on each side, thefts, the bots' K/D against
//!    humans.
//! 2. [`Mods`], per team: `aggression`, `risk`, `objective_urgency`, each a
//!    curve of signals (tuning), clamped and smoothed so one goal does not
//!    flip the team in a tick. Considerations read them
//!    (`curve::Input::Aggression`, ...).
//! 3. [`Skill`]: self-balancing (play 23). Every `every_s` the bots' K/D
//!    against humans over `window_s`; outside the dead band, one damped
//!    step (Unreal Tournament's `AdjustSkill`). A bot takes the new skill
//!    at its next respawn, with what the score adds to it or takes from it
//!    (`score_skill.rs`): [`Skill::life`], one [`LifeSkill`]. It changes the
//!    aim, the noticing delay and how often a bot uses the advanced tactics,
//!    never what bots know.

use std::collections::VecDeque;

use survarium::v026g::maps::Sides;

use super::curve::Input;
use super::side::Side;
use super::tuning::{BotTier, ModTuning, SkillTuning};
use super::view::{MatchView, Mode, PlaceView};

/// What a side's commander reads of the match.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct MatchSignals {
    mode: Option<Mode>,
    /// Our points less the one enemy's (`ObjectiveMap::score_gap_full_at`); none for a lone side, which is behind no one, and
    /// before the commander's first pass.
    pub(super) score_gap: Option<f32>,
    pub(super) time_left_s: f32,
    /// `[0, 1]` of the play time gone.
    progress: f32,
    pub(super) alive_ours: usize,
    pub(super) alive_theirs: usize,
    /// The share of the enemy team dead (waiting to respawn).
    pub(super) enemies_dead: f32,
    /// Seconds since a battery of ours was taken (large if none).
    pub(super) since_theft_s: f32,
    humans: usize,
}

impl MatchSignals {
    /// `back`: a dead place counted as alive ([Gap 13] its respawn time has come, `think.respawn_times`).
    #[cfg(test)]
    pub(super) fn read(view: &MatchView, side: Side, since_theft_s: f32, back: impl Fn(&PlaceView) -> bool) -> Self {
        Self::read_full_at(view, side, since_theft_s, back, None)
    }

    /// [`Self::read`] with Team Deathmatch's gap fully behind at `full_tickets` ([fix-team 4] `tdm.gap_full_tickets`,
    /// `ObjectiveMap::score_gap_full_at`; `None`: a tenth a ticket).
    pub(super) fn read_full_at(view: &MatchView, side: Side, since_theft_s: f32, back: impl Fn(&PlaceView) -> bool, full_tickets: Option<f32>) -> Self {
        let count = |ours: bool, alive: bool| {
            view.places
                .iter()
                .filter(|p| p.present && (p.side == side) == ours && (!alive || p.alive || back(p)))
                .count()
        };
        let theirs_all = count(false, false).max(1);
        Self {
            mode: Some(view.mode),
            score_gap: view.objective().score_gap_full_at(view, side, full_tickets),
            time_left_s: view.time_left_s,
            progress: if view.total_s > 0.0 {
                (1.0 - view.time_left_s / view.total_s).clamp(0.0, 1.0)
            } else {
                0.0
            },
            alive_ours: count(true, true),
            alive_theirs: count(false, true),
            enemies_dead: 1.0 - count(false, true) as f32 / theirs_all as f32,
            since_theft_s,
            humans: view.places.iter().filter(|p| p.present && !p.bot).count(),
        }
    }

    /// A signal as a consideration's input; none where there is no gap (every caller then reads 0, as for an input that is
    /// no signal).
    pub(super) fn input(&self, input: Input) -> Option<f32> {
        Some(match input {
            Input::TimeLeft => self.time_left_s,
            Input::ScoreGap => self.score_gap?,
            Input::EnemiesDead => self.enemies_dead,
            Input::SinceTheft => self.since_theft_s,
            Input::BehindLate => self.behind_late(),
            Input::TimeLeftBehind => self.time_left_behind(),
            _ => return None,
        })
    }

    /// Behind on points, `[0, 1]`: 1 from [`BEHIND_FULL`] points down; 0 with no gap.
    pub(super) fn behind(&self) -> f32 {
        self.score_gap.map_or(0.0, |gap| (-gap / BEHIND_FULL).clamp(0.0, 1.0))
    }

    /// Behind on points, late in the match, `[0, 1]`: [`Self::behind`]
    /// times the play time gone, full from [`LATE_FULL`] of it. A team
    /// far behind with little time left gains nothing by holding a spot
    /// (in the owner's match of 2026-10-16 the bots 1-3 to 1-5 behind
    /// spent 26 % of their time in hold plays).
    pub(super) fn behind_late(&self) -> f32 {
        self.behind() * (self.progress / LATE_FULL).clamp(0.0, 1.0)
    }

    /// Seconds left, fewer the farther behind: down to half at
    /// [`BEHIND_FULL`] points behind, so a team far behind starts the
    /// endgame (play 16, late denial) earlier.
    fn time_left_behind(&self) -> f32 {
        self.time_left_s * (1.0 - 0.5 * self.behind())
    }
}

/// [`MatchSignals::behind`] is full this many points behind.
pub(super) const BEHIND_FULL: f32 = 3.0;
/// [`MatchSignals::behind_late`] is full from this share of the play time
/// gone.
const LATE_FULL: f32 = 0.75;

/// A team's modifiers, `[min, max]`.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Mods {
    pub(super) aggression: f32,
    pub(super) risk: f32,
    pub(super) objective_urgency: f32,
}

impl Default for Mods {
    fn default() -> Self {
        Self {
            aggression: 0.5,
            risk: 0.5,
            objective_urgency: 0.3,
        }
    }
}

impl Mods {
    /// One commander tick: each modifier moves part of the way to its
    /// target.
    pub(super) fn update(&mut self, signals: &MatchSignals, tuning: &ModTuning) {
        let value = |input: Input| signals.input(input).unwrap_or(0.0);
        let aggression = tuning
            .aggression_gap
            .eval(value(tuning.aggression_gap.input))
            .get()
            * (0.5
                + 0.5
                    * tuning
                        .aggression_time
                        .eval(value(tuning.aggression_time.input))
                        .get());
        let risk = tuning.risk_alive.eval(value(tuning.risk_alive.input)).get();
        let urgency = tuning
            .urgency_time
            .eval(value(tuning.urgency_time.input))
            .get();
        let step = |m: &mut f32, target: f32, min: f32| {
            *m += (target.clamp(min, tuning.max) - *m) * tuning.smoothing;
        };
        let ahead = signals.score_gap.is_some_and(|gap| gap >= 2.0);
        let aggression_min = if ahead {
            tuning.min.max(0.25).min(tuning.max)
        } else {
            tuning.min
        };
        step(&mut self.aggression, aggression, aggression_min);
        if ahead {
            self.aggression = self.aggression.max(aggression_min);
        }
        step(&mut self.risk, risk, tuning.min);
        step(&mut self.objective_urgency, urgency, tuning.min);
    }

    pub(super) fn input(&self, input: Input) -> Option<f32> {
        Some(match input {
            Input::Aggression => self.aggression,
            Input::Risk => self.risk,
            Input::ObjectiveUrgency => self.objective_urgency,
            _ => return None,
        })
    }
}

/// A kill between a bot and a human.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Duel {
    pub(super) time: u32,
    /// The bot killed the human (else the human killed the bot).
    pub(super) bot_won: bool,
}

/// [A392] Which way a self-balancing step went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum StepWay {
    Down,
    Up,
}

/// What a look of the self-balancing did ([`Skill::balance`]), for the commander's log.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Balance {
    /// A step: the skill before and after it, the K/D against humans over the window, and the duels booked since the last
    /// step (all of the match's before the first).
    Stepped { before: f32, after: f32, kd: f32, new_duels: u32 },
    /// [RL1] The K/D is outside the band, but no duel was booked since the last step: the skill is held where it is.
    Held { skill: f32, kd: f32 },
}

/// Where a dial has been over the match, for the log.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct DialPath {
    pub(super) start: f32,
    pub(super) lowest: f32,
    pub(super) highest: f32,
    pub(super) steps: u32,
}

/// The skill of a life as its tactics read it: how often it smokes, traps, flanks, sneaks and throws, and whether a second mate
/// throws with it. A type of its own, so that no tactic reads the aim's skill, which a side ahead on the score plays under
/// (`score_skill.rs`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TacticsSkill(f32);

impl TacticsSkill {
    pub(crate) fn get(self) -> f32 {
        self.0
    }
}

/// The skill a life is played at from its spawn to its end ([`Skill::life`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LifeSkill {
    /// The aim's and the reactions': the hit rate, the noticing, the turn.
    pub(crate) aim: f32,
    pub(crate) tactics: TacticsSkill,
}

impl LifeSkill {
    /// The same skill for both, `[0, 1]`: the score takes nothing.
    pub(crate) fn even(skill: f32) -> Self {
        Self { aim: skill, tactics: TacticsSkill(skill) }
    }
}

/// How far over its tier's ceiling the score may take a side behind.
const OVER_CEILING: f32 = 0.1;

/// A crew's skill and its self-balancing (play 23): a team's bots, or all of a match of single players.
#[derive(Clone, Debug)]
pub(super) struct Skill {
    pub(super) skill: f32,
    /// The match's shape: whose dead band the K/D is held to ([`SkillTuning::kd_band`]).
    shape: Sides,
    path: DialPath,
    steps_down: u32,
    steps_up: u32,
    duels: VecDeque<Duel>,
    /// [RL1] Duels booked since the last step.
    new_duels: u32,
    last_look: u32,
    /// [A392 `step_reset`] The other way's step count the last step set back to 0, for the commander's log line.
    reset: Option<(StepWay, u32)>,
    /// The floor and the ceiling of its tier's bracket ([`SkillTuning::of_tier`], A244).
    floor: f32,
    ceiling: f32,
}

impl Skill {
    /// A crew of bots of `tier` in a match of `shape`: its tier's start, floor and ceiling.
    pub(super) fn new(tuning: &SkillTuning, tier: BotTier, shape: Sides) -> Self {
        let row = tuning.of_tier(tier);
        Self {
            skill: row.start,
            shape,
            path: DialPath { start: row.start, lowest: row.start, highest: row.start, steps: 0 },
            floor: row.min,
            ceiling: row.max,
            steps_down: 0,
            steps_up: 0,
            duels: VecDeque::new(),
            new_duels: 0,
            last_look: 0,
            reset: None,
        }
    }

    /// [A392] The step count the last step set back to 0 (the way it counted, and its count), once.
    pub(super) fn take_reset(&mut self) -> Option<(StepWay, u32)> {
        self.reset.take()
    }

    pub(super) fn duel(&mut self, duel: Duel) {
        self.duels.push_back(duel);
        self.new_duels += 1;
    }

    /// Where it has been, for the match-end log.
    pub(super) fn line(&self) -> String {
        let DialPath { start, lowest, highest, steps } = self.path;
        format!("from {start:.2} to {:.2} in {steps} steps (lowest {lowest:.2}, highest {highest:.2})", self.skill)
    }

    /// The skill of a life that begins now, with the score's part `by_score` (`score_skill::ScoreSkill::part`) on the dial's. A side
    /// behind, over 0: its aim and its tactics gain it, to at most [`OVER_CEILING`] over the tier's ceiling. A side ahead, under 0:
    /// its aim loses it, its tactics keep the dial's. Never outside 0 to 1; with no part, the dial's.
    pub(super) fn life(&self, by_score: f32) -> LifeSkill {
        let whole = (self.skill + by_score.max(0.0)).min(self.ceiling + OVER_CEILING).clamp(0.0, 1.0);
        LifeSkill { aim: (whole + by_score.min(0.0)).max(0.0), ..LifeSkill::even(whole) }
    }

    /// The duels it keeps, for the tests of who books one.
    #[cfg(test)]
    pub(super) fn duels_kept(&self) -> usize {
        self.duels.len()
    }

    /// Its last look, for the bench's tally of it: when it was, and the K/D of its window, none with too few duels to go by.
    #[cfg(test)]
    pub(super) fn last_look(&self, tuning: &SkillTuning) -> (u32, Option<f32>) {
        let (kd, duels) = self.kd(self.last_look, tuning.window_s * 1000);
        (self.last_look, (duels >= tuning.min_events).then_some(kd))
    }

    /// The bots' K/D against humans over the window, and how many duels.
    fn kd(&self, now: u32, window_ms: u32) -> (f32, u32) {
        let recent = self.duels.iter().filter(|d| d.time + window_ms >= now);
        let (won, lost) = recent.fold((0u32, 0u32), |(w, l), d| {
            if d.bot_won { (w + 1, l) } else { (w, l + 1) }
        });
        (won as f32 / lost.max(1) as f32, won + lost)
    }

    /// Every `every_s`: a step outside the dead band, kept inside the tier's
    /// bracket. [RL1] Only when a duel was booked since the last step: one
    /// bad minute no longer steps on for the whole window. Returns what it
    /// did, if anything (for the log).
    pub(super) fn balance(&mut self, now: u32, tuning: &SkillTuning) -> Option<Balance> {
        if now < self.last_look + tuning.every_s * 1000 {
            return None;
        }
        self.last_look = now;
        let window = tuning.window_s * 1000;
        self.duels.retain(|d| d.time + window >= now);
        let (kd, events) = self.kd(now, window);
        if events < tuning.min_events {
            return None;
        }
        let (low, high) = tuning.kd_band(self.shape);
        let way = if kd > high {
            StepWay::Down
        } else if kd < low {
            StepWay::Up
        } else {
            return None;
        };
        if self.new_duels == 0 {
            return Some(Balance::Held { skill: self.skill, kd });
        }
        let new_duels = std::mem::take(&mut self.new_duels);
        let before = self.skill;
        self.step(way, tuning);
        Some(Balance::Stepped { before, after: self.skill, kd, new_duels })
    }

    /// One damped step `way` (`step / min(steps that way, 10)`), the other way's count set back to 0, kept inside the tier's
    /// bracket.
    fn step(&mut self, way: StepWay, tuning: &SkillTuning) {
        match way {
            StepWay::Down => {
                if self.steps_up > 0 {
                    self.reset = Some((StepWay::Up, self.steps_up));
                    self.steps_up = 0;
                }
                self.steps_down += 1;
                self.skill -= tuning.step / self.steps_down.min(10) as f32;
            }
            StepWay::Up => {
                if self.steps_down > 0 {
                    self.reset = Some((StepWay::Down, self.steps_down));
                    self.steps_down = 0;
                }
                self.steps_up += 1;
                self.skill += tuning.step / self.steps_up.min(10) as f32;
            }
        }
        self.skill = self.skill.clamp(self.floor, self.ceiling);
        self.path.lowest = self.path.lowest.min(self.skill);
        self.path.highest = self.path.highest.max(self.skill);
        self.path.steps += 1;
    }
}

/// Smooth `[0, 1]` high-skill readiness ramp across `skill` `0.60 -> 0.75`: exact `0.0` at
/// `skill <= 0.60` (the play before the ramp) and `1.0` from `skill >= 0.75`, where the bots of levels 11-15 start.
pub(super) fn high_skill_readiness(skill: TacticsSkill) -> f32 {
    let skill = skill.get();
    if skill.is_nan() || skill <= 0.60 {
        0.0
    } else if skill >= 0.75 {
        1.0
    } else {
        ((skill - 0.60) / 0.15).clamp(0.0, 1.0)
    }
}

/// `a` to `b` by `t` in `[0, 1]`.
pub(super) fn mix(range: (f32, f32), t: f32) -> f32 {
    range.0 + (range.1 - range.0) * t.clamp(0.0, 1.0)
}

/// [fix-team 5] A life's key for the advanced tactics split by lives (T6 smoke, T8 traps): a hash of the match's static seed,
/// the place and the life's spawn time. Never a draw of the bot's own RNG, so paired bench runs keep every other draw.
pub(super) fn life_key(seed: u32, place: usize, spawned: u32) -> u64 {
    splitmix((u64::from(seed) << 32 | u64::from(spawned)) ^ (place as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15))
}

/// [fix-team 5] Whether the life of `key` uses `tactic` at `share`: its own draw for the tactic, under the share (a share of 1
/// or more: every life).
pub(super) fn life_uses(key: u64, tactic: crate::v026g::bots::tuning::Tactic, share: f32) -> bool {
    if share >= 1.0 {
        return true;
    }
    let draw = splitmix(key ^ (tactic as u64 + 1).wrapping_mul(0xD1B5_4A32_D192_ED03));
    ((draw >> 40) as f32 / (1u64 << 24) as f32) < share
}

/// SplitMix64's finaliser: a well-mixed 64-bit hash of `z`.
fn splitmix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// [fix-team 5] How often a bot of `skill` uses an advanced tactic of `row` (`LOSING-TEAM-ROOT-CAUSE.md` §6.3): a smoothstep
/// from `row.floor` at skill 0 to exactly 1 at `today`, and from 1 there to `row.top` at `top_at` and over. At `today`
/// the share is 1.0 exactly, so a score times it is the same float: a team at `today` plays as before.
pub(super) fn tactic_share(skill: f32, today: f32, top_at: f32, row: crate::v026g::bots::tuning::TacticRow) -> f32 {
    let smooth = |t: f32| t * t * (3.0 - 2.0 * t);
    if skill < today {
        let x = (skill / today).clamp(0.0, 1.0);
        row.floor + (1.0 - row.floor) * smooth(x)
    } else {
        let y = ((skill - today) / (top_at - today)).clamp(0.0, 1.0);
        1.0 + (row.top - 1.0) * smooth(y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::bots::objective::TeamMode;

    /// [fix-team 5] The share at its anchors: the floor at 0, exactly 1 at today, the top at top_at and over; rising.
    #[test]
    fn a_tactic_share_is_its_floor_at_0_one_at_today_and_its_top_at_the_ceiling() {
        use crate::v026g::bots::tuning::TacticRow;
        let row = TacticRow { floor: 0.3, top: 1.3 };
        assert_eq!(tactic_share(0.0, 0.6, 0.9, row), 0.3);
        assert_eq!(tactic_share(0.6, 0.6, 0.9, row), 1.0);
        assert!((tactic_share(0.9, 0.6, 0.9, row) - 1.3).abs() < 1e-6 && tactic_share(1.0, 0.6, 0.9, row) == tactic_share(0.9, 0.6, 0.9, row));
        let steps: Vec<f32> = (0..=10).map(|i| tactic_share(i as f32 / 10.0, 0.6, 0.9, row)).collect();
        assert!(steps.windows(2).all(|w| w[0] <= w[1]), "{steps:?}");
        // Between the floor and 1: halfway up at half of today, close under 1 at the lowest tier's start (0.5).
        assert!((tactic_share(0.3, 0.6, 0.9, row) - 0.65).abs() < 1e-6);
        assert!(tactic_share(0.5, 0.6, 0.9, row) > 0.9 && tactic_share(0.5, 0.6, 0.9, row) < 1.0);
    }

    /// [fix-team 5] Lives split by their own draw: every life at a share of 1, about the share of lives below it.
    #[test]
    fn lives_use_a_tactic_by_its_share() {
        use crate::v026g::bots::tuning::Tactic;
        let keys: Vec<u64> = (0..2_000u32).map(|i| life_key(7, (i % 16) as usize, i * 8_000)).collect();
        assert!(keys.iter().all(|&k| life_uses(k, Tactic::Smoke, 1.0)));
        let used = keys.iter().filter(|&&k| life_uses(k, Tactic::Smoke, 0.3)).count();
        assert!((500..700).contains(&used), "{used} of 2000 at 0.3");
        let both = keys.iter().filter(|&&k| life_uses(k, Tactic::Smoke, 0.3) && life_uses(k, Tactic::Traps, 0.3)).count();
        assert!(both < used, "the tactics draw apart");
    }

    #[test]
    fn a_team_behind_late_grows_aggressive_by_degrees() {
        let tuning = ModTuning::default();
        let mut mods = Mods::default();
        let behind = MatchSignals {
            score_gap: Some(-2.0),
            time_left_s: 60.0,
            ..MatchSignals::default()
        };
        let before = mods.aggression;
        mods.update(&behind, &tuning);
        let once = mods.aggression;
        assert!(once > before && once < 0.95, "smoothed: {once}");
        for _ in 0..30 {
            mods.update(&behind, &tuning);
        }
        assert!(mods.aggression > 0.7, "{}", mods.aggression);
        let mut slight = Mods::default();
        for _ in 0..30 {
            slight.update(
                &MatchSignals {
                    score_gap: Some(1.0),
                    time_left_s: 800.0,
                    ..MatchSignals::default()
                },
                &tuning,
            );
        }
        assert!(slight.aggression < 0.2, "{}", slight.aggression);
        let mut ahead = Mods::default();
        for _ in 0..30 {
            ahead.update(
                &MatchSignals {
                    score_gap: Some(3.0),
                    time_left_s: 800.0,
                    ..MatchSignals::default()
                },
                &tuning,
            );
        }
        assert!(ahead.aggression >= 0.25 && ahead.aggression < 0.30, "{}", ahead.aggression);
    }

    #[test]
    fn high_skill_readiness_is_zero_up_to_060_and_one_from_075() {
        let readiness = |skill: f32| high_skill_readiness(TacticsSkill(skill));
        assert_eq!(readiness(0.0), 0.0);
        assert_eq!(readiness(0.3), 0.0);
        assert_eq!(readiness(0.6), 0.0);
        assert_eq!(readiness(f32::NAN), 0.0);
        assert!((readiness(0.675) - 0.5).abs() < 1e-5);
        assert_eq!(readiness(0.75), 1.0);
        assert_eq!(readiness(0.90), 1.0);
        assert_eq!(readiness(1.0), 1.0);
    }

    #[test]
    fn behind_scales_linearly_from_zero_to_three_points_down() {
        let at = |gap| MatchSignals { score_gap: Some(gap), ..MatchSignals::default() }.behind();
        assert_eq!(at(2.0), 0.0);
        assert_eq!(at(0.0), 0.0);
        assert!((at(-1.0) - 1.0 / 3.0).abs() < 1e-6);
        assert!((at(-2.0) - 2.0 / 3.0).abs() < 1e-6);
        assert_eq!(at(-3.0), 1.0);
        assert_eq!(at(-6.0), 1.0);
        // A lone side has no gap: never behind, and a consideration on the gap reads none.
        let none = MatchSignals { score_gap: None, ..MatchSignals::default() };
        assert_eq!((none.behind(), none.input(Input::ScoreGap)), (0.0, None));
    }

    #[test]
    fn comfortable_lead_deturtles_aggression_without_touching_risk_or_urgency() {
        let tuning = ModTuning::default();
        for gap in [2.0_f32, 3.0_f32, 5.0_f32] {
            let mut mods = Mods::default();
            for _ in 0..60 {
                mods.update(
                    &MatchSignals {
                        score_gap: Some(gap),
                        time_left_s: 800.0,
                        enemies_dead: 0.0,
                        ..MatchSignals::default()
                    },
                    &tuning,
                );
            }
            assert!(mods.aggression >= 0.25 && mods.aggression < 0.26, "gap={gap}: {}", mods.aggression);
            assert!((mods.risk - tuning.min).abs() < 1e-4, "risk stays at min: {}", mods.risk);
            assert!(
                (mods.objective_urgency - tuning.min).abs() < 1e-4,
                "urgency stays at min: {}",
                mods.objective_urgency
            );
        }
        // Jumping straight into >= 2.0 lead from an earlier low aggression lifts immediately to >= 0.25.
        let mut from_low = Mods { aggression: 0.10, risk: 0.10, objective_urgency: 0.10 };
        from_low.update(
            &MatchSignals { score_gap: Some(2.0), time_left_s: 800.0, ..MatchSignals::default() },
            &tuning,
        );
        assert!(from_low.aggression >= 0.25, "immediate floor: {}", from_low.aggression);
        assert_eq!(from_low.risk, 0.10);
        assert_eq!(from_low.objective_urgency, 0.10);

        // Symmetric: holds identically for team 0 or team 1 leading by 2+ batteries.
        let view_t0 = MatchView {
            world_time: 1_000,
            mode: Mode::Teams(TeamMode::Batteries),
            time_left_s: 800.0,
            standing: crate::v026g::bots::view::Standing::Teams { points: [4, 2], can_respawn: [true, true] },
            ..MatchView::for_test(1_000, Vec::new())
        };
        let mut view_t1 = view_t0.clone();
        view_t1.standing.set_points([2, 4]);
        let sig_t0 = MatchSignals::read(&view_t0, Side::FIRST, 1e6, |_| false);
        let sig_t1 = MatchSignals::read(&view_t1, Side::SECOND, 1e6, |_| false);
        assert_eq!(sig_t0.score_gap, Some(2.0));
        assert_eq!(sig_t1.score_gap, Some(2.0));
        let (mut m0, mut m1) = (Mods::default(), Mods::default());
        for _ in 0..40 {
            m0.update(&sig_t0, &tuning);
            m1.update(&sig_t1, &tuning);
        }
        assert_eq!(m0, m1);
        assert!(m0.aggression >= 0.25);
    }

    #[test]
    fn skill_steps_outside_the_dead_band_in_damped_steps() {
        let tuning = SkillTuning::default();
        let mut skill = Skill::new(&tuning, BotTier::default(), Sides::Teams);
        // Bots win 8 of 10: too strong, a step down.
        for k in 0..10 {
            skill.duel(Duel {
                time: 1_000 + k * 1_000,
                bot_won: k < 8,
            });
        }
        let (before, after, kd) = stepped(skill.balance(60_000, &tuning));
        assert!(after < before && kd > tuning.kd_high);
        // Not again before `every_s` (30 s); in the band nothing changes.
        assert!(skill.balance(75_000, &tuning).is_none());
        let mut even = Skill::new(&tuning, BotTier::default(), Sides::Teams);
        for k in 0..10 {
            even.duel(Duel {
                time: k * 1_000,
                bot_won: k % 2 == 0,
            });
        }
        assert!(even.balance(60_000, &tuning).is_none());
        // Steps shrink: the second is half the first.
        let first = before - after;
        for k in 0..10 {
            skill.duel(Duel {
                time: 61_000 + k * 1_000,
                bot_won: true,
            });
        }
        let (b2, a2, _) = stepped(skill.balance(120_000, &tuning));
        assert!(((b2 - a2) - first / 2.0).abs() < 1e-4);
    }

    /// Each shape has its own dead band: even fights are inside a team's and over a lone room's (its bots are to lose more than
    /// they win), three won of five lost inside the lone room's and under a team's.
    #[test]
    fn a_lone_room_has_a_dead_band_of_its_own() {
        let tuning = SkillTuning::default();
        let step = |shape, won: u32, lost: u32| {
            let mut skill = Skill::new(&tuning, BotTier::Mid, shape);
            for k in 0..won + lost {
                skill.duel(Duel { time: 1_000 + k * 1_000, bot_won: k < won });
            }
            skill.balance(60_000, &tuning);
            (skill.skill - skill.path.start).partial_cmp(&0.0).unwrap()
        };
        use std::cmp::Ordering::{Equal, Greater, Less};
        assert_eq!((step(Sides::Teams, 5, 5), step(Sides::Own, 5, 5)), (Equal, Less));
        assert_eq!((step(Sides::Teams, 6, 10), step(Sides::Own, 6, 10)), (Greater, Equal));
        assert_eq!((step(Sides::Teams, 2, 8), step(Sides::Own, 2, 8)), (Greater, Greater));
    }

    /// The path the log gives: the start, the lowest and the highest skill and every step, both ways.
    #[test]
    fn the_dial_keeps_its_path() {
        let tuning = SkillTuning::default();
        let mut skill = Skill::new(&tuning, BotTier::Mid, Sides::Own);
        let start = skill.skill;
        assert_eq!(skill.path, DialPath { start, lowest: start, highest: start, steps: 0 });
        let mut look = |minute: u32, bot_won: bool| {
            for k in 0..10 {
                skill.duel(Duel { time: minute * 400_000 + k * 1_000, bot_won });
            }
            skill.balance(minute * 400_000 + 30_000, &tuning);
            skill.skill
        };
        let after = [look(1, true), look(2, false), look(3, false)];
        assert!(after[0] < start && after[2] > start, "{after:?}");
        assert_eq!(skill.path, DialPath { start, lowest: after[0], highest: after[2], steps: 3 });
    }

    /// The score's part on the dial's skill, by tier: a side behind gains it whole, tactics too, to at most a tenth over the tier's
    /// ceiling; a side ahead loses it in its aim alone; none is the dial's own, bit for bit; never outside 0 to 1.
    #[test]
    fn a_lifes_skill_is_the_dials_with_the_scores_part() {
        let tuning = SkillTuning::default();
        for tier in [BotTier::Low, BotTier::Six, BotTier::Mid, BotTier::High] {
            let row = tuning.of_tier(tier);
            let mut dial = Skill::new(&tuning, tier, Sides::Teams);
            for skill in [row.min, row.start, row.max] {
                dial.skill = skill;
                assert_eq!(dial.life(0.0), LifeSkill::even(skill), "{tier:?} at {skill}");
                let behind = dial.life(0.3);
                assert_eq!(behind, LifeSkill::even((skill + 0.3).min(row.max + 0.1).min(1.0)), "{tier:?} at {skill}");
                assert!(behind.aim > skill || skill == 1.0, "{tier:?} at {skill}: also over a ceiling under the scale's top");
                let ahead = dial.life(-0.2);
                assert_eq!((ahead.aim, ahead.tactics), ((skill - 0.2).max(0.0), TacticsSkill(skill)), "{tier:?} at {skill}");
                for part in [-1.0, -0.2, 0.2, 1.0] {
                    let life = dial.life(part);
                    assert!([life.aim, life.tactics.get()].iter().all(|skill| (0.0..=1.0).contains(skill)), "{tier:?} {life:?}");
                }
            }
        }
    }

    /// A look's step: before, after, K/D (a panic for anything else).
    fn stepped(look: Option<Balance>) -> (f32, f32, f32) {
        match look {
            Some(Balance::Stepped { before, after, kd, .. }) => (before, after, kd),
            other => panic!("no step: {other:?}"),
        }
    }

    /// [RL1] No second step without a duel booked since the first; a new duel allows one, and the log hears how many.
    #[test]
    fn skill_steps_only_after_a_new_duel() {
        let tuning = SkillTuning::default();
        let mut skill = Skill::new(&tuning, BotTier::default(), Sides::Teams);
        for k in 0..5 {
            skill.duel(Duel { time: 1_000 + k * 1_000, bot_won: true });
        }
        let look = skill.balance(30_000, &tuning);
        assert!(matches!(look, Some(Balance::Stepped { new_duels: 5, .. })), "{look:?}");
        let held_at = skill.skill;
        // The same five duels, still in the window: held, every look.
        for at in [60_000, 90_000, 120_000] {
            assert_eq!(skill.balance(at, &tuning), Some(Balance::Held { skill: held_at, kd: 5.0 }));
        }
        assert_eq!(skill.skill, held_at);
        // One new duel: one step, then held again.
        skill.duel(Duel { time: 125_000, bot_won: true });
        let look = skill.balance(150_000, &tuning);
        assert!(matches!(look, Some(Balance::Stepped { new_duels: 1, .. })), "{look:?}");
        assert!(skill.skill < held_at);
        assert!(matches!(skill.balance(180_000, &tuning), Some(Balance::Held { .. })));
    }

    /// [RL1] The replay of 0e44747b (Fort, TDM, `skill-dial-and-rules.md` RL1): the human lost duels at 57.6, 149.9, 174.0,
    /// 229.2 and 447.9 s and won one at 173.0 s. Before RL1 the dial stepped down every look from 180 s to 450 s on those
    /// six duels; with a new duel needed it steps at 180 s, at 240 s (the duel of 229.2 s) and at 450 s (447.9 s), and none
    /// between 241 and 426 s.
    #[test]
    fn the_replay_of_0e44747b_takes_no_step_without_a_new_duel() {
        let duels = [(57_600, true), (149_900, true), (173_000, false), (174_000, true), (229_200, true), (447_900, true)];
        let steps = |tuning: &SkillTuning| {
            let mut skill = Skill::new(tuning, BotTier::High, Sides::Teams);
            let mut booked = duels.iter().peekable();
            let mut steps = Vec::new();
            // The commander's tick, every 100 ms; each duel booked at its world.
            for now in (0..=460_000u32).step_by(100) {
                while let Some(&&(time, bot_won)) = booked.peek().filter(|d| d.0 <= now) {
                    skill.duel(Duel { time, bot_won });
                    booked.next();
                }
                if let Some(Balance::Stepped { .. }) = skill.balance(now, tuning) {
                    steps.push(now / 1000);
                }
            }
            steps
        };
        let new = steps(&SkillTuning::default());
        assert_eq!(new, [180, 240, 450]);
        assert!(new.iter().all(|&s| !(241..=426).contains(&s)));
    }

    #[test]
    fn each_tier_starts_at_its_skill_and_stays_in_its_bracket() {
        let tuning = SkillTuning::default();
        // Level 6 shares the lower bracket, including its floor and ceiling.
        for (tier, start, floor, ceiling) in [
            (BotTier::Low, 0.5, 0.2, 0.9),
            (BotTier::Six, 0.5, 0.2, 0.9),
            (BotTier::Mid, 0.6, 0.2, 1.0),
            (BotTier::High, 0.75, 0.3, 1.0),
        ] {
            let mut skill = Skill::new(&tuning, tier, Sides::Teams);
            assert_eq!(skill.skill, start, "{tier:?}");
            // The bots win every duel for ten minutes: down to the floor,
            // never under it.
            for minute in 0..10u32 {
                for k in 0..10 {
                    skill.duel(Duel {
                        time: minute * 60_000 + k * 1_000,
                        bot_won: true,
                    });
                }
                skill.balance(minute * 60_000 + 30_000, &tuning);
            }
            assert!(
                skill.skill >= floor - 1e-6 && skill.skill < start,
                "{tier:?} {}",
                skill.skill
            );
            // They lose every duel for an hour: up to the tier's ceiling, never over it.
            for minute in 10..70u32 {
                for k in 0..10 {
                    skill.duel(Duel {
                        time: minute * 60_000 + k * 1_000,
                        bot_won: false,
                    });
                }
                skill.balance(minute * 60_000 + 30_000, &tuning);
            }
            assert!(
                (skill.skill - ceiling).abs() < 1e-6,
                "{tier:?} {}",
                skill.skill
            );
        }
        // A tier with no row: the old `start`, `min` and `max`.
        let old = SkillTuning {
            tiers: Default::default(),
            ..SkillTuning::default()
        };
        assert_eq!(Skill::new(&old, BotTier::High, Sides::Teams).skill, old.start);
        assert_eq!(old.of_tier(BotTier::High).max, old.max);
        // The JSON names a tier by its band.
        let json = r#"{"tiers":{"9-10":{"start":0.8,"min":0.4,"max":0.9}}}"#;
        let file: SkillTuning = serde_json::from_str(json).unwrap();
        assert_eq!(file.of_tier(BotTier::Mid).start, 0.8);
        assert_eq!(file.of_tier(BotTier::Low).start, file.start);
        // A ceiling over the scale's top is held to it, a start over its ceiling to the ceiling.
        use super::super::tuning::{SkillBracket, TierSkill};
        let wide = SkillTuning {
            max: 0.7,
            tiers: [(SkillBracket::High, TierSkill { start: 0.85, min: 0.3, max: 0.9 })].into_iter().collect(),
            ..SkillTuning::default()
        };
        assert_eq!(wide.of_tier(BotTier::High), TierSkill { start: 0.7, min: 0.3, max: 0.7 });
    }
}
