//! A team's skill follows the score: the more decided a match is, the better the bots of the side behind play, and the worse those
//! of the side ahead aim and react. It comes on top of the difficulty dial (`signals::Skill`), which goes by the kills and deaths
//! against humans and stays as it is; a life takes both at its spawn (`signals::Skill::life`).
//!
//! - **How much**: by the lead in the mode's own points and the minutes left ([`ScoreNow`]), from the table of the tuning
//!   (`tuning/score.rs`). A level match, or a small lead, calls for nothing, and what was given goes back.
//! - **How fast**: a look every `skill.every_s`, as the dial's, and at most `skill.score.step` a look ([`ScoreSkill::look`]): all of
//!   it after three looks.
//! - **For whom**: both teams alike, whoever plays in them; a team with no bot has nobody to give it to. Blackout and Faction Wars
//!   reach the bots as Batteries and go by its table. Every player alone: nothing, as a lone side has no one enemy to be behind
//!   (the stage needs a team's points, `Has::Base`).

use super::objective::{ByMode, Score, TeamMode};
use super::tuning::SkillTuning;
use super::view::{KnownEnd, TeamPoints};

/// The least points a side is reckoned to make a minute (tickets it loses, Research's points it earns): a match's first quiet
/// minutes say little of its pace. Rounds are fewer: theirs is the pace that wins as the clock runs out.
const LEAST_PACE: f32 = 1.0;

/// Where a match of two teams stands for one of them.
#[derive(Clone, Copy, Debug)]
pub(super) struct ScoreNow {
    pub(super) mode: TeamMode,
    /// How the mode scores, with the map's numbers.
    pub(super) score: Score,
    pub(super) points: TeamPoints,
    pub(super) played_s: f32,
    pub(super) end: KnownEnd,
}

impl ScoreNow {
    /// The minutes the match has left: by the clock, or by the points still to go at the pace of the match so far (an average
    /// side's), whichever is less. Tickets run out, and Research's goal and the rounds that win are reached, often enough before the clock;
    /// the battery modes go by the clock.
    fn left_min(&self) -> f32 {
        let clock = self.end.left_s / 60.0;
        let played = (self.played_s / 60.0).max(1.0);
        let [ours, theirs] = [self.points.ours, self.points.theirs].map(|points| points as f32);
        let (to_go, made, least) = match self.score {
            Score::Items { .. } => return clock,
            Score::Tickets { full } => (ours.min(theirs), 2.0 * full as f32 - ours - theirs, LEAST_PACE),
            Score::Points { goal, .. } => ((goal / research_rule::MICRO) as f32 - ours.max(theirs), ours + theirs, LEAST_PACE),
            Score::Rounds { to_win } => {
                let goal = f32::from(to_win);
                (goal - ours.max(theirs), ours + theirs, goal / (self.end.total_s / 60.0).max(1.0))
            }
        };
        clock.min(to_go.max(0.0) / (made / 2.0 / played).max(least))
    }

    /// How much of it the score calls for, `[0, 1]`, whichever side is ahead, with `left_min` minutes left.
    fn share(&self, left_min: f32, tuning: &SkillTuning) -> f32 {
        let leads = &tuning.score.leads;
        let table = self.mode.by_mode(ByMode {
            tdm: &leads.tdm,
            batteries: &leads.batteries,
            timed: &leads.timed,
            research: &leads.research,
            hunt: &leads.hunt,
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

/// A look at the score, for the commander's log and the trace.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Look {
    /// The part before the look and after it.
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

    /// Every `every_s`: the part goes to what `score` calls for, by at most `skill.score.step`. None before the next
    /// look is due.
    pub(super) fn look(&mut self, now: u32, score: &ScoreNow, tuning: &SkillTuning) -> Option<Look> {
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
        // A whisker over the step is the steps' own rounding: the last look gets there.
        let step = tuning.score.step;
        self.part = if way.abs() <= step * 1.001 { wanted } else { before + step.copysign(way) };
        Some(Look { before, after: self.part, share, left_min })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::bots::objective::{Mode, ModeRules};

    /// The score of `mode` with its test map's numbers, `ours` to `theirs`, `left_min` minutes before the end of fifteen.
    fn score(mode: TeamMode, ours: u32, theirs: u32, left_min: f32) -> ScoreNow {
        let ModeRules::Teams { score, .. } = ModeRules::from(Mode::Teams(mode)) else { panic!("{mode:?} is a mode of two teams") };
        ScoreNow { mode, score, points: TeamPoints { ours, theirs }, played_s: 900.0 - left_min * 60.0, end: KnownEnd { left_s: left_min * 60.0, total_s: 900.0 } }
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

    /// The rule's table at 12.5, 7.5 and 3.5 minutes left and at 1, by the clock: the lead it starts at and the lead one under it, the
    /// lead it is whole at; the side behind gains up to 0.30, the side ahead loses up to 0.20, and a level match gives nothing.
    #[test]
    fn each_mode_goes_by_its_own_leads_at_each_time_left() {
        let tuning = SkillTuning::default();
        // (start, whole) at 12.5 and 7.5 minutes left, and from 3.5 on. The tickets and the goal are far off, so that the clock is
        // the nearer end.
        let table = [
            (TeamMode::Batteries, [(2, 6), (2, 4), (1, 2)], Score::Items { to_win: 10 }),
            (TeamMode::TimedBatteries, [(2, 6), (2, 5), (1, 2)], Score::Items { to_win: 10 }),
            (TeamMode::TeamDeathmatch, [(7, 24), (5, 19), (4, 10)], Score::Tickets { full: 1_000 }),
            (TeamMode::Research, [(18, 67), (15, 52), (5, 20)], Score::Points { goal: 1_000 * research_rule::MICRO, rates: [0; 3] }),
            (TeamMode::ArtefactHunt, [(2, 4), (2, 3), (1, 2)], Score::Rounds { to_win: 200 }),
        ];
        for (mode, leads, far) in table {
            let [early, middle, late] = leads;
            for ((start, whole), left_min) in [(early, 12.5), (middle, 7.5), (late, 3.5), (late, 1.0)] {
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
                assert!(close(behind, 0.3 * first) && close(ahead, -0.2 * first), "{case}: {start} ahead: {behind} {ahead}");
                let (behind, ahead) = parts(whole);
                assert!(close(behind, 0.3) && close(ahead, -0.2), "{case}: {whole} ahead: {behind} {ahead}");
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
        assert!(close(after(12, &SkillTuning::default(), |_| out), -0.2 * 3.0 / 7.0));
        // Before the first world both sides show no ticket: level.
        assert_eq!(after(12, &SkillTuning::default(), |_| score(TeamMode::TeamDeathmatch, 0, 0, 15.0)), 0.0);
        // 90 and 30 of Research's 100 points in 10 minutes: 6 a minute, 10 to go.
        let points = score(TeamMode::Research, 30, 90, 5.0);
        assert!(close(points.left_min(), 10.0 / 6.0), "{}", points.left_min());
        // A match's quiet start has no pace yet: the clock.
        assert_eq!(score(TeamMode::TeamDeathmatch, 49, 50, 14.0).left_min(), 14.0);
        assert_eq!(score(TeamMode::Research, 1, 0, 14.0).left_min(), 14.0);
        // 4 and 3 of the 5 rounds in 10 minutes: 0.35 a minute, one to go.
        let rounds = score(TeamMode::ArtefactHunt, 3, 4, 5.0);
        assert!(close(rounds.left_min(), 1.0 / 0.35), "{}", rounds.left_min());
        // One round in 10 minutes: at the least pace, 5 in 15 minutes, the clock is nearer.
        assert_eq!(score(TeamMode::ArtefactHunt, 1, 0, 5.0).left_min(), 5.0);
        assert_eq!(score(TeamMode::ArtefactHunt, 0, 0, 15.0).left_min(), 15.0);
        for mode in [TeamMode::Batteries, TeamMode::TimedBatteries] {
            assert_eq!(score(mode, 9, 0, 5.0).left_min(), 5.0, "{mode:?}");
        }
    }

    /// At most a tenth a look, a look every 30 s; back to nothing once the score is level, and through nothing to the other side's
    /// part when the lead turns.
    #[test]
    fn the_part_moves_a_step_a_look_and_goes_back() {
        let tuning = SkillTuning::default();
        let mut skill = ScoreSkill::default();
        let far_behind = score(TeamMode::Batteries, 0, 8, 7.5);
        assert_eq!(skill.look(29_999, &far_behind, &tuning), None, "before the first look is due");
        let first = skill.look(30_000, &far_behind, &tuning).expect("a look");
        assert_eq!((first.before, first.after, first.share, first.left_min), (0.0, 0.1, 1.0, 7.5));
        assert_eq!(skill.look(59_999, &far_behind, &tuning), None, "not again before 30 s");
        let mut parts = |looks: std::ops::RangeInclusive<u32>, score: &ScoreNow| -> Vec<f32> {
            looks.map(|look| skill.look(look * 30_000, score, &tuning).expect("a look").after).collect()
        };
        let up = parts(2..=4, &far_behind);
        assert!(close(up[0], 0.2) && up[1..] == [0.3, 0.3], "all of it, and no more: {up:?}");
        let level = score(TeamMode::Batteries, 8, 8, 4.0);
        let back = parts(5..=8, &level);
        assert!(close(back[0], 0.2) && close(back[1], 0.1) && back[2..] == [0.0, 0.0], "{back:?}");
        let turned = |look| if look <= 2 { far_behind } else { score(TeamMode::Batteries, 8, 0, 7.5) };
        assert!(close(after(3, &tuning, turned), 0.1) && close(after(5, &tuning, turned), -0.1));
        let mut slower = SkillTuning::default();
        slower.score.step = 0.05;
        assert!(close(after(2, &slower, |_| far_behind), 0.1) && close(after(9, &slower, |_| far_behind), 0.3));
    }

    /// Each of the two numbers at 0 switches its part off, and leaves the other.
    #[test]
    fn a_number_at_0_switches_its_part_off() {
        let [mut no_gain, mut no_loss] = [SkillTuning::default(), SkillTuning::default()];
        no_gain.score.behind_gain = 0.0;
        no_loss.score.ahead_loss = 0.0;
        let (behind, ahead) = (score(TeamMode::Research, 0, 90, 2.0), score(TeamMode::Research, 90, 0, 2.0));
        assert_eq!((after(9, &no_gain, |_| behind), after(9, &no_loss, |_| ahead)), (0.0, 0.0));
        assert!(close(after(9, &no_gain, |_| ahead), -0.2) && close(after(9, &no_loss, |_| behind), 0.3));
    }
}
