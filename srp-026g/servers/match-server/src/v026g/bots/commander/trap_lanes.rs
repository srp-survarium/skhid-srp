//! A stage of the commander pass (`commander.rs`): whose lanes the trap habit reads, and the lanes themselves.

use super::super::{Note, traps};
use super::CommanderPass;

impl CommanderPass<'_> {
    /// Whose lanes the trap habit reads, and the lanes themselves.
    pub(super) fn stage_trap_lanes(&mut self) {
        let Self { team, now, view, .. } = *self;
        let notes = &mut *self.notes;
        // [fix-team PvB traps] Whether an enemy human is in the match: `traps.lanes = facing` reads the humans' lanes then, every
        // enemy's otherwise. A line when it is first known (the match's start) and when it changes.
        let faces_humans = view.places.iter().any(|p| p.present && (p.team & 1) != (team & 1) && !p.bot);
        let traps = &mut self.teams[usize::from(team)].features.traps;
        if traps.faces_humans != Some(faces_humans) {
            let source = super::super::tuning::LaneSource::facing(faces_humans);
            let why = if faces_humans { "an enemy human in the match" } else { "enemy bots only" };
            notes.push(Note::decision(usize::MAX, now, format!("team {team}: trap lanes {source:?} ({why})")));
            traps.faces_humans = Some(faces_humans);
        }
        // [A292 S1] The trap habit's own lanes of every sensed enemy.
        if super::super::tuning::LaneSource::facing(faces_humans) == super::super::tuning::LaneSource::Enemies {
            let tracks = self.bots.iter().flatten().filter(|b| b.team == team).flat_map(|b| b.memory.tracks());
            traps::learn_enemy_lanes(&mut self.teams[usize::from(team)].features.traps.lanes, team, view, tracks);
        }
    }
}
