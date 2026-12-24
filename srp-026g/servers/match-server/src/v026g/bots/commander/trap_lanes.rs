//! A stage of the commander pass (`commander.rs`): whose lanes the trap habit reads, and the lanes themselves.

use super::super::side::Side;
use super::super::tuning::LaneSource;
use super::super::{Note, traps};
use super::CommanderPass;

impl CommanderPass<'_> {
    /// Whose lanes the trap habit reads, and the lanes themselves.
    pub(super) fn stage_trap_lanes(&mut self) {
        let Self { side, slot, now, view, first_pass, .. } = *self;
        let notes = &mut *self.notes;
        // [fix-team PvB traps] Whose lanes: a line at the side's first pass, and when an enemy human comes or the last one goes.
        let enemy_human = view.places.iter().any(|p| p.present && view.is_foe(side, p) && !p.bot);
        let source = LaneSource::of(side, enemy_human);
        let state = self.sides.state_mut(slot);
        if first_pass || state.trap_lanes != source {
            let why = match side {
                Side::Team(_) if enemy_human => "an enemy human in the match",
                Side::Team(_) => "enemy bots only",
                Side::Party(_) => "nobody is trapped before another",
                Side::Lone(_) => "every player alone",
            };
            notes.push(Note::decision(usize::MAX, now, format!("{side}: trap lanes {source:?} ({why})")));
            state.trap_lanes = source;
        }
        // [A292 S1] The trap habit's own lanes of every sensed enemy.
        if source == LaneSource::Enemies {
            let tracks = self.bots.iter().flat_map(|b| b.memory.tracks());
            traps::learn_enemy_lanes(&mut state.features.traps.lanes, side, view, tracks);
        }
    }
}
