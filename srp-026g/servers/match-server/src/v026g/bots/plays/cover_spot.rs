//! [Research] Where a unit's cover stands: a floor off the unit that sees a way the enemy comes in by.
//!
//! Before it, a cover stood on one of the map's watch spots (3-10 m off the unit, `unit_spots.rs`), each kept for seeing the
//! station: the mate inside, not who comes for him. Good players cover from up to 20 m off, where they see the way in.
//!
//! - **The ways in** ([`ways_in`]) are the other side's routes (`routes.rs`, what its players walked, as Cut reads them) that pass
//!   the station: each by its last point before it, one a bearing from the station, the most walked first.
//! - **The way watched**: with an enemy known the one in nearest him, else the most walked.
//! - **The spot**: of the floors round the unit that see that point (`Tactics::spots`, as Station finds its own), the nearest by the
//!   way that may be stood on now and is reached. With no route by the unit or no such floor, none: the play's watch spot.

use super::capture::{self, Floor, n};
use super::{Ctx, Rng, Vec3};
use crate::v026g::bots::routes::HumanRoute;
use crate::v026g::bots::tactics::SpotQuery;
use crate::v026g::bots::unit_spots::{UnitSpot, ground};

/// A route passes a station that a point of it lies this near, m (as Collect's routes pass a battery).
const PASSES_M: f32 = 30.0;
/// A route has come in at this from the station, m: its point before is where its walker is met.
const COME_IN_M: f32 = 10.0;
/// Two ways in by bearings from the station nearer than this are one, degrees.
const ONE_WAY_DEG: f32 = 30.0;
/// The spots weighed by the way to them, the best of the query's.
const SPOTS: usize = 8;

/// Where a cover stands, and the way in it watches.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Post {
    pub(super) spot: Floor,
    pub(super) way_in: Vec3,
}

/// The post of a cover of the unit at `unit` (the module's doc); none with no way in known there, or no floor that sees it.
pub(super) fn post(cx: &Ctx, unit: &UnitSpot, rng: &mut Rng) -> Option<Post> {
    let enemy = cx.enemy_side(cx.bot.map_side?)?;
    let ways = ways_in(cx.tactics.routes_of(enemy), unit.station);
    let way_in = match cx.threats().first() {
        Some(known) => ways.into_iter().min_by(|a, b| a.distance_xz(known.at).total_cmp(&b.distance_xz(known.at))),
        None => ways.into_iter().next(),
    }?;
    let edge = unit.stands.iter().map(|stand| stand.from_station_m).fold(0.0, f32::max);
    let query = SpotQuery {
        sight_to: Some(way_in),
        prefer_high: 0.3,
        up_m: cx.num(n::COVER_STOREY_M),
        down_m: cx.num(n::COVER_STOREY_M),
        side: cx.bot.map_side,
        ..SpotQuery::ring(unit.station, edge + cx.num(n::COVER_NEAR_M), edge + cx.num(n::COVER_FAR_M))
    };
    let grid = &cx.tactics.world.grid;
    cx.tactics
        .spots(&query, cx.now, SPOTS, rng)
        .into_iter()
        .filter_map(|spot| {
            let node = grid.locate(spot.at, 0.5)?;
            Some(Floor { node, at: spot.at, ground: ground(cx.tactics, node)? })
        })
        .filter(|floor| capture::usable(cx, floor.node, floor.ground) && cx.reachable(floor.at, true))
        .min_by(|a, b| cx.path_dist(a.at).total_cmp(&cx.path_dist(b.at)))
        .map(|spot| Post { spot, way_in })
}

/// Where the walkers of `routes` are met on their way to `station`, the most walked first, one a bearing ([`ONE_WAY_DEG`]): of each
/// route that passes it, the last point before it comes in ([`COME_IN_M`]), or its nearest if it never does.
fn ways_in<'a>(routes: impl Iterator<Item = &'a HumanRoute>, station: Vec3) -> Vec<Vec3> {
    let off = |p: &Vec3| p.distance_xz(station);
    let mut met: Vec<(u32, Vec3)> = routes
        .filter_map(|route| {
            let nearest = *route.points.iter().min_by(|a, b| off(a).total_cmp(&off(b)))?;
            if off(&nearest) > PASSES_M {
                return None;
            }
            let at = match route.points.iter().position(|p| off(p) < COME_IN_M) {
                // Its first point is by the station: it comes in from nowhere the table knows.
                Some(0) => return None,
                Some(come_in) => route.points[come_in - 1],
                None => nearest,
            };
            Some((route.lives, at))
        })
        .collect();
    met.sort_by_key(|&(lives, _)| std::cmp::Reverse(lives));
    let mut ways: Vec<Vec3> = Vec::new();
    for (_, at) in met {
        if ways.iter().all(|&way| apart_deg(station, way, at) >= ONE_WAY_DEG) {
            ways.push(at);
        }
    }
    ways
}

/// The angle between `a` and `b` as seen from `from`, degrees.
fn apart_deg(from: Vec3, a: Vec3, b: Vec3) -> f32 {
    let bearing = |p: Vec3| (p.z - from.z).atan2(p.x - from.x).to_degrees();
    let apart = (bearing(a) - bearing(b)).rem_euclid(360.0);
    apart.min(360.0 - apart)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn route(lives: u32, points: &[[f32; 2]]) -> HumanRoute {
        HumanRoute { team: 1, lives, points: points.iter().map(|p| Vec3::new(p[0], 0.0, p[1])).collect(), ..Default::default() }
    }

    /// A route that passes the station is met at its last point before it, one that stops short at its nearest, one that keeps 30 m
    /// off or starts by it nowhere; two from one bearing are the more walked one's; the most walked is first.
    #[test]
    fn the_ways_in_are_the_routes_last_points_before_the_station_one_a_bearing() {
        let station = Vec3::new(0.0, 0.0, 0.0);
        let routes = [
            route(5, &[[80.0, 0.0], [40.0, 0.0], [20.0, 0.0], [5.0, 0.0], [-60.0, 0.0]]),
            route(9, &[[80.0, 5.0], [25.0, 3.0], [4.0, 0.0]]),
            route(20, &[[0.0, 90.0], [0.0, 18.0], [60.0, 18.0]]),
            route(99, &[[0.0, -90.0], [0.0, -40.0]]),
            route(99, &[[0.0, -3.0], [0.0, -40.0]]),
        ];
        assert_eq!(ways_in(routes.iter(), station), [Vec3::new(0.0, 0.0, 18.0), Vec3::new(25.0, 0.0, 3.0)]);
        assert!((apart_deg(station, Vec3::new(1.0, 0.0, 0.1), Vec3::new(1.0, 0.0, -0.1)) - 11.42).abs() < 0.1, "over the bearing's wrap too");
        assert!((apart_deg(station, Vec3::new(-1.0, 0.0, 0.1), Vec3::new(-1.0, 0.0, -0.1)) - 11.42).abs() < 0.1);
    }
}
