//! Patch 471: a moving shape's first touch of a standing one, by `crates/physics` in place of the game's Bullet
//! (docs/PLAN-RUST-ENGINE.md, part 1b). The same results: check_convex_cast_026g.py runs both.
//!
//! The game's own functions still answer what the crate does not know: a shape that is not a triangle, a box, a
//! sphere, a cylinder or a capsule.

#![forbid(unsafe_code)]

use physics::cast::{Cast, CastEnd, Toi, cast_triangle_within, time_of_impact};

use crate::vostok::OrigProcessTriangleForConvexCastOnTriangle as OriginalTriangle;
use crate::vostok::OrigTimeOfImpactForConvexCastOnTimeOfImpact as OriginalTimeOfImpact;
use crate::vostok::convex_cast::{CastPlace, CastResult, ConvexCast, TriangleCast, TriangleCorners};

/// One triangle of a mesh under a sweep: a hit the sweep still wants goes to its callback.
pub fn on_triangle(
    original: &OriginalTriangle,
    callback: &mut TriangleCast<'_>,
    corners: &mut TriangleCorners<'_>,
    part: u32,
    index: u32,
) {
    let Some(sweep) = callback.sweep() else {
        return original.call(callback, corners, part, index);
    };
    let end = cast_triangle_within(
        &Cast { shape: sweep.side.shape, margin: sweep.side.margin, sweep: sweep.way },
        &corners.read(),
        sweep.triangle_margin,
        &sweep.mesh,
        sweep.allowed_penetration,
        sweep.hit_fraction,
        sweep.closest,
    );
    if let CastEnd::Hit { fraction, normal, point } = end {
        callback.report(normal, point, fraction, part, index);
    }
}

/// The time of impact of any two shapes: a sweep at a convex object or a compound's child.
#[allow(clippy::too_many_arguments)]
pub fn on_time_of_impact(
    original: &OriginalTimeOfImpact,
    caster: &mut ConvexCast<'_>,
    from_a: &mut CastPlace<'_>,
    to_a: &mut CastPlace<'_>,
    from_b: &mut CastPlace<'_>,
    to_b: &mut CastPlace<'_>,
    result: &mut CastResult<'_>,
) -> bool {
    let standing = from_b.read();
    let (Some((a, b)), Some(allowed_penetration), true) =
        (caster.sides(), result.allowed_penetration(), standing == to_b.read())
    else {
        return original.call(caster, from_a, to_a, from_b, to_b, result);
    };
    let cast = Cast { shape: a.shape, margin: a.margin, sweep: from_a.sweep_to(to_a) };
    match time_of_impact(&cast, &b.shape, b.margin, &standing, allowed_penetration) {
        Toi::Hit { fraction, normal, point } => {
            result.leave(fraction, normal, point);
            true
        }
        Toi::Miss(_) => false,
    }
}
