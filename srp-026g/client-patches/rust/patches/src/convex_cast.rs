//! Patch 471: a sweep through the world, by `crates/physics` in place of the game's Bullet (docs/PLAN-RUST-ENGINE.md,
//! parts 1b and 1c): btCollisionWorld::convexSweepTest whole. The same results: check_object_queries_026g.py runs both.

#![forbid(unsafe_code)]

use physics::cast::{
    Cast, CastEnd, Sweep, box_about_the_way, cast_convex, cast_triangle_within, compose, sweep_in_compound,
    sweep_in_mesh,
};
use physics::pair_detector::{Transform, WorldShape};
use physics::ray::ConvexShape;
use physics::trees::Ray;

use crate::vostok::OrigSweepWorldForConvexCastOnSweepWorld as Original;
use crate::vostok::convex_cast::{SweepHits, TakesSweep};
use crate::vostok::shapes::{Child, Place, QueriedObject, QueriedShape, QueriedWorld, Shape, Spot};

/// How far a shape may go into another before it counts as a hit: what the world asks for (0xA34F1).
const ALLOWED_PENETRATION: f32 = 0.0;

/// A shape on its way through the world: every hit closer than the callback has, on an object it wants, goes to it.
pub fn on_sweep_world(
    _original: &Original,
    world: &mut QueriedWorld<'_>,
    shape: &mut QueriedShape<'_>,
    start: &mut Place<'_>,
    end: &mut Place<'_>,
    callback: &mut SweepHits<'_>,
) {
    let Shape::Primitive(moving) = shape.read() else { panic!("convex_cast: only a primitive is ever swept") };
    let (from, to) = (start.read(), end.read());
    let side = moving.side();
    let cast = Cast { shape: side.shape, margin: side.margin, sweep: Sweep::between(&from, &to) };
    Way { cast, around: moving.outline(), from, to }.through(world, callback);
}

/// What moves, and how.
pub struct Way {
    pub cast: Cast<WorldShape>,
    /// The shape by its own numbers.
    pub around: ConvexShape,
    /// The two ends of the cast's sweep.
    pub from: Transform,
    pub to: Transform,
}

impl Way {
    /// The sweep through the world.
    pub fn through<'t>(&self, world: &QueriedWorld<'t>, hits: &mut impl TakesSweep<'t>) {
        let about = box_about_the_way(&self.cast, &self.around);
        let ray = Ray::swept_through_world(self.from.origin, self.to.origin);
        world.walk(|bounds| ray.meets(&bounds.reached_by(&about)), |found| {
            // no hit is closer than one at the start
            if hits.closest() != 0.0 && hits.wants(found) {
                let mut object = found.object();
                let (shape, place) = (object.shape(), object.place());
                self.try_at(&mut object, &shape, &place, None, hits);
            }
        });
    }

    /// The sweep at one shape of the object, the whole or a compound's `child`.
    fn try_at<'t>(
        &self,
        object: &mut QueriedObject<'t>,
        shape: &Shape<'t>,
        place: &Transform,
        child: Option<Child<'t>>,
        hits: &mut impl TakesSweep<'t>,
    ) {
        let allowed = ALLOWED_PENETRATION;
        match shape {
            Shape::Primitive(standing) => {
                let standing = standing.side();
                let closest = hits.closest();
                let end = cast_convex(&self.cast, &standing.shape, standing.margin, place, allowed, closest);
                if let CastEnd::Hit { fraction, normal, point } = end {
                    hits.add(object, &Spot { child, triangle: None }, normal, point, fraction);
                }
            }
            Shape::Mesh(mesh) => {
                let local = sweep_in_mesh(&self.from, &self.to, &self.around, place);
                let (margin, first) = (mesh.margin(), hits.closest());
                mesh.walk((local.from, local.to), &local.around, |part, triangle| {
                    let corners = mesh.triangle(part, triangle);
                    // a hit is held against the closest one when the sweep began and, by the report, the closest one now
                    let now = hits.closest();
                    let end = cast_triangle_within(&self.cast, &corners, margin, place, allowed, first, now);
                    if let CastEnd::Hit { fraction, normal, point } = end {
                        let spot = Spot { child, triangle: Some((part, triangle)) };
                        hits.add(object, &spot, normal, point, fraction);
                    }
                });
            }
            Shape::Compound(compound) => {
                let whole = sweep_in_compound(&self.from, &self.to, &self.around, place);
                compound.walk(|bounds| whole.meets(bounds), |child| {
                    self.try_at(object, &child.shape(), &compose(place, &child.place), Some(child), hits);
                });
            }
        }
    }
}
