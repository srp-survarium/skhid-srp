//! A route's corners kept where the body's capsule fits (A191b, `think.wall_clear_corners`).
//!
//! The grid keeps its floors 0.3175 m from a wall, the capsule is 0.38 m in radius and the controller holds it 0.41 m off
//! (`WalkGrid::wall_clearance`), so a waypoint on a floor in between is a place the body cannot stand, and a leg pulled past a
//! wall's corner passes it at the grid's distance. After the pull (the wall analogue of the lip rule of `pull_straight`):
//!
//! 1. a corner whose floor is under [`WALL_HOLD_M`] from a wall moves to the floor within [`NUDGE_M`] that is furthest from
//!    one (up to the hold), where both its legs stay straight walks;
//! 2. a leg whose floors dip under [`CAPSULE_FIT_M`] gets a corner at the floor with room (the hold or more) nearest to the
//!    dip, within [`ALTERNATIVE_M`], when both new legs stay straight and are clearer than the leg was (the funnel's portals
//!    inset by the radius, done after the pull).
//!
//! Corners of a jump, a drop, a low floor, an edge floor (a lip, near a fall), a door gate or any point the route's records are
//! keyed by stay where they are; a leg of those is left as it is. So does a jump's or a drop's run-up: the corner before its
//! take-off and the leg into it (the press is aimed along that line; a turned run-up made Rudnya's 0.94 m step jump fail). A grid without the clearance table changes nothing.

use super::{DROP_LINK_MIN_M, NodeId, Route, Vec3, WalkGrid, Waypoint, straight};

/// The distance to a wall the controller holds a body at, and the radius of the capsule: the clearances of [`WalkGrid::wall_clearance`].
pub const WALL_HOLD_M: f32 = 0.41;
pub const CAPSULE_FIT_M: f32 = 0.38;
/// How far a corner moves at most, m.
const NUDGE_M: f32 = 0.5;
/// How far from the dip of a leg its new corner may be, m.
const ALTERNATIVE_M: f32 = 0.6;
/// The step a leg is looked at in, m, and the shortest leg looked at.
const LEG_STEP_M: f32 = 0.125;
const LEG_MIN_M: f32 = 1.0;
/// Floors tried for a straight pair of legs, nearest the best first.
const TRIES: usize = 6;
/// A move or a corner is made for this much more clearance or more, m.
const GAIN_M: f32 = 0.02;
/// A floor this far in height from a point is not the point's floor, m.
const SAME_FLOOR_M: f32 = 0.3;

/// What the pass does, in counts, for the bench (a process-wide tally, as `below_walk`).
#[cfg(test)]
pub mod counts {
    use std::sync::atomic::{AtomicU64, Ordering};

    #[derive(Clone, Copy)]
    pub enum Count {
        /// Routes the pass looked at.
        Routes,
        /// Corners under the hold; of them moved, and kept (no floor with more room and straight legs).
        CornersLow,
        CornersMoved,
        CornersKept,
        /// Legs dipping under the radius; of them given a corner, and kept (no floor with room, or no clearer legs).
        LegsDipping,
        LegsCorner,
        LegsKept,
        /// Metres the routes got longer by, in millimetres.
        AddedMm,
        /// The time the pass took, in microseconds.
        Micros,
        /// [fix-lip] The records of the routes it changed, carried into the new route: walk-offs, risers, crouched climbs.
        WalkOffs,
        Risers,
        CrouchClimbs,
    }
    pub const NAMES: [&str; 12] = [
        "routes",
        "corners_low",
        "corners_moved",
        "corners_kept",
        "legs_dipping",
        "legs_corner",
        "legs_kept",
        "added_mm",
        "micros",
        "walk_offs",
        "risers",
        "crouch_climbs",
    ];
    static COUNTS: [AtomicU64; 12] = [const { AtomicU64::new(0) }; 12];

    pub fn add(count: Count, n: u64) {
        COUNTS[count as usize].fetch_add(n, Ordering::Relaxed);
    }

    /// The time from here to its drop, on [`Count::Micros`]; `None` for a pass that has nothing to look at.
    pub(super) struct Spent(Option<std::time::Instant>);

    impl Spent {
        pub(super) fn of(counted: bool) -> Self {
            Self(counted.then(std::time::Instant::now))
        }
    }

    impl Drop for Spent {
        fn drop(&mut self) {
            if let Some(started) = self.0 {
                add(Count::Micros, started.elapsed().as_micros() as u64);
            }
        }
    }

    pub fn counts() -> Vec<u64> {
        COUNTS.iter().map(|c| c.load(Ordering::Relaxed)).collect()
    }

    /// Where a corner or a dipping leg was kept as it was (no floor with room), in half metres, each place once, for the
    /// bench's tally to print with the stuck notes of the same run.
    static KEPT: std::sync::Mutex<Vec<(bool, [i32; 3])>> = std::sync::Mutex::new(Vec::new());

    pub fn kept(leg: bool, at: super::Vec3) {
        let key = (leg, [(at.x * 2.0).round() as i32, (at.y * 2.0).round() as i32, (at.z * 2.0).round() as i32]);
        let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
        if kept.len() < 4000 && !kept.contains(&key) {
            kept.push(key);
        }
    }

    pub fn take_kept() -> Vec<(bool, [i32; 3])> {
        std::mem::take(&mut *KEPT.lock().unwrap_or_else(|e| e.into_inner()))
    }
}
#[cfg(test)]
use counts::{Count, add};

fn edge(grid: &WalkGrid, node: NodeId) -> bool {
    grid.is_lip(node) || grid.near_fall(node) || grid.near_lip(node)
}

/// The least clearance of the floors under the straight line from `a` to `b`, sampled every [`LEG_STEP_M`], and where.
fn least_clearance(grid: &WalkGrid, a: Vec3, b: Vec3) -> Option<(f32, Vec3)> {
    let length = a.distance_xz(b);
    let steps = ((length / LEG_STEP_M).ceil() as usize).max(1);
    let mut least: Option<(f32, Vec3)> = None;
    for k in 0..=steps {
        let t = k as f32 / steps as f32;
        let p = Vec3::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, a.z + (b.z - a.z) * t);
        let Some(node) = grid.locate(p, SAME_FLOOR_M) else { continue };
        let Some(c) = grid.wall_clearance(node) else { continue };
        if least.is_none_or(|(l, _)| c < l) {
            least = Some((c, p));
        }
    }
    least
}

impl Route {
    /// Whether `at` is a point something of the route is keyed by (a gate, a jump's landing, a drop's).
    fn keyed(&self, at: Vec3) -> bool {
        self.gates.contains(&at)
            || self.ledge_tops.iter().any(|(p, _)| *p == at)
            || self.ledge_leads.iter().any(|(p, ..)| *p == at)
            || self.sprint_drops.iter().any(|(p, _)| *p == at)
            || self.walk_offs.iter().any(|w| w.take_off == at || w.landing == at)
            || self.risers.iter().any(|r| r.take_off == at || r.top == at)
            || self.crouch_climbs.iter().any(|&(take_off, top)| take_off == at || top == at)
    }

    /// Whether the leg into point `k` is a plain walk (no jump, no low floor, no drop).
    /// [walk lane] Whether `at` is a point of a lane walk ([`Route::lane_walks`]): the foot's centre the side step leaves from,
    /// or the side line's start or end. The line is the walk check's own: no corner moves off it and no leg of it gets one.
    fn lane_point(&self, grid: &WalkGrid, at: Vec3) -> bool {
        self.lane_walks.iter().any(|&(foot, top, lane)| {
            let (start, end) = lane.line(grid.position(foot), grid.position(top));
            at == grid.position(foot) || at == start || at == end
        })
    }

    fn walked_into(&self, k: usize) -> bool {
        let (a, b) = (self.points[k - 1], self.points[k]);
        b.jump.is_none() && !b.low && b.at.y - a.at.y > -DROP_LINK_MIN_M
    }
    /// Whether point `k` is where a jump or a drop leaves from: the leg into it is the run-up, whose line the press is
    /// aimed along.
    fn takes_off(&self, k: usize) -> bool {
        self.points.get(k + 1).is_some_and(|q| q.jump.is_some() || q.at.y - self.points[k].at.y <= -DROP_LINK_MIN_M)
    }

    /// This route with its corners kept where the capsule fits (module documentation). A grid with no clearance table, or a
    /// route of fewer than two points, comes back as it is.
    pub fn wall_cleared(self, grid: &WalkGrid) -> Self {
        #[cfg(test)]
        let _spent = counts::Spent::of(grid.has_wall_clearance() && self.points.len() >= 2);
        self.wall_cleared_inner(grid)
    }

    fn wall_cleared_inner(self, grid: &WalkGrid) -> Self {
        let n = self.points.len();
        if n < 2 || !grid.has_wall_clearance() {
            return self;
        }
        bench!(add(Count::Routes, 1));
        let mut points = self.points.clone();
        // 1. The corners.
        for k in 1..n - 1 {
            let p = points[k];
            if !self.walked_into(k)
                || !self.walked_into(k + 1)
                || self.takes_off(k + 1)
                || self.keyed(p.at)
                || self.lane_point(grid, p.at)
                || edge(grid, p.node)
            {
                continue;
            }
            let Some(here) = grid.wall_clearance(p.node) else { continue };
            if here >= WALL_HOLD_M {
                continue;
            }
            bench!(add(Count::CornersLow, 1));
            let mut candidates: Vec<(f32, f32, NodeId)> = grid
                .floors_in([p.at.x - NUDGE_M, p.at.z - NUDGE_M, p.at.x + NUDGE_M, p.at.z + NUDGE_M])
                .filter_map(|c| {
                    let at = grid.position(c);
                    let room = grid.wall_clearance(c)?.min(WALL_HOLD_M);
                    (at.distance_xz(p.at) <= NUDGE_M
                        && (at.y - p.at.y).abs() <= SAME_FLOOR_M
                        && room >= here.min(WALL_HOLD_M) + GAIN_M
                        && grid.can_stand(c)
                        && !edge(grid, c))
                    .then_some((room, at.distance_xz(p.at), c))
                })
                .collect();
            // Most room first, then the nearest.
            candidates.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.total_cmp(&b.1)).then(a.2.cmp(&b.2)));
            let (before, after) = (points[k - 1].node, points[k + 1].node);
            let chosen = candidates.iter().take(TRIES).find(|&&(_, _, c)| straight(grid, before, c) && straight(grid, c, after));
            match chosen {
                Some(&(_, _, c)) => {
                    points[k] = Waypoint { at: grid.position(c), node: c, ..p };
                    bench!(add(Count::CornersMoved, 1));
                }
                None => {
                    bench!(add(Count::CornersKept, 1));
                    bench!(counts::kept(false, p.at));
                }
            }
        }
        // 2. The legs: a corner put in the one that dips.
        let mut corner: Vec<Option<Waypoint>> = vec![None; n];
        for k in 1..n {
            let (a, b) = (points[k - 1], points[k]);
            if !self.walked_into(k)
                || self.takes_off(k)
                || a.at.distance_xz(b.at) < LEG_MIN_M
                || self.gates.contains(&a.at) && self.gates.contains(&b.at)
                || self.lane_point(grid, a.at) && self.lane_point(grid, b.at)
            {
                continue;
            }
            let Some((dip, at)) = least_clearance(grid, a.at, b.at) else { continue };
            if dip >= CAPSULE_FIT_M {
                continue;
            }
            bench!(add(Count::LegsDipping, 1));
            let mut candidates: Vec<(f32, NodeId)> = grid
                .floors_in([at.x - ALTERNATIVE_M, at.z - ALTERNATIVE_M, at.x + ALTERNATIVE_M, at.z + ALTERNATIVE_M])
                .filter_map(|c| {
                    let p = grid.position(c);
                    (p.distance_xz(at) <= ALTERNATIVE_M
                        && (p.y - at.y).abs() <= SAME_FLOOR_M
                        && grid.wall_clearance(c)? >= WALL_HOLD_M
                        && grid.can_stand(c)
                        && !edge(grid, c))
                    .then_some((p.distance_xz(at), c))
                })
                .collect();
            candidates.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            let clearer = |c: NodeId| {
                let p = grid.position(c);
                let (one, two) = (least_clearance(grid, a.at, p), least_clearance(grid, p, b.at));
                matches!((one, two), (Some((x, _)), Some((y, _))) if x.min(y) >= dip + GAIN_M)
            };
            let chosen = candidates
                .iter()
                .take(TRIES)
                .find(|&&(_, c)| straight(grid, a.node, c) && straight(grid, c, b.node) && clearer(c));
            match chosen {
                Some(&(_, c)) => {
                    corner[k] = Some(Waypoint { at: grid.position(c), node: c, jump: None, low: false });
                    bench!(add(Count::LegsCorner, 1));
                }
                None => {
                    bench!(add(Count::LegsKept, 1));
                    bench!(counts::kept(true, at));
                }
            }
        }
        if points.iter().zip(&self.points).all(|(a, b)| a.at == b.at) && corner.iter().all(Option::is_none) {
            return self;
        }
        let mut with_corners: Vec<Waypoint> = Vec::with_capacity(n + 2);
        let mut new_at = Vec::with_capacity(n);
        let mut total = 0.0f32;
        for k in 0..n {
            if k > 0 {
                let (a, b) = (points[k - 1].at, points[k].at);
                total += corner[k].map_or(a.distance_xz(b), |c| a.distance_xz(c.at) + c.at.distance_xz(b));
            }
            new_at.push(total);
            if let Some(c) = corner[k] {
                with_corners.push(c);
            }
            with_corners.push(points[k]);
        }
        bench!(add(Count::AddedMm, ((total - self.along[n - 1]).max(0.0) * 1000.0) as u64));
        let floors = self.rescaled_floors(&new_at);
        // [fix-lip] Every record of the route comes through, by name (no `..`: a new field of `Route` does not compile here until it
        // is carried). The walk-offs, the risers and the crouched climbs were dropped before: the lip guard then took the route's own
        // drops for unplanned falls (#2273's `walk_off_within` found none), the motor had no let-go for them (`walk_off_at`) and no
        // riser gait (`Route::riser_ahead`). Their points stay where they are ([`Self::keyed`]).
        let Self {
            points: _,
            along: _,
            floors: _,
            segment: _,
            below_walk_m,
            sprint_drops,
            ledge_leads,
            ledge_tops,
            gates,
            risers,
            crouch_climbs,
            planned,
            walk_offs,
            lane_walks,
            unverified,
            leg_paths,
            stranded,
        } = self;
        // [pull unknown] The unverified legs end at the same waypoints, now after the corners put in before them (a corner put in
        // on such a leg splits it: the leg is still tested by its own floors before the body walks to its end).
        let shift = |to: usize| to + corner[..=to].iter().filter(|c| c.is_some()).count();
        let unverified = unverified.into_iter().map(|leg| super::UnverifiedLeg { to: shift(leg.to), ..leg }).collect();
        bench!(add(Count::WalkOffs, walk_offs.len() as u64));
        bench!(add(Count::Risers, risers.len() as u64));
        bench!(add(Count::CrouchClimbs, crouch_climbs.len() as u64));
        let Self { points, along, floors, segment, .. } = Self::with_floors(with_corners, floors);
        Self {
            points,
            along,
            floors,
            segment,
            below_walk_m,
            sprint_drops,
            ledge_leads,
            ledge_tops,
            gates,
            risers,
            crouch_climbs,
            planned,
            walk_offs,
            lane_walks,
            unverified,
            leg_paths,
            stranded,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{DropLine, Leap, LetGo, RiserPress, RiserUp, WalkOffRelease};
    use super::*;
    use mapdata::{Body, Triangle, WalkerBehaviour};

    const AREA: [f32; 4] = [0.0, 0.0, 10.0, 10.0];

    fn tri(a: Vec3, b: Vec3, c: Vec3) -> Triangle {
        Triangle { v: [a, b, c], walker: WalkerBehaviour::BySlope }
    }

    fn floor() -> Vec<Triangle> {
        let p = |x, z| Vec3::new(x, 0.0, z);
        vec![tri(p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0)), tri(p(0.0, 0.0), p(10.0, 10.0), p(0.0, 10.0))]
    }

    /// A box of walls, 2 m high, from (`x0`, `z0`) to (`x1`, `z1`).
    fn block(x0: f32, z0: f32, x1: f32, z1: f32) -> Vec<Triangle> {
        let p = |x, y, z| Vec3::new(x, y, z);
        let mut out = Vec::new();
        for ((ax, az), (bx, bz)) in [((x0, z0), (x1, z0)), ((x1, z0), (x1, z1)), ((x1, z1), (x0, z1)), ((x0, z1), (x0, z0))] {
            out.push(tri(p(ax, 0.0, az), p(bx, 0.0, bz), p(bx, 2.0, bz)));
            out.push(tri(p(ax, 0.0, az), p(bx, 2.0, bz), p(ax, 2.0, az)));
        }
        out
    }

    fn grid_of(tris: &[Triangle]) -> WalkGrid {
        WalkGrid::build(tris, AREA, 0.25, Body::default()).with_wall_clearance(tris)
    }

    fn waypoint(grid: &WalkGrid, x: f32, z: f32) -> Waypoint {
        let node = grid.locate(Vec3::new(x, 0.0, z), 0.05).expect("a floor");
        Waypoint { at: grid.position(node), node, jump: None, low: false }
    }

    fn least(route: &Route, grid: &WalkGrid) -> f32 {
        route.points().windows(2).filter_map(|w| least_clearance(grid, w[0].at, w[1].at)).map(|(c, _)| c).fold(f32::MAX, f32::min)
    }

    /// A corner on a floor 0.375 m from a wall (the grid keeps it; the capsule does not fit) moves to the floor 0.625 m from
    /// it, the nearest with the hold's room, and the route's least clearance rises.
    #[test]
    fn a_corner_beside_a_wall_moves_to_where_the_capsule_fits() {
        let mut tris = floor();
        tris.extend(block(5.0, 0.0, 5.5, 10.0));
        let grid = grid_of(&tris);
        let route = Route::new(vec![waypoint(&grid, 1.125, 2.125), waypoint(&grid, 4.625, 5.125), waypoint(&grid, 1.125, 8.125)]);
        assert!(grid.wall_clearance(route.points()[1].node).unwrap() < CAPSULE_FIT_M);
        let cleared = route.clone().wall_cleared(&grid);
        let moved = cleared.points()[1];
        assert!(grid.wall_clearance(moved.node).unwrap() >= WALL_HOLD_M, "{:?}", grid.wall_clearance(moved.node));
        assert!(moved.at.distance_xz(route.points()[1].at) <= NUDGE_M + 1e-4);
        assert!(least(&cleared, &grid) > least(&route, &grid));
        // The first and last points are not moved.
        assert_eq!(cleared.points()[0].at, route.points()[0].at);
        assert_eq!(cleared.points()[2].at, route.points()[2].at);
    }

    /// A leg that passes a post's face at 0.375 m gets a corner on the floor with room beside the dip, and the legs
    /// beside it are clearer; a route with no clearance table, and one clear of walls, come back as they were.
    #[test]
    fn a_leg_past_a_post_gets_a_corner_with_room() {
        let mut tris = floor();
        tris.extend(block(5.0, 5.0, 5.5, 5.5));
        let grid = grid_of(&tris);
        let route = Route::new(vec![waypoint(&grid, 2.125, 4.625), waypoint(&grid, 8.125, 4.625)]);
        assert!(least(&route, &grid) < CAPSULE_FIT_M);
        let cleared = route.clone().wall_cleared(&grid);
        assert_eq!(cleared.points().len(), 3, "a corner put in the leg");
        assert!(least(&cleared, &grid) >= CAPSULE_FIT_M, "{}", least(&cleared, &grid));
        let plain = WalkGrid::build(&tris, AREA, 0.25, Body::default());
        let same = Route::new(route.points().to_vec()).wall_cleared(&plain);
        assert_eq!(same.points().len(), 2, "no table, no change");
        let open = Route::new(vec![waypoint(&grid, 1.125, 1.125), waypoint(&grid, 8.125, 1.125)]);
        assert_eq!(open.clone().wall_cleared(&grid).points().len(), 2, "a leg clear of walls is as it was");
    }

    /// [A333] The pull's hold (`grid.wall_clear_pull`): a floor 0.375 m off a wall is tight (a pulled leg crosses it only
    /// as a floor of its own path), one 1.125 m off is not; without the hold, or without the table, no floor is; a route between
    /// two floors clear of the post is the same with the hold.
    #[test]
    fn the_pull_hold_marks_the_floors_nearer_a_wall_than_the_body_holds() {
        let mut tris = floor();
        tris.extend(block(5.0, 0.0, 5.5, 10.0));
        let hold = crate::v026g::bots::tuning::PULL_HOLD_M;
        let plain = grid_of(&tris);
        let held = grid_of(&tris).with_pull_hold(hold);
        let node = |g: &WalkGrid, x: f32, z: f32| g.locate(Vec3::new(x, 0.0, z), 0.05).unwrap();
        assert!(held.pull_tight(node(&held, 4.625, 5.125)), "0.375 m off the wall");
        assert!(!held.pull_tight(node(&held, 3.875, 5.125)), "1.125 m off");
        assert!(!plain.pull_tight(node(&plain, 4.625, 5.125)), "no hold");
        let bare = WalkGrid::build(&tris, AREA, 0.25, Body::default()).with_pull_hold(hold);
        assert!(!bare.pull_tight(node(&bare, 4.625, 5.125)), "no table");
        let ends = |g: &WalkGrid| (node(g, 1.125, 1.125), node(g, 1.125, 8.125));
        let at = |r: &Route| r.points().iter().map(|p| (p.at.x, p.at.z)).collect::<Vec<_>>();
        let ((a, b), (c, d)) = (ends(&plain), ends(&held));
        assert_eq!(at(&super::super::plan(&plain, a, b).unwrap()), at(&super::super::plan(&held, c, d).unwrap()), "clear of walls: as before");
    }

    /// A door gate is a corner at the doorway's middle (A66): it stays where it is, where the same corner not a gate moves.
    #[test]
    fn a_gate_stays() {
        let mut tris = floor();
        tris.extend(block(5.0, 0.0, 5.5, 10.0));
        let grid = grid_of(&tris);
        let low = waypoint(&grid, 4.625, 5.125);
        let route = Route::new(vec![waypoint(&grid, 1.125, 2.125), low, waypoint(&grid, 1.125, 8.125)]);
        assert_ne!(route.clone().wall_cleared(&grid).points()[1].at, low.at, "moves as a plain corner");
        let gated = route.with_gate(low.at);
        assert_eq!(gated.wall_cleared(&grid).points()[1].at, low.at);
    }

    /// [fix-lip] A route's walk-offs, risers and crouched climbs come through the pass, and their points stay where they are: the lip
    /// guard reads the walk-offs to leave the route's own drop (`Route::walk_off_within`), the motor to let go (`Route::walk_off_at`)
    /// and to sprint or jump up a riser (`Route::riser_ahead`).
    #[test]
    fn the_walk_offs_and_risers_stay() {
        let mut tris = floor();
        tris.extend(block(5.0, 0.0, 5.5, 10.0));
        let grid = grid_of(&tris);
        let take_off = waypoint(&grid, 4.625, 5.125);
        let route = Route::new(vec![waypoint(&grid, 1.125, 2.125), take_off, waypoint(&grid, 1.125, 8.125)]);
        assert_ne!(route.clone().wall_cleared(&grid).points()[1].at, take_off.at, "moves as a plain corner");
        let mut dropping = route;
        let landing = dropping.points()[2].at;
        dropping.walk_offs = vec![WalkOffRelease { take_off: take_off.at, landing, let_go: LetGo::Standing, crouched: false, line: DropLine::ToLanding }];
        let cleared = dropping.clone().wall_cleared(&grid);
        assert_eq!(cleared.walk_offs, dropping.walk_offs);
        assert_eq!(cleared.points()[1].at, take_off.at);
        // A riser's and a crouched climb's points too.
        let mut rising = Route::new(vec![waypoint(&grid, 1.125, 2.125), take_off, waypoint(&grid, 1.125, 8.125)]);
        rising.risers = vec![RiserUp { top: landing, take_off: take_off.at, press: RiserPress::Unflown }];
        rising.crouch_climbs = vec![(take_off.at, landing)];
        let cleared = rising.clone().wall_cleared(&grid);
        assert_eq!(cleared.risers, rising.risers);
        assert_eq!(cleared.crouch_climbs, rising.crouch_climbs);
        assert_eq!(cleared.points()[1].at, take_off.at);
    }

    /// The run-up into a jump stays as planned: the corner before the take-off is not moved and the leg into the take-off
    /// gets no corner, where the same route with no jump after it changes (Rudnya's 0.94 m step: a turned run-up fails).
    #[test]
    fn a_jump_run_up_stays() {
        let mut tris = floor();
        tris.extend(block(5.0, 0.0, 5.5, 10.0));
        let grid = grid_of(&tris);
        let low = waypoint(&grid, 4.625, 5.125);
        let landing = Waypoint { jump: Some(Leap::Ledge), ..waypoint(&grid, 1.125, 9.125) };
        let walk = vec![waypoint(&grid, 1.125, 2.125), low, waypoint(&grid, 1.125, 8.125), waypoint(&grid, 1.125, 9.125)];
        assert_ne!(Route::new(walk.clone()).wall_cleared(&grid).points()[1].at, low.at, "moves before a walk");
        let mut jump = walk;
        jump[3] = landing;
        assert_eq!(Route::new(jump).wall_cleared(&grid).points()[1].at, low.at, "stays before a take-off");

        let mut tris = floor();
        tris.extend(block(5.0, 5.0, 5.5, 5.5));
        let grid = grid_of(&tris);
        let landing = Waypoint { jump: Some(Leap::Ledge), ..waypoint(&grid, 9.125, 4.625) };
        let route = Route::new(vec![waypoint(&grid, 2.125, 4.625), waypoint(&grid, 8.125, 4.625), landing]);
        assert_eq!(route.wall_cleared(&grid).points().len(), 3, "no corner in the run-up");
    }

    #[test]
    fn stranded_flag_survives_wall_cleared() {
        let mut tris = floor();
        tris.extend(block(5.0, 0.0, 5.5, 10.0));
        let grid = grid_of(&tris);
        let low = waypoint(&grid, 4.625, 5.125);
        let route = Route::new(vec![waypoint(&grid, 1.125, 2.125), low, waypoint(&grid, 1.125, 8.125)])
            .from_stand(Vec3::new(1.125, 3.0, 2.125));
        assert!(route.is_stranded());
        let cleared = route.wall_cleared(&grid);
        assert_ne!(cleared.points()[2].at, low.at, "wall_cleared rebuilt the route");
        assert!(cleared.is_stranded(), "stranded flag must survive wall_cleared");
    }
}
