//! Patch 472: where a ray meets one object, by `crates/physics` in place of the game's Bullet
//! (docs/PLAN-RUST-ENGINE.md, part 1b). The same results: check_ray_cast_026g.py runs both.
//!
//! A box, a sphere, an upright cylinder and a capsule are answered here, a compound's children too: the game's walk
//! asks for each. A mesh's walk is the game's and gives each triangle to [`on_ray_triangle`].

#![forbid(unsafe_code)]

use physics::ray::{ConvexRay, TriangleRay, ray_convex, ray_triangle};

use crate::vostok::OrigRayTestSingleForRayCastOnRayTestSingle as OriginalRay;
use crate::vostok::OrigRayTriangleForRayCastOnRayTriangle as OriginalTriangle;
use crate::vostok::convex_cast::{CastPlace, TriangleCorners};
use crate::vostok::ray_cast::{RayHits, RayObject, RayShape, TriangleRays};

/// A ray at one object or a compound's child: a hit closer than the callback has goes to it.
#[allow(clippy::too_many_arguments)]
pub fn on_ray_test_single(
    original: &OriginalRay,
    from: &mut CastPlace<'_>,
    to: &mut CastPlace<'_>,
    object: &mut RayObject<'_>,
    shape: &mut RayShape<'_>,
    place: &mut CastPlace<'_>,
    callback: &mut RayHits<'_>,
) {
    let Some(convex) = shape.convex() else {
        return original.call(from, to, object, shape, place, callback);
    };
    let ray = ray_convex(&from.read(), &to.read(), &convex, &place.read(), callback.closest());
    if let ConvexRay::Hit { fraction, normal } = ray.answer {
        callback.add(object, normal, fraction);
    }
}

/// A ray at one triangle of a mesh: a hit closer than the callback has goes to it.
pub fn on_ray_triangle(
    _original: &OriginalTriangle,
    callback: &mut TriangleRays<'_>,
    corners: &mut TriangleCorners<'_>,
    part: u32,
    index: u32,
) {
    let ray = callback.ray();
    let answer = ray_triangle(ray.from, ray.to, ray.flags, ray.hit_fraction, &corners.read().0);
    if let TriangleRay::Hit { normal, distance } = answer {
        callback.report(normal, distance, part, index);
    }
}
