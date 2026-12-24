//! Patch 470: the closest points of two convex shapes, by `crates/physics` in place of the game's Bullet
//! (docs/PLAN-RUST-ENGINE.md, part 1a). The same results: check_closest_points_026g.py runs both.
//! Nothing in the game asks here any more; the check does.

#![forbid(unsafe_code)]

use physics::closest_points::closest_points;

use crate::vostok::closest_points::{DetectorInput, DetectorResult, PairDetector};

pub fn on_closest_points(
    pair: &mut PairDetector<'_>,
    input: &mut DetectorInput<'_>,
    result: &mut DetectorResult<'_>,
    _drawer: u32,
) {
    let query = pair.query().expect("two convex shapes and Bullet's own penetration solver");
    let answer = closest_points(&query.detector, query.a.convex(), query.b.convex(), &input.read());
    pair.leave(&answer.left);
    if let Some(contact) = answer.contact {
        result.add(&contact);
    }
}
