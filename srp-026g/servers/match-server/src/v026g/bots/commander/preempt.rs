//! A stage of the commander pass (`commander.rs`): the holds a push, a strike or a support pivot takes its bots from.

use super::super::{plays, team};
use super::{CommanderPass, apply_push_preemption, apply_tdm_strike_preemption};

impl CommanderPass<'_> {
    /// Whether the team's bot at `place` is busy with the objective (`ObjectiveMap::busy_with_objective`, its running play's
    /// answer with it): a push or a strike does not pre-empt it.
    fn busy_with_objective(&self, place: super::super::Place) -> bool {
        let play = self.bots.iter().flatten().find(|b| b.place == place).and_then(|b| b.playing.running.as_ref());
        self.view.place(place).is_some_and(|me| self.view.objective().busy_with_objective(me, play).is_some())
    }

    /// The holds a push, a strike or a support pivot takes its bots from.
    pub(super) fn stage_preempt(&mut self) {
        let Self { team, now, tuning, .. } = *self;
        // Those of the bots asked that the objective keeps busy (a push or a strike does not pre-empt them).
        let busy_places: Vec<super::super::Place> =
            self.asked.iter().map(|(place, ..)| *place).filter(|&place| self.busy_with_objective(place)).collect();
        let state = &self.teams[usize::from(team)];
        // [fix-team push] Active Push takers/escorts preempt non-alarm holds (while staying below Survival and Rank::Alarm).
        if tuning.mods.push.is_some() {
            for (place, candidates, current) in &mut self.asked {
                let Some(role) = state.knowledge.orders.push.role(*place) else {
                    continue;
                };
                let busy = busy_places.contains(place);
                let mut commit = self.commits.iter().find(|(p, _)| p == place).map_or(team::Commit::Free, |&(_, c)| c);
                if apply_push_preemption(role, candidates, current.as_ref(), &mut commit, busy) {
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
                let busy = busy_places.contains(place);
                let mut commit = self.commits.iter().find(|(p, _)| p == place).map_or(team::Commit::Free, |&(_, c)| c);
                if apply_tdm_strike_preemption(role, candidates, current.as_ref(), &mut commit, busy) {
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
                if has_support && current.as_ref().is_some_and(|a| a.kind.takes_post()) {
                    self.commits.retain(|(p, _)| p != place);
                    for c in candidates.iter_mut() {
                        if c.kind.takes_post() {
                            c.rank = plays::Rank::Roam;
                        }
                    }
                }
            }
        }
    }
}
