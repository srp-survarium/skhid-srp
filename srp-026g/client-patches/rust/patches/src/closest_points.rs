//! Patch 470: the closest points of two convex shapes, by `crates/physics` in place of the game's Bullet
//! (docs/PLAN-RUST-ENGINE.md, part 1a). The same results: check_closest_points_026g.py runs both.
//!
//! The game's own function still answers what the crate does not know: a shape that is not a triangle, a box, a
//! sphere, a cylinder or a capsule, or a penetration solver that is not Bullet's EPA.

#![forbid(unsafe_code)]

use physics::closest_points::closest_points;

use crate::vostok::OrigClosestPointsForClosestPointsOnClosestPoints as Original;
use crate::vostok::closest_points::{DetectorInput, DetectorResult, PairDetector};

pub fn on_closest_points(
    original: &Original,
    pair: &mut PairDetector<'_>,
    input: &mut DetectorInput<'_>,
    result: &mut DetectorResult<'_>,
    drawer: u32,
) {
    let Some(query) = pair.query() else {
        return original.call(pair, input, result, drawer);
    };
    let answer = closest_points(&query.detector, query.a.convex(), query.b.convex(), &input.read());
    pair.leave(&answer.left);
    if let Some(contact) = answer.contact {
        result.add(&contact);
    }
}
