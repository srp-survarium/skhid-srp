//! Where to stand: the spots of a query ([`SpotQuery`]), what they see and what reaches them, how exposed they are, and the lists
//! kept between asks.

use std::sync::Arc;

use mapdata::NodeId;
use mapdata::Shape;
use mapdata::Vec3;

use super::super::rng::Rng;
use super::super::tuning::CoverRule;
use super::super::tuning::Exposure;
use super::super::view::still_eye;
use super::{LOCATE_M, Tactics, WalkUp};

/// How much height a spot earns [`SpotQuery::prefer_high`] for, metres: raised
/// to 4.5 m so genuine 2nd-floor rooms, balconies, and ramparts at 3-5 m
/// outscore 1.5 m ground crates while keeping extreme heights capped.
pub(super) const HIGH_CREDIT_M: f32 = 4.5;
/// A spot higher than this over its anchor is on a storey above it, metres:
/// the old search's reach.
const STOREY_FROM_M: f32 = 2.0;
/// How far past the ring's outer edge the walk up to a storey may go, and
/// how many floors it may visit, metres and floors.
const WALK_UP_MARGIN_M: f32 = 20.0;
/// A use reaches this far from the eye, metres: the client's ray is
/// `usable_objects_detection_distance`, 2.0 (PROVEN), and must hit the
/// object's own shape; 0.2 is kept for the aim and the body's sway.
pub(crate) const USE_REACH_M: f32 = 1.8;
/// Client use reach onto a battery's inner ball (`USE_RAY_CLIENT_M + BATTERY_INNER_M`
/// less 0.03 m margin): matches `mapdata::objective::battery_reach` so jump-free
/// ground stands beside elevated props are admitted consistently with `Contract`.
pub(crate) const BATTERY_USE_REACH_M: f32 =
    mapdata::stands::USE_RAY_CLIENT_M + mapdata::objective::BATTERY_INNER_M - 0.03;
/// Cap on cached 12-bit sector masks in [`ExposureCache`] per match (~1.5 MB worst case).
const SPOT_EXPOSURE_CACHE_MAX: usize = 65_536;
/// A sight ray's first hit this near a body is on the body, metres: on the
/// real maps the rays toward a container's use box stop on its faces (0.00
/// from the box, 2026-10-16 bench); this is for rounding.
const BODY_HIT_M: f32 = 0.1;
/// Per-match cache for flattened enemy approach points and 12-bit sector visibility masks used by [`Tactics::spot_exposure`].
#[derive(Default)]
pub(super) struct ExposureCache {
    routes_fp: (usize, usize, u64),
    approaches: Vec<(i32, Arc<Vec<Vec3>>)>,
    pub(super) masks: std::collections::HashMap<(NodeId, i32, u32, u32), u16>,
}

/// What [`Tactics::line_of_fire`] finds: whether the line is open to fire and the share of the bullet's damage that reaches its end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Fire {
    open: bool,
    pub(super) share: f32,
}

/// The verdicts of [`Tactics::shot_reaches`] and the lines it opened where the solid mesh had shut them.
#[derive(Debug, Default)]
pub(crate) struct CoverTally {
    /// Asked with the cover tuning off (answered as sight).
    pub(crate) plain: std::sync::atomic::AtomicU64,
    /// A clear line.
    #[cfg(test)]
    pub(crate) open_clear: std::sync::atomic::AtomicU64,
    /// Open through cover the solid mesh counts as a wall (`opened`): over the tuning's share reached.
    #[cfg(test)]
    pub(crate) open_through: std::sync::atomic::AtomicU64,
    /// Shut: some of the damage reached, no more than the tuning's share.
    pub(crate) shut_partial: std::sync::atomic::AtomicU64,
    /// Shut: the bullet stopped.
    pub(crate) shut_stopped: std::sync::atomic::AtomicU64,
    /// The wall share's trace (client patch 175, `damage::wall_share`): the tests whose bullet crossed one face or
    /// more and was not stopped, and the share of the damage they kept (thousandths) summed: as the test left it, so a
    /// shut line's is where it gave up (at most the tuning's share).
    pub(crate) walled: std::sync::atomic::AtomicU64,
    pub(crate) walled_share_milli: std::sync::atomic::AtomicU64,
    /// The first [`COVER_EVENTS`] of `open_through`, drained by the bench's event file.
    #[cfg(test)]
    events: std::sync::Mutex<Vec<CoverEvent>>,
    /// Hiding-spot queries weighed by the share that reaches (`CoverRule::spot_cost`) that found a spot.
    pub(crate) spot_weighed: std::sync::atomic::AtomicU64,
    /// Of those, the ones where the weighed best is not the spot the filter alone would have given first (the
    /// nearest by the base score that passes).
    pub(crate) spot_changed: std::sync::atomic::AtomicU64,
    /// The share (thousandths) that reaches the first spot the filter alone would have given, summed over `spot_weighed`.
    pub(crate) spot_share_filter_milli: std::sync::atomic::AtomicU64,
    /// The share (thousandths) that reaches the spot given, summed over `spot_weighed`.
    pub(crate) spot_share_weighed_milli: std::sync::atomic::AtomicU64,
    /// [A195] Spot lists ranked with an [`Exposure`] term; those whose best is not the best by height and nearness; the
    /// bearings (other than the anchor's) of the best by height and nearness, and of the best given, summed over the lists.
    pub(crate) exposure_lists: std::sync::atomic::AtomicU64,
    pub(crate) exposure_changed: std::sync::atomic::AtomicU64,
    pub(crate) exposure_other_filter: std::sync::atomic::AtomicU64,
    pub(crate) exposure_other_weighed: std::sync::atomic::AtomicU64,
    spot_events: std::sync::Mutex<Vec<SpotEvent>>,
    /// All of them, drained or not.
    #[cfg(test)]
    pub(crate) events_seen: std::sync::atomic::AtomicU64,
    /// Those kept for the logs, drained or not ([`COVER_EVENTS`] at most).
    #[cfg(test)]
    events_kept: std::sync::atomic::AtomicU64,
}

/// A line the pierce opened: one note per event (`from` shoots at `to`).
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CoverEvent {
    pub(crate) from: Vec3,
    pub(crate) to: Vec3,
    /// The share of the damage that reaches, and the front faces it crossed.
    pub(crate) share: f32,
    pub(crate) crossed: u32,
}

/// A hiding spot the weighing changed: the spot the filter alone gives and the one given, and the share of the bullet
/// that reaches each (`around` is where the bot stands, `from` the enemy).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SpotEvent {
    pub(crate) around: Vec3,
    pub(crate) from: Vec3,
    pub(crate) filter: (Vec3, f32),
    pub(crate) weighed: (Vec3, f32),
}

/// Events kept for the logs per match.
#[cfg(test)]
const COVER_EVENTS: usize = 100;

/// Changed hiding spots kept for the logs per match.
const SPOT_EVENTS: usize = 300;

impl CoverTally {
    /// The events not yet drained.
    #[cfg(test)]
    pub(crate) fn drain_events(&self) -> Vec<CoverEvent> {
        std::mem::take(&mut *self.events.lock().unwrap_or_else(|e| e.into_inner()))
    }

    /// The changed hiding spots not yet drained.
    #[cfg(test)]
    pub(crate) fn drain_spot_events(&self) -> Vec<SpotEvent> {
        std::mem::take(&mut *self.spot_events.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

/// A key for [`Tactics::spots_kept`]: full `u32` tag (never truncated to 8 bits), side, and 4 m cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SpotKey {
    tag: u32,
    side: u8,
    cell: [u16; 3],
}

impl std::ops::BitXor<u64> for SpotKey {
    type Output = u64;

    fn bitxor(self, rhs: u64) -> u64 {
        let bits = u64::from(self.tag) << 56
            | u64::from(self.side) << 48
            | u64::from(self.cell[0]) << 32
            | u64::from(self.cell[1]) << 16
            | u64::from(self.cell[2]);
        bits ^ u64::from(self.tag >> 8).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ rhs
    }
}

/// A list of [`Tactics::spots_kept`]: (key, kept until, the spots).
pub(super) type KeptSpots = (SpotKey, u32, Arc<Vec<Vec3>>);

/// Maximum cold [`Tactics::spots_kept`] builds permitted per commander tick.
pub(crate) const SPOTS_KEPT_COLD_CAP_PER_TICK: usize = 4;

/// Scoped RAII guard for [`Tactics::spots_cold_cap_scope`]; restores the previous cap on drop.
pub(crate) struct SpotsColdScope<'a> {
    tactics: &'a Tactics,
    prev: Option<usize>,
}

impl Drop for SpotsColdScope<'_> {
    fn drop(&mut self) {
        *self.tactics.spots_cold_left.lock().unwrap_or_else(|e| e.into_inner()) = self.prev;
    }
}

/// At most this many of the enemy's route points are cast to for one spot's exposure.
pub(super) const EXPOSURE_POINTS: usize = 160;

/// [fix-team D5] One sample of a spot query, as [`Tactics::spots_samples`] judges it.
#[cfg(test)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct SpotSample {
    pub(crate) stage: &'static str,
    /// The floor judged (a stage of a floor).
    pub(crate) at: Option<Vec3>,
    /// A probe with no floor at the anchor's height: the nearest floor's height over the anchor in the probe's column.
    pub(crate) column: Option<f32>,
}

/// What a spot is for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SpotQuery {
    pub(crate) around: Vec3,
    pub(crate) min_m: f32,
    pub(crate) max_m: f32,
    /// The spot must see this point (from crouched eyes).
    pub(crate) sight_to: Option<Vec3>,
    /// The solid `sight_to` lies in (a container's box): a sight line that
    /// ends on it sees it ([`Tactics::sees_body`]).
    pub(crate) sight_body: Option<Shape>,
    /// The spot must be out of this point's sight (no clear line on the bullet mesh): will he see me there, so will he
    /// fire. Ambush spots, the way point of a flank.
    pub(crate) unseen_by: Option<Vec3>,
    /// The spot must be out of the fire of this point: no line a bullet of [`Self::cover`] reaches the spot by
    /// (crates, cars and thin walls are no cover). Hide spots, heal cover.
    pub(crate) out_of_fire_of: Option<Vec3>,
    /// The bullet [`Self::out_of_fire_of`] means (the bot's `Tuning::cover.rule()`); none: every surface is cover.
    pub(crate) cover: Option<CoverRule>,
    /// Prefer spots higher than `around` (by this weight per metre, up to
    /// [`HIGH_CREDIT_M`] of height).
    pub(crate) prefer_high: f32,
    /// Also look at the floors of the storeys above the one the ring is
    /// on, up to this many metres over `around` (0: only the floor the
    /// grid's [`WalkGrid::locate`] finds, which lies at most 2 m above it).
    /// Only with a `sight_to`: a spot up there must see the point.
    pub(crate) up_m: f32,
    /// Also look at the floors of the storeys under the ring's, down to this many metres under `around` (0: none).
    /// Only with a `sight_to`, as `up_m`.
    pub(crate) down_m: f32,
    /// [fix-team D5] A probe with no floor at the anchor's height (the grid's `locate`: 1.5 m under to 2 m over it) takes
    /// its column's floor nearest that height within this many metres over or under it (0: none). The ground round a held
    /// spot is not at the camper's height: of a job flank's samples round 135 real held spots on Rudnya, 51.5 % had no
    /// floor at it and every one of them a floor within 8 m in its column.
    pub(crate) column_m: f32,
    /// The bot's map side: the other side's spawn area is out.
    pub(crate) side: Option<i32>,
    /// Candidates sampled before the rays.
    pub(crate) samples: usize,
    /// Prefer spots the enemy's way does not see from many bearings ([`Exposure`]); none: the order is by height and nearness.
    pub(crate) exposure: Option<Exposure>,
}

impl SpotQuery {
    pub(crate) fn ring(around: Vec3, min_m: f32, max_m: f32) -> Self {
        Self {
            around,
            min_m,
            max_m,
            sight_to: None,
            sight_body: None,
            unseen_by: None,
            out_of_fire_of: None,
            cover: None,
            prefer_high: 0.0,
            up_m: 0.0,
            down_m: 0.0,
            column_m: 0.0,
            side: None,
            samples: 48,
            exposure: None,
        }
    }
}

/// A spot found, with its score (higher is better).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Spot {
    pub(crate) at: Vec3,
    pub(super) node: NodeId,
    pub(super) score: f32,
}

impl Tactics {
    /// Where a body stands to take a battery lying at `at`: `at` itself
    /// when the floor there is one a walk gets to (nearly every battery);
    /// else the walkable floor whose crouched eye is nearest it, within client
    /// battery use reach ([`BATTERY_USE_REACH_M`]) and in a clear line (a battery on a
    /// shelf, taken from the floor beside it, as players do); none if no
    /// floor is so.
    pub fn stand_to_take(&self, at: Vec3) -> Option<Vec3> {
        let grid = &self.world.grid;
        if grid
            .locate(at, LOCATE_M)
            .is_some_and(|node| self.walkable(node))
        {
            return Some(at);
        }
        self.stand_to_take_beside(at, None, |_| true)
    }

    /// Fallback walkable stand beside `at` within client battery reach ([`BATTERY_USE_REACH_M`])
    /// and clear line (`mapdata::objective::battery_reach`), excluding `at`'s own floor node and
    /// sibling cells on the same elevated surface. Used when `at`'s prop-top floor is unreachable
    /// or its access jump is shut in `DeadLinks` / `no_way_lately`.
    pub(crate) fn stand_to_take_alt(&self, at: Vec3, allowed: impl Fn(Vec3) -> bool) -> Option<Vec3> {
        let own = self.world.grid.locate(at, LOCATE_M);
        self.stand_to_take_beside(at, own, allowed)
    }

    fn stand_to_take_beside(
        &self,
        at: Vec3,
        exclude: Option<NodeId>,
        allowed: impl Fn(Vec3) -> bool,
    ) -> Option<Vec3> {
        let grid = &self.world.grid;
        let excluded_pos = exclude.map(|n| grid.position(n));
        let r = BATTERY_USE_REACH_M;
        let mut best: Option<(f32, Vec3)> = None;
        for node in grid.floors_in([at.x - r, at.z - r, at.x + r, at.z + r]) {
            if Some(node) == exclude || !self.walkable(node) {
                continue;
            }
            let feet = grid.position(node);
            // When falling back off an elevated prop top (`exclude`), only accept a strictly lower
            // floor beside the prop, never a sideways cell on the same flat surface.
            if let Some(own) = excluded_pos
                && feet.y >= own.y - 0.25
            {
                continue;
            }
            let eye = still_eye(feet, true);
            let d = (at - eye).length();
            if d <= r && best.is_none_or(|(b, _)| d < b) && allowed(feet) && self.sees(eye, at) {
                best = Some((d, feet));
            }
        }
        best.map(|(_, feet)| feet)
    }

    /// Whether `b` is seen from `a` (points at the eyes).
    pub(crate) fn sees(&self, a: Vec3, b: Vec3) -> bool {
        super::super::rays::visible(&self.world.sight, a, b)
    }

    /// Whether a bullet fired at `b` from `a` (points at the eyes) is a threat to `b`: the danger tests' question,
    /// what [`Self::sees`] is to sight (will he fire at me: ask `sees`; can his bullets reach me: ask this). With a
    /// `cover` rule a surface that lets the bullet through is not cover (the client's rule,
    /// `RayTree::damage_share`): the line is open when the share of the damage that reaches `b` is over the rule's.
    /// Without one, as [`Self::sees`].
    pub(crate) fn shot_reaches(&self, cover: Option<CoverRule>, a: Vec3, b: Vec3) -> bool {
        self.line_of_fire(cover, a, b).open
    }

    /// [`Self::shot_reaches`] with the share of the damage that reaches `b` (1 for a clear line and 0 for a shut one
    /// when there is no rule).
    fn line_of_fire(&self, cover: Option<CoverRule>, a: Vec3, b: Vec3) -> Fire {
        self.fire_line(cover, a, b, false)
    }

    /// [`Self::line_of_fire`] with the flight followed to its end: the share of a shut line is what really reaches
    /// (the plain one gives up as soon as the share is under the rule's, so a shut line's share is only an upper bound).
    pub(super) fn line_of_fire_exact(&self, cover: Option<CoverRule>, a: Vec3, b: Vec3) -> Fire {
        self.fire_line(cover, a, b, true)
    }

    fn fire_line(&self, cover: Option<CoverRule>, a: Vec3, b: Vec3, exact: bool) -> Fire {
        use std::sync::atomic::Ordering::Relaxed;
        let tally = &self.cover_tally;
        let Some(CoverRule { pierce, max_share, .. }) = cover else {
            tally.plain.fetch_add(1, Relaxed);
            let open = self.sees(a, b);
            return Fire { open, share: if open { 1.0 } else { 0.0 } };
        };
        let line = super::super::rays::follow(&self.world.sight, a, b, pierce, if exact { 0.0 } else { max_share });
        let share = line.share.value();
        if line.crossed > 0 && share > 0.0 {
            tally.walled.fetch_add(1, Relaxed);
            tally.walled_share_milli.fetch_add((share * 1000.0).round() as u64, Relaxed);
        }
        if share > max_share {
            // Open. Through cover where the solid mesh has a wall: the lines the pierce opens.
            // `cover_tally` is only read in test/bench builds; skip the extra BVH raycast in production,
            // and short-circuit when `line.crossed > 0` (which already implies `!self.sees(a, b)`).
            #[cfg(test)]
            if line.crossed == 0 && self.sees(a, b) {
                tally.open_clear.fetch_add(1, Relaxed);
            } else {
                tally.open_through.fetch_add(1, Relaxed);
                tally.events_seen.fetch_add(1, Relaxed);
                // The first events of the match only (the count above has them all): a log is read by its notes.
                if tally.events_kept.load(Relaxed) < COVER_EVENTS as u64 {
                    tally.events_kept.fetch_add(1, Relaxed);
                    let mut events = tally.events.lock().unwrap_or_else(|e| e.into_inner());
                    events.push(CoverEvent { from: a, to: b, share, crossed: line.crossed });
                }
            }
            Fire { open: true, share }
        } else {
            if share > 0.0 {
                tally.shut_partial.fetch_add(1, Relaxed);
            } else {
                tally.shut_stopped.fetch_add(1, Relaxed);
            }
            Fire { open: false, share }
        }
    }

    /// Whether `b`, a point inside `body` (a solid of the sight tree, such
    /// as a container's box), shows from `a`: the ray toward it hits
    /// nothing, or first hits `body` itself. [`Self::sees`] never sees a
    /// point inside a solid: the box's own faces block the ray.
    pub(crate) fn sees_body(&self, a: Vec3, b: Vec3, body: &Shape) -> bool {
        let d = b - a;
        let length = d.length();
        if !length.is_finite() {
            return false;
        }
        if length <= 0.02 {
            return true;
        }
        let dir = d * (1.0 / length);
        super::super::rays::ray_cast(&self.world.sight, a, dir, length - 0.01)
            .is_none_or(|t| body.distance(a + dir * t) <= BODY_HIT_M)
    }

    /// The use box of the map's container used at `at` (its
    /// [`mapdata::Container::use_point`], as the view has it), if the map
    /// has one: the container's solid body for [`Self::sees_body`].
    pub(crate) fn container_body(&self, at: Vec3) -> Option<Shape> {
        self.world
            .map
            .containers
            .iter()
            .find(|c| (c.use_point() - at).length() < 0.5)
            .and_then(|c| c.use_shapes.first().copied())
    }

    /// Why [`Self::spots`] gives nothing for `query` (the bench's class; its own `rng`): the stage that lost the most
    /// of its samples. A probe with no floor near the anchor's height is split by whether a floor lies under or over
    /// it within 30 m (`floor_off_height`) or none at all (`no_floor`).
    #[cfg(test)]
    pub(crate) fn spots_why(&self, query: &SpotQuery, time: u32, rng: &mut Rng) -> &'static str {
        super::super::threat::most_failed(&self.spots_stages(query, time, rng))
    }

    /// [`Self::spots_why`]'s stage of each sample (a probe with no floor: one; a probe with floors: one a floor), in
    /// the query's order: the first test of [`Self::spots`] that left it out, `other_filter` for one that passed them all.
    #[cfg(test)]
    fn spots_stages(&self, query: &SpotQuery, time: u32, rng: &mut Rng) -> Vec<&'static str> {
        self.spots_samples(query, time, rng).into_iter().map(|s| s.stage).collect()
    }

    /// [fix-team D5] [`Self::spots_stages`] with each sample's floor (a stage of a floor) or, for a probe with no floor at the
    /// anchor's height, the height over the anchor of the nearest floor in the probe's column (1 m round it; none: no floor
    /// there at any height).
    #[cfg(test)]
    pub(crate) fn spots_samples(&self, query: &SpotQuery, time: u32, rng: &mut Rng) -> Vec<SpotSample> {
        let grid = &self.world.grid;
        let past_fixed = self.past_fixed_regions();
        let mut fails: Vec<SpotSample> = Vec::new();
        let mut by_walk: Option<Arc<WalkUp>> = None;
        for _ in 0..query.samples {
            let angle = rng.range(0.0, std::f32::consts::TAU);
            let r = rng.range(query.min_m, query.max_m);
            let probe = Vec3::new(query.around.x + r * angle.cos(), query.around.y, query.around.z + r * angle.sin());
            let mut nodes: Vec<NodeId> = grid.locate(Vec3::new(probe.x, probe.y + 1.0, probe.z), 2.0).into_iter().collect();
            if query.up_m > 0.0 && query.sight_to.is_some() {
                self.storeys_over(probe, query.up_m, &mut nodes);
            }
            if query.down_m > 0.0 && query.sight_to.is_some() {
                self.storeys_under(probe, query.down_m, &mut nodes);
            }
            if nodes.is_empty() {
                nodes.extend(self.column_floor(probe, query.column_m));
            }
            if nodes.is_empty() {
                let off = grid.locate(Vec3::new(probe.x, probe.y + 1.0, probe.z), 30.0).is_some();
                let column = grid
                    .floors_in([probe.x - 1.0, probe.z - 1.0, probe.x + 1.0, probe.z + 1.0])
                    .map(|n| grid.position(n).y - probe.y)
                    .min_by(|a, b| a.abs().total_cmp(&b.abs()));
                fails.push(SpotSample { stage: if off { "floor_off_height" } else { "no_floor" }, at: None, column });
                continue;
            }
            for node in nodes {
                let at = grid.position(node);
                let d = at.distance_xz(query.around);
                let region = self.base.regions.of(node) as usize;
                let past_fixed_ok = past_fixed
                    .get(region / 64)
                    .is_some_and(|bits| bits >> (region % 64) & 1 == 1);
                let stage = if d < query.min_m || d > query.max_m {
                    "off_ring"
                } else if !self.walkable(node) {
                    "not_walkable"
                } else if grid.in_pocket(node) {
                    "in_pocket"
                } else if !past_fixed_ok {
                    "dry_island"
                } else if self.near_lethal_zone(node) {
                    "near_lethal_zone"
                } else if !self.allowed(node, time, query.side, false) {
                    "not_allowed"
                } else if at.y > query.around.y + STOREY_FROM_M
                    && !self.walk_up_has(
                        by_walk.get_or_insert_with(|| self.walk_up_set(self.walk_up_anchor(query), query.max_m + WALK_UP_MARGIN_M)),
                        node,
                    )
                {
                    "storey_no_walk"
                } else if query.sight_to.is_some_and(|t| !self.sees(still_eye(at, true), t + Vec3::new(0.0, 1.0, 0.0))) {
                    "no_sight"
                } else {
                    "other_filter"
                };
                fails.push(SpotSample { stage, at: Some(at), column: None });
            }
        }
        fails
    }

    /// The best spots for `query`, best first, at most `n`.
    pub(crate) fn spots(&self, query: &SpotQuery, time: u32, n: usize, rng: &mut Rng) -> Vec<Spot> {
        #[cfg(test)]
        super::super::bench_work::add(super::super::bench_work::Work::Spots, 1);
        let grid = &self.world.grid;
        let past_fixed = self.past_fixed_regions();
        let mut found: Vec<Spot> = Vec::new();
        for _ in 0..query.samples {
            let angle = rng.range(0.0, std::f32::consts::TAU);
            let r = rng.range(query.min_m, query.max_m);
            let probe = Vec3::new(
                query.around.x + r * angle.cos(),
                query.around.y,
                query.around.z + r * angle.sin(),
            );
            // The floor the grid finds near the probe, and with `up_m` the
            // floors of the storeys over it.
            let mut nodes: Vec<NodeId> = grid
                .locate(Vec3::new(probe.x, probe.y + 1.0, probe.z), 2.0)
                .into_iter()
                .collect();
            if query.up_m > 0.0 && query.sight_to.is_some() {
                self.storeys_over(probe, query.up_m, &mut nodes);
            }
            if query.down_m > 0.0 && query.sight_to.is_some() {
                self.storeys_under(probe, query.down_m, &mut nodes);
            }
            if nodes.is_empty() {
                nodes.extend(self.column_floor(probe, query.column_m));
            }
            for node in nodes {
                let at = grid.position(node);
                let d = at.distance_xz(query.around);
                let region = self.base.regions.of(node) as usize;
                let past_fixed_ok = past_fixed
                    .get(region / 64)
                    .is_some_and(|bits| bits >> (region % 64) & 1 == 1);
                if d < query.min_m
                    || d > query.max_m
                    || !self.walkable(node)
                    || grid.in_pocket(node)
                    || !past_fixed_ok
                    || self.near_lethal_zone(node)
                    || !self.allowed(node, time, query.side, false)
                {
                    continue;
                }
                if found.iter().any(|spot| spot.node == node) {
                    continue;
                }
                let rise = (at.y - query.around.y).min(HIGH_CREDIT_M);
                let score = query.prefer_high * rise - d * 0.01;
                found.push(Spot { at, node, score });
            }
        }
        found.sort_by(|a, b| b.score.total_cmp(&a.score));
        // Rays lazily, from the best down.
        let mut out = Vec::new();
        let mut by_walk: Option<Arc<WalkUp>> = None;
        // A hiding spot is weighed by the share of his bullet that reaches it, not only filtered: every candidate is
        // tried, the first to pass in the base order is what the filter alone gives.
        let mut shares: Vec<f32> = Vec::new();
        let cost = query.cover.filter(|_| query.out_of_fire_of.is_some()).map(|rule| rule.spot_cost);
        // The enemy's route points the exposure is cast to, when the query asks for it and the map has them.
        let approach: Option<Arc<Vec<Vec3>>> = if query.exposure.is_some() {
            let pts = self.exposure_approach_arc(query.side);
            (!pts.is_empty()).then_some(pts)
        } else {
            None
        };
        let weighing = query.exposure.filter(|_| approach.is_some());
        // The bearings of each spot in `out`, when weighed.
        let mut seen_from: Vec<u8> = Vec::new();
        for mut spot in found {
            if out.len() >= n && cost.is_none() && weighing.is_none() {
                break;
            }
            let eye = still_eye(spot.at, true);
            if let Some(target) = query.sight_to {
                let target = target + Vec3::new(0.0, 1.0, 0.0);
                let seen = match &query.sight_body {
                    Some(body) => self.sees_body(eye, target, body),
                    None => self.sees(eye, target),
                };
                if !seen {
                    continue;
                }
            }
            if let Some(from) = query.unseen_by
                && self.sees(still_eye(from, false), still_eye(spot.at, false))
            {
                continue;
            }
            // A spot on a storey over the anchor is one a walk up gets to (stairs,
            // a ramp), not one only a jump chain does ([`Self::walk_up_has`]).
            // [CPU] Asked after the sight rays above, which are pure tests as this
            // one is (a spot passes all or is left out, in any order): the walk-up
            // set (a search of up to 40,000 floors, 2.2 ms) is made only when a
            // storey spot is in sight. Most are not: 62 % of the sets made before
            // were never needed on Chemical Plant's batteries, 27 % on Mamayev
            // Kurgan's deathmatch (the gate bench of 2026-11-23, batt m2 s2 and
            // tdm m6 s1). Before the line of fire below, whose tallies count only
            // the spots that pass.
            if spot.at.y > query.around.y + STOREY_FROM_M
                && !self.walk_up_has(
                    by_walk.get_or_insert_with(|| self.walk_up_set(self.walk_up_anchor(query), query.max_m + WALK_UP_MARGIN_M)),
                    spot.node,
                )
            {
                continue;
            }
            if let Some(from) = query.out_of_fire_of {
                let (from, to) = (still_eye(from, false), still_eye(spot.at, false));
                match cost {
                    Some(cost) => {
                        let fire = self.line_of_fire_exact(query.cover, from, to);
                        if fire.open {
                            continue;
                        }
                        spot.score -= cost.get() * fire.share;
                        shares.push(fire.share);
                    }
                    None if self.shot_reaches(query.cover, from, to) => continue,
                    None => {}
                }
            }
            if let (Some(exposure), Some(approach)) = (&weighing, &approach) {
                let bearings = self.spot_exposure_for_node(spot.node, spot.at, query.around, query.side, approach, exposure);
                spot.score -= exposure.weight.get() * f32::from(bearings);
                seen_from.push(bearings);
            }
            out.push(spot);
        }
        if weighing.is_some() && cost.is_none() && !out.is_empty() {
            use std::sync::atomic::Ordering::Relaxed;
            // `seen_from[i]` is `out[i]`'s; `out[0]` is what height and nearness alone give first.
            let mut ranked: Vec<(Spot, u8)> = out.into_iter().zip(seen_from).collect();
            let first = ranked[0];
            ranked.sort_by(|a, b| b.0.score.total_cmp(&a.0.score));
            let tally = &self.cover_tally;
            tally.exposure_lists.fetch_add(1, Relaxed);
            tally.exposure_changed.fetch_add(u64::from(ranked[0].0.node != first.0.node), Relaxed);
            tally.exposure_other_filter.fetch_add(u64::from(first.1), Relaxed);
            tally.exposure_other_weighed.fetch_add(u64::from(ranked[0].1), Relaxed);
            ranked.truncate(n);
            out = ranked.into_iter().map(|(spot, _)| spot).collect();
        }
        if cost.is_some() && !out.is_empty() {
            use std::sync::atomic::Ordering::Relaxed;
            // `shares[i]` is `out[i]`'s; the filter alone gives out[0]. Best first by the weighed score.
            let tally = &self.cover_tally;
            let mut ranked: Vec<(Spot, f32)> = out.into_iter().zip(shares).collect();
            let filter_first = ranked[0];
            ranked.sort_by(|a, b| b.0.score.total_cmp(&a.0.score));
            tally.spot_weighed.fetch_add(1, Relaxed);
            if ranked[0].0.node != filter_first.0.node
                && tally.spot_changed.fetch_add(1, Relaxed) < SPOT_EVENTS as u64
                && let Some(from) = query.out_of_fire_of
            {
                let mut events = tally.spot_events.lock().unwrap_or_else(|e| e.into_inner());
                events.push(SpotEvent {
                    around: query.around,
                    from,
                    filter: (filter_first.0.at, filter_first.1),
                    weighed: (ranked[0].0.at, ranked[0].1),
                });
            }
            tally.spot_share_filter_milli.fetch_add((filter_first.1 * 1000.0) as u64, Relaxed);
            tally.spot_share_weighed_milli.fetch_add((ranked[0].1 * 1000.0) as u64, Relaxed);
            ranked.truncate(n);
            out = ranked.into_iter().map(|(spot, _)| spot).collect();
        }
        out
    }

    /// Fingerprint of `self.routes` so [`ExposureCache`] automatically invalidates if routes are replaced or mutated.
    fn routes_fingerprint(&self) -> (usize, usize, u64) {
        let mut total = 0usize;
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        let mix = |h: &mut u64, v: u64| {
            *h ^= v;
            *h = h.wrapping_mul(0x0100_0000_01b3);
        };
        for r in &self.routes {
            total += r.points.len();
            mix(&mut hash, r.team as u64);
            mix(&mut hash, r.points.len() as u64);
            if let Some(first) = r.points.first() {
                mix(&mut hash, u64::from(first.x.to_bits()) << 32 | u64::from(first.z.to_bits()));
            }
            if let Some(last) = r.points.last() {
                mix(&mut hash, u64::from(last.x.to_bits()) << 32 | u64::from(last.z.to_bits()));
            }
        }
        (self.routes.len(), total, hash)
    }

    /// [A195] Cached enemy route points used for [`Self::spot_exposure`], for a bot on `side`.
    pub(super) fn exposure_approach_arc(&self, side: Option<i32>) -> Arc<Vec<Vec3>> {
        let Some(side) = side else {
            return Arc::new(Vec::new());
        };
        let fp = self.routes_fingerprint();
        let mut cache = self.exposure_cache.lock().unwrap_or_else(|e| e.into_inner());
        if cache.routes_fp != fp {
            cache.routes_fp = fp;
            cache.approaches.clear();
            cache.masks.clear();
        }
        if let Some((_, pts)) = cache.approaches.iter().find(|(s, _)| *s == side) {
            return pts.clone();
        }
        let enemy = self.world.map.spawns.iter().map(|s| s.team).find(|team| *team != side);
        let pts = Arc::new(enemy.map_or_else(Vec::new, |enemy| {
            self.routes_of(enemy).flat_map(|r| r.points.iter().copied()).collect()
        }));
        cache.approaches.push((side, pts.clone()));
        pts
    }

    /// [A195] Enemy route points used for [`Self::spot_exposure`], for a bot on `side`.
    #[cfg(test)]
    #[allow(dead_code)]
    fn exposure_approach(&self, side: Option<i32>) -> Vec<Vec3> {
        self.exposure_approach_arc(side).as_ref().clone()
    }

    /// 12-bit mask of 30-degree sectors strictly outside `anchor_deg` of the bearing from `spot` to `anchor`.
    fn exposure_want_mask(spot: Vec3, anchor: Vec3, anchor_deg: f32) -> u16 {
        const SECTORS: usize = 12;
        let anchor_deg_bearing = (anchor.z - spot.z).atan2(anchor.x - spot.x).to_degrees().rem_euclid(360.0);
        let mut want: u16 = 0;
        for i in 0..SECTORS {
            let centre = (i as f32 + 0.5) * (360.0 / SECTORS as f32);
            let off = (centre - anchor_deg_bearing).rem_euclid(360.0);
            if off.min(360.0 - off) > anchor_deg {
                want |= 1u16 << i;
            }
        }
        want
    }

    /// Evaluates which sectors in `want` (12-bit mask) have at least one visible `approach` point in `[near_m, far_m]`.
    fn spot_exposure_sector_mask(&self, spot: Vec3, approach: &[Vec3], exposure: &Exposure, want: u16) -> u16 {
        const SECTORS: usize = 12;
        if want == 0 {
            return 0;
        }
        let in_range = |p: &&Vec3| (exposure.near_m..=exposure.far_m).contains(&p.distance_xz(spot));
        let count = approach.iter().filter(in_range).count();
        if count == 0 {
            return 0;
        }
        let stride = count.div_ceil(EXPOSURE_POINTS).max(1);
        let eye = still_eye(spot, true);
        let mut seen: u16 = 0;
        for p in approach.iter().filter(in_range).step_by(stride) {
            let angle = (p.z - spot.z).atan2(p.x - spot.x).to_degrees().rem_euclid(360.0);
            let bit = 1u16 << ((angle / (360.0 / SECTORS as f32)) as usize).min(SECTORS - 1);
            if (want & bit) == 0 || (seen & bit) != 0 {
                continue;
            }
            if self.sees(eye, still_eye(*p, false)) {
                seen |= bit;
                if seen == want {
                    break;
                }
            }
        }
        seen
    }

    /// Cached, bit-exact [`Self::spot_exposure`] for a grid floor `node` whose position is `spot`, using the
    /// per-match 12-bit sector mask cache keyed on `(node, side, near_m, far_m)`.
    pub(super) fn spot_exposure_for_node(
        &self,
        node: NodeId,
        spot: Vec3,
        anchor: Vec3,
        side: Option<i32>,
        approach: &[Vec3],
        exposure: &Exposure,
    ) -> u8 {
        let want = Self::exposure_want_mask(spot, anchor, exposure.anchor_deg);
        if want == 0 {
            return 0;
        }
        let Some(side) = side else {
            return self.spot_exposure_sector_mask(spot, approach, exposure, want).count_ones() as u8;
        };
        let key = (node, side, exposure.near_m.to_bits(), exposure.far_m.to_bits());
        {
            let cache = self.exposure_cache.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(&all_seen) = cache.masks.get(&key) {
                return (all_seen & want).count_ones() as u8;
            }
        }
        const ALL_SECTORS: u16 = (1u16 << 12) - 1;
        let all_seen = self.spot_exposure_sector_mask(spot, approach, exposure, ALL_SECTORS);
        let mut cache = self.exposure_cache.lock().unwrap_or_else(|e| e.into_inner());
        if cache.masks.len() >= SPOT_EXPOSURE_CACHE_MAX {
            cache.masks.clear();
        }
        cache.masks.insert(key, all_seen);
        (all_seen & want).count_ones() as u8
    }

    /// [A195] The sectors (30 degrees) of `approach` seen from `spot`, not counting those within `exposure.anchor_deg` of the
    /// bearing to `anchor`: a clear line from the spot's crouched eye to the standing eye of a point `near_m` to `far_m` off.
    /// At most [`EXPOSURE_POINTS`] points are cast to (every k-th of those in range).
    #[cfg(test)]
    pub(super) fn spot_exposure(&self, spot: Vec3, anchor: Vec3, approach: &[Vec3], exposure: &Exposure) -> u8 {
        let want = Self::exposure_want_mask(spot, anchor, exposure.anchor_deg);
        self.spot_exposure_sector_mask(spot, approach, exposure, want).count_ones() as u8
    }

    /// Limits cold [`Self::spots_kept`] builds to `max_builds` while the returned guard lives.
    /// Cache hits do not consume budget; cold keys beyond the cap return an uncached empty list.
    pub(crate) fn spots_cold_cap_scope(&self, max_builds: usize) -> SpotsColdScope<'_> {
        let prev = self
            .spots_cold_left
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .replace(max_builds);
        SpotsColdScope { tactics: self, prev }
    }

    fn take_cold_spots_budget(&self) -> bool {
        let mut left = self.spots_cold_left.lock().unwrap_or_else(|e| e.into_inner());
        match left.as_mut() {
            None => true,
            Some(0) => false,
            Some(n) => {
                *n -= 1;
                true
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn spot_lists_len(&self) -> usize {
        self.spot_lists.lock().unwrap_or_else(|e| e.into_inner()).len()
    }

    /// The spots `find` gives for `key`, made once and kept for at least `keep_ms` (deterministically
    /// staggered up to `+50%` per key so entries created on the first poll do not all expire in lockstep
    /// on the same boundary) for every bot that asks: a play that offers itself only
    /// where it has a spot (HoldExit, Crossfire) looks at each poll, and
    /// [`Self::spots`]'s sight rays are too dear for that.
    pub(crate) fn spots_kept(
        &self,
        key: SpotKey,
        now: u32,
        keep_ms: u32,
        find: impl FnOnce() -> Vec<Vec3>,
    ) -> Arc<Vec<Vec3>> {
        self.spots_kept_inner(key, now, keep_ms, true, find)
    }

    /// As [`Self::spots_kept`], but exempt from the per-commander-tick cold cap (for callers that
    /// already bound themselves to at most one call per tick, e.g. `breach::plan`, where returning
    /// an empty list would be misread as `NoCover`).
    pub(crate) fn spots_kept_uncapped(
        &self,
        key: SpotKey,
        now: u32,
        keep_ms: u32,
        find: impl FnOnce() -> Vec<Vec3>,
    ) -> Arc<Vec<Vec3>> {
        self.spots_kept_inner(key, now, keep_ms, false, find)
    }

    fn spots_kept_inner(
        &self,
        key: SpotKey,
        now: u32,
        keep_ms: u32,
        respect_cap: bool,
        find: impl FnOnce() -> Vec<Vec3>,
    ) -> Arc<Vec<Vec3>> {
        {
            let mut lists = self.spot_lists.lock().unwrap_or_else(|e| e.into_inner());
            lists.retain(|&(_, until, _)| now < until);
            if let Some((_, _, spots)) = lists.iter().find(|(k, ..)| *k == key) {
                return spots.clone();
            }
        }
        if respect_cap && !self.take_cold_spots_budget() {
            return Arc::default();
        }
        let spots = Arc::new(find());
        let ttl = spots_keep_staggered(key, keep_ms);
        let mut lists = self.spot_lists.lock().unwrap_or_else(|e| e.into_inner());
        lists.push((key, now.saturating_add(ttl), spots.clone()));
        spots
    }

    /// A key for [`Self::spots_kept`]: the play's full `u32` `tag`, the side and the
    /// point the spots are round, to `KEY_GRID_M`.
    pub(crate) fn spot_key(tag: u32, side: Option<i32>, around: Vec3) -> SpotKey {
        const KEY_GRID_M: f32 = 4.0;
        let cell = |v: f32| (v / KEY_GRID_M).round() as i32 as u16;
        SpotKey {
            tag,
            side: side.map_or(0xff, |s| s as u8),
            cell: [cell(around.x), cell(around.y), cell(around.z)],
        }
    }
}

/// Deterministic per-key TTL in `[keep_ms, keep_ms + keep_ms / 2]` so entries created on the same
/// commander tick spread their expiry across subsequent ticks instead of expiring in lockstep.
pub(super) fn spots_keep_staggered(key: SpotKey, keep_ms: u32) -> u32 {
    let extra_max = keep_ms / 2;
    if extra_max == 0 {
        return keep_ms;
    }
    let mut z = (key ^ 0x9e37_79b9_7f4a_7c15).wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^= z >> 31;
    keep_ms.saturating_add((z % (u64::from(extra_max) + 1)) as u32)
}
