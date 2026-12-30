//! The walk steps a body shuts to its searches: those its walk was held at ([`Stuck::held_walk`]) and those it gave up at
//! ([`Stuck::shut_walk_on_give_up`]), and the way seen that opens one again ([`Stuck::walk_passed`]).

use mapdata::Vec3;

use super::super::geom::flat_to_segment_sqrt;
use super::{Stuck, AGAIN_MS, BESIDE_M, near};
use super::landings::JUMP_SHUT_MS;

/// [held fail-fast] The fast failures of a held walk at one spot ([`Stuck::held_walk`]) before the world's watch and its ladder take
/// it (back off, side step, give up), unchanged: a spot the fast tries do not get the body out of gets the old ladder.
const HELD_FAST_TRIES: u32 = 2;

/// [held fail-fast] A body's way between two worlds passed a shut walk step within this of its middle, flat, m
/// ([`Stuck::walk_passed`]). [held link] Half the lattice's 0.25 m cell and a little: a way along the parallel line one cell over is
/// another step's. At a step's length (0.35 m) the held link's small world (`tests/held_link_walk.rs`) made the doorway's shut step
/// (9.4, 5.4) -> (9.6, 5.4) by a way along the line a cell beside it, 0.29 m from its middle, 7 s after the match shut it.
const WALK_PASSED_M: f32 = 0.15;

/// [held link] A step is crossed only by a way that reaches its landing within this, m: a body held a cell short of a post
/// reached the middle of the step into it (the small world's doorway: feet at x 9.52, the step 9.4 -> 9.6) and opened it again
/// each time it backed off, 14 times in 160 s.
pub(crate) const WALK_REACHED_M: f32 = 0.03;

/// [held link] ... and that passes its landing within this, flat, m, unless it ends [`WALK_BEYOND_M`] past it along the step: a body
/// walking along the doorway's face passed the middle of the diagonal step into the post and ended past its landing along it,
/// 0.12 m to the landing's side (feet at x 9.48, the landing at 9.6).
const WALK_LANDING_M: f32 = 0.1;

/// [held link] ... a way that ends this far past the landing along the step crossed it however near it passed, m (worlds a second
/// apart give the chord of a curved way).
const WALK_BEYOND_M: f32 = 0.25;

/// [held fail-fast] ... with the feet at its floors' heights within this, m: a held step's floors are 0.2-0.6 m apart in height
/// (the f3 table of dead walk links).
const WALK_PASSED_UP_M: f32 = 0.15;

/// [held fail-fast] Whether a body seen at `before`, then at `feet` (two worlds of one life) crossed the walk step `p` -> `q`:
/// forward motion along it ([held link] the way's part along the step, not its length) of at least `(step_len * 0.5).max(0.25)`,
/// from at most its middle to its landing ([held link] within [`WALK_REACHED_M`], passing it within [`WALK_LANDING_M`] or ending
/// [`WALK_BEYOND_M`] past it), passing within [`WALK_PASSED_M`] of its middle (flat), `before`
/// at `p`'s height and `feet` at `q`'s (within [`WALK_PASSED_UP_M`]). For a bot's own steps ([`Stuck::walk_passed`]); [held link] a
/// human's way has its own, looser test (`dead_links::human_crossed`).
///
/// [held link] With the way's length, a walk along a wall made the steps across it: on the held link's small world
/// (`tests/held_link_walk.rs`) a way of 0.9 m along the doorway's wall that drifted 4 cm toward it passed within 0.33 m of a shut
/// step's middle and made it, and the doorway's walk shut for the match was open a second later.
fn walk_crossed(p: Vec3, q: Vec3, before: Vec3, feet: Vec3) -> bool {
    let (sx, sz) = (q.x - p.x, q.z - p.z);
    let step_len = sx.hypot(sz);
    let (mx, mz) = (feet.x - before.x, feet.z - before.z);
    let along = if step_len > 1e-3 { (mx * sx + mz * sz) / step_len } else { 0.0 };
    let middle = Vec3::new((p.x + q.x) * 0.5, 0.0, (p.z + q.z) * 0.5);
    step_len > 1e-3
        && along >= (step_len * 0.5).max(0.25)
        && {
            let (ux, uz) = (sx / step_len, sz / step_len);
            let proj_before = (before.x - p.x) * ux + (before.z - p.z) * uz;
            let proj_feet = (feet.x - p.x) * ux + (feet.z - p.z) * uz;
            proj_before <= step_len * 0.5
                && proj_feet >= step_len - WALK_REACHED_M
                && (proj_feet >= step_len + WALK_BEYOND_M || flat_to_segment_sqrt(q, before, feet) <= WALK_LANDING_M)
        }
        && (before.y - p.y).abs() < WALK_PASSED_UP_M
        && (feet.y - q.y).abs() < WALK_PASSED_UP_M
        && flat_to_segment_sqrt(middle, before, feet) < WALK_PASSED_M
}

/// [held fail-fast] A walk step the body was held at is shut to its searches this long, ms: a jump's landing's time
/// ([`JUMP_SHUT_MS`]); the match's dead walks stay shut for the match.
pub(crate) const WALK_SHUT_MS: u32 = JUMP_SHUT_MS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WalkShutKind {
    /// Failed fast by `held_walk`: reopened by `unshut` if it is the only way.
    HeldFast,
    /// Blocked on geometry at `Recovery::GiveUp`: stays closed for its TTL (`WALK_SHUT_MS`).
    GiveUp,
    /// [held link] Given up at twice by this body, alone and by its keys ([`Stuck::shut_walk_on_give_up`], [`OWN_FAILS`]): shut to
    /// its searches for the match until a world shows it across the step ([`Stuck::walk_passed`]); reopened by `unshut` if it is
    /// the only way.
    Failed,
}

/// [held link] A body's own give-ups at a walk step that shut it to its own searches for the match ([`WalkShutKind::Failed`]).
/// The match's list counts a walk once a bot (`DeadLinks::learn`): one bot's failures shut a walk for that bot alone.
const OWN_FAILS: u8 = 2;

/// [slid step] A step is the one that holds a body that slides once the body was caught before it at so many catches of one spot
/// ([`Stuck::held_at_step`]).
const SAME_STEP_CATCHES: u32 = 3;

/// [held link] A body's give-ups at a walk step count together only this near in time, ms: a give-up after a longer quiet starts
/// the count again ([`Stuck::shut_walk_on_give_up`]), so two give-ups minutes apart do not shut a step.
pub(super) const OWN_FAILS_KEPT_MS: u32 = 60_000;

/// [held link] A leg with no grid link between its points is pulled (its next point floors on) past this many lattice cells
/// ([`Stuck::shut_walk_on_give_up`]); a leg to its own floor or a neighbour is not (the bench's trap stand 0.2 m off).
const PULLED_LEG_CELLS: f32 = 1.5;

/// [held link] A give-up counts only with the body facing its leg's next point within 90 degrees, its keys pushing toward it
/// ([`Stuck::shut_walk_on_give_up`]). Within 60 degrees left out the give-ups of a body pushing into the small world's doorway
/// at 56-72 degrees off its next point, and the route took 177 s to go round instead of 125 s.
const GIVE_UP_FACING_COS: f32 = 0.0;

/// How a give-up knows that the step before the body holds it ([`Stuck::held_at_step`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HeldBy {
    /// Its keys held and the body still: it stands at the face.
    Keys,
    /// [slid step] It slides to and fro before the same step again and again: at the catch it may stand short of the face.
    Slides,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct WalkShut {
    from: mapdata::NodeId,
    to: mapdata::NodeId,
    /// [held link] Shut since then, unbroken ([`Stuck::walk_passed`] counts only a way seen after it).
    since: u32,
    until: u32,
    kind: WalkShutKind,
}

impl Stuck {
    /// [held fail-fast] Its walk held at `feet` (its reckoning held by the walk grid with a walk key down, `drive::held_watch`), the
    /// grid's walk `steps` there crossing the face that holds it: the leg failed at once. Gives the fast try's number at this spot,
    /// or none past [`HELD_FAST_TRIES`] at one spot ([`near`]) within [`AGAIN_MS`] of the last: the world's watch and its ladder
    /// ([`Self::walking_in`]: back off, side step, give up) take it then, as before. Taken: each step is shut to this body's searches
    /// one way for [`WALK_SHUT_MS`] (its way back stays open, and no floor is kept out).
    ///
    /// [held link] Nothing is told to the match from here: a fast fail has no guard against a body beside or a hit, and about a
    /// quarter of the holds it takes move on by themselves; its two tries at one spot told the same steps twice, which shut them
    /// for the match by one bot. The match hears a walk from the ladder's give-ups ([`Self::shut_walk_on_give_up`]).
    pub(crate) fn held_walk(&mut self, time: u32, feet: Vec3, steps: &[(mapdata::NodeId, mapdata::NodeId)]) -> Option<u32> {
        self.held_spots.retain(|&(_, last, _)| last + AGAIN_MS > time);
        let times = match self.held_spots.iter_mut().find(|(at, _, _)| near(*at, feet)) {
            Some((_, last, times)) => {
                *last = time;
                *times += 1;
                *times
            }
            None => {
                self.held_spots.push((feet, time, 1));
                1
            }
        };
        if times > HELD_FAST_TRIES {
            return None;
        }
        self.walk_shuts.retain(|shut| shut.until > time);
        for &(from, to) in steps {
            match self.walk_shuts.iter_mut().find(|s| (s.from, s.to) == (from, to)) {
                Some(shut) => shut.until = shut.until.max(time + WALK_SHUT_MS),
                None => self.walk_shuts.push(WalkShut { from, to, since: time, until: time + WALK_SHUT_MS, kind: WalkShutKind::HeldFast }),
            }
        }
        #[cfg(test)]
        {
            self.last_fast = Some(time);
        }
        Some(times)
    }

    /// [bench, team hits] When its walk was last failed fast ([`Self::held_walk`]; none: never), its own walk steps shut at
    /// `time`, and the match's dead walks shared to it: the bench's team-hit lines only.
    #[cfg(test)]
    pub(crate) fn walk_fail_state(&self, time: u32) -> (Option<u32>, usize, usize) {
        let own = self.walk_shuts.iter().filter(|s| s.until > time).count();
        (self.last_fast, own, self.dead_walks.len())
    }

    /// [held fail-fast] The match's dead walks' steps (`DeadLinks::shut_walks`; none while its team's `unstick.dead_links` is off):
    /// every search of this body keeps off them, one way, as off its own ([`Self::shut_walks`]). [held link] `now`: the time they
    /// are shared, kept for a step from the time it was first shared.
    pub(crate) fn share_dead_walks(&mut self, steps: Vec<(mapdata::NodeId, mapdata::NodeId)>, now: u32) {
        let since = |a, b| self.dead_walks.iter().find(|&&(x, y, _)| (x, y) == (a, b)).map_or(now, |&(_, _, since)| since);
        self.dead_walks = steps.into_iter().map(|(a, b)| (a, b, since(a, b))).collect();
    }

    /// [held fail-fast] The walk steps every search of this body keeps off at `time`, one way: its own ([`Self::held_walk`],
    /// [`Self::shut_walk_on_give_up`]) and the match's dead walks ([`Self::share_dead_walks`]). With them the drops that caught it
    /// ([`Self::caught_on_drop`]). None when none is: the search as it was.
    pub(crate) fn shut_walks(&self, time: u32) -> Option<std::sync::Arc<mapdata::regions::ShutWalks>> {
        let own = self.walk_shuts.iter().filter(|s| s.until > time).map(|s| (s.from, s.to));
        let drops = self.shut_drops.iter().filter(|&&(_, until)| until > time).map(|&(drop, _)| drop);
        let all: Vec<_> = own.chain(self.dead_walks.iter().map(|&(a, b, _)| (a, b))).chain(drops).collect();
        (!all.is_empty()).then(|| std::sync::Arc::new(mapdata::regions::ShutWalks::shut_walks_of(all)))
    }

    /// Active walk steps shut by [`Self::shut_walk_on_give_up`] at `time`: kept shut even in `unshut` fallback searches.
    pub(crate) fn give_up_shut_walks(&self, time: u32) -> Option<std::sync::Arc<mapdata::regions::ShutWalks>> {
        let give_up: Vec<_> = self
            .walk_shuts
            .iter()
            .filter(|s| s.until > time && s.kind == WalkShutKind::GiveUp)
            .map(|s| (s.from, s.to))
            .collect();
        (!give_up.is_empty()).then(|| std::sync::Arc::new(mapdata::regions::ShutWalks::shut_walks_of(give_up)))
    }

    /// Whether any active walk shut at `time` is reopenable in a last-resort `unshut` search (`HeldFast`, [held link] `Failed`,
    /// team `dead_walks` not superseded by an active `GiveUp` shut, or a drop that caught it).
    pub(crate) fn has_reopenable_walks(&self, time: u32) -> bool {
        let is_give_up = |a: mapdata::NodeId, b: mapdata::NodeId| {
            self.walk_shuts
                .iter()
                .any(|s| s.until > time && s.kind == WalkShutKind::GiveUp && (s.from, s.to) == (a, b))
        };
        self.walk_shuts
            .iter()
            .any(|s| s.until > time && matches!(s.kind, WalkShutKind::HeldFast | WalkShutKind::Failed))
            || self.dead_walks.iter().any(|&(a, b, _)| !is_give_up(a, b))
            || self.shut_drops.iter().any(|&(_, until)| until > time)
    }

    /// How a give-up at `time` at `feet` says that what is before the body holds it ([`Self::shut_walk_on_give_up`]), if it does: its keys held
    /// and the body still (`by_keys`), or [slid step] by whichever watch, at a spot hopeless already where it was caught before this step, to
    /// the floor `to`, [`SAME_STEP_CATCHES`] times.
    ///
    /// A body before a step its walk does not make does not stand still where the ground slopes: it slides to and fro, the reckoned watch
    /// catches it, and the step would stay open. Level 6's hollow: the grid walks up the rock at (62.6, 23.2, 74.9) to (62.9, 23.4, 75.1), the
    /// client's body does not (0 of 50 in the exe rig), and bots got that step again after up to 12 give-ups in 90 s.
    ///
    /// The reckoned watch also catches a body that turns to and fro between two goals, and the step at that moment may be any good one: in
    /// 192 team matches 3 of the 8 give-ups at a hopeless spot had a step nobody had been caught before. So the step has to come again.
    pub(crate) fn held_at_step(&self, time: u32, feet: Vec3, to: mapdata::NodeId, by_keys: bool) -> Option<HeldBy> {
        let caught = |spot: &super::Spot| spot.before.iter().find(|&&(floor, _)| floor == to).map_or(0, |&(_, times)| times);
        let again = || self.spots.iter().any(|spot| spot.last == time && near(spot.at, feet) && caught(spot) >= SAME_STEP_CATCHES);
        if by_keys {
            return Some(HeldBy::Keys);
        }
        (self.hopeless_here(time, feet) && again()).then_some(HeldBy::Slides)
    }

    /// [slid step] The body was caught at `time` at `feet` (the catch [`Self::walking_in`] just told) with its route going on to the floor `to`.
    pub(crate) fn caught_before(&mut self, time: u32, feet: Vec3, to: mapdata::NodeId) {
        for spot in self.spots.iter_mut().filter(|spot| spot.last == time && near(spot.at, feet)) {
            match spot.before.iter_mut().find(|(floor, _)| *floor == to) {
                Some((_, times)) => *times += 1,
                None => spot.before.push((to, 1)),
            }
        }
    }

    /// Shut an active Walk leg locally on `Recovery::GiveUp` when genuinely held by geometry (`held`: [`Self::held_at_step`], no close enemy
    /// capsule within [`BESIDE_M`], no combat hit within 2 s, and feet near the leg's start floor), on `self.walk_shuts` for
    /// [`WALK_SHUT_MS`]. Returns true when the step was shut.
    ///
    /// [held link] With no body at all within [`BESIDE_M`] (an enemy's capsule holds a body; friends pass through each other, but
    /// a give-up next to any body is left out of what is counted, so only a bot alone at the face counts), and the body facing its
    /// leg's next point within [`GIVE_UP_FACING_COS`] (`yaw`, the world's; none: not counted), the give-up counts:
    /// - its steps: the leg's own step when the leg is a grid walk; on a pulled leg (no grid link of any kind between its points,
    ///   its next point more than [`PULLED_LEG_CELLS`] cells on) the walk steps the held body pushes across toward it
    ///   (`drive::crossing_steps`), shut to nothing here; a body that slides ([`HeldBy::Slides`]) may stand short of the face, and good steps
    ///   lie between: of a pulled leg the one step counts by which it goes up a face ahead of the body (`drive::climb_over`), its foot as near
    ///   as a leg's own start. With none, or a leg to its own floor or a neighbour, nothing counts;
    /// - each is told to the match as a walk it failed (`FailedKind::Walk`). The match counts a walk once a bot, so two bots must
    ///   give it up for the match to shut it (`DeadLinks::learn`); a world showing a body across it makes it again;
    /// - each counts one of this body's own give-ups there, two ([`OWN_FAILS`]) shutting it to this body's searches for the match
    ///   ([`WalkShutKind::Failed`], [`Self::take_own_failed`]). A give-up at a spot the ladder holds hopeless (its fifth catch
    ///   there or later, the note's "hopeless (Ladder)") counts both: the body was held there, alone and unhit, five
    ///   times. The held link's small world: at 5 s a give-up and one count each, a doorway five rows wide took 160 s to go round.
    ///
    /// A body facing away from its next point pushes its keys into whatever is in front of it, not across the steps toward the
    /// point: on the held link's small world a bot whose route had turned back from the doorway gave up facing 114-124 degrees off
    /// it, and the steps toward its next point (open floor) were shut to it and opened again by its next walk, 5 at a time.
    ///
    /// Before, a give-up shut the leg for its own body alone, 10 s at a time: on level_03 day_2's gap of the 0.25 m lattice shift
    /// (the throwaway gap walk of 2026-12-07) a bot gave its leg (-22.1, -2.1) -> (-21.9, -2.1) up 15 times in 180 s.
    #[allow(clippy::too_many_arguments, reason = "one give-up as its caller saw it: the leg, and what may have held the body")]
    pub(crate) fn shut_walk_on_give_up(
        &mut self,
        time: u32,
        grid: &mapdata::WalkGrid,
        feet: Vec3,
        from: super::super::path::Waypoint,
        next: super::super::path::Waypoint,
        held: Option<HeldBy>,
        beside: Option<super::super::view::Beside>,
        last_hit_ms: Option<u32>,
        yaw: Option<f32>,
    ) -> bool {
        const GIVE_UP_HIT_QUIET_MS: u32 = 2_000;
        const LEG_NEAR_FLAT_M: f32 = 1.0;
        const LEG_NEAR_UP_M: f32 = 0.8;
        let link = grid.links(from.node).find(|&(to, _)| to == next.node).map(|(_, kind)| kind);
        // [slid step] A pulled leg may start far back: the climb's foot is what the body has to be near.
        let climb = (link.is_none() && held == Some(HeldBy::Slides))
            .then(|| super::super::drive::climb_over(grid, from.node, next.node, feet))
            .flatten();
        let foot = climb.map_or(from.at, |(foot, _)| grid.position(foot));
        if held.is_none()
            || beside.is_some_and(|b| b.enemy && b.distance_m <= BESIDE_M)
            || last_hit_ms.is_some_and(|at| time.saturating_sub(at) < GIVE_UP_HIT_QUIET_MS)
            || next.jump.is_some()
            || next.at.y <= feet.y - mapdata::grid::LIP_DROP_M
            || feet.distance_xz(foot) > LEG_NEAR_FLAT_M
            || (feet.y - foot.y).abs() > LEG_NEAR_UP_M
        {
            return false;
        }
        let alone = beside.is_none_or(|b| b.distance_m > BESIDE_M);
        let facing = yaw.is_some_and(|yaw| {
            let want = super::super::kin::yaw_of([next.at.x - feet.x, next.at.z - feet.z]);
            super::super::kin::wrap(want - yaw).cos() >= GIVE_UP_FACING_COS
        });
        let (steps, shut_here) = match link {
            Some(mapdata::LinkKind::Walk) => (vec![(from.node, next.node)], true),
            // A leg over a link of another kind is not a walk's.
            Some(_) => return false,
            // [held link] A pulled leg: its next point floors on. A leg to its own floor or the next one (a play's goal a step off,
            // a trap's stand) has no step of its own to count.
            None if held == Some(HeldBy::Keys) && from.at.distance_xz(next.at) > grid.cell_size() * PULLED_LEG_CELLS => {
                (super::super::drive::crossing_steps(grid, feet, next.at), false)
            }
            None if climb.is_some() => (climb.into_iter().collect(), false),
            None => return false,
        };
        if shut_here {
            self.walk_shuts.retain(|s| s.until > time);
            match self.walk_shuts.iter_mut().find(|s| (s.from, s.to) == (from.node, next.node)) {
                Some(shut) if shut.kind == WalkShutKind::Failed => {}
                Some(shut) => {
                    shut.until = time + WALK_SHUT_MS;
                    shut.kind = WalkShutKind::GiveUp;
                }
                None => self.walk_shuts.push(WalkShut {
                    from: from.node,
                    to: next.node,
                    since: time,
                    until: time + WALK_SHUT_MS,
                    kind: WalkShutKind::GiveUp,
                }),
            }
        }
        if alone && facing {
            let counts = if self.hopeless_here(time, feet) { OWN_FAILS } else { 1 };
            for &(a, b) in &steps {
                let link = super::super::dead_links::FailedLink {
                    kind: super::super::dead_links::FailedKind::Walk,
                    take_off: grid.position(a),
                    landing: grid.position(b),
                };
                self.failed_links.push(link);
                self.keep_fail(time, link);
                self.count_own_fail(time, a, b, counts);
            }
        }
        shut_here
    }

    /// [held link] `counts` more of this body's own give-ups at the walk step `a` -> `b`; at [`OWN_FAILS`] the step is shut to its
    /// searches for the match ([`WalkShutKind::Failed`]).
    fn count_own_fail(&mut self, time: u32, a: mapdata::NodeId, b: mapdata::NodeId, counts: u8) {
        if self.made_walks.contains(&(a, b)) {
            return;
        }
        let n = match self.walk_fails.iter_mut().find(|f| (f.0, f.1) == (a, b)) {
            Some(f) => {
                let kept = if time.saturating_sub(f.3) <= OWN_FAILS_KEPT_MS { f.2 } else { 0 };
                f.2 = kept.saturating_add(counts).min(OWN_FAILS);
                f.3 = time;
                f.2
            }
            None => {
                self.walk_fails.push((a, b, counts.min(OWN_FAILS), time));
                counts.min(OWN_FAILS)
            }
        };
        if n < OWN_FAILS {
            return;
        }
        match self.walk_shuts.iter_mut().find(|s| (s.from, s.to) == (a, b)) {
            Some(shut) if shut.kind == WalkShutKind::Failed => return,
            Some(shut) => {
                shut.kind = WalkShutKind::Failed;
                shut.until = u32::MAX;
            }
            None => self.walk_shuts.push(WalkShut { from: a, to: b, since: time, until: u32::MAX, kind: WalkShutKind::Failed }),
        }
        self.own_failed.push((a, b));
    }

    /// [held link] The walk steps the match knows a body walked (`DeadLinks::made_walks`): a step this body shut for itself by its
    /// own give-ups ([`WalkShutKind::Failed`]) is opened, and its give-ups there are not counted again. A human or a mate across
    /// a step it gave up at is the client making it.
    pub(crate) fn share_made_walks(&mut self, steps: Vec<(mapdata::NodeId, mapdata::NodeId)>) {
        self.walk_shuts.retain(|s| !(s.kind == WalkShutKind::Failed && steps.contains(&(s.from, s.to))));
        self.walk_fails.retain(|f| !steps.contains(&(f.0, f.1)));
        self.made_walks = steps;
    }

    /// [held link] The walk steps shut to this body for the match by its own give-ups since the last call, for the log.
    pub(crate) fn take_own_failed(&mut self) -> Vec<(mapdata::NodeId, mapdata::NodeId)> {
        std::mem::take(&mut self.own_failed)
    }

    /// [held fail-fast] Two worlds of one life showed this body at `before`, then at `feet`: a walk step shut to it (its own or the
    /// match's) that the way between them crossed is a walk the client makes. Crossed: forward motion along `p -> q` of at least
    /// `(step_len * 0.5).max(0.25)` from at most the step's middle to its landing ([held link] within [`WALK_REACHED_M`]), passing within
    /// [`WALK_PASSED_M`] of the step's middle (flat), `before` at its start floor's height and `feet` at its end's (within
    /// [`WALK_PASSED_UP_M`]). Its own shut of each is lifted, and each is told to the match as made ([`Self::tell_made_links`],
    /// `DeadLinks::made`: a dead walk opened, its siblings with it). Gives how many were.
    ///
    /// [held link] Of the steps this body failed itself (its own shuts and give-ups), only one shut at or before `before_time` (the
    /// earlier world's) counts; a match's dead walk it never failed counts on any way across it. The way from a world before the
    /// shut is the walk up to the hold, and it crosses the steps shut ahead of the reckoned feet, which the world's feet are past by a
    /// few tenths. The held link's small world (`tests/held_link_walk.rs`): every step the held body shut, told and given up was
    /// made so within a world, and the doorway was never shut for the match.
    pub(crate) fn walk_passed(&mut self, grid: &mapdata::WalkGrid, before_time: u32, before: Vec3, feet: Vec3) -> usize {
        if self.walk_shuts.is_empty() && self.dead_walks.is_empty() {
            return 0;
        }
        let crossed = |(a, b): (mapdata::NodeId, mapdata::NodeId)| walk_crossed(grid.position(a), grid.position(b), before, feet);
        // [held link] A step this body failed itself counts only on a way from a world after its shut (the walk up to its own hold
        // crosses the steps shut ahead of its reckoned feet); a match's dead walk it never failed counts on any way across.
        // For a dead walk it failed too, the later of the sharing and its own failure.
        let own_since = |a: mapdata::NodeId, b: mapdata::NodeId| {
            let fails = self.walk_fails.iter().filter(|f| (f.0, f.1) == (a, b)).map(|f| f.3);
            fails.chain(self.walk_shuts.iter().filter(|w| (w.from, w.to) == (a, b)).map(|w| w.since)).max()
        };
        let mut passed: Vec<(mapdata::NodeId, mapdata::NodeId)> = self
            .walk_shuts
            .iter()
            .filter(|w| w.since <= before_time)
            .map(|w| (w.from, w.to))
            .chain(
                self.dead_walks
                    .iter()
                    .filter(|&&(a, b, since)| own_since(a, b).is_none_or(|own| since.max(own) <= before_time))
                    .map(|&(a, b, _)| (a, b)),
            )
            .filter(|&step| crossed(step))
            .collect();
        passed.sort_unstable();
        passed.dedup();
        for &(a, b) in &passed {
            self.walk_shuts.retain(|w| (w.from, w.to) != (a, b));
            self.walk_fails.retain(|f| (f.0, f.1) != (a, b));
            let link = super::super::dead_links::FailedLink { kind: super::super::dead_links::FailedKind::Walk, take_off: grid.position(a), landing: grid.position(b) };
            if !self.made_links.iter().any(|made| made.same(&link)) {
                self.made_links.push(link);
            }
        }
        passed.len()
    }
}
