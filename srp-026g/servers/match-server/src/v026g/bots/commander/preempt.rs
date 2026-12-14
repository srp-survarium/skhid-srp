//! A stage of the commander pass (`commander.rs`): the holds a push, a strike or a support pivot takes its bots from.

use super::super::{group, plays, team};
use super::{CommanderPass, apply_push_preemption, apply_tdm_strike_preemption};

impl CommanderPass<'_> {
    /// The holds a push, a strike or a support pivot takes its bots from.
    pub(super) fn stage_preempt(&mut self) {
        let Self { team, now, view, tuning, .. } = *self;
        let state = &self.teams[usize::from(team)];
        // [fix-team push] Active Push takers/escorts preempt non-alarm holds (while staying below Survival and Rank::Alarm).
        if tuning.mods.push.is_some() {
            for (place, candidates, current) in &mut self.asked {
                let Some(role) = state.knowledge.orders.push.role(*place) else {
                    continue;
                };
                let is_actor = view.place(*place).is_some_and(|me| view.objective().is_actor(me));
                let mut commit = self.commits.iter().find(|(p, _)| p == place).map_or(team::Commit::Free, |&(_, c)| c);
                if apply_push_preemption(role, candidates, current.as_ref(), &mut commit, is_actor) {
                    self.commits.retain(|(p, _)| p != place);
                    log::debug!(
                        "commander: team {team} bot {place} push {role:?} preempts non-alarm hold at {now} ms"
                    );
                }
            }
        }
        // Coordinated TDM strike (`tdm.strike`): recruited strikers preempt passive holds while staying below Survival/Alarm.
        if tuning.tdm.strike.is_some() {
            for (place, candidates, current) in &mut self.asked {
                let Some(role) = state.knowledge.orders.tdm_strike.role(*place) else {
                    continue;
                };
                let is_actor = view.place(*place).is_some_and(|me| view.objective().is_actor(me));
                let mut commit = self.commits.iter().find(|(p, _)| p == place).map_or(team::Commit::Free, |&(_, c)| c);
                if apply_tdm_strike_preemption(role, candidates, current.as_ref(), &mut commit, is_actor) {
                    self.commits.retain(|(p, _)| p != place);
                    log::debug!(
                        "commander: team {team} bot {place} tdm_strike {role:?} preempts passive hold at {now} ms"
                    );
                }
            }
        }
        // Trailing idle-hold support pivots: let the chosen `Trade` cover candidate beat the quiet hold without MARGIN deadlock.
        if !self.idle_hold_pivots.is_empty() {
            for (place, candidates, current) in &mut self.asked {
                let Some(&(_, mate)) = self.idle_hold_pivots.iter().find(|&&(bot_place, _)| bot_place == *place) else {
                    continue;
                };
                let has_support = candidates
                    .iter()
                    .any(|c| c.kind == plays::PlayKind::Trade && c.target == plays::TargetRef::Place(mate));
                if has_support && current.as_ref().is_some_and(|a| group::pivotable_hold(a.kind)) {
                    self.commits.retain(|(p, _)| p != place);
                    for c in candidates.iter_mut() {
                        if group::pivotable_hold(c.kind) {
                            c.rank = plays::Rank::Roam;
                        }
                    }
                }
            }
        }
    }
}
