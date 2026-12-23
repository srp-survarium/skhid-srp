//! Patch 471: a sweep at one object, by `crates/physics` in place of the game's Bullet (docs/PLAN-RUST-ENGINE.md, part
//! 1b): btCollisionWorld::objectQuerySingle whole. The same results: check_object_queries_026g.py runs both.

#![forbid(unsafe_code)]

use physics::cast::{
    Cast, CastEnd, Sweep, cast_convex, cast_triangle_within, compose, sweep_in_compound, sweep_in_mesh,
};
use physics::pair_detector::{Transform, WorldShape};
use physics::ray::ConvexShape;

use crate::vostok::OrigSweepAtObjectForConvexCastOnSweepAtObject as Original;
use crate::vostok::convex_cast::SweepHits;
use crate::vostok::shapes::{Child, Place, QueriedObject, QueriedShape, Shape, Spot};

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
    let (from, to) = (from.read(), to.read());
    let side = moving.side();
    let way = Way {
        cast: Cast { shape: side.shape, margin: side.margin, sweep: Sweep::between(&from, &to) },
        around: moving.outline(),
        from,
        to,
        allowed_penetration,
    };
    way.try_at(object, &shape.read(), &place.read(), None, callback);
}

/// What moves, and how.
struct Way {
    cast: Cast<WorldShape>,
    around: ConvexShape,
    from: Transform,
    to: Transform,
    allowed_penetration: f32,
}

impl Way {
    /// The sweep at one shape of the object, the whole or a compound's `child`.
    fn try_at(
        &self,
        object: &mut QueriedObject<'_>,
        shape: &Shape<'_>,
        place: &Transform,
        child: Option<Child<'_>>,
        callback: &mut SweepHits<'_>,
    ) {
        let allowed = self.allowed_penetration;
        match shape {
            Shape::Primitive(standing) => {
                let standing = standing.side();
                let closest = callback.closest();
                let end = cast_convex(&self.cast, &standing.shape, standing.margin, place, allowed, closest);
                if let CastEnd::Hit { fraction, normal, point } = end {
                    callback.add(object, &Spot { child, triangle: None }, normal, point, fraction);
                }
            }
            Shape::Mesh(mesh) => {
                let local = sweep_in_mesh(&self.from, &self.to, &self.around, place);
                let (margin, first) = (mesh.margin(), callback.closest());
                mesh.walk((local.from, local.to), &local.around, |part, triangle| {
                    let corners = mesh.triangle(part, triangle);
                    // a hit is held against the closest one when the sweep began and, by the report, the closest one now
                    let now = callback.closest();
                    let end = cast_triangle_within(&self.cast, &corners, margin, place, allowed, first, now);
                    if let CastEnd::Hit { fraction, normal, point } = end {
                        let spot = Spot { child, triangle: Some((part, triangle)) };
                        callback.add(object, &spot, normal, point, fraction);
                    }
                });
            }
            Shape::Compound(compound) => {
                let whole = sweep_in_compound(&self.from, &self.to, &self.around, place);
                compound.walk(|bounds| whole.meets(bounds), |child| {
                    self.try_at(object, &child.shape(), &compose(place, &child.place), Some(child), callback);
                });
            }
        }
    }
}
