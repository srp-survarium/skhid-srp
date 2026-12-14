//! Where a route runs through ground a shooter sees: the metres exposed ([`exposure`]), the regions kept open at its two ends
//! and the corridor a costed search keeps to.

use mapdata::Vec3;

use super::super::path::{Route, RouteHeight};
use super::super::tactics::Tactics;
use super::spots::Covered;

/// A route is searched again round the covered regions when more than this
/// of its first [`HORIZON_M`] runs through them, m.
pub(crate) const EXPOSED_M: f32 = 8.0;
pub(crate) const HORIZON_M: f32 = 100.0;
/// A local detour round a lane is searched from this far before its first
/// exposed stretch to this far after its last, m: a little more than
/// [`FREE_M`], so the lane itself is closed in the search.
pub(crate) const DETOUR_MARGIN_M: f32 = 13.0;
/// The route is sampled this often, m.
pub(crate) const STEP_M: f32 = 3.0;

/// The floors of a route's ends this near are never kept out, m: a bot in a
/// covered spawn, or going to a covered goal, still moves.
pub(crate) const FREE_M: f32 = 10.0;

/// Where a route runs through ground someone sees (a shooter's lane, `K1`;
/// the sight of a shooter who outranges a bot, fighting's X3): the metres
/// exposed in all, and each stretch as (from, to) metres along the route.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Exposure {
    pub(crate) metres: f32,
    pub(crate) spans: Vec<(f32, f32)>,
}

/// The exposure of the first [`HORIZON_M`] of `route`, sampled every
/// [`STEP_M`]: a sample is exposed when `exposed` says its point is, unless
/// it lies within [`FREE_M`] of one of `free` (the ends of the way: a bot
/// in a covered spawn, or going to a covered goal, still moves). The one
/// function of a route and the ground seen; what is seen is the caller's
/// ([`Covered::exposed_at`] for the threat spots).
pub(crate) fn exposure(route: &Route, height: RouteHeight, exposed: impl Fn(Vec3) -> bool, free: &[Vec3]) -> Exposure {
    exposure_from(route, 0.0, height, exposed, free)
}

/// [`exposure`] of the [`HORIZON_M`] of `route` after `from` metres along
/// it (the way ahead of a bot that walked them), spans in metres along the
/// whole route.
pub(crate) fn exposure_from(route: &Route, from: f32, height: RouteHeight, exposed: impl Fn(Vec3) -> bool, free: &[Vec3]) -> Exposure {
    let length = route.length().min(from + HORIZON_M);
    let mut out = Exposure::default();
    let mut open: Option<f32> = None;
    let mut s = from;
    while s <= length {
        let p = route.at(s, height);
        let seen = !free.iter().any(|f| f.distance_xz(p) < FREE_M) && exposed(p);
        match (seen, open) {
            (true, None) => open = Some(s),
            (false, Some(from)) => {
                out.spans.push((from, s - STEP_M));
                open = None;
            }
            _ => {}
        }
        out.metres += if seen { STEP_M } else { 0.0 };
        s += STEP_M;
    }
    if let Some(from) = open {
        out.spans.push((from, s - STEP_M));
    }
    out
}

/// Where the first [`HORIZON_M`] of `route` runs through any of the discs
/// `(centre, radius)` (small hazards such as a trap, which sampling every
/// [`STEP_M`] would step over): each leg is tested against each disc on the
/// ground plane, so the spans are exact to the leg. Spans are in metres along
/// the route, in order; overlapping ones are merged.
pub(crate) fn hits(route: &Route, discs: &[(Vec3, f32)]) -> Exposure {
    let mut spans: Vec<(f32, f32)> = Vec::new();
    let mut along = 0.0_f32;
    for leg in route.points().windows(2) {
        let (a, b) = (leg[0].at, leg[1].at);
        let length = a.distance_xz(b);
        if along > HORIZON_M {
            break;
        }
        if length > 1e-4 {
            let (dx, dz) = ((b.x - a.x) / length, (b.z - a.z) / length);
            for &(centre, radius) in discs {
                // The leg's distance from `a` where it is within `radius` of
                // the centre: the chord of the circle on the line.
                let (rx, rz) = (centre.x - a.x, centre.z - a.z);
                let t = rx * dx + rz * dz;
                let off2 = rx * rx + rz * rz - t * t;
                if off2 > radius * radius {
                    continue;
                }
                let half = (radius * radius - off2).sqrt();
                let (from, to) = ((t - half).max(0.0), (t + half).min(length));
                if from <= to {
                    spans.push((along + from, along + to));
                }
            }
        }
        along += length;
    }
    spans.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut merged: Vec<(f32, f32)> = Vec::new();
    for (from, to) in spans {
        match merged.last_mut() {
            Some(last) if from <= last.1 => last.1 = last.1.max(to),
            _ => merged.push((from, to)),
        }
    }
    let metres = merged.iter().map(|(from, to)| to - from).sum();
    Exposure { metres, spans: merged }
}

/// The covered regions kept open for a route from floor `from` to floor
/// `to`: those with a middle within [`FREE_M`] of an end, and the regions
/// of the two ends.
pub(crate) fn free_regions(covered: &Covered, tactics: &Tactics, from: mapdata::NodeId, to: mapdata::NodeId) -> Vec<u32> {
    let (grid, regions) = (&tactics.world.grid, tactics.regions());
    let ends = [grid.position(from), grid.position(to)];
    let mut free: Vec<u32> = covered
        .regions()
        .iter()
        .copied()
        .filter(|&r| {
            let middle = grid.position(regions.middle(r));
            ends.iter().any(|end| end.distance_xz(middle) < FREE_M)
        })
        .collect();
    free.extend([regions.of(from), regions.of(to)]);
    free
}

/// The regions his lanes are weighed on: the covered ones, and those of them that are `free` ([`free_regions`]).
#[derive(Clone, Copy)]
pub(crate) struct LaneMap<'a> {
    pub(crate) grid: &'a mapdata::WalkGrid,
    pub(crate) regions: &'a mapdata::regions::Regions,
    pub(crate) covered: &'a Covered,
    pub(crate) free: &'a [u32],
}

// The room of the cheapest way from region `from` to `to` (A*, A2): a walk
/// into a covered region (`covered`, but those in `free`) costs
/// `1 + lane_cost` times its length (the whole route weighed, Valve's and
/// Killzone's danger cost, not a closure); `region_ok` shuts regions (never
/// the goal). The room is the way's regions and those next to it that are
/// not covered: by region, whether the floors' search may go there. None
/// with no way.
pub(crate) fn costed_corridor(lanes: &LaneMap<'_>, from: u32, to: u32, lane_cost: f32, region_ok: impl Fn(u32) -> bool) -> Option<Vec<bool>> {
    use std::cmp::Reverse;
    use std::collections::BinaryHeap;
    let LaneMap { grid, regions, covered, free } = *lanes;
    let n = regions.len();
    if from as usize >= n || to as usize >= n {
        return None;
    }
    let goal = grid.position(regions.middle(to));
    let h = |r: u32| grid.position(regions.middle(r)).distance_xz(goal);
    let in_lane = |r: u32| covered.region(r) && !free.contains(&r);
    let mut cost = vec![f32::INFINITY; n];
    let mut parent: Vec<Option<u32>> = vec![None; n];
    let mut closed = vec![false; n];
    let mut open = BinaryHeap::new();
    // Ordered by the bits of a non-negative f32, which order as its value.
    let key = |c: f32| Reverse(c.max(0.0).to_bits());
    cost[from as usize] = 0.0;
    open.push((key(h(from)), from));
    let mut found = false;
    while let Some((_, u)) = open.pop() {
        if std::mem::replace(&mut closed[u as usize], true) {
            continue;
        }
        if u == to {
            found = true;
            break;
        }
        let cu = cost[u as usize];
        for &(v, step) in regions.out(u) {
            if closed[v as usize] || (v != to && !region_ok(v)) {
                continue;
            }
            let c = cu + step * if in_lane(v) { 1.0 + lane_cost } else { 1.0 };
            if c < cost[v as usize] {
                cost[v as usize] = c;
                parent[v as usize] = Some(u);
                open.push((key(c + h(v)), v));
            }
        }
    }
    if !found {
        return None;
    }
    let mut room = vec![false; n];
    let mut at = to;
    loop {
        room[at as usize] = true;
        for v in regions.out(at).iter().map(|&(v, _)| v).chain(regions.into(at).iter().copied()) {
            if !in_lane(v) && region_ok(v) {
                room[v as usize] = true;
            }
        }
        match parent[at as usize] {
            Some(up) if at != from => at = up,
            _ => break,
        }
    }
    Some(room)
}
