//! [bot traps] Goals a bot's own search proved it has no way to from where it stands, and the cool-down they get.
//!
//! A route search that runs out of floors (or one the regions rule out at once) is exhaustive: every floor the body may walk
//! on from its start was tried. Asked again from the same part of the grid, it floods the same floors to the same answer.
//! Before, such a goal was learned for the plays only when the failure was a proof for the team (`Stuck::no_way_is_proof`:
//! none of the body's own shut drops or match-long shut landings in the way); otherwise the play kept its goal and the
//! drive searched again every [`super::search::NO_WAY_RETRY_MS`].
//!
//! Measured (2026-11-25, the battery cells of Rudnya, Vostok and Cologne, seeds 1-3, at ce6f992df and on the S5b arm
//! 8b831edbd, `private/pvb-343-check/bot-traps-20261125`):
//! - **Vostok seed 3, S5b arm.** One bot's Collect of a spawner whose floor a zone refused failed 61 times in 65 s, 16.9 M
//!   floors of the cell's 30.4 M.
//! - **Vostok seed 2.** Two carriers asked their way home every 0.5 s for 22 s and 44 s.
//! - **Most failures were no proof.** Of 480 exhaustive failures, 290 came within a minute of the same bot's last one for
//!   the same goal.
//! - **The cool-down.** One of [`COOL_DOWN_MS`] would have skipped 287 of those 290 (20.7 M of their 21.4 M floors), and
//!   delayed 5 routes, each found within 2 s of the failure. Longer cool-downs skip almost nothing more: 30 s skips 290.
//!
//! So each exhaustive failure keeps its goal for this bot alone (never its team: a mate's floors are another matter) for
//! [`COOL_DOWN_MS`], while the bot stays in the part of the grid it failed from ([`Unreachable::from`]: the regions its
//! start's region reaches by the grid's links). The plays read it with the bot's own no-way goals
//! ([`UnreachableGoals::no_way_view`]): a play's goal there is left (`think`'s `goal_shut`), and a carrier's way home counts
//! as failing (`collect`'s strand).

use std::borrow::Cow;
use std::sync::Arc;

use mapdata::Vec3;

use super::drive::REPLAN_MOVED_M;
use super::search::{NO_WAY_KEEP_MS, NO_WAY_RETRY_MS, TEAM_NO_WAY_KEEP_MS};

/// How long a goal an exhaustive search failed to reach is left by the bot, ms (the measure above).
pub(super) const COOL_DOWN_MS: u32 = 5_000;

/// Goals kept at most at once: the oldest goes first.
const KEPT: usize = 8;

/// How far from the feet the bot's floor is looked for, to know where it stands, m.
pub(super) const STAND_M: f32 = 1.5;

/// One goal on cool-down.
#[derive(Clone, Debug)]
struct Unreachable {
    goal: Vec3,
    until: u32,
    /// The regions reached by the grid's links from the region of the floor the search started from, a bit a region
    /// (`Tactics::regions_reached`): a bot that stands in a region outside them is elsewhere, and asks again.
    from: Arc<Vec<u64>>,
}

/// Why an entry is no longer kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Release {
    /// The cool-down ran out.
    Expired,
    /// The bot stands where the failed search could not have walked from.
    Elsewhere,
}

/// A bot's goals on cool-down.
#[derive(Clone, Debug, Default)]
pub(super) struct UnreachableGoals(Vec<Unreachable>);

fn has(set: &[u64], region: u32) -> bool {
    set.get(region as usize / 64).is_some_and(|w| w >> (region % 64) & 1 == 1)
}

impl UnreachableGoals {
    /// An exhaustive failure to reach `goal` from the regions `from` at `now`: kept for [`COOL_DOWN_MS`] (a goal near one
    /// kept already takes its place).
    pub(super) fn note(&mut self, goal: Vec3, from: Arc<Vec<u64>>, now: u32) {
        self.note_for(goal, from, now, COOL_DOWN_MS);
    }

    /// Like [`Self::note`], with an explicit per-bot cool-down duration, ms.
    pub(super) fn note_for(&mut self, goal: Vec3, from: Arc<Vec<u64>>, now: u32, duration_ms: u32) {
        self.0.retain(|u| u.goal.distance_xz(goal) > REPLAN_MOVED_M);
        if self.0.len() >= KEPT {
            self.0.remove(0);
        }
        self.0.push(Unreachable { goal, until: now + duration_ms, from });
    }

    /// Drops the entries no longer kept for a bot standing in `region` (none: on no floor, which keeps them) at `now`: each
    /// with why, for the log.
    pub(super) fn release(&mut self, region: Option<u32>, now: u32) -> Vec<(Vec3, Release)> {
        let mut gone = Vec::new();
        self.0.retain(|u| {
            let why = if now >= u.until {
                Some(Release::Expired)
            } else if region.is_some_and(|r| !has(&u.from, r)) {
                Some(Release::Elsewhere)
            } else {
                None
            };
            if let Some(why) = why {
                gone.push((u.goal, why));
            }
            why.is_none()
        });
        gone
    }

    /// Whether a goal near `at` is kept now ([`Self::release`] made first).
    #[cfg(test)]
    pub(super) fn holds(&self, at: Vec3, now: u32) -> bool {
        self.0.iter().any(|u| now < u.until && u.goal.distance_xz(at) <= REPLAN_MOVED_M)
    }

    /// Until when a goal near `at` is kept, if it is.
    pub(super) fn until(&self, at: Vec3, now: u32) -> Option<u32> {
        self.0.iter().filter(|u| now < u.until && u.goal.distance_xz(at) <= REPLAN_MOVED_M).map(|u| u.until).max()
    }

    /// The kept goals as the plays' no-way marks (`BotFacts::no_way_to`): each as freshly failing, a mark of
    /// [`NO_WAY_KEEP_MS`] from now (`goals::no_way_failing` reads a mark that young as renewed by a failing search: the
    /// cool-down stands in for the searches it spares).
    fn no_way_view(&self, now: u32) -> impl Iterator<Item = (Vec3, u32)> + '_ {
        self.0.iter().filter(move |u| now < u.until).map(move |u| (u.goal, now + NO_WAY_KEEP_MS))
    }

    fn clear(&mut self) {
        self.0.clear();
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.0.len()
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// Why the drive holds off a goal ([`NoWayMemory::hold`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HoldWhy {
    /// The drive's search gave no route to it ([`NoWayMemory::hold_failed_search`]).
    SearchFailed,
    /// The route to it passes one of the team's own traps too near.
    OwnTrap,
    /// The route's jump failed all its tries, and the goal's floor is its landing.
    JumpFailed,
    /// The client refuses the route's sprint link now, and the goal is on its landing.
    JumpRefused,
    /// The client refuses the riser now, and the goal is on its top.
    RiserRefused,
    /// Its routes end at once, again and again, at one spot.
    OffSpin,
}

/// The goal held off.
#[derive(Clone, Copy, Debug)]
struct Held {
    goal: Vec3,
    /// Until when it is not tried again.
    until: u32,
    why: HoldWhy,
    /// The tick that held it.
    since: u32,
    /// How the failed search ended, for the bench's "no way by cause" row.
    #[cfg(test)]
    bench_end: Option<super::path::SearchEnd>,
}

/// A bot's no-way memory: the only owner of the goal it holds off, of the goals its own searches proved no way to, and of
/// those on cool-down. The drive and the trap habit write, the commander and the plays read.
#[derive(Clone, Debug, Default)]
pub(super) struct NoWayMemory {
    /// A goal no way was found to, not tried again for a moment: one at most, the latest.
    held: Option<Held>,
    /// Goals a search from its own floor proved no way to (over the floors
    /// it may walk on then), and until when the plays leave them
    /// ([`NO_WAY_KEEP_MS`]): a battery ringed by fire is not fetched again
    /// and again, standing.
    proven: Vec<(Vec3, u32)>,
    /// [bot traps] Goals its own exhaustive searches failed to reach from where it stands, on cool-down.
    pub(super) unreachable: UnreachableGoals,
}

impl NoWayMemory {
    /// `goal` is not tried again for `hold_ms` from `now`, in place of the one held before.
    pub(super) fn hold(&mut self, goal: Vec3, now: u32, hold_ms: u32, why: HoldWhy) {
        self.held = Some(Held {
            goal,
            until: now + hold_ms,
            why,
            since: now,
            #[cfg(test)]
            bench_end: None,
        });
    }

    /// The drive's search gave no route to `goal` at `now`: held for [`NO_WAY_RETRY_MS`], and this tick's failure
    /// ([`Self::search_failed_now`]).
    pub(super) fn hold_failed_search(&mut self, goal: Vec3, now: u32) {
        self.hold(goal, now, NO_WAY_RETRY_MS, HoldWhy::SearchFailed);
        // The bench's row reads the end and leaves it: [`after_drive`] takes it, for the goal's cool-down.
        #[cfg(test)]
        if let Some(held) = &mut self.held {
            held.bench_end = super::path::peek_end_since_mark();
        }
    }

    /// No goal is held off: a way was found, or the body steps to its goal.
    pub(super) fn release_hold(&mut self) {
        self.held = None;
    }

    /// The goal held off last and until when, also once that time is past (`BotFacts::no_way`).
    pub(super) fn held(&self) -> Option<(Vec3, u32)> {
        self.held.map(|held| (held.goal, held.until))
    }

    /// Whether the goal is held off for its failed jump: the way to its floor alone, so a goal near it on another level is no goal
    /// of that hold.
    pub(super) fn held_for_a_jump(&self) -> bool {
        self.held.is_some_and(|held| held.why == HoldWhy::JumpFailed)
    }

    /// The goal held off at `now` for its failed jump, as a no-way mark of now: the hold stands in for the searches it spares, each
    /// of which would fail at once (the motor keeps its tries at the jump for the match).
    fn failed_jump_view(&self, now: u32) -> Option<(Vec3, u32)> {
        self.held.filter(|held| held.why == HoldWhy::JumpFailed && now < held.until).map(|held| (held.goal, now + NO_WAY_KEEP_MS))
    }

    /// When the drive's search last found no way to the goal it holds off for that.
    pub(super) fn no_way_at(&self) -> Option<u32> {
        self.held.filter(|held| held.why == HoldWhy::SearchFailed).map(|held| held.since)
    }

    /// The goal the drive's search failed to reach in the tick `now`, if that is why it is held.
    fn search_failed_now(&self, now: u32) -> Option<Vec3> {
        self.held.filter(|held| held.why == HoldWhy::SearchFailed && held.since == now).map(|held| held.goal)
    }

    /// [goal check] What held the goal off, a word for the bench's "no way by cause" row.
    #[cfg(test)]
    pub(super) fn bench_held_why(&self) -> &'static str {
        self.held.map_or("", |held| match held.why {
            HoldWhy::SearchFailed => held.bench_end.map_or("no route", |end| end.short()),
            HoldWhy::OwnTrap => "own trap",
            HoldWhy::JumpFailed => "jump failed",
            HoldWhy::JumpRefused => "jump refused",
            HoldWhy::RiserRefused => "riser refused",
            HoldWhy::OffSpin => "off spin",
        })
    }

    /// No way to `goal` is proven at `now`: kept [`NO_WAY_KEEP_MS`] in place of what ran out and of one near it
    /// ([`REPLAN_MOVED_M`]).
    pub(super) fn prove_no_way(&mut self, goal: Vec3, now: u32) {
        self.proven.retain(|&(old, until)| now < until && old.distance_xz(goal) > REPLAN_MOVED_M);
        self.proven.push((goal, now + NO_WAY_KEEP_MS));
    }

    /// The goals proven, each with until when, the latest proof last; those on cool-down are not among them.
    pub(super) fn proven_no_ways(&self) -> &[(Vec3, u32)] {
        &self.proven
    }

    /// The proven goals, those on cool-down and the one held off for its failed jump, as the bot's own play reads them
    /// (`BotFacts::no_way_to`).
    pub(super) fn no_ways_for_play(&self, now: u32) -> Cow<'_, [(Vec3, u32)]> {
        let jump = self.failed_jump_view(now);
        if self.unreachable.is_empty() && jump.is_none() {
            Cow::Borrowed(&self.proven)
        } else {
            self.proven.iter().copied().chain(self.unreachable.no_way_view(now)).chain(jump).collect()
        }
    }

    /// The bot's own no-way goals (with those on its cool-down) and its team's, for the commander's choice.
    pub(super) fn no_ways_with_team(&self, team: &TeamNoWays, now: u32) -> NoWays {
        let mut goals: Vec<(Vec3, u32)> = self.proven.iter().copied().chain(self.unreachable.no_way_view(now)).collect();
        let own = goals.len();
        goals.extend(&team.0);
        NoWays { goals, own }
    }

    /// A new life stands elsewhere: its goals are tried again.
    pub(super) fn forget_no_ways(&mut self) {
        self.held = None;
        self.unreachable.clear();
        self.proven.clear();
    }

    /// A test's own mark: no way to `goal` until `until`, beside those kept.
    #[cfg(test)]
    pub(super) fn mark_no_way(&mut self, goal: Vec3, until: u32) {
        self.proven.push((goal, until));
    }
}

/// The goals with no way a commander asks a bot with ([`NoWayMemory::no_ways_with_team`]), each with until when.
pub(super) struct NoWays {
    /// Its own first.
    goals: Vec<(Vec3, u32)>,
    /// How many are its own.
    own: usize,
}

impl NoWays {
    pub(super) fn all(&self) -> &[(Vec3, u32)] {
        &self.goals
    }

    /// Those its own searches proved.
    pub(super) fn own(&self) -> &[(Vec3, u32)] {
        &self.goals[..self.own]
    }
}

/// Goals a bot of a team proved no way to, and until when the team's plays leave them ([`TEAM_NO_WAY_KEEP_MS`]).
#[derive(Clone, Debug, Default)]
pub(super) struct TeamNoWays(Vec<(Vec3, u32)>);

impl TeamNoWays {
    /// Drops what ran out at `now`.
    pub(super) fn drop_old_no_ways(&mut self, now: u32) {
        self.0.retain(|&(_, until)| now < until);
    }

    /// A team learns its bot's goals with no way lately ([`NoWayMemory::proven_no_ways`],
    /// kept [`NO_WAY_KEEP_MS`] from the proof): each is left by the team
    /// [`TEAM_NO_WAY_KEEP_MS`] from its latest proof.
    pub(super) fn learn_no_ways(&mut self, own: &[(Vec3, u32)], now: u32) {
        for &(goal, until) in own {
            let until = until - NO_WAY_KEEP_MS.min(until) + TEAM_NO_WAY_KEEP_MS;
            if now >= until {
                continue;
            }
            match self
                .0
                .iter_mut()
                .find(|(old, _)| old.distance_xz(goal) <= REPLAN_MOVED_M)
            {
                Some(old) => old.1 = old.1.max(until),
                None => self.0.push((goal, until)),
            }
        }
    }

    /// The goals kept, each with until when.
    #[cfg(test)]
    pub(super) fn kept_no_ways(&self) -> &[(Vec3, u32)] {
        &self.0
    }
}

/// The event line of a goal put on cool-down: its failed search started in region `region`.
fn noted_line(goal: Vec3, region: u32, end: super::path::SearchEnd, now: u32) -> String {
    format!(
        "unreachable: goal ({:.1}, {:.1}, {:.1}) on cool-down {} s from region {region} (exhaustive search failed: {}) at {:.1} s",
        goal.x,
        goal.y,
        goal.z,
        COOL_DOWN_MS / 1_000,
        end.word(),
        f64::from(now) / 1_000.0
    )
}

/// The event line of a goal's cool-down ended.
pub(super) fn released_line(goal: Vec3, why: Release, now: u32) -> String {
    let why = match why {
        Release::Expired => "cool-down ended",
        Release::Elsewhere => "bot left the regions the search started in",
    };
    format!("unreachable: goal ({:.1}, {:.1}, {:.1}) tried again: {why} at {:.1} s", goal.x, goal.y, goal.z, f64::from(now) / 1_000.0)
}

/// Notes for `bot` an exhaustive failure of its search from floor `from` to `goal` (how it ended: `end`), with its line.
pub(super) fn note(
    bot: &mut super::Bot,
    tactics: &super::Tactics,
    goal: Vec3,
    from: mapdata::NodeId,
    end: super::path::SearchEnd,
    time: u32,
) {
    bot.routing.no_ways.unreachable.note(goal, tactics.regions_reached(from), time);
    let line = noted_line(goal, tactics.regions().of(from), end, time);
    // [S3] No `nav: ` on this line: the decision digest hashes it.
    bot.logs.nav_log.push_as(super::nav_log::Kind::Unreachable, time, line, super::NoteKind::Decision);
}

/// After the drive's tick: a goal its search failed to reach this tick ([`NoWayMemory::search_failed_now`]) whose proof was
/// exhaustive is noted from the floor under the feet (none: not noted). The proof (`end`, `path::end_since_mark`) is the plain search's end (a crossing's
/// search after it is put back, `path::EndsKept`), or the escape's [`super::path::SearchEnd::NoExit`].
pub(super) fn after_drive(
    bot: &mut super::Bot,
    me: &super::PlaceView,
    tactics: &super::Tactics,
    end: Option<super::path::SearchEnd>,
    time: u32,
) {
    let Some(goal) = bot.routing.no_ways.search_failed_now(time) else {
        return;
    };
    let Some(end) = end.filter(|end| end.exhaustive()) else {
        return;
    };
    if let Some(from) = tactics.world.grid.locate(me.feet, STAND_M) {
        note(bot, tactics, goal, from, end, time);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::bots::plays::goals::{no_way_failing, no_way_near};

    fn regions(set: &[u32]) -> Arc<Vec<u64>> {
        let mut words = vec![0u64; 4];
        for &r in set {
            words[r as usize / 64] |= 1 << (r % 64);
        }
        Arc::new(words)
    }

    /// A goal noted is kept for the cool-down while the bot stays in the regions it failed from; it goes when the cool-down
    /// ends or the bot stands elsewhere, each with its reason; a goal near it replaces it; the plays read it as failing.
    #[test]
    fn an_unreachable_goal_is_kept_for_the_cool_down_in_its_part_of_the_grid() {
        let goal = Vec3::new(10.0, 0.0, 10.0);
        let mut kept = UnreachableGoals::default();
        kept.note(goal, regions(&[3, 4, 70]), 1_000);
        assert!(kept.release(Some(4), 2_000).is_empty());
        assert!(kept.holds(goal, 2_000) && kept.holds(goal + Vec3::new(1.0, 0.0, 0.0), 2_000));
        assert_eq!(kept.until(goal, 2_000), Some(1_000 + COOL_DOWN_MS));
        assert!(!kept.holds(Vec3::new(30.0, 0.0, 10.0), 2_000));
        // As the plays read it: a fresh failure, renewed.
        let view: Vec<_> = kept.no_way_view(2_000).collect();
        assert!(no_way_near(&view, goal, 2_000) && no_way_failing(&view, goal, 2_000));
        // A region of the set's second word, and no floor: kept.
        assert!(kept.release(Some(70), 3_000).is_empty());
        assert!(kept.release(None, 3_000).is_empty());
        // Elsewhere: released.
        assert_eq!(kept.release(Some(5), 3_000), vec![(goal, Release::Elsewhere)]);
        assert!(!kept.holds(goal, 3_000) && kept.is_empty());
        // The cool-down's end: released.
        kept.note(goal, regions(&[3]), 10_000);
        assert!(kept.holds(goal, 10_000 + COOL_DOWN_MS - 1));
        assert_eq!(kept.release(Some(3), 10_000 + COOL_DOWN_MS), vec![(goal, Release::Expired)]);
        assert_eq!(kept.no_way_view(10_000 + COOL_DOWN_MS).count(), 0);
        // One entry a goal: a second failure near it renews it.
        kept.note(goal, regions(&[3]), 20_000);
        kept.note(goal + Vec3::new(0.5, 0.0, 0.0), regions(&[3]), 21_000);
        assert_eq!(kept.len(), 1);
        assert!(kept.holds(goal, 21_000 + COOL_DOWN_MS - 1));
        // At most KEPT goals: the oldest goes.
        for i in 0..KEPT as u32 + 2 {
            kept.note(Vec3::new(100.0 + 10.0 * i as f32, 0.0, 0.0), regions(&[3]), 30_000);
        }
        assert_eq!(kept.len(), KEPT);
        assert!(!kept.holds(goal, 30_000));
    }

    /// The bench's word for a failed search leaves the search's end for [`after_drive`], as the server has it.
    #[test]
    fn a_failed_searchs_hold_leaves_its_end_for_the_cool_down() {
        use super::super::path::{SearchEnd, end_since_mark, mark_ends, mark_no_exit};
        mark_ends();
        mark_no_exit();
        let mut no_ways = NoWayMemory::default();
        no_ways.hold_failed_search(Vec3::new(10.0, 0.0, 10.0), 1_000);
        assert_eq!(no_ways.bench_held_why(), SearchEnd::NoExit.short());
        assert_eq!(end_since_mark(), Some(SearchEnd::NoExit));
    }

    /// Only the drive's failed search is the tick's failure, and only in its tick: no other cause is, whatever its hold
    /// time, nor an older hold that happens to end [`NO_WAY_RETRY_MS`] from now.
    #[test]
    fn a_held_goal_is_the_ticks_failure_only_when_its_search_failed_in_that_tick() {
        let (goal, other) = (Vec3::new(10.0, 0.0, 10.0), Vec3::new(30.0, 0.0, 10.0));
        let mut no_ways = NoWayMemory::default();
        assert_eq!((no_ways.held(), no_ways.search_failed_now(0)), (None, None));

        no_ways.hold_failed_search(goal, 1_000);
        assert_eq!(no_ways.held(), Some((goal, 1_000 + NO_WAY_RETRY_MS)));
        assert_eq!(no_ways.search_failed_now(1_000), Some(goal));
        assert_eq!(no_ways.search_failed_now(1_050), None);

        for why in [HoldWhy::OwnTrap, HoldWhy::JumpFailed, HoldWhy::JumpRefused, HoldWhy::RiserRefused, HoldWhy::OffSpin] {
            no_ways.hold(other, 2_000, NO_WAY_RETRY_MS, why);
            assert_eq!(no_ways.held(), Some((other, 2_000 + NO_WAY_RETRY_MS)), "one goal at a time, the latest");
            assert_eq!(no_ways.search_failed_now(2_000), None, "{why:?}");
        }

        no_ways.hold(other, 3_000, 2_500, HoldWhy::OwnTrap);
        assert_eq!(no_ways.search_failed_now(5_500 - NO_WAY_RETRY_MS), None);

        no_ways.release_hold();
        assert_eq!(no_ways.held(), None);
        no_ways.hold_failed_search(goal, 6_000);
        no_ways.forget_no_ways();
        assert_eq!(no_ways.held(), None, "a new life");
    }
}
