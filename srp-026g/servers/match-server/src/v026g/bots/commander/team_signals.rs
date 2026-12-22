//! A stage of the commander pass (`commander.rs`): the match's signals, the modifiers and the skill balance they move.

use survarium::v026g::maps::Sides;

use super::super::{MatchSignals, Note, PlaceView};
use super::CommanderPass;

impl CommanderPass<'_> {
    /// The match's signals, the modifiers and the skill balance they move.
    pub(super) fn stage_team_signals(&mut self) {
        let Self { side, slot, now, view, tuning, .. } = *self;
        let notes = &mut *self.notes;
        // Whose dial it is: a team's, or the whole room's.
        let whose = match self.sides.shape() {
            Sides::Teams => format!("{side}'s"),
            Sides::Own => "the room's".to_string(),
        };
        let (state, crew) = self.sides.parts_mut(slot);
        let since_theft = state
            .knowledge
            .stolen.thefts
            .iter()
            .map(|t| now.saturating_sub(t.time) as f32 / 1000.0)
            .fold(1e6, f32::min);
        // [Gap 13] A dead place whose respawn time the worlds gave has come is back.
        let tracker = self.tracker;
        let back = |p: &PlaceView| tracker.back(view, side, p, false);
        state.signals = MatchSignals::read_full_at(view, side, since_theft, back, tuning.tdm.gap_full_tickets.map(|t| t.get()));
        state.mods.update(&state.signals, &tuning.mods);
        // A team that can no longer respawn (Team Deathmatch, its tickets
        // out) plays it safe.
        if !view.standing.may_respawn(side) {
            state.mods.aggression = state.mods.aggression.min(0.2);
        }
        match crew.dial.balance(now, &tuning.skill) {
            Some(super::super::signals::Balance::Stepped { before, after, kd, new_duels }) => {
                notes.push(Note::decision(
                    usize::MAX,
                    now,
                    format!(
                        "{whose} skill {before:.2} -> {after:.2} (K/D against humans {kd:.2}) (new duels since the last step: {new_duels})"
                    ),
                ));
                // [A392 `skill.step_reset`] The other way's step count set back by this step.
                if let Some((way, count)) = crew.dial.take_reset() {
                    log::debug!("{whose} dial at {now} ms: skill step {:?} count {count} reset by a step the other way", way);
                }
            }
            // [RL1] Outside the band on old duels only: no step.
            Some(super::super::signals::Balance::Held { skill, kd }) => notes.push(Note::decision(
                usize::MAX,
                now,
                format!("{whose} skill held at {skill:.2}: no duel since the last step (K/D against humans {kd:.2})"),
            )),
            None => {}
        }
    }
}
