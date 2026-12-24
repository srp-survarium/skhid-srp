//! Patch 472: a ray, through the world or at one object, by `crates/physics` in place of the game's Bullet
//! (docs/PLAN-RUST-ENGINE.md, parts 1b and 1c): btCollisionWorld::rayTest and rayTestSingle whole. The same results:
//! check_object_queries_026g.py runs both.

#![forbid(unsafe_code)]

use physics::motion::IDENTITY;
use physics::pair_detector::{Transform, Vec3};
use physics::ray::{
    ConvexRay, RayFlags, TriangleRay, bridge_normal, compose_child, compound_ray, mesh_ray, ray_convex, ray_triangle,
};
use physics::trees::{Bounds, Ray};

use crate::vostok::ray_cast::{RayHits, TakesRay};
use crate::vostok::shapes::{Candidate, Child, Place, QueriedObject, QueriedPoint, QueriedShape, QueriedWorld, Shape, Spot};
use crate::vostok::{
    OrigRayTestSingleForRayCastOnRayTestSingle as OriginalAtOne, OrigRayTestWorldForRayCastOnRayTestWorld as Original,
};

/// A ray through the world: every hit closer than the callback has, on an object it wants, goes to it.
pub fn on_ray_test_world(
    _original: &Original,
    world: &mut QueriedWorld<'_>,
    start: &mut QueriedPoint<'_>,
    end: &mut QueriedPoint<'_>,
    callback: &mut RayHits<'_>,
) {
    Way::between(start.read(), end.read()).through(world, |callback, found| callback.wants(found), callback);
}

/// A ray at one object: every hit closer than the callback has goes to it.
#[allow(clippy::too_many_arguments)]
pub fn on_ray_test_single(
    _original: &OriginalAtOne,
    from: &mut Place<'_>,
    to: &mut Place<'_>,
    object: &mut QueriedObject<'_>,
    shape: &mut QueriedShape<'_>,
    place: &mut Place<'_>,
    callback: &mut RayHits<'_>,
) {
    let ray = Way { from: from.read(), to: to.read() };
    ray.try_at(object, &shape.read(), &place.read(), None, callback);
}

/// The ray's two ends.
pub struct Way {
    from: Transform,
    to: Transform,
}

impl Way {
    pub fn between(from: Vec3, to: Vec3) -> Way {
        let at = |origin| Transform { origin, ..IDENTITY };
        Way { from: at(from), to: at(to) }
    }

    /// The ray through the world, at every object that `wants` answers yes to.
    pub fn through<'t, T: TakesRay>(
        &self,
        world: &QueriedWorld<'t>,
        wants: impl Fn(&T, &Candidate<'t>) -> bool,
        callback: &mut T,
    ) {
        let ray = Ray::through_world(self.from.origin, self.to.origin);
        world.walk(|bounds| ray.meets(bounds), |found| {
            // no hit is closer than one at the start
            if callback.closest() != 0.0 && wants(callback, found) {
                let mut object = found.object();
                let (shape, place) = (object.shape(), object.place());
                self.try_at(&mut object, &shape, &place, None, callback);
            }
        });
    }

    /// The ray at one shape of the object, the whole or a compound's `child`.
    pub fn try_at(
        &self,
        object: &mut QueriedObject<'_>,
        shape: &Shape<'_>,
        place: &Transform,
        child: Option<Child<'_>>,
        callback: &mut impl TakesRay,
    ) {
        let (from, to) = (&self.from, &self.to);
        match shape {
            Shape::Primitive(standing) => {
                let ray = ray_convex(from, to, &standing.outline(), place, callback.closest());
                if let ConvexRay::Hit { fraction, normal } = ray.answer {
                    callback.add(object, &Spot { child, triangle: None }, normal, fraction);
                }
            }
            Shape::Mesh(mesh) => {
                let (start, end) = mesh_ray(from.origin, to.origin, place);
                // a compound asks its children through a callback of its own, whose flags are none (0xA1457)
                let flags = if child.is_some() { RayFlags(0) } else { callback.flags() };
                let mut bound = callback.closest();
                mesh.walk((start, end), &Bounds::NONE, |part, triangle| {
                    let corners = mesh.triangle(part, triangle).0;
                    if let TriangleRay::Hit { normal, distance } = ray_triangle(start, end, flags, bound, &corners) {
                        let normal = bridge_normal(&place.basis, normal);
                        let spot = Spot { child, triangle: Some((part, triangle)) };
                        bound = callback.add(object, &spot, normal, distance);
                    }
                });
            }
            Shape::Compound(compound) => {
                let (start, end) = compound_ray(from.origin, to.origin, place);
                let ray = Ray::between(start, end);
                compound.walk(|bounds| ray.meets(bounds), |inner| {
                    // that callback names every hit by the number of the child it was made for (0xA144F)
                    let number = child.map_or_else(|| callback.number_of(inner.number), |outer| outer.number);
                    let at = compose_child(place, &inner.place);
                    self.try_at(object, &inner.shape(), &at, Some(inner.reported_as(number)), callback);
                });
            }
        }
    }
}
