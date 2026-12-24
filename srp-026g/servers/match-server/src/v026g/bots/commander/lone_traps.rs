//! A stage of the commander pass (`commander.rs`): the camper traps of a side of one. It has no mates, so no jobs on its held spots
//! (`threat_jobs.rs`) and nobody to hold off a man at a loose battery with: what it does about a place it was killed from again and
//! again is a trap on the way there.

use super::super::{threat, traps};
use super::CommanderPass;

impl CommanderPass<'_> {
    /// [traps.camper_job] The camper trap jobs on the side's holds: a held spot is one from as many kills as open a team's job on it
    /// (`ThreatTuning::job_kills`). The one who goes is the side's own bot, while the room's limit of traps leaves it one. It runs with
    /// nothing held too: a bot on its way is let go.
    pub(super) fn stage_lone_traps(&mut self) {
        let Self { side, slot, now, view, tactics, tuning, .. } = *self;
        let sources = self.held.as_ref().map_or_else(Vec::new, |found| threat::cued_holds(&found.held, &tuning.threat));
        let others = self.sides.others_standing_traps(slot);
        let state = self.sides.state_mut(slot);
        let standing = others + state.knowledge.trapping.traps.standing_count();
        traps::camper_tick(
            &self.bots,
            (&mut state.knowledge, &mut state.features.traps.ways_in),
            view,
            tactics,
            &tuning.traps,
            side,
            Some(usize::from(tuning.traps.cap_crew).saturating_sub(standing)),
            &sources,
            now,
            tuning.think.commander_ms,
            self.notes,
        );
    }
}
