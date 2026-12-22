//! A stage of the commander pass (`commander.rs`): what the score gives the team's skill (`score_skill.rs`).

use super::super::Note;
use super::super::objective::ModeRules;
use super::super::score_skill::{Look, ScoreNow};
use super::CommanderPass;

impl CommanderPass<'_> {
    /// The score looked at again. Every look is a line of the trace; a change is told in the log, with the skill the team's next lives
    /// take.
    pub(super) fn stage_score_skill(&mut self) {
        let Self { side, slot, now, view, tuning, rules, .. } = *self;
        let (ModeRules::Teams { mode, score, .. }, Some(points)) = (rules, view.standing.points(side)) else {
            return;
        };
        // A team with no bot has nobody to give it to.
        if !self.bots.iter().flatten().any(|bot| bot.side == side) {
            return;
        }
        let score = ScoreNow { mode, score, points, time_left_s: view.time_left_s, total_s: view.total_s };
        let crew = self.sides.crew_of_mut(slot);
        let Some(Look { before, after, share, left_min }) = crew.by_score.look(now, &score, &tuning.skill) else {
            return;
        };
        let life = crew.life_skill();
        if self.trace.enabled() {
            self.trace.line(serde_json::json!({
                "t": now, "team": side.byte(),
                "score_rule": {
                    "lead": points.gap(), "left_min": left_min, "share": share, "offset": after,
                    "skill": life.aim, "tactics_skill": life.tactics.get(),
                },
            }));
        }
        if before == after {
            return;
        }
        let whose = self.sides.crew_name(self.sides.side(slot).crew);
        self.notes.push(Note::decision(
            usize::MAX,
            now,
            format!(
                "{whose}'s skill by the score {before:+.2} -> {after:+.2} ({} to {}, {left_min:.1} min left: {:.0} % of it); its next \
                 lives aim at {:.2}, their tactics at {:.2}",
                points.ours,
                points.theirs,
                100.0 * share,
                life.aim,
                life.tactics.get(),
            ),
        ));
    }
}
