//! A stage of the commander pass (`commander.rs`): the bots a committed push or strike swings in on their own lanes.

use super::CommanderPass;

impl CommanderPass<'_> {
    /// The bots a committed push or strike swings in on their own lanes.
    pub(super) fn stage_swing(&mut self) {
        let Self { team, .. } = *self;
        {
            let state = &mut self.teams[usize::from(team)];
            let mut swing = Vec::new();
            if let super::super::push::Push::Commit { target, .. } = &state.knowledge.orders.push {
                let obj = super::super::pincer::Objective::of_push(*target);
                for m in state.knowledge.orders.push.members() {
                    swing.push((m, obj));
                }
            }
            if let super::super::tdm_strike::TdmStrike::Commit { target, ref members, .. } = state.knowledge.orders.tdm_strike {
                let obj = super::super::pincer::Objective::Strike(target.enemy());
                for &m in members {
                    swing.push((m, obj));
                }
            }
            state.features.lanes.set_swing(swing);
        }
    }
}
