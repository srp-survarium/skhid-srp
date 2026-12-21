//! A stage of the commander pass (`commander.rs`): the team's clock: this pass noted, the next one timed (team 1 staggered off team 0's).

use super::CommanderPass;
use super::super::side::two_teams;

impl CommanderPass<'_> {
    /// The team's clock: this pass noted, the next one timed (team 1 staggered off team 0's).
    pub(super) fn stage_clock(&mut self) {
        let Self { slot, now, tuning, .. } = *self;
        let tick_ms = survarium::v026g::match_msgs::TICK_MS;
        let same_cadence = self.tunings.of(two_teams::SIDES[0]).think.commander_ms == tuning.think.commander_ms;
        let team0_next = self.teams[0].next_commander;
        let state = &mut self.teams[slot];
        let was_deferred = state.commander_deferred > 0;
        state.last_commander = Some(now);
        state.commander_deferred = 0;
        // Both teams run their opening commander tick immediately; when both teams share the
        // same cadence and would otherwise land on the same next tick (at start or after a
        // deferred wake-up), stagger team 1 by half a period so commander passes do not
        // stack on the same poll.
        let next = now + tuning.think.commander_ms;
        let stagger = if slot == 1
            && same_cadence
            && (team0_next == next
                || (was_deferred && tuning.think.commander_ms > 2 * tick_ms && next.abs_diff(team0_next) <= tick_ms))
        {
            tuning.think.commander_ms / 2
        } else {
            0
        };
        state.next_commander = next.saturating_sub(stagger);
        if stagger > 0 {
            log::debug!("commander: team 1 staggered next tick by -{stagger} ms to {} ms", state.next_commander);
        }
    }
}
