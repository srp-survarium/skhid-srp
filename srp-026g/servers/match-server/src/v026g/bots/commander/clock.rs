//! When a team's commander runs: whether its pass is due in a poll ([`Bots::commander_due`]), and the stage of the commander pass
//! (`commander.rs`) that notes this pass and times the next one (team 1 staggered off team 0's).

use super::super::side::{Side, two_teams};
use super::super::{Bots, Clock, MatchView};
use super::CommanderPass;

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

impl Bots {
    /// Whether `side`'s commander runs in this poll: when its time has come and play has begun; and, with `roam.fresh_claims` on, once
    /// in the start countdown, so the opening plays are chosen (and their routes drawn, each seeing the picks before it) before go,
    /// while the bots rest (no think runs before play begins).
    pub(in super::super) fn commander_due(&mut self, side: Side, clock: &Clock, view: &MatchView) -> bool {
        let slot = two_teams::index(side);
        if clock.clock < self.teams[slot].next_commander {
            return false;
        }
        self.opening_pass = !clock.playing;
        if clock.playing {
            // Avoid running both teams' commanders on the exact same poll after a simultaneous
            // wake-up (`next_commander = time`) when both teams share a cadence (> 1 tick), while
            // keeping the match-start opening pass symmetric (team 1 has not run yet).
            if slot == 1
                && self.teams[0].last_commander == Some(clock.clock)
                && self.teams[1].last_commander.is_some()
                && self.teams[1].commander_deferred < 2
            {
                let tick_ms = survarium::v026g::match_msgs::TICK_MS;
                let [c0, c1] = two_teams::SIDES.map(|side| self.tuning_of(side).think.commander_ms);
                if c0 == c1 && c0 > tick_ms {
                    let deferred_to = clock.clock.saturating_add(tick_ms);
                    self.teams[1].next_commander = deferred_to;
                    self.teams[1].commander_deferred += 1;
                    log::trace!(
                        "commander: team 1 deferred from {} ms to {} ms (team 0 ran on this tick, deferred={})",
                        clock.clock,
                        deferred_to,
                        self.teams[1].commander_deferred
                    );
                    return false;
                }
            }
            return true;
        }
        // Once, when the team's bots are in the match (alive in the view), not before.
        let opening = !self.opened[slot]
            && self
                .bots
                .iter()
                .flatten()
                .any(|b| b.side == side && b.life.entered.is_some() && view.place(b.place).is_some_and(|p| p.alive));
        self.opened[slot] |= opening;
        opening
    }
}
