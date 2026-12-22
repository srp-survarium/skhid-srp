//! A team's skill follows the score: the more decided a match is, the better the bots of the side behind play, and the worse those
//! of the side ahead aim and react. It comes on top of the difficulty dial (`signals::Skill`), which goes by the kills and deaths
//! against humans and stays as it is; a life takes both at its spawn (`signals::Skill::life`).
//!
//! - **How much**: by the lead in the mode's own points and the minutes left ([`ScoreNow`]), from the table of the tuning
//!   (`tuning/score.rs`). A level match, or a small lead, calls for nothing, and what was given goes back.
//! - **How fast**: a look every `skill.every_s`, as the dial's, and at most [`STEP`] a look ([`ScoreSkill::look`]).
//! - **For whom**: both teams alike, whoever plays in them; a team with no bot has nobody to give it to. Blackout and Faction Wars
//!   reach the bots as Batteries and go by its table. Every player alone: nothing, as a lone side has no one enemy to be behind
//!   (`Runs::TeamsOnly`).

use super::objective::{ByMode, Score, TeamMode};
use super::tuning::SkillTuning;
use super::view::TeamPoints;

/// The most the score's part changes at one look.
const STEP: f32 = 0.05;

/// The least points a side is reckoned to make a minute (tickets it loses, Research's points it earns): a match's first quiet
/// minutes say little of its pace.
const LEAST_PACE: f32 = 1.0;

/// Where a match of two teams stands for one of them.
#[derive(Clone, Copy, Debug)]
pub(super) struct ScoreNow {
    pub(super) mode: TeamMode,
    /// How the mode scores, with the map's numbers.
    pub(super) score: Score,
    pub(super) points: TeamPoints,
    pub(super) time_left_s: f32,
    pub(super) total_s: f32,
}

impl ScoreNow {
    /// The minutes the match has left: by the clock, or by the points still to go at the pace of the match so far (an average
    /// side's), whichever is less. Tickets run out and Research's goal is reached often enough before the clock; the battery modes
    /// go by the clock.
    fn left_min(&self) -> f32 {
        let clock = self.time_left_s / 60.0;
        let played = ((self.total_s - self.time_left_s) / 60.0).max(1.0);
        let [ours, theirs] = [self.points.ours, self.points.theirs].map(|points| points as f32);
        let (to_go, made) = match self.score {
            Score::Items { .. } => return clock,
            Score::Tickets { full } => (ours.min(theirs), 2.0 * full as f32 - ours - theirs),
            Score::Points { goal, .. } => ((goal / research_rule::MICRO) as f32 - ours.max(theirs), ours + theirs),
        };
        clock.min(to_go.max(0.0) / (made / 2.0 / played).max(LEAST_PACE))
    }

    /// How much of it the score calls for, `[0, 1]`, whichever side is ahead, with `left_min` minutes left.
    fn share(&self, left_min: f32, tuning: &SkillTuning) -> f32 {
        let leads = &tuning.score.leads;
        let table = self.mode.by_mode(ByMode {
            tdm: &leads.tdm,
            batteries: &leads.batteries,
            timed: &leads.timed,
            research: &leads.research,
        });
        table.share(self.points.gap().abs(), left_min)
    }
}

/// What the score gives a crew's skill, and when it was last looked at. A crew nobody looks at (a lone room's) has none.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct ScoreSkill {
    /// Over 0: what a side behind gains. Under 0: what a side ahead loses.
    part: f32,
    last_look: u32,
}

/// A look that changed the score's part, for the commander's log.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Change {
    pub(super) before: f32,
    pub(super) after: f32,
    /// How much of it the score calls for ([`ScoreNow::share`]).
    pub(super) share: f32,
    pub(super) left_min: f32,
}

impl ScoreSkill {
    /// What it adds to the dial's skill of a life that begins now, or takes from it (`signals::Skill::life`).
    pub(super) fn part(self) -> f32 {
        self.part
    }

    /// Every `every_s`: the part goes to what `score` calls for, by at most [`STEP`]. Returns the change, if there was one.
    pub(super) fn look(&mut self, now: u32, score: &ScoreNow, tuning: &SkillTuning) -> Option<Change> {
        if now < self.last_look + tuning.every_s * 1000 {
            return None;
        }
        self.last_look = now;
        let left_min = score.left_min();
        let share = score.share(left_min, tuning);
        let behind = score.points.gap() < 0.0;
        let wanted = if behind { tuning.score.behind_gain * share } else { 0.0 - tuning.score.ahead_loss * share };
        let before = self.part;
        let way = wanted - before;
        // A whisker over the step is the step's own rounding: the last look gets there.
        self.part = if way.abs() <= STEP * 1.001 { wanted } else { before + STEP.copysign(way) };
        (self.part != before).then_some(Change { before, after: self.part, share, left_min })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::bots::objective::{Mode, ModeRules};

    /// The score of `mode` with its test map's numbers, `ours` to `theirs`, `left_min` minutes before the end of fifteen.
    fn score(mode: TeamMode, ours: u32, theirs: u32, left_min: f32) -> ScoreNow {
        let ModeRules::Teams { score, .. } = Mode::Teams(mode).into() else { panic!("{mode:?} is a mode of two teams") };
        ScoreNow { mode, score, points: TeamPoints { ours, theirs }, time_left_s: left_min * 60.0, total_s: 900.0 }
    }

    /// The part after `looks` looks at the score `now` gives of each look's number, 30 s apart.
    fn after(looks: u32, tuning: &SkillTuning, now: impl Fn(u32) -> ScoreNow) -> f32 {
        let mut skill = ScoreSkill::default();
        for look in 1..=looks {
            skill.look(look * 30_000, &now(look), tuning);
        }
        skill.part()
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    /// The rule's table at 12.5, 7.5 and 2.5 minutes left, by the clock: the lead it starts at and the lead one under it, the lead it
    /// is whole at; the side behind gains it, the side ahead loses half as much (0.30 and 0.15), and a level match gives nothing.
    #[test]
    fn each_mode_goes_by_its_own_leads_at_each_time_left() {
        let tuning = SkillTuning::default();
        // (start, whole) at 12.5, 7.5 and 2.5 minutes left. The tickets and the goal are far off, so that the clock is the nearer end.
        let table = [
            (TeamMode::Batteries, [(2, 6), (2, 4), (1, 2)], Score::Items { to_win: 10 }),
            (TeamMode::TimedBatteries, [(2, 6), (2, 5), (1, 2)], Score::Items { to_win: 10 }),
            (TeamMode::TeamDeathmatch, [(7, 24), (5, 19), (4, 10)], Score::Tickets { full: 1_000 }),
            (TeamMode::Research, [(18, 67), (15, 52), (5, 20)], Score::Points { goal: 1_000 * research_rule::MICRO, rates: [0; 3] }),
        ];
        for (mode, leads, far) in table {
            for ((start, whole), left_min) in leads.into_iter().zip([12.5, 7.5, 2.5]) {
                let parts = |lead: u32| {
                    // Tickets are what is left of a thousand.
                    let (more, less) = if mode == TeamMode::TeamDeathmatch { (1_000, 1_000 - lead) } else { (lead, 0) };
                    let of = |ours, theirs| after(12, &tuning, |_| ScoreNow { score: far, ..score(mode, ours, theirs, left_min) });
                    (of(less, more), of(more, less))
                };
                let case = format!("{mode:?}, {left_min} min left");
                assert_eq!(parts(0), (0.0, 0.0), "{case}: level");
                assert_eq!(parts(start - 1), (0.0, 0.0), "{case}: {} ahead", start - 1);
                let first = 1.0 / (whole - start + 1) as f32;
                let (behind, ahead) = parts(start);
                assert!(close(behind, 0.3 * first) && close(ahead, -0.15 * first), "{case}: {start} ahead: {behind} {ahead}");
                let (behind, ahead) = parts(whole);
                assert!(close(behind, 0.3) && close(ahead, -0.15), "{case}: {whole} ahead: {behind} {ahead}");
                assert_eq!(parts(whole + 5), parts(whole), "{case}: no more over the whole");
            }
        }
    }

    /// Minutes left: tickets nearly out and a goal nearly reached end a match before its clock, at the pace it had; the battery
    /// modes go by the clock.
    #[test]
    fn points_still_to_go_can_end_a_match_before_the_clock() {
        // Of 50 tickets each, 40 and 46 gone in 10 minutes: 4.3 a minute, 4 left.
        let tickets = score(TeamMode::TeamDeathmatch, 10, 4, 5.0);
        assert!(close(tickets.left_min(), 4.0 / 4.3), "{}", tickets.left_min());
        // No ticket left: the last column of the table, not a division by nothing.
        let out = score(TeamMode::TeamDeathmatch, 6, 0, 5.0);
        assert_eq!(out.left_min(), 0.0);
        assert!(close(after(12, &SkillTuning::default(), |_| out), -0.15 * 3.0 / 7.0));
        // Before the first world both sides show no ticket: level.
        assert_eq!(after(12, &SkillTuning::default(), |_| score(TeamMode::TeamDeathmatch, 0, 0, 15.0)), 0.0);
        // 90 and 30 of Research's 100 points in 10 minutes: 6 a minute, 10 to go.
        let points = score(TeamMode::Research, 30, 90, 5.0);
        assert!(close(points.left_min(), 10.0 / 6.0), "{}", points.left_min());
        // A match's quiet start has no pace yet: the clock.
        assert_eq!(score(TeamMode::TeamDeathmatch, 49, 50, 14.0).left_min(), 14.0);
        assert_eq!(score(TeamMode::Research, 1, 0, 14.0).left_min(), 14.0);
        for mode in [TeamMode::Batteries, TeamMode::TimedBatteries] {
            assert_eq!(score(mode, 9, 0, 5.0).left_min(), 5.0, "{mode:?}");
        }
    }

    /// At most a twentieth a look, a look every 30 s; back to nothing once the score is level, and through nothing to the other side's
    /// part when the lead turns.
    #[test]
    fn the_part_moves_a_step_a_look_and_goes_back() {
        let tuning = SkillTuning::default();
        let mut skill = ScoreSkill::default();
        let far_behind = score(TeamMode::Batteries, 0, 8, 7.5);
        assert_eq!(skill.look(29_999, &far_behind, &tuning), None, "before the first look is due");
        let first = skill.look(30_000, &far_behind, &tuning).expect("a change");
        assert_eq!((first.before, first.after, first.share, first.left_min), (0.0, 0.05, 1.0, 7.5));
        assert_eq!(skill.look(59_999, &far_behind, &tuning), None, "not again before 30 s");
        let mut part = first.after;
        for look in 2..=6 {
            let change = skill.look(look * 30_000, &far_behind, &tuning).expect("a change");
            assert!(change.before == part && close(change.after, 0.05 * look as f32), "look {look}: {change:?}");
            part = change.after;
        }
        assert_eq!((part, skill.look(210_000, &far_behind, &tuning)), (0.3, None), "all of it, and no more");
        let level = score(TeamMode::Batteries, 8, 8, 4.0);
        let back: Vec<f32> = (8..=13).filter_map(|look| skill.look(look * 30_000, &level, &tuning)).map(|change| change.after).collect();
        assert!(back.len() == 6 && back.windows(2).all(|pair| pair[1] < pair[0]) && back[5] == 0.0, "{back:?}");
        assert_eq!(skill.look(14 * 30_000, &level, &tuning), None, "nothing left to give back");
        let turned = |look| if look <= 3 { far_behind } else { score(TeamMode::Batteries, 8, 0, 7.5) };
        assert!(close(after(5, &tuning, turned), 0.05) && close(after(8, &tuning, turned), -0.1));
    }

    /// Each of the two numbers at 0 switches its part off, for good and without a word in the log.
    #[test]
    fn a_number_at_0_switches_its_part_off() {
        let [mut no_gain, mut no_loss] = [SkillTuning::default(), SkillTuning::default()];
        no_gain.score.behind_gain = 0.0;
        no_loss.score.ahead_loss = 0.0;
        let (behind, ahead) = (score(TeamMode::Research, 0, 90, 2.0), score(TeamMode::Research, 90, 0, 2.0));
        assert_eq!((after(9, &no_gain, |_| behind), after(9, &no_loss, |_| ahead)), (0.0, 0.0));
        assert!(close(after(9, &no_gain, |_| ahead), -0.15) && close(after(9, &no_loss, |_| behind), 0.3));
        let mut skill = ScoreSkill::default();
        assert_eq!((skill.look(30_000, &behind, &no_gain), skill.look(60_000, &ahead, &no_loss)), (None, None), "no change to tell");
    }
}
