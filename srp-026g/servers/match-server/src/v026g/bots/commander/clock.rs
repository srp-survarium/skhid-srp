//! When a side's commander runs: its clock ([`CommanderClock`]), which sides' passes run in a poll, and the stage of the commander
//! pass (`commander.rs`) that notes the pass and times the next one. Two rules, not one, by the match's shape
//! (`SideStates::shape`), each a `match` arm where the poll picks the passes (`Bots::commanders`) and in [`CommanderPass::stage_clock`].
//! Two teams: the rule they always had ([`Bots::team_due`], `team_ran`: team 1 put off a tick, or pulled half a period early, off team
//! 0's pass). Every player alone: at most [`LONE_PASSES_A_POLL`] passes a poll, the side due longest first ([`lone_served`]).

use survarium::v026g::maps::Sides;

use super::super::side::{Scope, Side, TEAMS, Team};
use super::super::side_states::{SideSlot, SideStates, scope_bots};
use super::super::{Bot, Bots, MatchView, PlayNow};
use super::CommanderPass;

/// Every player alone: the most commander passes a poll, the number a match of two teams runs in its worst poll.
const LONE_PASSES_A_POLL: usize = 2;

/// When a side's commander ran and runs next: a field of its state (`SideState::clock`).
#[derive(Clone, Copy, Debug, Default)]
pub(in super::super) struct CommanderClock {
    /// The match clock ms from which its next pass is due.
    pub(in super::super) next: u32,
    /// The match clock ms of its last pass (`None` before its opening pass).
    pub(in super::super) last: Option<u32>,
    /// Consecutive polls team 1 deferred to avoid colliding with team 0 on the same tick. Two teams only: a lone side's stays 0.
    pub(in super::super) deferred: u8,
    /// Whether its opening pass of the countdown was made (`roam.fresh_claims`): the match's, or since then a round's
    /// ([`Self::open_again`]).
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

    /// Its bots stand at their spawn points for a round that has not begun: it opens again, as at the match's start, from `now` on.
    pub(in super::super) fn open_again(&mut self, now: u32) {
        self.opened = false;
        self.wake(Wake::By(now));
    }

    /// Every player alone: its pass ran at `now`, and the next is due a period on. No stagger: [`lone_served`] spreads the sides.
    fn ran_alone(&mut self, now: u32, period_ms: u32) {
        self.last = Some(now);
        self.next = now.saturating_add(period_ms);
    }
}

impl CommanderPass<'_> {
    /// The side's clock: this pass noted, the next one timed, by the match's shape.
    pub(super) fn stage_clock(&mut self) {
        match self.sides.shape() {
            Sides::Teams => self.team_ran(),
            Sides::Own => {
                let Self { slot, now, tuning, .. } = *self;
                self.sides.state_mut(slot).clock.ran_alone(now, tuning.think.commander_ms);
            }
        }
    }

    /// Two teams: this pass noted, the next one timed (team 1 staggered off team 0's).
    fn team_ran(&mut self) {
        let Self { side, slot, now, tuning, .. } = *self;
        let tick_ms = survarium::v026g::match_msgs::TICK_MS;
        let same_cadence = self.sides.tuning_of(Scope::of_team(Team::First)).think.commander_ms == tuning.think.commander_ms;
        let team0_next = self.sides.of(Scope::of_team(Team::First)).clock.next;
        let clock = &mut self.sides.state_mut(slot).clock;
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
    /// Two teams: whether `slot`'s commander runs in this poll: when its time has come and play is on; and once in the countdown to the
    /// match's go, and to each round's, so the opening plays are chosen (and their routes drawn, each seeing the picks before it) while the
    /// bots rest.
    pub(in super::super) fn team_due(&mut self, slot: SideSlot, play: PlayNow, view: &MatchView) -> bool {
        let scope = self.sides.state(slot).scope;
        let now = view.clock;
        if now < self.sides.state(slot).clock.next {
            return false;
        }
        self.opening_pass = play.opens();
        if !play.opens() {
            // Avoid running both teams' commanders on the exact same poll after a simultaneous
            // wake-up (`next_commander = time`) when both teams share a cadence (> 1 tick), while
            // keeping the match-start opening pass symmetric (team 1 has not run yet).
            let [team0, team1] = TEAMS.map(|team| self.sides.slot_of(Scope::of_team(team)));
            if scope == Scope::of_team(Team::Second)
                && self.sides.state(team0).clock.last == Some(now)
                && self.sides.state(team1).clock.last.is_some()
                && self.sides.state(team1).clock.deferred < 2
            {
                let tick_ms = survarium::v026g::match_msgs::TICK_MS;
                let [c0, c1] = [team0, team1].map(|slot| self.sides.tuning(slot).think.commander_ms);
                if c0 == c1 && c0 > tick_ms {
                    let deferred_to = now.saturating_add(tick_ms);
                    let team1_clock = &mut self.sides.state_mut(team1).clock;
                    team1_clock.next = deferred_to;
                    team1_clock.deferred += 1;
                    log::trace!(
                        "commander: team 1 deferred from {} ms to {} ms (team 0 ran on this tick, deferred={})",
                        now,
                        deferred_to,
                        team1_clock.deferred
                    );
                    return false;
                }
            }
            return true;
        }
        // Once, when the team's bots are in the match (alive in the view), not before.
        let opening = !self.sides.state(slot).clock.opened && in_match(&self.bots, scope, view);
        self.sides.state_mut(slot).clock.opened |= opening;
        opening
    }

    /// Every player alone: the sides whose commander passes run in this poll, in the order they run ([`lone_served`]). The passes'
    /// notes say whether they are a countdown's.
    pub(in super::super) fn lone_due(&mut self, play: PlayNow, view: &MatchView) -> Vec<SideSlot> {
        self.opening_pass = play.opens();
        let bots = &self.bots;
        lone_served(&mut self.sides, view.clock, play, |scope| in_match(bots, scope, view))
    }
}

/// Whether a bot of `scope` is in the match: entered, and alive in the view. Its commander's opening pass waits for it.
fn in_match(bots: &[Option<Bot>], scope: Scope, view: &MatchView) -> bool {
    scope_bots(bots, scope).any(|b| b.life.entered.is_some() && view.place(b.place).is_some_and(|p| p.alive))
}

/// Every player alone: the sides whose passes run in this poll, at most [`LONE_PASSES_A_POLL`], in the order they run. A side is due
/// when its time has come (`next`) and play is on; while it is off, once, when `in_match` says its bot is in the match (its opening
/// pass, noted here). The due sides go by the time each has been due, counted from no earlier than the match's latest pass (the
/// newest `last` of every side), then the one whose last pass is older (never: first), then the lower slot. The others are written
/// nothing, so they are asked first at the next poll.
///
/// Why the floor: a wake-up can write a time older than the last poll (a world's new life comes after the polls that followed it),
/// and by `next` alone such a side would go ahead of sides waiting longer, time after time. With it, every bound holds whatever the
/// wake-up's time. While a side X waits, each poll runs a pass, so the floor is the poll before's clock: every side due since then
/// ties there and goes by its last pass. A side ahead of X at such a poll has an older last pass than X's; once served, its last pass
/// is newer than X's for good. So each other side goes ahead of X at most once, two a poll: X runs by the `ceil(n / 2)`-th poll at
/// which it is due (n sides, polls at rising clocks). With no wake-up each side's passes are a period apart while the polls come at
/// least `n / 2` times a period (the match loop's come every few ms: `server.rs`, `BOT_WORKER_TICK`).
fn lone_served(sides: &mut SideStates, now: u32, play: PlayNow, in_match: impl Fn(Scope) -> bool) -> Vec<SideSlot> {
    let floor = sides.iter().filter_map(|state| state.clock.last).max();
    let mut due: Vec<(u32, Option<u32>, SideSlot)> = Vec::new();
    for slot in sides.slots() {
        let state = sides.state(slot);
        let CommanderClock { next, last, opened, .. } = state.clock;
        if now >= next && (!play.opens() || (!opened && in_match(state.scope))) {
            due.push((floor.map_or(next, |floor| next.max(floor)), last, slot));
        }
    }
    due.sort_unstable();
    due.truncate(LONE_PASSES_A_POLL);
    for &(.., slot) in &due {
        sides.state_mut(slot).clock.opened |= play.opens();
    }
    due.into_iter().map(|(.., slot)| slot).collect()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::super::super::rng::Rng;
    use super::super::super::tuning::{CrewTunings, Tuning};
    use super::*;

    const TICK: u32 = survarium::v026g::match_msgs::TICK_MS;

    /// A lone match of `n` bots: a human at place 0 (his side has no state), the bots at places 1 to `n`, so bot `b` (place `b + 1`)
    /// has the `b`-th slot.
    fn lone_sides(n: usize) -> SideStates {
        let places: Vec<(Side, bool)> = (0..=n).map(|place| (Side::Lone(place), place > 0)).collect();
        SideStates::new(&places, CrewTunings::new(Arc::new(Tuning::default())))
    }

    /// The bot of `slot`, as [`lone_sides`] seats them.
    fn bot(sides: &SideStates, slot: SideSlot) -> usize {
        match sides.state(slot).side() {
            Side::Lone(place) => place - 1,
            Side::Team(team) => panic!("{} in a lone match", Side::Team(team)),
        }
    }

    /// One poll of the commanders, as `Bots::commanders` runs them where every player is alone: the passes [`lone_served`] gives,
    /// each noted by its pass's clock stage (`CommanderPass::stage_clock`), at its crew's period.
    fn poll(sides: &mut SideStates, now: u32, play: PlayNow, in_match: impl Fn(Scope) -> bool) -> Vec<SideSlot> {
        let served = lone_served(sides, now, play, in_match);
        for &slot in &served {
            let period = sides.tuning(slot).think.commander_ms;
            sides.state_mut(slot).clock.ran_alone(now, period);
        }
        served
    }

    /// For 2 to 10 lone sides, 200 matches each: bots entering in the countdown at polls of their own, then polls at gaps of 1 to 120
    /// ms with wake-ups (`Wake::At`, `Wake::By`) at random polls, to any time at or before the poll's. Never more than two passes a
    /// poll, none before its side's time, each side's opening once and only once it is in the match; and a side that is due is
    /// served by the `ceil(n / 2)`-th poll at which it is due (counted again when a wake-up puts its time later).
    #[test]
    fn lone_sides_get_at_most_two_passes_a_poll_and_each_its_turn_in_time() {
        for n in 2..=10usize {
            let bound = n.div_ceil(2);
            for seed in 0..200u64 {
                let mut rng = Rng::new(seed.wrapping_mul(0x9E37_79B9) ^ n as u64);
                let mut sides = lone_sides(n);
                let enters: Vec<u32> = (0..n).map(|_| TICK * (rng.next_u64() % 8) as u32).collect();
                let mut opened = vec![false; n];
                let mut waited = vec![0usize; n];
                let mut now = 0;
                let start = 1_000;
                while now < start {
                    let entered = |scope: Scope| match scope.side() {
                        Side::Lone(place) => enters[place - 1] <= now,
                        Side::Team(_) => false,
                    };
                    let served = poll(&mut sides, now, PlayNow::Off, entered);
                    assert!(served.len() <= 2, "n {n} seed {seed} at {now}: {} passes", served.len());
                    for b in 0..n {
                        let is_served = served.iter().any(|&slot| bot(&sides, slot) == b);
                        if is_served {
                            assert!(!opened[b] && enters[b] <= now, "n {n} seed {seed} at {now}: bot {b} opened again or before it entered");
                            opened[b] = true;
                            waited[b] = 0;
                        } else if enters[b] <= now && !opened[b] {
                            waited[b] += 1;
                            assert!(waited[b] < bound, "n {n} seed {seed} at {now}: bot {b} waits {} polls for its opening", waited[b]);
                        }
                    }
                    now += TICK;
                }
                assert!(opened.iter().all(|&o| o), "n {n} seed {seed}: every bot opened in the countdown");
                let mut waited = vec![0usize; n];
                while now < start + 8_000 {
                    // Wake-ups since the last poll: a world's new life (`By`, its time can be older than the last poll) or a play ended
                    // (`At`).
                    for _ in 0..rng.next_u64() % 3 {
                        let slot = sides.slots().nth((rng.next_u64() % n as u64) as usize).expect("a slot");
                        let at = now.saturating_sub((rng.next_u64() % 700) as u32);
                        let wake = if rng.next_u64().is_multiple_of(2) { Wake::At(at) } else { Wake::By(at) };
                        let before = sides.state(slot).clock.next;
                        sides.state_mut(slot).clock.wake(wake);
                        if sides.state(slot).clock.next > before {
                            waited[bot(&sides, slot)] = 0;
                        }
                    }
                    let due: Vec<bool> = sides.slots().map(|slot| sides.state(slot).clock.next <= now).collect();
                    let served = poll(&mut sides, now, PlayNow::On, |_| true);
                    assert!(served.len() <= 2, "n {n} seed {seed} at {now}: {} passes", served.len());
                    for (b, slot) in sides.slots().enumerate() {
                        let is_served = served.contains(&slot);
                        assert!(!is_served || due[b], "n {n} seed {seed} at {now}: bot {b} ran before its time");
                        if is_served || !due[b] {
                            waited[b] = 0;
                        } else {
                            waited[b] += 1;
                            assert!(waited[b] < bound, "n {n} seed {seed} at {now}: bot {b} due for {} polls (n {n})", waited[b]);
                        }
                    }
                    now += 1 + (rng.next_u64() % 120) as u32;
                }
            }
        }
    }

    /// With a poll every tick and no wake-up, each of 2 to 10 lone sides runs exactly one period apart all through play, and no poll
    /// runs more than two passes.
    #[test]
    fn lone_sides_without_wake_ups_keep_their_period() {
        for n in 2..=10 {
            let mut sides = lone_sides(n);
            let period = sides.tuning(sides.slots().next().expect("a slot")).think.commander_ms;
            let mut passes: Vec<Vec<u32>> = vec![Vec::new(); n];
            for now in (0..6_000).step_by(TICK as usize) {
                let playing = now >= 1_000;
                let served = poll(&mut sides, now, if playing { PlayNow::On } else { PlayNow::Off }, |_| true);
                assert!(served.len() <= 2);
                for slot in served.into_iter().filter(|_| playing) {
                    passes[bot(&sides, slot)].push(now);
                }
            }
            for (b, times) in passes.iter().enumerate() {
                assert!(times.len() >= 9, "n {n}: bot {b} ran {} times", times.len());
                assert!(times.windows(2).all(|pair| pair[1] - pair[0] == period), "n {n}: bot {b} ran at {times:?}");
            }
        }
    }

    /// ARCHITECTURE 2.1's nine bots, worked by hand (its third table corrected 2026-12-22 for the floor): all opened in the
    /// countdown, a poll a tick from the first playing poll T; bot 6's play ends at T + 1020 (`Wake::At`); at T + 2010 a world shows
    /// bots 1, 3, 4, 6 and 8 alive again (`Wake::By`). The bots served by each poll that serves any, ms after T.
    #[test]
    fn the_plans_nine_bots_as_worked_by_hand() {
        let start = 1_000;
        let mut sides = lone_sides(9);
        let wakes: Vec<(usize, Wake)> =
            [(6, Wake::At(start + 1_020))].into_iter().chain([1, 3, 4, 6, 8].map(|b| (b, Wake::By(start + 2_010)))).collect();
        let mut served = Vec::new();
        let mut last_poll = 0;
        for now in (0..=start + 2_500).step_by(TICK as usize) {
            for &(b, wake) in &wakes {
                let (Wake::At(at) | Wake::By(at)) = wake;
                if (last_poll + 1..=now).contains(&at) {
                    let slot = sides.slots().find(|&slot| bot(&sides, slot) == b).expect("the bot's slot");
                    sides.state_mut(slot).clock.wake(wake);
                }
            }
            last_poll = now;
            let playing = now >= start;
            let these: Vec<usize> = poll(&mut sides, now, if playing { PlayNow::On } else { PlayNow::Off }, |_| true).into_iter().map(|slot| bot(&sides, slot)).collect();
            if playing && !these.is_empty() {
                served.push((now - start, these));
            }
        }
        let worked: &[(u32, &[usize])] = &[
            // Nine bots, no wake-up.
            (0, &[0, 1]),
            (50, &[2, 3]),
            (100, &[4, 5]),
            (150, &[6, 7]),
            (200, &[8]),
            (500, &[0, 1]),
            (550, &[2, 3]),
            (600, &[4, 5]),
            (650, &[6, 7]),
            (700, &[8]),
            // One wake-up: bot 6 at 1020.
            (1_000, &[0, 1]),
            (1_050, &[6, 2]),
            (1_100, &[3, 4]),
            (1_150, &[5, 7]),
            (1_200, &[8]),
            (1_500, &[0, 1]),
            (1_550, &[2, 6]),
            (1_600, &[3, 4]),
            (1_650, &[5, 7]),
            (1_700, &[8]),
            // Five new lives in one world at 2010.
            (2_000, &[0, 1]),
            (2_050, &[6, 3]),
            (2_100, &[2, 4]),
            (2_150, &[8, 1]),
            (2_200, &[5, 7]),
            (2_500, &[0]),
        ];
        let worked: Vec<(u32, Vec<usize>)> = worked.iter().map(|&(at, bots)| (at, bots.to_vec())).collect();
        assert_eq!(served, worked);
    }
}
