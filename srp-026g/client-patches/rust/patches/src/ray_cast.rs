//! Patch 472: a ray at one object, by `crates/physics` in place of the game's Bullet (docs/PLAN-RUST-ENGINE.md, part
//! 1b): btCollisionWorld::rayTestSingle whole. The same results: check_object_queries_026g.py runs both.

#![forbid(unsafe_code)]

use physics::ray::{
    ConvexRay, TriangleRay, bridge_normal, compose_child, compound_ray, mesh_ray, ray_convex, ray_triangle,
};
use physics::trees::{Bounds, Ray};

use crate::vostok::OrigRayTestSingleForRayCastOnRayTestSingle as Original;
use crate::vostok::ray_cast::RayHits;
use crate::vostok::shapes::{Place, QueriedObject, QueriedShape, Shape, Spot};

/// A ray at one object: every hit closer than the callback has goes to it.
#[allow(clippy::too_many_arguments)]
pub fn on_ray_test_single(
    _original: &Original,
    from: &mut Place<'_>,
    to: &mut Place<'_>,
    object: &mut QueriedObject<'_>,
    shape: &mut QueriedShape<'_>,
    place: &mut Place<'_>,
    callback: &mut RayHits<'_>,
) {
    let (from, to, place) = (from.read(), to.read(), place.read());
    match shape.read() {
        Shape::Primitive(standing) => {
            let ray = ray_convex(&from, &to, &standing.outline(), &place, callback.closest());
            if let ConvexRay::Hit { fraction, normal } = ray.answer {
                callback.add(object, &Spot::Shape, normal, fraction);
            }
        }
        Shape::Mesh(mesh) => {
            let (start, end) = mesh_ray(from.origin, to.origin, &place);
            let (flags, mut bound) = (callback.flags(), callback.closest());
            mesh.walk((start, end), &Bounds::NONE, |part, triangle| {
                let corners = mesh.triangle(part, triangle).0;
                if let TriangleRay::Hit { normal, distance } = ray_triangle(start, end, flags, bound, &corners) {
                    let normal = bridge_normal(&place.basis, normal);
                    bound = callback.add(object, &Spot::Triangle { part, triangle }, normal, distance);
                }
            });
        }
        Shape::Compound(compound) => {
            let (start, end) = compound_ray(from.origin, to.origin, &place);
            let ray = Ray::between(start, end);
            compound.walk(|bounds| ray.meets(bounds), |number, child| {
                let at = compose_child(&place, &child.place);
                let ray = ray_convex(&from, &to, &child.shape.outline(), &at, callback.closest());
                if let ConvexRay::Hit { fraction, normal } = ray.answer {
                    let number = callback.number_of(number);
                    callback.add(object, &Spot::Child { number, shape: child.shape }, normal, fraction);
                }
            });
        }
    }
}
