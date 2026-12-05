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
//!    at its next respawn; it changes only the aim and the noticing delay,
//!    never what bots know. [ally dial] The bots on a human's team (and
//!    no human on the other) step by the score instead ([`Dial`]).

use std::collections::VecDeque;

use super::curve::Input;
use super::tuning::{BotTier, GapRule, ModTuning, SkillTuning};
use super::view::{MatchView, Mode, PlaceView};

/// What the commander of `team` reads of the match.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MatchSignals {
    pub team: u8,
    pub mode: Option<Mode>,
    pub score_gap: f32,
    pub time_left_s: f32,
    /// `[0, 1]` of the play time gone.
    pub progress: f32,
    pub alive_ours: usize,
    pub alive_theirs: usize,
    /// The share of the enemy team dead (waiting to respawn).
    pub enemies_dead: f32,
    /// Seconds since a battery of ours was taken (large if none).
    pub since_theft_s: f32,
    pub humans: usize,
}

impl MatchSignals {
    /// `back`: a dead place counted as alive ([Gap 13] its respawn time has come, `think.respawn_times`).
    pub fn read(view: &MatchView, team: u8, since_theft_s: f32, back: impl Fn(&PlaceView) -> bool) -> Self {
        Self::read_full_at(view, team, since_theft_s, back, None)
    }

    /// [`Self::read`] with Team Deathmatch's gap fully behind at `full_tickets` ([fix-team 4] `tdm.gap_full_tickets`,
    /// `ObjectiveMap::score_gap_full_at`; `None`: a tenth a ticket).
    pub fn read_full_at(view: &MatchView, team: u8, since_theft_s: f32, back: impl Fn(&PlaceView) -> bool, full_tickets: Option<f32>) -> Self {
        let count = |ours: bool, alive: bool| {
            view.places
                .iter()
                .filter(|p| p.present && (p.team == team) == ours && (!alive || p.alive || back(p)))
                .count()
        };
        let theirs_all = count(false, false).max(1);
        Self {
            team,
            mode: Some(view.mode),
            score_gap: view.objective().score_gap_full_at(view, team, full_tickets),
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

    /// A signal as a consideration's input.
    pub fn input(&self, input: Input) -> Option<f32> {
        Some(match input {
            Input::TimeLeft => self.time_left_s,
            Input::ScoreGap => self.score_gap,
            Input::EnemiesDead => self.enemies_dead,
            Input::SinceTheft => self.since_theft_s,
            Input::BehindLate => self.behind_late(),
            Input::TimeLeftBehind => self.time_left_behind(),
            _ => return None,
        })
    }

    /// Behind on points, `[0, 1]`: 1 from [`BEHIND_FULL`] points down.
    pub fn behind(&self) -> f32 {
        (-self.score_gap / BEHIND_FULL).clamp(0.0, 1.0)
    }

    /// Behind on points, late in the match, `[0, 1]`: [`Self::behind`]
    /// times the play time gone, full from [`LATE_FULL`] of it. A team
    /// far behind with little time left gains nothing by holding a spot
    /// (in the owner's match of 2026-10-16 the bots 1-3 to 1-5 behind
    /// spent 26 % of their time in hold plays).
    pub fn behind_late(&self) -> f32 {
        self.behind() * (self.progress / LATE_FULL).clamp(0.0, 1.0)
    }

    /// Where the team stands on points (`dead_band`: a gap this small or smaller is level). The one score state every team-level
    /// rule reads (A296's team plan, A297's TDM tactics), from the HUD's points like the rest of the signals.
    pub fn standing(&self, dead_band: f32) -> Standing {
        if self.score_gap > dead_band {
            Standing::Ahead(self.score_gap)
        } else if self.score_gap < -dead_band {
            Standing::Behind(-self.score_gap)
        } else {
            Standing::Level
        }
    }

    /// Seconds left, fewer the farther behind: down to half at
    /// [`BEHIND_FULL`] points behind, so a team far behind starts the
    /// endgame (play 16, late denial) earlier.
    pub fn time_left_behind(&self) -> f32 {
        self.time_left_s * (1.0 - 0.5 * self.behind())
    }
}

/// A team's standing on points ([`MatchSignals::standing`]): ahead or behind by how many points (positive), or level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Standing {
    Ahead(f32),
    Level,
    Behind(f32),
}

/// [`MatchSignals::behind`] is full this many points behind.
pub const BEHIND_FULL: f32 = 3.0;
/// [`MatchSignals::behind_late`] is full from this share of the play time
/// gone.
pub const LATE_FULL: f32 = 0.75;

/// A team's modifiers, `[min, max]`.
#[derive(Clone, Debug, PartialEq)]
pub struct Mods {
    pub aggression: f32,
    pub risk: f32,
    pub objective_urgency: f32,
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
    pub fn update(&mut self, signals: &MatchSignals, tuning: &ModTuning) {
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
        let aggression_min = if signals.score_gap >= 2.0 {
            tuning.min.max(0.25).min(tuning.max)
        } else {
            tuning.min
        };
        step(&mut self.aggression, aggression, aggression_min);
        if signals.score_gap >= 2.0 {
            self.aggression = self.aggression.max(aggression_min);
        }
        step(&mut self.risk, risk, tuning.min);
        step(&mut self.objective_urgency, urgency, tuning.min);
    }

    pub fn input(&self, input: Input) -> Option<f32> {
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
pub struct Duel {
    pub time: u32,
    /// The bot killed the human (else the human killed the bot).
    pub bot_won: bool,
}

/// [A392] Which way a self-balancing step went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepWay {
    Down,
    Up,
}

/// What a look of the self-balancing did ([`Skill::balance`]), for the commander's log.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Balance {
    /// A step: the skill before and after it, the K/D against humans over the window, and the duels booked since the last
    /// step (all of the match's before the first).
    Stepped { before: f32, after: f32, kd: f32, new_duels: u32 },
    /// [RL1] The K/D is outside the band, but no duel was booked since the last step: the skill is held where it is.
    Held { skill: f32, kd: f32 },
    /// [ally dial] A step of the human's side by the score ([`Dial::Score`]): the skill before and after it, the score read,
    /// and which way.
    Score { before: f32, after: f32, read: ScoreRead, way: StepWay },
}

/// [ally dial] What drives a team's skill dial at a look of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Dial<'a> {
    /// Its bots' duels against the humans of the other team (play 23, the enemy dial): a team with no human, or both teams
    /// with humans (each side's bots then duel the other side's humans), or Timed Batteries.
    Duels,
    /// The score, by the mode's rule: the team has a human and the other team none (several humans on one team are one
    /// side), in Batteries or Team Deathmatch.
    Score { rule: &'a GapRule, read: ScoreRead },
}

impl<'a> Dial<'a> {
    /// The dial of `team` in the match `view` shows (the bench's stand-in human counts as a human, as the commander's view
    /// has him).
    pub fn of(view: &MatchView, team: u8, tuning: &'a SkillTuning) -> Self {
        let humans = |ours: bool| view.places.iter().any(|p| p.present && !p.bot && (p.team == team) == ours);
        Self::by(tuning, view.mode, [humans(true), humans(false)], ScoreRead::of(view, team))
    }

    /// The dial of a team in `mode` with `humans` (on its own team, on the other) at the score `read`.
    pub fn by(tuning: &'a SkillTuning, mode: Mode, humans: [bool; 2], read: ScoreRead) -> Self {
        let ally = &tuning.ally;
        if humans != [true, false] {
            return Self::Duels;
        }
        // Timed Batteries has no live data for a rule: its dial stays on duels, which a one-human team never books.
        let rule = match mode {
            Mode::Batteries => &ally.batteries,
            Mode::TeamDeathmatch => &ally.tdm,
            Mode::TimedBatteries => return Self::Duels,
        };
        Self::Score { rule, read }
    }
}

/// [ally dial] The score as the ally dial reads it: the team's points and the other's (batteries home; tickets left in Team
/// Deathmatch), and whether half the play time is gone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScoreRead {
    pub ours: u32,
    pub theirs: u32,
    pub second_half: bool,
}

impl ScoreRead {
    pub fn of(view: &MatchView, team: u8) -> Self {
        Self {
            ours: view.points[usize::from(team & 1)],
            theirs: view.points[usize::from(!team & 1)],
            second_half: view.total_s > 0.0 && view.time_left_s <= view.total_s / 2.0,
        }
    }

    /// Ours minus theirs: below 0 behind.
    pub fn gap(&self) -> i64 {
        i64::from(self.ours) - i64::from(self.theirs)
    }

    /// Which way `rule` steps at this score, if it does: up behind by its half's `up_*` or more, down ahead by `down_*` or
    /// more.
    pub fn way(&self, rule: &GapRule) -> Option<StepWay> {
        let (up, down) = if self.second_half {
            (rule.up_second_half, rule.down_second_half)
        } else {
            (rule.up_first_half, rule.down_first_half)
        };
        let gap = self.gap();
        if up.is_some_and(|up| -gap >= i64::from(up)) {
            Some(StepWay::Up)
        } else if down.is_some_and(|down| gap >= i64::from(down)) {
            Some(StepWay::Down)
        } else {
            None
        }
    }
}

/// A team's skill and its self-balancing (play 23).
#[derive(Clone, Debug)]
pub struct Skill {
    pub skill: f32,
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
    /// A team of bots of `tier`: its tier's start, floor and ceiling.
    pub fn new(tuning: &SkillTuning, tier: BotTier) -> Self {
        let row = tuning.of_tier(tier);
        Self {
            skill: row.start,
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
    pub fn take_reset(&mut self) -> Option<(StepWay, u32)> {
        self.reset.take()
    }

    pub fn duel(&mut self, duel: Duel) {
        self.duels.push_back(duel);
        self.new_duels += 1;
    }

    /// The bots' K/D against humans over the window, and how many duels.
    pub fn kd(&self, now: u32, window_ms: u32) -> (f32, u32) {
        let recent = self.duels.iter().filter(|d| d.time + window_ms >= now);
        let (won, lost) = recent.fold((0u32, 0u32), |(w, l), d| {
            if d.bot_won { (w + 1, l) } else { (w, l + 1) }
        });
        (won as f32 / lost.max(1) as f32, won + lost)
    }

    /// Every `every_s`: a step outside the dead band, kept inside the tier's
    /// bracket. [RL1] Only when a duel was booked since the last step: one
    /// bad minute no longer steps on for the whole window. [ally dial] With
    /// [`Dial::Score`], a step while the score's gap holds instead, the duels
    /// not read. Returns what it did, if anything (for the log).
    pub fn balance(&mut self, now: u32, tuning: &SkillTuning, dial: Dial) -> Option<Balance> {
        if now < self.last_look + tuning.every_s * 1000 {
            return None;
        }
        self.last_look = now;
        let window = tuning.window_s * 1000;
        self.duels.retain(|d| d.time + window >= now);
        if let Dial::Score { rule, read } = dial {
            let way = read.way(rule)?;
            let before = self.skill;
            self.step(way, tuning);
            return Some(Balance::Score { before, after: self.skill, read, way });
        }
        let (kd, events) = self.kd(now, window);
        if events < tuning.min_events {
            return None;
        }
        let way = if kd > tuning.kd_high {
            StepWay::Down
        } else if kd < tuning.kd_low {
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
    }
}

/// Smooth `[0, 1]` high-skill readiness ramp across `skill` `0.60 -> 0.75`: exact `0.0` at
/// `skill <= 0.60` (preserving Tier 3 `0.60` baseline identity) and `1.0` from `skill >= 0.75`.
pub fn high_skill_readiness(skill: f32) -> f32 {
    if skill.is_nan() || skill <= 0.60 {
        0.0
    } else if skill >= 0.75 {
        1.0
    } else {
        ((skill - 0.60) / 0.15).clamp(0.0, 1.0)
    }
}

/// `a` to `b` by `t` in `[0, 1]`.
pub fn mix(range: (f32, f32), t: f32) -> f32 {
    range.0 + (range.1 - range.0) * t.clamp(0.0, 1.0)
}

/// [fix-team 5] A life's key for the advanced tactics split by lives (T6 smoke, T8 traps): a hash of the match's static seed,
/// the place and the life's spawn time. Never a draw of the bot's own RNG, so paired bench runs keep every other draw.
pub fn life_key(seed: u32, place: usize, spawned: u32) -> u64 {
    splitmix((u64::from(seed) << 32 | u64::from(spawned)) ^ (place as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15))
}

/// [fix-team 5] Whether the life of `key` uses `tactic` at `share`: its own draw for the tactic, under the share (a share of 1
/// or more: every life).
pub fn life_uses(key: u64, tactic: crate::v026g::bots::tuning::Tactic, share: f32) -> bool {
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
pub fn tactic_share(skill: f32, today: f32, top_at: f32, row: crate::v026g::bots::tuning::TacticRow) -> f32 {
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
    use crate::v026g::bots::tuning::AllyDial;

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
        // The tier starts: Low 0.3 and Mid 0.5 below 1, High 0.6 at 1.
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
            score_gap: -2.0,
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
                    score_gap: 1.0,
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
                    score_gap: 3.0,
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
        assert_eq!(high_skill_readiness(0.0), 0.0);
        assert_eq!(high_skill_readiness(0.3), 0.0);
        assert_eq!(high_skill_readiness(0.6), 0.0);
        assert_eq!(high_skill_readiness(f32::NAN), 0.0);
        assert!((high_skill_readiness(0.675) - 0.5).abs() < 1e-5);
        assert_eq!(high_skill_readiness(0.75), 1.0);
        assert_eq!(high_skill_readiness(0.90), 1.0);
        assert_eq!(high_skill_readiness(1.0), 1.0);
    }

    #[test]
    fn behind_scales_linearly_from_zero_to_three_points_down() {
        let at = |gap| MatchSignals { score_gap: gap, ..MatchSignals::default() }.behind();
        assert_eq!(at(2.0), 0.0);
        assert_eq!(at(0.0), 0.0);
        assert!((at(-1.0) - 1.0 / 3.0).abs() < 1e-6);
        assert!((at(-2.0) - 2.0 / 3.0).abs() < 1e-6);
        assert_eq!(at(-3.0), 1.0);
        assert_eq!(at(-6.0), 1.0);
    }

    #[test]
    fn comfortable_lead_deturtles_aggression_without_touching_risk_or_urgency() {
        let tuning = ModTuning::default();
        for gap in [2.0_f32, 3.0_f32, 5.0_f32] {
            let mut mods = Mods::default();
            for _ in 0..60 {
                mods.update(
                    &MatchSignals {
                        score_gap: gap,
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
            &MatchSignals { score_gap: 2.0, time_left_s: 800.0, ..MatchSignals::default() },
            &tuning,
        );
        assert!(from_low.aggression >= 0.25, "immediate floor: {}", from_low.aggression);
        assert_eq!(from_low.risk, 0.10);
        assert_eq!(from_low.objective_urgency, 0.10);

        // Symmetric: holds identically for team 0 or team 1 leading by 2+ batteries.
        let view_t0 = MatchView {
            clock: 1_000,
            world_time: 1_000,
            mode: Mode::Batteries,
            time_left_s: 800.0,
            total_s: 900.0,
            points: [4, 2],
            places: Vec::new(),
            batteries: Vec::new(),
            marks: Vec::new(),
            containers: Vec::new(),
            sounds: Vec::new(),
            deaths: Vec::new(),
            can_respawn: [true, true],
            next_battery: None,
            grenades: Vec::new(),
            smoke: Default::default(),
        };
        let mut view_t1 = view_t0.clone();
        view_t1.points = [2, 4];
        let sig_t0 = MatchSignals::read(&view_t0, 0, 1e6, |_| false);
        let sig_t1 = MatchSignals::read(&view_t1, 1, 1e6, |_| false);
        assert_eq!(sig_t0.score_gap, 2.0);
        assert_eq!(sig_t1.score_gap, 2.0);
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
        let mut skill = Skill::new(&tuning, BotTier::default());
        // Bots win 8 of 10: too strong, a step down.
        for k in 0..10 {
            skill.duel(Duel {
                time: 1_000 + k * 1_000,
                bot_won: k < 8,
            });
        }
        let (before, after, kd) = stepped(skill.balance(60_000, &tuning, Dial::Duels));
        assert!(after < before && kd > tuning.kd_high);
        // Not again before `every_s` (30 s); in the band nothing changes.
        assert!(skill.balance(75_000, &tuning, Dial::Duels).is_none());
        let mut even = Skill::new(&tuning, BotTier::default());
        for k in 0..10 {
            even.duel(Duel {
                time: k * 1_000,
                bot_won: k % 2 == 0,
            });
        }
        assert!(even.balance(60_000, &tuning, Dial::Duels).is_none());
        // Steps shrink: the second is half the first.
        let first = before - after;
        for k in 0..10 {
            skill.duel(Duel {
                time: 61_000 + k * 1_000,
                bot_won: true,
            });
        }
        let (b2, a2, _) = stepped(skill.balance(120_000, &tuning, Dial::Duels));
        assert!(((b2 - a2) - first / 2.0).abs() < 1e-4);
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
        let mut skill = Skill::new(&tuning, BotTier::default());
        for k in 0..5 {
            skill.duel(Duel { time: 1_000 + k * 1_000, bot_won: true });
        }
        let look = skill.balance(30_000, &tuning, Dial::Duels);
        assert!(matches!(look, Some(Balance::Stepped { new_duels: 5, .. })), "{look:?}");
        let held_at = skill.skill;
        // The same five duels, still in the window: held, every look.
        for at in [60_000, 90_000, 120_000] {
            assert_eq!(skill.balance(at, &tuning, Dial::Duels), Some(Balance::Held { skill: held_at, kd: 5.0 }));
        }
        assert_eq!(skill.skill, held_at);
        // One new duel: one step, then held again.
        skill.duel(Duel { time: 125_000, bot_won: true });
        let look = skill.balance(150_000, &tuning, Dial::Duels);
        assert!(matches!(look, Some(Balance::Stepped { new_duels: 1, .. })), "{look:?}");
        assert!(skill.skill < held_at);
        assert!(matches!(skill.balance(180_000, &tuning, Dial::Duels), Some(Balance::Held { .. })));
    }

    /// [ally dial] Which dial a team runs: the score only for a team with a human facing a team with none, in Batteries or
    /// Team Deathmatch; the duels otherwise (both teams with humans: each side's duels).
    #[test]
    fn a_team_with_the_only_humans_runs_the_score_dial() {
        let tuning = SkillTuning::default();
        let read = ScoreRead { ours: 1, theirs: 2, second_half: false };
        let score = |d: Dial| matches!(d, Dial::Score { .. });
        let ally = &tuning.ally;
        assert_eq!(Dial::by(&tuning, Mode::Batteries, [true, false], read), Dial::Score { rule: &ally.batteries, read });
        assert_eq!(Dial::by(&tuning, Mode::TeamDeathmatch, [true, false], read), Dial::Score { rule: &ally.tdm, read });
        // The enemy of the human, no human at all, humans on both sides: duels.
        for humans in [[false, true], [false, false], [true, true]] {
            assert!(!score(Dial::by(&tuning, Mode::Batteries, humans, read)), "{humans:?}");
        }
        // Timed Batteries (no live data): duels.
        assert!(!score(Dial::by(&tuning, Mode::TimedBatteries, [true, false], read)));
    }

    /// [ally dial] The default gaps (`skill-rules-evaluation.md`): Batteries up 3+ behind in the first half, 2+ in the
    /// second, down 4+ ahead; Team Deathmatch up 10+ tickets behind in the second half only, down 30+ ahead.
    #[test]
    fn the_ally_gaps_step_up_behind_and_down_ahead_by_half() {
        let ally = AllyDial::default();
        let way = |rule: &GapRule, ours: u32, theirs: u32, second_half: bool| ScoreRead { ours, theirs, second_half }.way(rule);
        let b = &ally.batteries;
        assert_eq!(way(b, 0, 2, false), None);
        assert_eq!(way(b, 0, 3, false), Some(StepWay::Up));
        assert_eq!(way(b, 1, 3, true), Some(StepWay::Up));
        assert_eq!(way(b, 2, 3, true), None);
        assert_eq!(way(b, 4, 1, false), None);
        assert_eq!(way(b, 5, 1, false), Some(StepWay::Down));
        assert_eq!(way(b, 6, 2, true), Some(StepWay::Down));
        let t = &ally.tdm;
        assert_eq!(way(t, 50, 90, false), None, "no step up in Team Deathmatch's first half");
        assert_eq!(way(t, 50, 59, true), None);
        assert_eq!(way(t, 50, 60, true), Some(StepWay::Up));
        assert_eq!(way(t, 89, 60, false), None);
        assert_eq!(way(t, 90, 60, false), Some(StepWay::Down));
        assert_eq!(way(t, 90, 60, true), Some(StepWay::Down));
        // The half: half the play time gone.
        let mut view = MatchView {
            clock: 0,
            world_time: 0,
            mode: Mode::Batteries,
            time_left_s: 451.0,
            total_s: 900.0,
            points: [1, 4],
            places: Vec::new(),
            batteries: Vec::new(),
            marks: Vec::new(),
            containers: Vec::new(),
            sounds: Vec::new(),
            deaths: Vec::new(),
            can_respawn: [true, true],
            next_battery: None,
            grenades: Vec::new(),
            smoke: Default::default(),
        };
        assert_eq!(ScoreRead::of(&view, 0), ScoreRead { ours: 1, theirs: 4, second_half: false });
        assert_eq!(ScoreRead::of(&view, 1), ScoreRead { ours: 4, theirs: 1, second_half: false });
        view.time_left_s = 450.0;
        assert!(ScoreRead::of(&view, 0).second_half);
        // No human anywhere in the view: duels.
        assert_eq!(Dial::of(&view, 0, &SkillTuning::default()), Dial::Duels);
    }

    /// [ally dial] The score dial: one step a look while the gap holds, of the duel dial's damped size, inside the tier's
    /// bracket; the duels are not read; no gap, no step.
    #[test]
    fn the_score_dial_steps_once_a_look_while_the_gap_holds() {
        let tuning = SkillTuning::default();
        let rule = &tuning.ally.batteries;
        let behind = Dial::Score { rule, read: ScoreRead { ours: 0, theirs: 3, second_half: false } };
        let ahead = Dial::Score { rule, read: ScoreRead { ours: 5, theirs: 1, second_half: true } };
        let level = Dial::Score { rule, read: ScoreRead { ours: 2, theirs: 2, second_half: true } };
        let mut skill = Skill::new(&tuning, BotTier::Mid);
        // Duels the human won by far: the duel dial would step up on them; the score dial only reads the score.
        for k in 0..10 {
            skill.duel(Duel { time: k * 1_000, bot_won: true });
        }
        assert_eq!(skill.balance(30_000, &tuning, level), None);
        let Some(Balance::Score { before, after, read, way }) = skill.balance(60_000, &tuning, behind) else { panic!() };
        assert_eq!((before, read, way), (0.5, ScoreRead { ours: 0, theirs: 3, second_half: false }, StepWay::Up));
        assert!((after - 0.65).abs() < 1e-6, "{after}");
        // Not again before `every_s`.
        assert_eq!(skill.balance(75_000, &tuning, behind), None);
        // Damped: the second step up is half the first.
        let Some(Balance::Score { before, after, .. }) = skill.balance(90_000, &tuning, behind) else { panic!() };
        assert!((after - before - 0.075).abs() < 1e-5, "{before} -> {after}");
        // Up to the tier's ceiling (Mid 0.8), never over it.
        for look in 4..40u32 {
            skill.balance(look * 30_000, &tuning, behind);
        }
        assert!((skill.skill - 0.8).abs() < 1e-6, "{}", skill.skill);
        // Ahead: down, the up count set back (a full step), to the floor (Mid 0.2).
        let Some(Balance::Score { before, after, way: StepWay::Down, .. }) = skill.balance(40 * 30_000, &tuning, ahead) else { panic!() };
        assert!((before - after - 0.15).abs() < 1e-5, "{before} -> {after}");
        for look in 41..120u32 {
            skill.balance(look * 30_000, &tuning, ahead);
        }
        assert!((skill.skill - 0.2).abs() < 1e-6, "{}", skill.skill);
    }

    /// [RL1] The replay of 0e44747b (Fort, TDM, `skill-dial-and-rules.md` RL1): the human lost duels at 57.6, 149.9, 174.0,
    /// 229.2 and 447.9 s and won one at 173.0 s. Before RL1 the dial stepped down every look from 180 s to 450 s on those
    /// six duels; with a new duel needed it steps at 180 s, at 240 s (the duel of 229.2 s) and at 450 s (447.9 s), and none
    /// between 241 and 426 s.
    #[test]
    fn the_replay_of_0e44747b_takes_no_step_without_a_new_duel() {
        let duels = [(57_600, true), (149_900, true), (173_000, false), (174_000, true), (229_200, true), (447_900, true)];
        let steps = |tuning: &SkillTuning| {
            let mut skill = Skill::new(tuning, BotTier::High);
            let mut booked = duels.iter().peekable();
            let mut steps = Vec::new();
            // The commander's tick, every 100 ms; each duel booked at its world.
            for now in (0..=460_000u32).step_by(100) {
                while let Some(&&(time, bot_won)) = booked.peek().filter(|d| d.0 <= now) {
                    skill.duel(Duel { time, bot_won });
                    booked.next();
                }
                if let Some(Balance::Stepped { .. }) = skill.balance(now, tuning, Dial::Duels) {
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
        // The owner's brackets (A244, 2026-11-01): 0-5 0.0-0.6 from 0.3, 6-10 0.2-0.8 from 0.5, 11-15 0.3-0.9 from 0.6.
        for (tier, start, floor, ceiling) in [
            (BotTier::Low, 0.3, 0.0, 0.6),
            (BotTier::Mid, 0.5, 0.2, 0.8),
            (BotTier::High, 0.6, 0.3, 0.9),
        ] {
            let mut skill = Skill::new(&tuning, tier);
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
                skill.balance(minute * 60_000 + 30_000, &tuning, Dial::Duels);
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
                skill.balance(minute * 60_000 + 30_000, &tuning, Dial::Duels);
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
        assert_eq!(Skill::new(&old, BotTier::High).skill, old.start);
        assert_eq!(old.of_tier(BotTier::High).max, old.max);
        // The JSON names a tier by its band.
        let json = r#"{"tiers":{"9-10":{"start":0.8,"min":0.4,"max":0.9}}}"#;
        let file: SkillTuning = serde_json::from_str(json).unwrap();
        assert_eq!(file.of_tier(BotTier::Mid).start, 0.8);
        assert_eq!(file.of_tier(BotTier::Low).start, file.start);
        // A ceiling over the scale's top is held to it, a start over its ceiling to the ceiling.
        use super::super::tuning::TierSkill;
        let wide = SkillTuning {
            max: 0.7,
            tiers: [(BotTier::High, TierSkill { start: 0.85, min: 0.3, max: 0.9 })].into_iter().collect(),
            ..SkillTuning::default()
        };
        assert_eq!(wide.of_tier(BotTier::High), TierSkill { start: 0.7, min: 0.3, max: 0.7 });
    }
}
