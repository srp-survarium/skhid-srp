//! The plays' shared rules for a goal a bot may go to (HOT-FILES "Shared or
//! targeted": one home each, never written out again in a play):
//!
//! - [`no_way_near`]: whether a list of goals no search found a way to
//!   (`Bot::no_way_to`, the team's) holds one near `at` yet. The one
//!   distance test: [`Ctx::no_way_lately`] and the think's `goal_shut` both
//!   use it.
//! - [`Ctx::can_go`]: a goal the bot can go to: a way may be open
//!   ([`Ctx::reachable`], checked before any search: Red Blob Games, A*
//!   notes, "no path") and no search of its own proved none lately.
//! - [`yields_to`], [`Ctx::spot_taken`]: the bots' claims on spots
//!   (`know::Claim`, one a bot, made at every think): a spot choice drops a
//!   spot within [`APART_M`] of a teammate's claim, and of two bots on one
//!   spot the higher place gives way.
//! - [`keep_apart`]: the one place a hold's intent is moved off a spot a
//!   teammate of a lower place has claimed (two bots on one spot: the higher
//!   place gives way, held [`YIELD_HOLD_MS`]).
//! - [`perch_first`]: the humans' perches (the routes table, V-S2b) offered
//!   first in a hold's spot pick, for a share of the picks.
//! - [`repick_if_shut`]: a play holding a spot swaps it for another pick
//!   only on that proof, and asks for the pick only then (a pick draws
//!   from the bot's random stream, so asking it earlier would change every
//!   draw after it). The failed target is reported by the search and the
//!   play chooses again (Detour's crowd), by the play's own score, not by
//!   nearness to the old spot (benched worse, 2026-10-25).

use mapdata::Vec3;

use super::{Ctx, Go, Intent, Look, PlayKind, roam};
use crate::v026g::bots::alert::Ground;
use crate::v026g::bots::view::Place;
use crate::v026g::bots::objective::ObjectiveMap;
use crate::v026g::bots::path;
use crate::v026g::bots::rng::Rng;
use crate::v026g::bots::view::{PlaceView, still_eye};

/// How near another bot's claim on a spot (`know::Claim`) a spot may be,
/// metres: two capsule widths (2 x 0.76 m, `default.player`). Players do
/// not collide in 0.26g, so it is a courtesy spacing, not a physical one.
pub(super) const APART_M: f32 = 1.5;

/// Whether the bot of place `mine` gives way to the bot of place `theirs`
/// when their spots coincide: the higher place yields, the lower keeps.
/// The one rule of the plays' claims and of the motor's separation, so two
/// bots never both dodge. A human mate is yielded to whatever the places
/// (the caller decides that: this is the bot-against-bot rule).
fn yields_to(mine: usize, theirs: usize) -> bool {
    mine > theirs
}

/// A conflict (a claim of a lower place within [`APART_M`] of the point)
/// must hold this long before the bot gives way, ms: a bot passing by is no
/// conflict.
const YIELD_PROOF_MS: u32 = 1_000;
/// A point given way to is kept this long at least, ms (no flapping between
/// two spots: Johnson, "Taming Spatial Queries").
const YIELD_HOLD_MS: u32 = 5_000;
/// The first seconds of a life are exempt, ms: the bots come out of a few
/// spawn points.
const SETTLE_MS: u32 = 8_000;

/// The plays [`keep_apart`] moves: the holds, whose spot choices read the
/// claims too, and the two that walk to a mate (PairUp, Buddy), whose goals
/// are the mate's place: two of them on one mate stood on one spot (12 of 24
/// standing pairs of nine live matches were PairUp and PairUp). Two who follow one player walk in his steps, and stand apart.
fn keeps_apart(kind: PlayKind, go: &Go) -> bool {
    match kind {
        PlayKind::Follow => matches!(go, Go::Stay),
        PlayKind::Crossfire | PlayKind::Cut | PlayKind::HoldExit | PlayKind::GuardLead | PlayKind::PairUp
        | PlayKind::Buddy => true,
        PlayKind::Roam | PlayKind::Collect | PlayKind::Ambush | PlayKind::Intercept | PlayKind::Escort
        | PlayKind::Sneak | PlayKind::Flank | PlayKind::Retreat | PlayKind::CoverHuman | PlayKind::LateDenial
        | PlayKind::Trade | PlayKind::Heal | PlayKind::Hunt | PlayKind::Station | PlayKind::Raid | PlayKind::Resupply
        | PlayKind::Breach | PlayKind::TrapSpot | PlayKind::Capture | PlayKind::Contest
        | PlayKind::Grab | PlayKind::Evade | PlayKind::Strike | PlayKind::Prowl | PlayKind::Bring | PlayKind::Sentry | PlayKind::LookInto | PlayKind::Round | PlayKind::Lead | PlayKind::Carry | PlayKind::Shelter => false,
    }
}

/// Whether a play that [`keeps_apart`] gives way to a human mate too. A friend who goes with the players does not: they come up
/// to him to talk to him or to tell him to wait, and he would step from under their eyes.
fn gives_way_to_humans(kind: PlayKind) -> bool {
    kind != PlayKind::Follow
}

/// What a bot remembers of giving way: since when a claim of a lower place
/// has lain on its point, and the point it gave way to (with the point it
/// gave up and until when it is kept at least).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Apart {
    conflict_since: Option<u32>,
    held: Option<Held>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Held {
    gave_up: Vec3,
    at: Vec3,
    until: u32,
}

impl Apart {
    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }
}

/// `intent` with its goal moved to `at`; a bot that was to stay walks to
/// within `0.6` m of it.
fn moved(intent: Intent, at: Vec3) -> Intent {
    let within_m = match intent.go {
        Go::To { within_m, .. } => within_m,
        Go::Stay => 0.6,
    };
    Intent {
        go: Go::To { at, within_m },
        ..intent
    }
}

/// The step's intent for a hold, moved off a spot a teammate of a lower place
/// claims, and the point this bot claims now (its goal, or its feet when it
/// stays). Exempt: other plays, a carrier, the first [`SETTLE_MS`] of a life,
/// a point in a spawn area, an objective or a use, a straight walk.
///
/// Root cause (`push-record.md` S1, PROVEN from worlds): two teammates stood
/// on one spot for seconds (188 of 621 both-still pairs within 0.5 m in
/// nine matches): both chose in one pass, each seeing only the other's
/// feet, and a standing body is not steered off another. The higher place
/// gives way ([`yields_to`]) after [`YIELD_PROOF_MS`] of conflict, to the
/// nearest free point 1.75-3 m off; the point is kept [`YIELD_HOLD_MS`] and
/// longer while the claim still lies on the spot it gave up.
pub(crate) fn keep_apart(cx: &Ctx, apart: &mut Apart, kind: PlayKind, intent: Intent) -> (Intent, Vec3) {
    let point = match intent.go {
        Go::To { at, .. } => at,
        Go::Stay => cx.me.feet,
    };
    let exempt = !keeps_apart(kind, &intent.go)
        || cx.view.objective().walk_is_objective(cx.me)
        || cx.now.saturating_sub(cx.me.spawned) < SETTLE_MS
        || intent.objective
        || intent.straight
        || intent.press != 0
        || matches!(intent.look, Look::Use(_))
        || cx.tactics.in_spawn_area(point, None)
        || cx.tactics.in_spawn_area(cx.me.feet, None);
    if exempt {
        apart.reset();
        return (intent, point);
    }
    // The claim of a lower place on a spot, or a human mate's feet there (a
    // bot gives way to a human whatever the places, [`gives_way_to_humans`]).
    let lying_on = |spot: Vec3| {
        cx.team
            .claims_of_others(cx.me.place, cx.now)
            .any(|c| yields_to(cx.me.place, c.who) && c.at.distance_xz(spot) < APART_M)
            || gives_way_to_humans(kind)
                && cx
                    .view
                    .spared_by(cx.me.side)
                    .any(|p| p.place != cx.me.place && !p.bot && p.feet.distance_xz(spot) < APART_M)
    };
    if let Some(held) = apart.held {
        if cx.now < held.until || lying_on(held.gave_up) {
            let until = held.until.max(cx.now + 1);
            apart.held = Some(Held { until, ..held });
            return (moved(intent, held.at), held.at);
        }
        apart.held = None;
    }
    if !lying_on(point) {
        apart.conflict_since = None;
        return (intent, point);
    }
    let since = *apart.conflict_since.get_or_insert(cx.now);
    if cx.now < since + YIELD_PROOF_MS {
        return (intent, point);
    }
    let Some(free) = free_point(cx, point) else {
        return (intent, point);
    };
    apart.conflict_since = None;
    apart.held = Some(Held {
        gave_up: point,
        at: free,
        until: cx.now + YIELD_HOLD_MS,
    });
    (moved(intent, free), free)
}

/// The nearest to the bot of the points 1.75-3 m round `point`, on a floor a
/// goal may be on, with a way, out of the spawn areas and clear of every
/// claim of a teammate.
fn free_point(cx: &Ctx, point: Vec3) -> Option<Vec3> {
    let grid = &cx.tactics.world.grid;
    [APART_M + 0.25, 2.25, 3.0]
        .iter()
        .flat_map(|&m| {
            (0..8).map(move |k| {
                let yaw = k as f32 * std::f32::consts::FRAC_PI_4;
                Vec3::new(point.x + m * yaw.cos(), point.y, point.z + m * yaw.sin())
            })
        })
        .filter_map(|p| grid.locate(p, 1.5).map(|n| grid.position(n)))
        .filter(|p| (p.y - point.y).abs() < 1.0)
        .filter(|&p| {
            cx.tactics.fine_goal(p, cx.now, cx.bot.map_side)
                && cx.can_go(p)
                && !cx.tactics.in_spawn_area(p, None)
                && !cx.spot_taken(p, APART_M)
        })
        .min_by(|a, b| {
            a.distance_xz(cx.me.feet)
                .total_cmp(&b.distance_xz(cx.me.feet))
        })
}

/// Vertical separation beyond which two goals lie on distinct floors/surfaces (e.g. a prop
/// top vs the ground beside it), so a no-way proof for one does not falsely block the other.
pub(crate) const NO_WAY_UP_M: f32 = 0.6;

/// Whether `list` (goals no way was found to, each with the time it is
/// left until) has one near `at`, within the motor's replan distance
/// ([`crate::v026g::bots::drive::REPLAN_MOVED_M`]) and [`NO_WAY_UP_M`] vertically, still unexpired at `now`.
pub(crate) fn no_way_near(list: &[(Vec3, u32)], at: Vec3, now: u32) -> bool {
    list.iter().any(|&(goal, until)| {
        now < until
            && goal.distance_xz(at) <= crate::v026g::bots::drive::REPLAN_MOVED_M
            && (goal.y - at.y).abs() <= NO_WAY_UP_M
    })
}

/// How lately a search to a goal must have failed to count as failing still, ms: the motor searches again every half second while it has no way, so a mark that
/// is older than this is a proof that no search has renewed since (a way was found, or the goal changed), though it is kept [`NO_WAY_KEEP_MS`].
const NO_WAY_FRESH_MS: u32 = 4_000;

/// Whether `list` has a mark near `at` that a search to it renewed within [`NO_WAY_FRESH_MS`] (a mark is left [`NO_WAY_KEEP_MS`] after its failure).
pub(crate) fn no_way_failing(list: &[(Vec3, u32)], at: Vec3, now: u32) -> bool {
    let kept = crate::v026g::bots::search::NO_WAY_KEEP_MS;
    list.iter().any(|&(goal, until)| {
        now < until
            && until > now.saturating_add(kept.saturating_sub(NO_WAY_FRESH_MS))
            && goal.distance_xz(at) <= crate::v026g::bots::drive::REPLAN_MOVED_M
            && (goal.y - at.y).abs() <= NO_WAY_UP_M
    })
}

/// [fine any] The plays' checks whether a fine-spot list has a spot, made by stopping at the first that passes (Cut's and
/// HoldExit's offers, Crossfire's job pin's peek spots): their count and how many found one, and TEST ONLY with
/// `SRP_BENCH_FINE_DUAL` each also answered by the whole list, the two compared.
pub(crate) mod fine_any {
    #[cfg(test)]
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

    use crate::v026g::bots::counters::{Count, here, parts};

    /// Whose check.
    #[derive(Clone, Copy)]
    pub(crate) enum Play {
        Cut,
        HoldExit,
    }

    // Each by [`Play`].
    parts! {
        checks: [Count; 2],
        found: [Count; 2],
    }

    #[cfg(test)]
    static SAME: AtomicU64 = AtomicU64::new(0);
    #[cfg(test)]
    static DIFFER: AtomicU64 = AtomicU64::new(0);

    /// A check of `play` that answered `found`; TEST ONLY with `SRP_BENCH_FINE_DUAL`, `whole` (the whole list's answer) asked
    /// and compared. `found`.
    pub(crate) fn checked(play: Play, found: bool, whole: impl FnOnce() -> bool) -> bool {
        here(|c| {
            c.fine_any.checks[play as usize].add(1);
            c.fine_any.found[play as usize].add(u64::from(found));
        });
        #[cfg(test)]
        if crate::v026g::bots::tests::bench_settings().flag("SRP_BENCH_FINE_DUAL") {
            if whole() == found { &SAME } else { &DIFFER }.fetch_add(1, Relaxed);
        }
        #[cfg(not(test))]
        let _ = whole;
        found
    }

    /// (checks, found) by play (Cut, HoldExit, and legacy 0 slot) since the last take, and zero again.
    pub(crate) fn take() -> [(u64, u64); 3] {
        here(|c| {
            let Parts { checks, found } = &c.fine_any;
            [(checks[0].take(), found[0].take()), (checks[1].take(), found[1].take()), (0, 0)]
        })
    }

    /// TEST ONLY: the dual run's (same, differ) since the last take, and zero again.
    #[cfg(test)]
    pub(crate) fn take_dual() -> (u64, u64) {
        (SAME.swap(0, Relaxed), DIFFER.swap(0, Relaxed))
    }
}

/// A track of an enemy counts for the climb's exposure while its own sense
/// (sight, hearing, a teammate's word) is this fresh, ms.
const CLIMB_FRESH_MS: u32 = 5_000;
/// The climb is looked at every this many metres, and by the nearest this
/// many tracks.
const CLIMB_STEP_M: f32 = 3.0;
const CLIMB_TRACKS: usize = 3;
/// A spot higher than this over its anchor is on a storey over it, metres
/// (`tactics::STOREY_FROM_M`).
const STOREY_OVER_M: f32 = 2.0;

/// Whether any spot in `spots` satisfies `test`, scanning non-storey spots (`s.y <= anchor.y + STOREY_OVER_M`,
/// where [`Ctx::exposed_climb`] returns `false` with zero pierce raycasts) before storey spots.
/// Boolean-identical to `spots.iter().any(|&s| test(s))` for any pure predicate `test`.
pub(super) fn any_fine_spot(spots: &[Vec3], anchor: Vec3, mut test: impl FnMut(Vec3) -> bool) -> bool {
    let limit = anchor.y + STOREY_OVER_M;
    spots.iter().any(|&s| s.y <= limit && test(s))
        || spots.iter().any(|&s| s.y > limit && test(s))
}

impl Ctx<'_> {
    /// Whether the way up to `to`, a spot on a storey over its `anchor`, lies
    /// in sight of an enemy the bot knows of just now: the straight line from
    /// where it stands, looked at every 3 m from the eyes of the nearest three
    /// tracks (no new information: only what its senses and its team's gave in
    /// the last 5 s, and a ray each).
    ///
    /// Root cause (`push-record.md` V-S2a, held-line entries): in the
    /// deathmatch bench the extra bots that came into a held line were
    /// those bound for a spot more than 2 m up (158 to 243 of 1,404 to 1,510
    /// entries in the killed lane; 99 % knew the shooter), under a shooter
    /// over them: the choice of a storey spot never weighed the enemy it
    /// knew of in the way.
    pub(super) fn exposed_climb(&self, to: Vec3, anchor: Vec3) -> bool {
        if to.y <= anchor.y + STOREY_OVER_M {
            return false;
        }
        let mut seen: Vec<Vec3> = self
            .memory
            .tracks()
            .iter()
            .filter_map(|t| t.own.filter(|&(_, time)| self.now.saturating_sub(time) < CLIMB_FRESH_MS))
            .map(|(at, _)| at)
            .collect();
        if seen.is_empty() {
            return false;
        }
        seen.sort_by(|a, b| {
            a.distance_xz(self.me.feet)
                .total_cmp(&b.distance_xz(self.me.feet))
        });
        seen.truncate(CLIMB_TRACKS);
        let length = self.me.feet.distance_xz(to);
        let steps = (length / CLIMB_STEP_M).ceil().max(1.0) as usize;
        seen.iter().any(|&enemy| {
            (1..=steps).any(|k| {
                let p = self.me.feet + (to - self.me.feet) * (k as f32 / steps as f32);
                self.tactics.shot_reaches(Some(self.tuning.cover.rule()), still_eye(enemy, false), still_eye(p, false))
            })
        })
    }

    /// Whether a teammate's claim lies within `apart_m` of `at`: a spot
    /// choice drops it. The bot's own claim does not count.
    pub(super) fn spot_taken(&self, at: Vec3, apart_m: f32) -> bool {
        self.team
            .claims_of_others(self.me.place, self.now)
            .any(|c| c.at.distance_xz(at) < apart_m)
    }

    /// Whether the mode lets the bot wait at `at` (`ObjectiveMap::may_wait_at`).
    pub(super) fn may_wait_at(&self, at: Vec3) -> bool {
        self.view.objective().may_wait_at(self.view, self.me.side, at)
    }

    /// Whether the bot may hold `at`, for the plays that take a post ([`PlayKind::takes_post`]): a floor its goal may be on, where the mode
    /// lets it wait, and no teammate's.
    pub(super) fn fine_post(&self, at: Vec3) -> bool {
        self.tactics.fine_goal(at, self.now, self.bot.map_side) && self.may_wait_at(at) && !self.spot_taken(at, APART_M)
    }

    /// Whether the bot can go to `at`: a way may be open there
    /// ([`Ctx::reachable`], not for the objective) and no search of its own
    /// proved none lately ([`Ctx::no_way_lately`]).
    pub(super) fn can_go(&self, at: Vec3) -> bool {
        self.reachable(at, false) && !self.no_way_lately(at)
    }

    /// [`Self::can_go`] for a goal the bot then walks to bound for their base (`Intent::into_base`, Raid's): no way ever is
    /// asked with the spawn rule off, as its search does.
    pub(super) fn can_go_into_base(&self, at: Vec3) -> bool {
        self.reachable_walking(at, false, true) && !self.no_way_lately(at)
    }

    /// [PL4, NV5] [`Ctx::reachable_spot`] (a way may ever lead to `at` from the bot's floor, every zone open) for a goal the
    /// bot walks to bound for their base when `into_base` (`Intent::into_base`: the spawn rule off for the way, as its
    /// search does; a hunt in the endgame, a sneak's way out of their base).
    pub(super) fn way_ever(&self, at: Vec3, into_base: bool) -> bool {
        if !into_base {
            return self.reachable_spot(at);
        }
        let tactics = self.tactics;
        let grid = &tactics.world.grid;
        let Some(goal) = grid.locate(at, 3.0) else {
            return false;
        };
        let from = grid.locate(self.me.feet, 1.5).or_else(|| {
            tactics.spawns.of_side(self.bot.map_side).find_map(|s| grid.locate(s.position, 1.5))
        });
        let Some(from) = from else {
            return true;
        };
        tactics.reach(from, self.bot.map_side, true).way(goal)
            != crate::v026g::bots::tactics::WayTo::Never
    }
}

/// Maximum own-side `Camp | High` route vantage anchors added to hold plays (`HoldExit` / `Crossfire`).
const CAMP_HIGH_ANCHORS_MAX: usize = 2;
/// Minimum horizontal spacing (m) between a `Camp | High` route anchor and any enemy exit or another anchor.
const CAMP_HIGH_APART_M: f32 = 15.0;

/// Up to [`CAMP_HIGH_ANCHORS_MAX`] own-side `Camp | High` route vantage points (the final waypoint
/// of each tagged route), prioritizing `High` routes and highest `reward`, that are `fine_goal`,
/// outside spawn areas, and at least [`CAMP_HIGH_APART_M`] from existing enemy exits and each other.
/// Memoized per `(side, now)` in [`Memo`] so all bots and hold plays share one computation per tick.
pub(super) fn camp_high_anchors(cx: &Ctx) -> std::sync::Arc<Vec<Vec3>> {
    use crate::v026g::bots::routes::RouteRole;
    let Some(side) = cx.bot.map_side else {
        return std::sync::Arc::new(Vec::new());
    };
    cx.memo.camp_high_anchors(cx.tactics, cx.now, side, || {
        let exits = cx
            .enemy_side(side)
            .map(|enemy| cx.tactics.exits(enemy))
            .unwrap_or(&[]);
        let mut ranked: Vec<(bool, f32, Vec3)> = cx
            .tactics
            .routes_of(side)
            .filter(|route| route.has_any_role(&[RouteRole::Camp, RouteRole::High]))
            .filter_map(|route| {
                let &vantage = route.points.last()?;
                let is_high = route.has_any_role(&[RouteRole::High]);
                let reward = if route.reward.is_finite() { route.reward } else { 0.0 };
                Some((is_high, reward, vantage))
            })
            .collect();
        ranked.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.total_cmp(&a.1)));
        let mut anchors: Vec<Vec3> = Vec::with_capacity(CAMP_HIGH_ANCHORS_MAX);
        for (_, _, vantage) in ranked {
            if anchors.len() >= CAMP_HIGH_ANCHORS_MAX {
                break;
            }
            if !cx.tactics.fine_goal(vantage, cx.now, Some(side))
                || cx.tactics.in_spawn_area(vantage, None)
                || exits.iter().any(|&e| e.distance_xz(vantage) < CAMP_HIGH_APART_M)
                || anchors.iter().any(|&a| a.distance_xz(vantage) < CAMP_HIGH_APART_M)
            {
                continue;
            }
            anchors.push(vantage);
        }
        if !anchors.is_empty() {
            log::trace!(
                "goals: side {side} selected {} Camp/High anchors (cap {CAMP_HIGH_ANCHORS_MAX})",
                anchors.len()
            );
        }
        anchors
    })
}

/// The spots a hold may pick from, with the humans' perches first for a share
/// of the picks (V-S2b). Humans spend 4.0-8.1 % of their alive time on a
/// perch (a run of 3 s or more above the map's p75 height); the stand-in bots
/// 0.3-1.6 % (`push-record.md`, V-S2b data): the hold plays pick a spot to
/// watch an anchor from, and the table's perches that see the anchor are
/// the high places humans watch from.
///
/// `fine` is the play's own list of spots it may take now, best first. The
/// perches within `PerchTuning::min_m..max_m` of `anchor` that pass the same
/// tests as a ring spot (a fine goal, a way, not a spawn area, not taken by a
/// teammate's claim, the climb to it not in sight of an enemy the bot knows
/// of: [`Ctx::exposed_climb`]), off the edges (`near_lip`, `near_fall`) and
/// in sight of the anchor, go in front of `fine` with probability the map's
/// perch share over `PerchTuning::hold_share` (a GUESS, 0.4; times
/// `p_scale`, 1; at most `p_max`) replace `fine` altogether, in an order
/// drawn by their visit rates (Efraimidis and Spirakis' weighted sampling
/// without replacement: key `u^(1/rate)`), so the play's "one of the best n"
/// takes a perch by its weight. A perch that proves no way is repicked
/// by the play (`repick_if_shut`), which asks this again. No table or no perch in range: `fine` as it
/// was and no draw from `rng` (a bot's stream is unchanged).
pub(super) fn perch_first(cx: &Ctx, anchor: Vec3, rng: &mut Rng, fine: Vec<Vec3>) -> Vec<Vec3> {
    #[cfg(test)]
    let ring = fine.clone();
    let out = perch_first_of(cx, anchor, rng, fine);
    #[cfg(test)]
    if out == ring {
        // the control: a pick from the ring, watched the same way
        PERCH_GOALS.with(|g| {
            g.borrow_mut().insert(
                cx.me.place,
                Watch::new(&out, cx, true),
            );
        });
        perch_count(27);
    }
    out
}

fn perch_first_of(cx: &Ctx, anchor: Vec3, rng: &mut Rng, fine: Vec<Vec3>) -> Vec<Vec3> {
    let tuning = &cx.tuning.perch;
    perch_count(0);
    let Some(share) = cx.tactics.perch_share.filter(|_| !cx.tactics.perches.is_empty()) else {
        return fine;
    };
    perch_count(1);
    let grid = &cx.tactics.world.grid;
    let target = anchor + Vec3::new(0.0, 1.0, 0.0);
    let in_range: Vec<&crate::v026g::bots::routes::Perch> = cx
        .tactics
        .perches
        .iter()
        .filter(|p| (tuning.min_m..=tuning.max_m).contains(&p.at.distance_xz(anchor)))
        .collect();
    perch_count_n(2, in_range.len());
    let mut candidates: Vec<(Vec3, f32)> = Vec::new();
    for p in in_range {
        if !cx.tactics.fine_goal(p.at, cx.now, cx.bot.map_side) || !cx.may_wait_at(p.at) {
            perch_count(3);
            continue;
        }
        if cx.tactics.in_spawn_area(p.at, None) {
            perch_count(10);
            continue;
        }
        match grid.locate(p.at, 0.5) {
            None => {
                perch_count(11);
                continue;
            }
            Some(n) if grid.near_fall(n) => {
                perch_count(12);
                continue;
            }
            Some(n) if grid.near_lip(n) => {
                perch_count(13);
                continue;
            }
            Some(_) => {}
        }
        if !cx.tactics.sees(still_eye(p.at, false), target) {
            perch_count(4);
            continue;
        }
        if cx.spot_taken(p.at, APART_M) {
            perch_count(5);
            continue;
        }
        if !cx.can_go(p.at) {
            perch_count(6);
            continue;
        }
        if cx.exposed_climb(p.at, anchor) {
            perch_count(7);
            continue;
        }
        candidates.push((p.at, p.rate));
    }
    if candidates.is_empty() {
        return fine;
    }
    perch_count(8);
    let p = (share.share / tuning.hold_share * tuning.p_scale).clamp(0.0, tuning.p_max);
    if rng.unit() >= p {
        return fine;
    }
    perch_count(9);
    #[cfg(test)]
    PERCH_GOALS.with(|g| {
        // a new offer before the last one was reached
        if let Some(Watch { reached: false, ring: false, closest, .. }) = g.borrow_mut().remove(&cx.me.place) {
            perch_count(16);
            lost_at(closest);
        }
    });
    let mut keyed: Vec<(f32, Vec3)> = candidates
        .into_iter()
        .map(|(at, rate)| (rng.unit().max(1e-6).powf(1.0 / rate.max(0.1)), at))
        .collect();
    keyed.sort_by(|a, b| b.0.total_cmp(&a.0));
    // Perches only: the plays take one of the best few of the list, and with
    // the ring behind the perches a taken perch was picked a third of the time
    // (the bench's counts: 3-19 takes a match, perch time unmoved).
    let out: Vec<Vec3> = keyed.into_iter().map(|(_, at)| at).collect();
    #[cfg(test)]
    PERCH_GOALS.with(|g| {
        // the plays take one of the first three at random
        g.borrow_mut().insert(cx.me.place, Watch::new(&out, cx, false));
    });
    out
}

/// The bench's look at the bot at `place`, at `feet`, alive or not: the perch
/// it was last offered first is reached (within 2 m, once) and stood on.
#[cfg(test)]
pub(crate) fn perch_watch(place: usize, feet: Vec3, alive: bool, play: Option<super::PlayKind>) {
    PERCH_GOALS.with(|g| {
        let mut g = g.borrow_mut();
        let Some(watch) = g.get_mut(&place) else { return };
        let Watch { spots, reached, age, closest, first_play, left, ring } = watch;
        let ring = *ring;
        if !alive {
            if !*reached && ring {
                perch_count(32);
            } else if !*reached {
                // dying within 20 s of the take, or long after the play moved on
                perch_count(if *age <= 400 { 17 } else { 19 });
                lost_at(*closest);
            }
            g.remove(&place);
            return;
        }
        if !*reached {
            match *first_play {
                None => *first_play = Some(play),
                Some(first) if first != play => {
                    // the bot's play changed before it got there (the first change only)
                    if !*left && ring {
                        *left = true;
                        perch_count(30);
                        perch_count_n(31, *age as usize);
                    } else if !*left {
                        *left = true;
                        perch_count(25);
                        perch_count_n(26, *age as usize);
                        PERCH_LEFT.with(|m| {
                            *m.borrow_mut().entry(format!("{first:?}->{play:?}")).or_insert(0) += 1;
                        });
                    }
                    *first_play = Some(play);
                }
                Some(_) => {}
            }
            *age += 1;
            if *age > 1400 {
                // longer than a play's give-up time: the take is lost
                if !ring {
                    perch_count(20);
                    lost_at(*closest);
                }
                g.remove(&place);
                return;
            }
        }
        for at in spots.iter() {
            *closest = closest.min(feet.distance_xz(*at));
        }
        if spots.iter().any(|at| feet.distance_xz(*at) <= 2.0 && (feet.y - at.y).abs() < 1.5) {
            if !*reached {
                *reached = true;
                if ring {
                    perch_count(28);
                    perch_count_n(29, *age as usize);
                } else {
                    perch_count(14);
                    perch_count_n(18, *age as usize);
                }
            }
            if !ring {
                perch_count(15);
            }
        }
    });
}

/// The plays the bots left before reaching an offered perch (`from->to`, counts).
#[cfg(test)]
pub(crate) fn perch_left() -> String {
    PERCH_LEFT.with(|m| format!("{:?}", m.borrow()))
}

/// How near a lost take came to its perches: at most 2.5 m (a wrong
/// height), 6 m, 15 m, farther.
#[cfg(test)]
fn lost_at(closest: f32) {
    perch_count(match closest {
        d if d <= 2.5 => 21,
        d if d <= 6.0 => 22,
        d if d <= 15.0 => 23,
        _ => 24,
    });
}

/// What the bench watches of a bot after a pick (`perch_first`): the first three spots the pick was made from
/// (the plays take one of them at random), a pick from the ring (`ring`) or a perch, and how it went.
#[cfg(test)]
struct Watch {
    spots: Vec<Vec3>,
    reached: bool,
    /// Ticks since the pick while it is not reached.
    age: u32,
    /// The nearest it came to a spot, m.
    closest: f32,
    /// The play it had when picked (none: no play), then the play it had at the last look.
    first_play: Option<Option<super::PlayKind>>,
    /// Its play changed before it reached a spot (counted once).
    left: bool,
    ring: bool,
}

#[cfg(test)]
impl Watch {
    fn new(out: &[Vec3], cx: &Ctx, ring: bool) -> Self {
        Self {
            spots: out.iter().take(3).copied().collect(),
            reached: false,
            age: 0,
            closest: f32::MAX,
            first_play: Some(cx.bot.current.map(|c| c.0)),
            left: false,
            ring,
        }
    }
}

// The bench's counts of what `perch_first` did: calls, with a table, perches
// in range (summed), dropped for the fine goal/edge, the sight, a claim, no
// way, an exposed climb, calls with a candidate, calls that took a perch.
#[cfg(test)]
thread_local! {
    static PERCHED: std::cell::Cell<[u64; 33]> = const { std::cell::Cell::new([0; 33]) };
    static PERCH_LEFT: std::cell::RefCell<std::collections::BTreeMap<String, u32>> = const { std::cell::RefCell::new(std::collections::BTreeMap::new()) };
    static PERCH_GOALS: std::cell::RefCell<std::collections::HashMap<usize, Watch>> = std::cell::RefCell::new(std::collections::HashMap::new());
}

#[cfg(test)]
fn perch_count_n(k: usize, n: usize) {
    PERCHED.with(|c| {
        let mut v = c.get();
        v[k] += n as u64;
        c.set(v);
    });
}

#[cfg(test)]
fn perch_count(k: usize) {
    perch_count_n(k, 1);
}

#[cfg(not(test))]
fn perch_count_n(_: usize, _: usize) {}

#[cfg(not(test))]
fn perch_count(_: usize) {}

/// The counts of `perch_first` so far ([`perch_count`]).
#[cfg(test)]
pub(crate) fn perch_counts() -> [u64; 33] {
    PERCHED.with(|c| c.get())
}

/// A spot proved no way to is swapped for the pick `pick` makes. `pick` is
/// asked only when the spot is shut, so a bot whose spot stands draws
/// nothing. Returns whether the spot was swapped; with no pick (none
/// left) the spot is kept, and the think leaves the play (`goal_shut`).
pub(super) fn repick_if_shut(cx: &Ctx, spot: &mut Vec3, pick: impl FnOnce() -> Option<Vec3>) -> bool {
    if cx.no_way_lately(*spot)
        && let Some(new) = pick()
    {
        *spot = new;
        return true;
    }
    false
}

/// [NV5] The point the drive walks to and searches for a goal drawn at `at` (a point a play makes up: a waypoint off a straight
/// line at the bot's own height, a spot round a known place): the floor the drive plans to for it ([`path::goal_floor`]), moved
/// inward off a lip as the drive moves every goal before its search ([`path::off_lip`], `drive/arrival.rs`). A play that hands the drive
/// this point gets its no-way proof at the play's own goal (`Bot::no_way_to` holds the searched point), so [`goal_shut`]
/// leaves a shut goal at once. None: no floor near it, no way to it either.
///
/// 18f76552, bot 15: Sneak's via was drawn at its feet's height, 37.71; the drive moved it to the floor 1.31 m under it,
/// (85.6, 36.4, 143.9), proved no way there and marked that point; the play's goal stayed 1.31 m over the mark, more than
/// [`NO_WAY_UP_M`], so [`goal_shut`] never matched: 46 s stood, a search every 0.5 s.
pub(super) fn drive_goal(grid: &mapdata::WalkGrid, at: Vec3) -> Option<Vec3> {
    let floor = grid.position(path::goal_floor(grid, at)?);
    Some(path::off_lip(grid, floor).unwrap_or(floor))
}

/// Whether a play's goal is one the bot's own search proved no way to
/// lately (`Bot::no_way_to`, [`NO_WAY_KEEP_MS`] from the proof): the bench
/// at 1dee0543 (288 matches) had a fifth of its stood-with-no-route ticks
/// at such goals, Buddy's and Crossfire's most, each searched again every
/// [`NO_WAY_RETRY_MS`] and kept up to the play's end. A carrier keeps
/// its play: its way home is the play's to change (`collect::way_home`).
///
/// The proof is held at the point the drive searched; a goal the drive moves first (off a lip, onto the floor under it) is
/// matched only when the play drew it where the drive takes it ([`drive_goal`]).
pub(crate) fn goal_shut(intent: &Intent, me: &PlaceView, objective: ObjectiveMap, no_way_to: &[(Vec3, u32)], now: u32) -> bool {
    !objective.walk_is_objective(me)
        && matches!(intent.go, Go::To { at, within_m }
        if me.feet.distance_xz(at) > within_m
            && no_way_near(no_way_to, at, now))
}

/// Whether a play of this kind would take a man off the `ground` that he holds. He leaves it for his own life, and for what his group has him
/// go and do ([`PlayKind::LookInto`]).
pub(crate) fn leaves_ground(intent: &Intent, kind: PlayKind, ground: Option<&Ground>) -> bool {
    let may_leave = kind.keeps_alive() || kind == PlayKind::LookInto;
    !may_leave && ground.is_some_and(|ground| matches!(intent.go, Go::To { at, .. } if !ground.has(at)))
}

/// Where the bot last got `headway_m` further on its way to a goal, and when. Roam's numbers, for whichever play asks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Headway {
    at: Vec3,
    time: u32,
}

impl Headway {
    pub(super) fn new(cx: &Ctx) -> Self {
        Self {
            at: cx.me.feet,
            time: cx.now,
        }
    }

    /// Whether the bot has got nowhere for `headway_s` (it stood or went
    /// round within `headway_m`).
    pub(super) fn none(&mut self, cx: &Ctx) -> bool {
        let num = |number| cx.num(number);
        if cx.me.feet.distance_xz(self.at) > num(roam::n::HEADWAY_M) {
            *self = Self::new(cx);
            return false;
        }
        cx.now > self.time + (num(roam::n::HEADWAY_S) * 1000.0) as u32
    }
}

/// The degrees round `centre` between the ground directions to `a` and to `b` (0-180).
fn degrees_round(centre: Vec3, a: Vec3, b: Vec3) -> f32 {
    let (u, v) = ([a.x - centre.x, a.z - centre.z], [b.x - centre.x, b.z - centre.z]);
    let (lu, lv) = (u[0].hypot(u[1]), v[0].hypot(v[1]));
    if lu < 1e-4 || lv < 1e-4 {
        return 0.0;
    }
    ((u[0] * v[0] + u[1] * v[1]) / (lu * lv)).clamp(-1.0, 1.0).acos().to_degrees()
}

/// [posts apart] The spots the teammates (not this bot) running a position play ([`PlayKind::takes_post`],
/// `TeamKnowledge::posts`) claim within Crossfire's `partner_m` of `centre`: (place, spot).
fn posts_round(cx: &Ctx, centre: Vec3) -> Vec<(Place, Vec3)> {
    let near = cx.num(super::crossfire::n::PARTNER_M);
    cx.team
        .running.posts
        .iter()
        .filter(|&&(place, _)| place != cx.me.place)
        .filter_map(|&(place, _)| cx.team.claims_of_others(cx.me.place, cx.now).find(|c| c.who == place).map(|c| (place, c.at)))
        .filter(|(_, at)| at.distance_xz(centre) <= near)
        .collect()
}

/// [posts apart] Of a position play's (`kind`) `fine` spots round `centre`, those at least Crossfire's `apart_deg` round it from
/// every teammate's post there ([`posts_round`]): the three plays' spots spread by bearing as Crossfire's halves are. None apart:
/// `fine` as it was (no play loses its spot to it). A line on the log when there were posts to keep apart from.
pub(super) fn apart_from_posts(cx: &Ctx, kind: PlayKind, centre: Vec3, fine: Vec<Vec3>) -> Vec<Vec3> {
    let posts = posts_round(cx, centre);
    if posts.is_empty() || fine.is_empty() {
        return fine;
    }
    let apart = cx.num(super::crossfire::n::APART_DEG);
    let kept: Vec<Vec3> = fine.iter().copied().filter(|&at| posts.iter().all(|&(_, o)| degrees_round(centre, at, o) >= apart)).collect();
    let line = format!(
        "{}posts apart: {kind:?} round ({:.1}, {:.1}): {} of {} fine spots {apart:.0} deg off {} teammates' posts{}",
        crate::v026g::bots::nav_log::PREFIX,
        centre.x,
        centre.z,
        kept.len(),
        fine.len(),
        posts.len(),
        if kept.is_empty() { ", none apart: all kept" } else { "" },
    );
    let key = ((centre.x.floor() as i32 as u32 as u64) << 32) ^ (centre.z.floor() as i32 as u32 as u64) ^ ((kind as u64) << 56);
    cx.lines.push(crate::v026g::bots::nav_log::Kind::Posts, Some(key), line);
    if kept.is_empty() { fine } else { kept }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Scenario;
    use super::*;
    use crate::v026g::bots::body::Carried;
    use crate::v026g::bots::tactics::{Access, Tactics};
    use crate::v026g::bots::drive::REPLAN_MOVED_M;
    use crate::v026g::bots::objective::{Mode, TeamMode};

    /// [NV5] 18f76552, bot 15: Sneak's via drawn at the bot's feet height, 1.31 m over a floor on a lip. The drive moves the
    /// goal to the floor off the lip (`path::off_lip`, the same 1.31 m down) and holds its no-way proof there; with the play's
    /// goal at the drawn point the proof is 1.31 m under it, past [`NO_WAY_UP_M`], and the play was never left (46 s). The
    /// goal [`drive_goal`] gives is the point the drive searches, so the proof there shuts it.
    #[test]
    fn a_no_way_mark_under_a_goal_drawn_over_a_lip_shuts_the_goal_the_drive_searched() {
        use crate::v026g::bots::body::tests::floor;
        // A deck at height 5 over a ground 5 m lower: a drop along x = 10 (`path`'s lip test).
        let mut tris = floor(0.0, 0.0, 10.0, 10.0, 5.0).to_vec();
        tris.extend(floor(10.0, 0.0, 20.0, 10.0, 0.0));
        let grid = mapdata::WalkGrid::build(
            &tris,
            [0.0, 0.0, 20.0, 10.0],
            0.25,
            mapdata::Body::default(),
        );
        let drawn = Vec3::new(9.9, 5.0 + 1.31, 5.0);
        // What the drive searches for a goal drawn there: moved off the lip, onto the floor 1.31 m under it.
        let searched = path::off_lip(&grid, drawn).expect("on a lip");
        assert!((drawn.y - searched.y - 1.31).abs() < 0.01, "{searched:?}");
        assert_eq!(drive_goal(&grid, drawn), Some(searched));
        // Handed that point, the drive leaves it as it is.
        assert_eq!(path::off_lip(&grid, searched), None);
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        let me = s.bot(0, 0, Vec3::new(2.0, 5.0, 2.0)).clone();
        let now = s.view.clock;
        let proved = [(searched, now + 5_000)];
        let goal = |at: Vec3| Intent {
            go: Go::To { at, within_m: 2.8 },
            ..Intent::stay()
        };
        assert!(
            !goal_shut(&goal(drawn), &me, s.view.objective(), &proved, now),
            "the drawn point: never left"
        );
        assert!(
            goal_shut(&goal(searched), &me, s.view.objective(), &proved, now),
            "the searched point: left"
        );
        // No floor near it: no goal.
        assert_eq!(drive_goal(&grid, Vec3::new(5.0, 30.0, 5.0)), None);
    }

    /// The way up to a spot on a storey over its anchor is out of the question
    /// when it lies in sight of an enemy known of just now, and for a spot that
    /// is not up there, or an enemy not known (or only stale), it never is.
    #[test]
    fn a_climb_in_sight_of_a_known_enemy_is_exposed_only_for_a_storey_spot() {
        use crate::v026g::bots::know::Source;
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.tactics = crate::v026g::bots::tactics::Tactics::new(crate::v026g::bots::tactics::tests::platform_world(), 1.0);
        s.bot(0, 0, Vec3::new(14.0, 0.0, 24.0));
        let anchor = Vec3::new(26.0, 0.0, 24.0);
        let up = Vec3::new(26.0, 4.0, 33.0);
        // No enemy known: nothing is exposed.
        assert!(!s.cx(0).exposed_climb(up, anchor));
        // An enemy on the ground in the open, seen just now.
        s.enemy(5, 1, Vec3::new(20.0, 0.0, 20.0), Some(Source::Seen));
        assert!(s.cx(0).exposed_climb(up, anchor));
        // The same climb to a spot on the anchor's own level is not looked at.
        assert!(!s.cx(0).exposed_climb(Vec3::new(30.0, 0.5, 24.0), anchor));
        // Stale: known 10 s ago.
        s.view.clock += 10_000;
        assert!(!s.cx(0).exposed_climb(up, anchor));
    }

    /// A crate of wood stops an enemy's sight but not his bullets: the danger test ("am I exposed to a known enemy")
    /// goes by the bot's own cover rule (`Tuning::cover`, per team), and is the old sight test with it off.
    #[test]
    fn a_wooden_crate_is_no_cover_from_a_known_enemys_bullets_but_a_wall_to_his_sight() {
        use crate::v026g::bots::know::Source;
        use mapdata::{Armor, FaceArmor, RayTree, World};
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        let base = crate::v026g::bots::tactics::tests::field();
        let (points, triangles) = mapdata::library::PrimitiveShape::Box { half: Vec3::new(0.3, 2.0, 2.0) }.tessellate();
        let centre = Vec3::new(17.0, 2.0, 24.0);
        let wood = FaceArmor::Material(Armor::new(0.1).unwrap());
        let tree = RayTree::from_armored_corners(triangles.iter().map(|t| (t.map(|i| points[i as usize] + centre), wood)));
        let world = std::sync::Arc::new(World::assemble(base.map.clone(), base.grid.clone(), tree.into()));
        s.tactics = crate::v026g::bots::tactics::Tactics::new(world, 1.0);
        s.bot(0, 0, Vec3::new(14.0, 0.0, 24.0));
        s.enemy(5, 1, Vec3::new(20.0, 0.0, 24.0), Some(Source::Seen));
        // The crate shuts his sight.
        let (him, me) = (Vec3::new(20.0, 1.6, 24.0), Vec3::new(14.0, 1.6, 24.0));
        assert!(!s.tactics.sees(him, me));
        // The cover rule sees through thin wood: his bullets reach, so exposed.
        s.tuning.cover = crate::v026g::bots::tuning::CoverTuning::default();
        assert_eq!(s.cx(0).exposed_to(25.0, 1000, 15.0), Some(5));
    }

    #[test]
    fn a_no_way_proof_holds_within_the_replan_distance_until_it_expires() {
        let goal = Vec3::new(10.0, 0.0, 10.0);
        let list = [(goal, 5_000)];
        let near = Vec3::new(10.0 + REPLAN_MOVED_M, 0.0, 10.0);
        let far = Vec3::new(10.0 + REPLAN_MOVED_M + 0.1, 0.0, 10.0);
        assert!(no_way_near(&list, goal, 4_999));
        assert!(no_way_near(&list, near, 0));
        assert!(!no_way_near(&list, far, 0));
        assert!(!no_way_near(&list, goal, 5_000), "expired at `until`");
        assert!(!no_way_near(&[], goal, 0));
    }

    #[test]
    fn the_higher_place_yields_and_never_both() {
        assert!(yields_to(5, 2));
        assert!(!yields_to(2, 5));
        assert!(!yields_to(3, 3), "never to itself");
        for a in 0..6 {
            for b in 0..6 {
                assert!(!(yields_to(a, b) && yields_to(b, a)), "{a} and {b}");
            }
        }
    }

    /// [posts apart] Round a point at (40, 30): a teammate on a position play claims the spot west of it; of a play's fine spots,
    /// those 60 deg or more round from it are kept (east, north), the one beside it (north-west, 45 deg) is not; a teammate on
    /// another play, a post past `partner_m`, or no spot apart: the list as it was.
    #[test]
    fn a_position_plays_spots_keep_apart_from_its_teammates_posts_round_one_point() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        let centre = Vec3::new(40.0, 0.0, 30.0);
        s.bot(0, 0, Vec3::new(10.0, 0.0, 10.0));
        s.bot(3, 0, Vec3::new(12.0, 0.0, 10.0));
        let now = s.view.clock;
        let (east, north, beside) = (centre + Vec3::new(15.0, 0.0, 0.0), centre + Vec3::new(0.0, 0.0, 15.0), centre + Vec3::new(-10.0, 0.0, 10.0));
        let fine = vec![east, north, beside];
        assert_eq!(apart_from_posts(&s.cx(0), PlayKind::HoldExit, centre, fine.clone()), fine, "no posts");
        s.team.claim(3, centre + Vec3::new(-15.0, 0.0, 0.0), now);
        assert_eq!(apart_from_posts(&s.cx(0), PlayKind::HoldExit, centre, fine.clone()), fine, "its claim, but on no position play");
        s.team.running.posts = vec![(3, PlayKind::Cut)];
        let cx = s.cx(0);
        assert_eq!(posts_round(&cx, centre), vec![(3, centre + Vec3::new(-15.0, 0.0, 0.0))]);
        assert_eq!(apart_from_posts(&cx, PlayKind::HoldExit, centre, fine.clone()), vec![east, north]);
        assert!(cx.lines.take().iter().any(|(kind, _, text, _)| *kind == crate::v026g::bots::nav_log::Kind::Posts
            && text.ends_with("posts apart: HoldExit round (40.0, 30.0): 2 of 3 fine spots 60 deg off 1 teammates' posts")));
        assert_eq!(apart_from_posts(&cx, PlayKind::Crossfire, centre, vec![beside]), vec![beside], "none apart: kept");
        assert!(posts_round(&s.cx(3), centre).is_empty(), "not its own post");
        s.team.claim(3, centre + Vec3::new(-60.0, 0.0, 0.0), now);
        assert!(posts_round(&s.cx(0), centre).is_empty(), "past partner_m");
        assert!((degrees_round(centre, east, north) - 90.0).abs() < 1e-3);
    }

    #[test]
    fn a_spot_is_taken_by_a_teammates_fresh_claim_but_not_the_bots_own() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        s.bot(0, 0, Vec3::new(20.0, 0.0, 30.0));
        let spot = Vec3::new(25.0, 0.0, 30.0);
        let now = s.view.clock;
        assert!(!s.cx(0).spot_taken(spot, APART_M));
        s.team.claim(0, spot, now);
        assert!(!s.cx(0).spot_taken(spot, APART_M), "own claim");
        s.team.claim(3, Vec3::new(25.0 + APART_M - 0.1, 0.0, 30.0), now);
        assert!(s.cx(0).spot_taken(spot, APART_M));
        s.team.claim(3, Vec3::new(25.0 + APART_M + 0.1, 0.0, 30.0), now);
        assert!(!s.cx(0).spot_taken(spot, APART_M), "renewed elsewhere");
    }

    /// In Artifact Hunt no bot takes a post by the enemies' base, though the floor is open to it; it may by its own, and where the mode has no
    /// bases it may there too.
    #[test]
    fn no_post_is_taken_by_the_enemies_base() {
        let fine = |mode: TeamMode, at: Vec3| {
            let mut s = Scenario::field(Mode::Teams(mode));
            s.bot(0, 0, Vec3::new(30.0, 0.0, 30.0));
            assert!(s.tactics.fine_goal(at, s.view.clock, s.side), "{at:?}");
            s.cx(0).fine_post(at)
        };
        // The bases stand at x 16 and x 64.
        let [by_theirs, off_it, by_ours] = [50.0, 42.0, 20.0].map(|x| Vec3::new(x, 0.0, 30.0));
        assert_eq!([by_theirs, off_it, by_ours].map(|at| fine(TeamMode::ArtefactHunt, at)), [false, true, true]);
        assert!(fine(TeamMode::TeamDeathmatch, by_theirs));
    }

    #[test]
    fn a_claim_not_renewed_expires_and_a_departure_drops_it() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        s.bot(0, 0, Vec3::new(20.0, 0.0, 30.0));
        let spot = Vec3::new(25.0, 0.0, 30.0);
        let now = s.view.clock;
        s.team.claim(3, spot, now);
        assert!(s.cx(0).spot_taken(spot, APART_M));
        s.team.claim(3, spot, now.saturating_sub(crate::v026g::bots::know::CLAIM_KEEP_MS + 1));
        assert!(!s.cx(0).spot_taken(spot, APART_M), "stale");
        s.team.claim(3, spot, now);
        s.team.forget(3);
        assert!(!s.cx(0).spot_taken(spot, APART_M), "left the match");
    }

    /// Two holds on one spot: the higher place gives way after a second of
    /// it, to a point clear of the claim, kept; the lower place keeps its spot.
    #[test]
    fn the_higher_place_gives_way_off_a_claimed_spot_after_a_second_and_keeps_to_it() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        let spot = Vec3::new(30.0, 0.0, 30.0);
        s.bot(1, 0, spot);
        s.bot(2, 0, Vec3::new(30.5, 0.0, 30.0));
        let mut apart = Apart::default();
        let mut now = s.view.clock;
        s.team.claim(1, spot, now);
        let stay = Intent::stay();
        // The first moment of the conflict: no move yet.
        let (intent, claim) = keep_apart(&s.cx(2), &mut apart, PlayKind::HoldExit, stay);
        assert_eq!(intent.go, Go::Stay);
        assert!(claim.distance_xz(Vec3::new(30.5, 0.0, 30.0)) < 0.01);
        // A second on, it gives way: to a point clear of the claim.
        now += YIELD_PROOF_MS;
        s.view.clock = now;
        s.team.claim(1, spot, now);
        let (intent, claim) = keep_apart(&s.cx(2), &mut apart, PlayKind::HoldExit, stay);
        let Go::To { at, .. } = intent.go else {
            panic!("did not give way: {intent:?}");
        };
        assert!(at.distance_xz(spot) >= APART_M, "{at:?}");
        assert_eq!(claim, at);
        // Kept while the claim lies on the spot it gave up, past the hold.
        now += YIELD_HOLD_MS + 2_000;
        s.view.clock = now;
        s.team.claim(1, spot, now);
        let (intent, _) = keep_apart(&s.cx(2), &mut apart, PlayKind::HoldExit, stay);
        assert_eq!(intent.go, Go::To { at, within_m: 0.6 });
        // The claim gone: after the hold it is its own again.
        now += 3_000;
        s.view.clock = now;
        let (intent, _) = keep_apart(&s.cx(2), &mut apart, PlayKind::HoldExit, stay);
        assert_eq!(intent.go, Go::Stay);
        // The lower place never gives way.
        let mut other = Apart::default();
        s.team.claim(2, Vec3::new(30.5, 0.0, 30.0), now);
        for _ in 0..3 {
            now += YIELD_PROOF_MS;
            s.view.clock = now;
            s.team.claim(2, Vec3::new(30.5, 0.0, 30.0), now);
            let (intent, _) = keep_apart(&s.cx(1), &mut other, PlayKind::HoldExit, stay);
            assert_eq!(intent.go, Go::Stay);
        }
    }

    /// A bot walking to a mate (PairUp, Buddy) gives way off a human mate's
    /// feet whatever the places, and off a bot of a lower place.
    #[test]
    fn a_bot_pairing_up_stands_beside_a_human_mate_not_on_him() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        let spot = Vec3::new(30.0, 0.0, 30.0);
        s.human(5, 0, spot);
        s.bot(2, 0, Vec3::new(30.4, 0.0, 30.0));
        let mut apart = Apart::default();
        let to_him = Intent::to(spot, super::super::Pace::Walk);
        let now = s.view.clock;
        let mut moved_to = None;
        for k in 0..3 {
            s.view.clock = now + k * YIELD_PROOF_MS;
            let (intent, _) = keep_apart(&s.cx(2), &mut apart, PlayKind::PairUp, to_him);
            if let Go::To { at, .. } = intent.go
                && at.distance_xz(spot) > APART_M
            {
                moved_to = Some(at);
            }
        }
        let at = moved_to.expect("did not give way to the human");
        assert!(at.distance_xz(spot) >= APART_M && at.distance_xz(spot) <= 3.1, "{at:?}");
        // Another play that stays by a human on purpose is left alone.
        let mut apart = Apart::default();
        for k in 0..3 {
            s.view.clock = now + k * YIELD_PROOF_MS;
            let (intent, _) = keep_apart(&s.cx(2), &mut apart, PlayKind::CoverHuman, to_him);
            assert_eq!(intent.go, to_him.go);
        }
    }

    /// A friend who goes with the players stands on: a player has come to talk to him. Off another bot's claim he steps as ever.
    #[test]
    fn a_friend_who_stands_is_moved_by_a_bot_and_not_by_a_human_mate() {
        let spot = Vec3::new(30.0, 0.0, 30.0);
        for (mate_is_human, moves) in [(true, false), (false, true)] {
            let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
            s.bot(2, 0, spot);
            if mate_is_human {
                s.human(1, 0, Vec3::new(30.4, 0.0, 30.0));
            } else {
                s.bot(1, 0, Vec3::new(30.4, 0.0, 30.0));
            }
            let mut apart = Apart::default();
            let now = s.view.clock;
            let moved = (0..3).any(|k| {
                s.view.clock = now + k * YIELD_PROOF_MS;
                // Only a bot claims its spot.
                if !mate_is_human {
                    s.team.claim(1, Vec3::new(30.4, 0.0, 30.0), s.view.clock);
                }
                keep_apart(&s.cx(2), &mut apart, PlayKind::Follow, Intent::stay()).0.go != Go::Stay
            });
            assert_eq!(moved, moves, "a human: {mate_is_human}");
        }
    }

    /// Other plays, a carrier, a bot new to its life and a spawn area are not
    /// moved.
    #[test]
    fn a_bot_is_not_moved_off_a_claim_in_the_exempt_cases() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        let spot = Vec3::new(30.0, 0.0, 30.0);
        s.bot(1, 0, spot);
        s.bot(2, 0, spot);
        let now = s.view.clock;
        let stay = Intent::stay();
        // A conflict that lasts: the clock moves with each call.
        let moves = |s: &mut Scenario, kind: PlayKind| {
            let mut apart = Apart::default();
            for k in 0..4 {
                s.view.clock = now + k * YIELD_PROOF_MS;
                s.team.claim(1, spot, s.view.clock);
                let (intent, _) = keep_apart(&s.cx(2), &mut apart, kind, stay);
                if intent.go != Go::Stay {
                    return true;
                }
            }
            false
        };
        assert!(moves(&mut s, PlayKind::Crossfire));
        assert!(!moves(&mut s, PlayKind::Roam), "other plays");
        let carrier = s.view.places.iter().position(|p| p.place == 2).unwrap();
        s.view.places[carrier].carried = Carried::Battery(0);
        assert!(!moves(&mut s, PlayKind::Crossfire), "a carrier");
        s.view.places[carrier].carried = Carried::Nothing;
        s.view.places[carrier].spawned = now;
        assert!(!moves(&mut s, PlayKind::Crossfire), "a new life");
    }

    /// [bot traps] A spot reached only through the other side's spawn area is not reachable for this side and is for the other;
    /// one behind a zone on all match stays reachable as before (a crossing may take the bot there); bound for their base (Raid's
    /// walk) the spawn rule is off.
    #[test]
    fn a_spot_past_the_other_sides_spawn_area_is_not_reachable_for_this_side() {
        let mut solids = crate::v026g::bots::body::tests::wall_x(60.0, 0.0, 14.0).to_vec();
        solids.extend(crate::v026g::bots::body::tests::wall_x(60.0, 16.0, 40.0));
        let world = crate::v026g::bots::tactics::tests::field_with_solids(&solids, |_| {});
        let past = Vec3::new(62.0, 0.0, 38.0);
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        s.tactics = crate::v026g::bots::tactics::Tactics::new(world, 1.0);
        s.bot(0, 0, Vec3::new(20.0, 0.0, 30.0));
        assert!(!s.cx(0).reachable(past, false), "side 0: only through side 1's spawn area");
        assert!(!s.cx(0).can_go(past));
        assert!(s.cx(0).can_go_into_base(past), "bound for their base");
        s.side = Some(1);
        s.view.places.clear();
        s.bot(0, 1, Vec3::new(70.0, 0.0, 30.0));
        assert!(s.cx(0).reachable(past, false), "side 1: its own spawn area");
    }

    #[test]
    fn can_go_needs_a_way_and_no_proof_against_it() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        s.bot(0, 0, Vec3::new(20.0, 0.0, 30.0));
        let there = Vec3::new(25.0, 0.0, 30.0);
        assert!(s.cx(0).can_go(there));
        // A proof against it, still unexpired.
        s.no_way_to = vec![(there, s.view.clock + 1_000)];
        assert!(!s.cx(0).can_go(there));
        s.no_way_to = vec![(there, s.view.clock)];
        assert!(s.cx(0).can_go(there));
        // Off the map: no way may be open.
        let off = Vec3::new(1_000.0, 0.0, 1_000.0);
        assert!(!s.cx(0).can_go(off));
    }

    /// [goal check] The bug, from the plays' side: a goal on the island inside a ring of zones that switch (on now) passed
    /// `can_go` (a walkable floor, allowed, entered from allowed floors; the ring is no zone on all match, so not past the fixed
    /// zones), and the drive's search ended at once ("the regions rule it out"): the bot stood there with no way, searched every
    /// 0.5 s. Now it is refused before it is picked; a goal outside the ring is not.
    #[test]
    fn can_go_refuses_a_goal_the_drives_search_refuses_at_once() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        s.tactics = Tactics::new(crate::v026g::bots::tactics::tests::ringed_island(), 1.0);
        for zone in &mut s.tactics.hazards.zones {
            zone.control = crate::v026g::bots::anomalies::Control::Timer;
        }
        let feet = Vec3::new(10.0, 0.0, 30.0);
        s.bot(0, 0, feet);
        let island = Vec3::new(25.0, 0.0, 32.0);
        let outside = Vec3::new(30.0, 0.0, 10.0);
        // The drive's search from where the bot stands: the island refused at once, the floor outside found.
        let grid = &s.tactics.world.grid;
        let start = grid.locate(feet, 1.5).unwrap();
        let search = |at: Vec3| {
            let _ = crate::v026g::bots::path::last_end();
            let mut iters = usize::MAX;
            let goal = crate::v026g::bots::path::goal_floor(grid, at).unwrap();
            match s.tactics.start_route(start, goal, Access { time: s.view.clock, side: Some(0), objective: false }, &crate::v026g::bots::route_filter::RouteFilter::open(), &mut iters) {
                Ok(route) => (route.is_some(), crate::v026g::bots::path::last_end()),
                Err(_) => panic!("an unbounded search ends"),
            }
        };
        assert_eq!(search(island), (false, Some(crate::v026g::bots::path::SearchEnd::Regions)));
        assert!(search(outside).0);
        assert!(s.cx(0).can_go(outside));
        assert!(!s.cx(0).can_go(island), "refused before it is picked");
        // Off the ground (in a jump, 0.8 m over its floor): not asked, the floor under it is not where its search starts.
        s.view.places.clear();
        s.bot(0, 0, feet + Vec3::new(0.0, 0.8, 0.0));
        assert!(!s.cx(0).search_refuses(island, false));
    }

    #[test]
    fn a_spot_is_repicked_only_when_shut_and_only_to_a_pick() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        s.bot(0, 0, Vec3::new(20.0, 0.0, 30.0));
        let spot = Vec3::new(25.0, 0.0, 30.0);
        let other = Vec3::new(30.0, 0.0, 30.0);
        // Not shut: the pick is not asked, the spot stands.
        let mut kept = spot;
        let mut asked = false;
        let swapped = repick_if_shut(&s.cx(0), &mut kept, || {
            asked = true;
            Some(other)
        });
        assert!(!swapped && !asked && kept == spot);
        // Shut, with a pick: swapped.
        s.no_way_to = vec![(spot, s.view.clock + 1_000)];
        let swapped = repick_if_shut(&s.cx(0), &mut kept, || Some(other));
        assert!(swapped && kept == other);
        // Shut, with none to pick: kept.
        let mut kept = spot;
        let swapped = repick_if_shut(&s.cx(0), &mut kept, || None);
        assert!(!swapped && kept == spot);
    }

    #[test]
    fn a_hold_pick_takes_a_perch_for_a_share_of_the_picks_and_draws_nothing_without_one() {
        use crate::v026g::bots::routes::{Perch, PerchShare};
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        s.bot(0, 0, Vec3::new(20.0, 0.0, 30.0));
        let anchor = Vec3::new(30.0, 0.0, 30.0);
        let ring = vec![Vec3::new(25.0, 0.0, 28.0)];
        let mut rng = Rng::new(5);
        let untouched = rng.clone().next_u64();
        // No table: the list as it was, and the stream not drawn from.
        assert_eq!(perch_first(&s.cx(0), anchor, &mut rng, ring.clone()), ring);
        assert_eq!(rng.clone().next_u64(), untouched);
        let perch = |x: f32, z: f32, rate: f32| Perch { at: Vec3::new(x, 0.0, z), rate, dwell_s: 5.0, visits: 10.0 };
        // 20 m north (rate 100), 20 m east (rate 1), 4 m off (too near), 60 m off (too far).
        let table = vec![perch(30.0, 10.0, 100.0), perch(50.0, 30.0, 1.0), perch(32.0, 32.0, 50.0), perch(75.0, 30.0, 50.0)];
        s.tactics.set_perches(table, Some(PerchShare { p75: 0.0, share: 0.2 }));
        s.tuning.perch.hold_share = 0.2;
        s.tuning.perch.p_max = 1.0;
        // A share of 1: the two in range, the ring not offered.
        let mut first_is_heavy = 0;
        for k in 0..200 {
            let mut rng = Rng::new(100 + k);
            let out = perch_first(&s.cx(0), anchor, &mut rng, ring.clone());
            assert_eq!(out.len(), 2, "{out:?}");
            // (The perches stand on the floor cell under them.)
            let at = |p: Vec3, x: f32, z: f32| p.distance_xz(Vec3::new(x, 0.0, z)) < 1.0;
            assert!(out[..2].iter().any(|&p| at(p, 30.0, 10.0)) && out[..2].iter().any(|&p| at(p, 50.0, 30.0)));
            first_is_heavy += usize::from(at(out[0], 30.0, 10.0));
        }
        assert!(first_is_heavy > 180, "the rate-100 perch first {first_is_heavy} of 200");
        // A share of 0 never takes one.
        s.tactics.perch_share = Some(PerchShare { p75: 0.0, share: 0.0 });
        assert_eq!(perch_first(&s.cx(0), anchor, &mut Rng::new(7), ring.clone()), ring);
        // A share of 0.1 over holds of 0.2: about half the picks.
        s.tactics.perch_share = Some(PerchShare { p75: 0.0, share: 0.1 });
        s.tuning.perch.p_max = 0.5;
        let taken = (0..400)
            .filter(|&k| perch_first(&s.cx(0), anchor, &mut Rng::new(900 + k), ring.clone()).len() == 2)
            .count();
        assert!((150..250).contains(&taken), "{taken} of 400");
    }

    #[test]
    fn camp_high_anchors_caps_at_two_and_prioritizes_high_then_reward() {
        use crate::v026g::bots::routes::{HumanRoute, RouteRole};
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.bot(0, 0, Vec3::new(20.0, 0.0, 20.0));
        let camp_lo = Vec3::new(26.0, 0.0, 4.0);
        let camp_hi = Vec3::new(26.0, 0.0, 20.0);
        let high_lo = Vec3::new(24.0, 0.0, 36.0);
        let high_hi = Vec3::new(46.0, 0.0, 4.0);
        for &pt in &[camp_lo, camp_hi, high_lo, high_hi] {
            assert!(s.tactics.fine_goal(pt, s.view.clock, Some(0)), "{pt:?}");
            assert!(!s.tactics.in_spawn_area(pt, None), "{pt:?}");
            assert!(
                s.tactics.exits(1).iter().all(|e| e.distance_xz(pt) >= CAMP_HIGH_APART_M),
                "{pt:?} too near exits {:?}",
                s.tactics.exits(1)
            );
        }
        let mk = |vantage: Vec3, reward: f32, roles: Vec<RouteRole>| HumanRoute {
            team: 0,
            lives: 10,
            reward,
            fight: reward,
            points: vec![Vec3::new(15.0, 0.0, 15.0), vantage],
            roles,
            ..Default::default()
        };
        s.tactics.set_routes(vec![
            mk(camp_lo, 1.0, vec![RouteRole::Camp]),
            mk(camp_hi, 5.0, vec![RouteRole::Camp]),
            mk(high_lo, 1.5, vec![RouteRole::High]),
            mk(high_hi, 3.0, vec![RouteRole::High, RouteRole::Camp]),
        ]);
        let out = camp_high_anchors(&s.cx(0));
        assert_eq!(out.len(), 2, "capped at CAMP_HIGH_ANCHORS_MAX=2: {out:?}");
        // Both `High` routes outrank `Camp`-only routes, ordered by highest reward first.
        assert!(out[0].distance_xz(high_hi) < 0.5, "expected highest-reward High first: {out:?}");
        assert!(out[1].distance_xz(high_lo) < 0.5, "expected second High next: {out:?}");

        // With only 1 High route and 2 Camp routes, fills slot 2 with the highest-reward Camp route.
        s.tactics.set_routes(vec![
            mk(camp_lo, 1.0, vec![RouteRole::Camp]),
            mk(camp_hi, 5.0, vec![RouteRole::Camp]),
            mk(high_lo, 1.5, vec![RouteRole::High]),
        ]);
        let out = camp_high_anchors(&s.cx(0));
        assert_eq!(out.len(), 2, "{out:?}");
        assert!(out[0].distance_xz(high_lo) < 0.5, "{out:?}");
        assert!(out[1].distance_xz(camp_hi) < 0.5, "{out:?}");
    }

    #[test]
    fn any_fine_spot_scans_non_storey_before_storey_with_exact_boolean_parity() {
        let anchor = Vec3::new(0.0, 1.0, 0.0);
        let storey_a = Vec3::new(5.0, 5.0, 0.0);
        let storey_b = Vec3::new(6.0, 4.0, 0.0);
        let ground_a = Vec3::new(7.0, 1.5, 0.0);
        let ground_b = Vec3::new(8.0, 3.0, 0.0); // exactly anchor.y + STOREY_OVER_M -> non-storey
        let spots = [storey_a, storey_b, ground_a, ground_b];

        // When a non-storey spot passes, storey spots are never visited at all.
        let mut visited = Vec::new();
        let found = any_fine_spot(&spots, anchor, |p| {
            visited.push(p);
            p == ground_b
        });
        assert!(found);
        assert_eq!(visited, vec![ground_a, ground_b], "non-storey spots checked before storey spots");

        // When only a storey spot passes, non-storey spots are checked first and then the storey spot matches.
        visited.clear();
        let found = any_fine_spot(&spots, anchor, |p| {
            visited.push(p);
            p == storey_b
        });
        assert!(found);
        assert_eq!(visited, vec![ground_a, ground_b, storey_a, storey_b]);

        // Parity across all 16 pass/fail bitmasks of the 4 spots + empty slice.
        assert!(!any_fine_spot(&[], anchor, |_| true));
        for mask in 0u8..16 {
            let pred = |p: Vec3| spots.iter().position(|&q| q == p).is_some_and(|i| (mask >> i) & 1 != 0);
            assert_eq!(any_fine_spot(&spots, anchor, pred), spots.iter().copied().any(pred), "mask={mask:#b}");
        }
    }
}
