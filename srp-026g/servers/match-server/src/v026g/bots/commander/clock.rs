//! When a side's commander runs: its clock ([`CommanderClock`]), whether its pass is due in a poll ([`Bots::team_due`]), and
//! the stage of the commander pass (`commander.rs`) that notes this pass and times the next one (team 1 staggered off team 0's).

use super::super::side::{Side, Team};
use super::super::side_states::SideSlot;
use super::super::{Bot, Bots, Clock, MatchView};
use super::CommanderPass;

/// When a side's commander ran and runs next: a field of its state (`SideState::clock`).
#[derive(Clone, Copy, Debug, Default)]
pub(in super::super) struct CommanderClock {
    /// The match clock ms from which its next pass is due.
    pub(in super::super) next: u32,
    /// The match clock ms of its last pass (`None` before its opening pass).
    pub(in super::super) last: Option<u32>,
    /// Consecutive polls team 1 deferred to avoid colliding with team 0 on the same tick.
    pub(in super::super) deferred: u8,
    /// Whether its opening pass of the start countdown was made (`roam.fresh_claims`).
    pub(in super::super) opened: bool,
}

/// When a woken commander's pass is due: its bots need a play (a new life, a play ended, a second stuck).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) enum Wake {
    /// At this time.
    At(u32),
    /// At this time, or sooner if it was due sooner.
    By(u32),
}

impl CommanderClock {
    /// Its pass is due again at `wake`'s time.
    pub(in super::super) fn wake(&mut self, wake: Wake) {
        self.next = match wake {
            Wake::At(at) => at,
            Wake::By(at) => self.next.min(at),
        };
    }
}

impl CommanderPass<'_> {
    /// The side's clock: this pass noted, the next one timed.
    pub(super) fn stage_clock(&mut self) {
        self.team_ran();
    }

    /// Two teams: this pass noted, the next one timed (team 1 staggered off team 0's).
    fn team_ran(&mut self) {
        let Self { side, slot, now, tuning, .. } = *self;
        let tick_ms = survarium::v026g::match_msgs::TICK_MS;
        let same_cadence = self.sides.tuning_of(Side::Team(Team::First)).think.commander_ms == tuning.think.commander_ms;
        let team0_next = self.sides.of(Side::Team(Team::First)).clock.next;
        let clock = &mut self.sides.side_mut(slot).clock;
        let was_deferred = clock.deferred > 0;
        clock.last = Some(now);
        clock.deferred = 0;
        // Both teams run their opening commander tick immediately; when both teams share the
        // same cadence and would otherwise land on the same next tick (at start or after a
        // deferred wake-up), stagger team 1 by half a period so commander passes do not
        // stack on the same poll.
        let next = now + tuning.think.commander_ms;
        let stagger = if side == Side::Team(Team::Second)
            && same_cadence
            && (team0_next == next
                || (was_deferred && tuning.think.commander_ms > 2 * tick_ms && next.abs_diff(team0_next) <= tick_ms))
        {
            tuning.think.commander_ms / 2
        } else {
            0
        };
        clock.next = next.saturating_sub(stagger);
        if stagger > 0 {
            log::debug!("commander: team 1 staggered next tick by -{stagger} ms to {} ms", clock.next);
        }
    }
}

impl Bots {
    /// Two teams: whether `slot`'s commander runs in this poll: when its time has come and play has begun; and, with
    /// `roam.fresh_claims` on, once in the start countdown, so the opening plays are chosen (and their routes drawn, each seeing the
    /// picks before it) before go, while the bots rest (no think runs before play begins).
    pub(in super::super) fn team_due(&mut self, slot: SideSlot, clock: &Clock, view: &MatchView) -> bool {
        let side = self.sides.side(slot).side;
        if clock.clock < self.sides.side(slot).clock.next {
            return false;
        }
        self.opening_pass = !clock.playing;
        if clock.playing {
            // Avoid running both teams' commanders on the exact same poll after a simultaneous
            // wake-up (`next_commander = time`) when both teams share a cadence (> 1 tick), while
            // keeping the match-start opening pass symmetric (team 1 has not run yet).
            let [team0, team1] = [Team::First, Team::Second].map(|team| self.sides.slot_of(Side::Team(team)));
            if side == Side::Team(Team::Second)
                && self.sides.side(team0).clock.last == Some(clock.clock)
                && self.sides.side(team1).clock.last.is_some()
                && self.sides.side(team1).clock.deferred < 2
            {
                let tick_ms = survarium::v026g::match_msgs::TICK_MS;
                let [c0, c1] = [team0, team1].map(|slot| self.sides.tuning(slot).think.commander_ms);
                if c0 == c1 && c0 > tick_ms {
                    let deferred_to = clock.clock.saturating_add(tick_ms);
                    let team1_clock = &mut self.sides.side_mut(team1).clock;
                    team1_clock.next = deferred_to;
                    team1_clock.deferred += 1;
                    log::trace!(
                        "commander: team 1 deferred from {} ms to {} ms (team 0 ran on this tick, deferred={})",
                        clock.clock,
                        deferred_to,
                        team1_clock.deferred
                    );
                    return false;
                }
            }
            return true;
        }
        // Once, when the team's bots are in the match (alive in the view), not before.
        let opening = !self.sides.side(slot).clock.opened && in_match(&self.bots, side, view);
        self.sides.side_mut(slot).clock.opened |= opening;
        opening
    }
}

/// Whether a bot of `side` is in the match: entered, and alive in the view. A side's opening pass waits for it.
fn in_match(bots: &[Option<Bot>], side: Side, view: &MatchView) -> bool {
    bots.iter().flatten().any(|b| b.side == side && b.life.entered.is_some() && view.place(b.place).is_some_and(|p| p.alive))
}
