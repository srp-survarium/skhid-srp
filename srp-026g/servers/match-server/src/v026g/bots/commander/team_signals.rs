//! A stage of the commander pass (`commander.rs`): the match's signals, the modifiers and the skill balance they move.

use super::super::objective::DialReads;
use super::super::{MatchSignals, Note, PlaceView};
use super::CommanderPass;

impl CommanderPass<'_> {
    /// The match's signals, the modifiers and the skill balance they move.
    pub(super) fn stage_team_signals(&mut self) {
        let Self { side, slot, now, view, tuning, rules, .. } = *self;
        let notes = &mut *self.notes;
        let whose = self.sides.crew_name(self.sides.state(slot).crew);
        let (state, crew) = self.sides.parts_mut(slot);
        let since_theft = state
            .knowledge
            .stolen.thefts
            .iter()
            .map(|t| now.saturating_sub(t.time) as f32 / 1000.0)
            .fold(1e6, f32::min);
        // [Gap 13] A dead place whose respawn time the worlds gave has come is back.
        let tracker = self.tracker;
        let back = |p: &PlaceView| tracker.back(view, state.scope, p, false);
        state.signals = MatchSignals::read_full_at(view, state.scope, since_theft, back, tuning.gap_full(rules));
        state.mods.update(&state.signals, &tuning.mods);
        // A team that can no longer respawn (Team Deathmatch, its tickets
        // out) plays it safe while the enemy's dead still come back. When
        // neither side's do, caution on both only buys a draw.
        let objective = view.objective();
        if !objective.may_respawn(view, side) && !objective.last_stand(view, side) {
            state.mods.aggression = state.mods.aggression.min(0.2);
        }
        // A dial that goes by nothing stands, and nothing is said of it.
        let Some(reads) = crew.dial.reads else {
            return;
        };
        let (reading, event) = match reads {
            DialReads::Duels(_) => ("K/D against humans", "duel"),
            DialReads::HeldTime => ("the best bot's held time over the best human's", "gain"),
        };
        match crew.dial.balance(now, &tuning.skill) {
            Some(super::super::signals::Balance::Stepped { before, after, read, new_events }) => {
                notes.push(Note::decision(
                    usize::MAX,
                    now,
                    format!(
                        "{whose}'s skill {before:.2} -> {after:.2} ({reading} {read:.2}) (new {event}s since the last step: {new_events})"
                    ),
                ));
                // [A392 `skill.step_reset`] The other way's step count set back by this step.
                if let Some((way, count)) = crew.dial.take_reset() {
                    log::debug!("{whose}'s dial at {now} ms: skill step {:?} count {count} reset by a step the other way", way);
                }
            }
            // [RL1] Outside the band on old events only: no step.
            Some(super::super::signals::Balance::Held { skill, read }) => notes.push(Note::decision(
                usize::MAX,
                now,
                format!("{whose}'s skill held at {skill:.2}: no {event} since the last step ({reading} {read:.2})"),
            )),
            None => {}
        }
    }
}
