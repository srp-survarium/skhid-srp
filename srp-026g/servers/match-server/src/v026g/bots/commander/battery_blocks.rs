//! A stage of the commander pass (`commander.rs`): why known batteries left a bot's Collect candidates.

use super::super::{Note, plays};
use super::CommanderPass;

impl CommanderPass<'_> {
    /// Why known batteries left a bot's Collect candidates.
    pub(super) fn stage_battery_blocks(&mut self) {
        let Self { team, now, .. } = *self;
        let notes = &mut *self.notes;
        // Why known batteries left a bot's Collect candidates, when it
        // changed (`collect::note_take_blocks`).
        let knowledge = &mut self.teams[usize::from(team)].knowledge;
        for (place, blocks) in std::mem::take(&mut self.blocks) {
            for text in plays::collect::note_take_blocks(knowledge, place, &blocks) {
                notes.push(Note::decision(place, now, text));
            }
        }
    }
}
