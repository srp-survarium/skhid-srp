//! Patch 471: a sweep at one object, by `crates/physics` in place of the game's Bullet (docs/PLAN-RUST-ENGINE.md, part
//! 1b): btCollisionWorld::objectQuerySingle whole. The same results: check_object_queries_026g.py runs both.

#![forbid(unsafe_code)]

use physics::cast::{
    Cast, CastEnd, Sweep, cast_convex, cast_triangle_within, compose, sweep_in_compound, sweep_in_mesh,
};

use crate::vostok::OrigSweepAtObjectForConvexCastOnSweepAtObject as Original;
use crate::vostok::convex_cast::SweepHits;
use crate::vostok::shapes::{Place, QueriedObject, QueriedShape, Shape, Spot};

/// A shape on its way at one object: every hit the callback still wants goes to it.
#[allow(clippy::too_many_arguments)]
pub fn on_sweep_at_object(
    _original: &Original,
    moving: &mut QueriedShape<'_>,
    from: &mut Place<'_>,
    to: &mut Place<'_>,
    object: &mut QueriedObject<'_>,
    shape: &mut QueriedShape<'_>,
    place: &mut Place<'_>,
    callback: &mut SweepHits<'_>,
    allowed_penetration: f32,
) {
    let Shape::Primitive(moving) = moving.read() else { panic!("convex_cast: only a primitive is ever swept") };
    let (from, to, place) = (from.read(), to.read(), place.read());
    let side = moving.side();
    let cast = Cast { shape: side.shape, margin: side.margin, sweep: Sweep::between(&from, &to) };
    match shape.read() {
        Shape::Primitive(standing) => {
            let standing = standing.side();
            let closest = callback.closest();
            let end = cast_convex(&cast, &standing.shape, standing.margin, &place, allowed_penetration, closest);
            if let CastEnd::Hit { fraction, normal, point } = end {
                callback.add(object, &Spot::Shape, normal, point, fraction);
            }
        }
        Shape::Mesh(mesh) => {
            let local = sweep_in_mesh(&from, &to, &moving.outline(), &place);
            let (margin, first) = (mesh.margin(), callback.closest());
            mesh.walk((local.from, local.to), &local.around, |part, triangle| {
                let corners = mesh.triangle(part, triangle);
                // a hit is held against the closest one when the sweep began and, by the report, the closest one now
                let now = callback.closest();
                let end = cast_triangle_within(&cast, &corners, margin, &place, allowed_penetration, first, now);
                if let CastEnd::Hit { fraction, normal, point } = end {
                    callback.add(object, &Spot::Triangle { part, triangle }, normal, point, fraction);
                }
            });
        }
        Shape::Compound(compound) => {
            let whole = sweep_in_compound(&from, &to, &moving.outline(), &place);
            compound.walk(|bounds| whole.meets(bounds), |number, child| {
                let (at, standing) = (compose(&place, &child.place), child.shape.side());
                let closest = callback.closest();
                let end = cast_convex(&cast, &standing.shape, standing.margin, &at, allowed_penetration, closest);
                if let CastEnd::Hit { fraction, normal, point } = end {
                    callback.add(object, &Spot::Child { number, shape: child.shape }, normal, point, fraction);
                }
            });
        }
    }
}
