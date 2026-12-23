//! The parts of the game's shapes, each with its place: what a question about contacts asks one by one
//! (`physics::overlap`), for patches 474 (world_tick) and 475 (world_questions).
//!
//! A mesh is only ever what a primitive is in: nothing that is a mesh is pushed or thrown, and the original has no test
//! of two meshes.

#![forbid(unsafe_code)]

use physics::cast::compose;
use physics::overlap::{self, Held, Reach, WayOut, WaysOut};
use physics::pair_detector::{Transform, WorldShape};
use physics::trees::Bounds;

use crate::vostok::shapes::{Candidate, Child, Primitive, QueriedWorld, Shape, Spot};

/// A primitive or a triangle of an object.
pub struct Part<'t> {
    pub shape: WorldShape,
    pub margin: f32,
    pub place: Transform,
    /// Where on the object it is.
    pub spot: Spot<'t>,
}

impl Part<'_> {
    pub fn held(&self) -> Held<'_> {
        Held { shape: &self.shape, margin: self.margin, place: &self.place }
    }
}

/// Goes through the parts of a shape at `place` that are within reach.
pub fn within<'t>(shape: &Shape<'t>, place: &Transform, reach: &Reach, visit: &mut impl FnMut(&Part<'t>)) {
    within_child(shape, place, None, reach, visit);
}

/// Goes through the parts of the whole shape, or of a compound's `child`.
fn within_child<'t>(
    shape: &Shape<'t>,
    place: &Transform,
    child: Option<Child<'t>>,
    reach: &Reach,
    visit: &mut impl FnMut(&Part<'t>),
) {
    match shape {
        Shape::Primitive(primitive) => {
            let side = primitive.side();
            let spot = Spot { child, triangle: None };
            visit(&Part { shape: side.shape, margin: side.margin, place: *place, spot });
        }
        Shape::Mesh(mesh) => mesh.within(&reach.in_mesh(place, mesh.margin()), |of, triangle| {
            let spot = Spot { child, triangle: Some((of, triangle)) };
            visit(&Part { shape: mesh.triangle(of, triangle).into(), margin: mesh.margin(), place: *place, spot });
        }),
        Shape::Compound(compound) => {
            let seen = reach.in_compound(place);
            compound.walk(|bounds| seen.meets(bounds), |child| {
                within_child(&child.shape(), &compose(place, &child.place), Some(child), reach, visit);
            });
        }
    }
}

/// Goes through the primitives of a shape at `place`; a mesh has none.
pub fn primitives(shape: &Shape<'_>, place: &Transform, visit: &mut impl FnMut(&Primitive<'_>, &Transform)) {
    match shape {
        Shape::Primitive(primitive) => visit(primitive, place),
        Shape::Mesh(_) => {}
        Shape::Compound(compound) => {
            compound.walk(|_| true, |child| primitives(&child.shape(), &compose(place, &child.place), visit));
        }
    }
}

/// The deepest that something held is in the parts of a shape at `place`.
pub fn deepest(held: Held<'_>, reach: &Reach, shape: &Shape<'_>, place: &Transform) -> Option<WayOut> {
    let mut deepest = None;
    within(shape, place, reach, &mut |part| deepest = deeper(deepest, overlap::way_out(held, part.held())));
    deepest
}

/// How a shape gets out of another: the way out of where it is the deepest in it.
pub fn way_out(shape: &Shape<'_>, place: &Transform, other: &Shape<'_>, there: &Transform) -> Option<WayOut> {
    let mut out = None;
    primitives(shape, place, &mut |primitive, place| {
        let side = primitive.side();
        let held = Held { shape: &side.shape, margin: side.margin, place };
        out = deeper(out, deepest(held, &Reach::of(primitive.outline(), *place), other, there));
    });
    out
}

/// The ways out of every object of the world a shape is in, of those it `wants`.
pub fn ways_out<'t>(
    world: &QueriedWorld<'t>,
    shape: &Shape<'_>,
    place: &Transform,
    wants: impl Fn(&Candidate<'t>) -> bool,
) -> WaysOut {
    let mut around: Option<Bounds> = None;
    primitives(shape, place, &mut |primitive, place| {
        let part = Reach::of(primitive.outline(), *place).in_world();
        around = Some(around.map_or(part, |around| around.with(&part)));
    });
    let mut ways = WaysOut::default();
    if let Some(around) = around {
        world.walk(|bounds| around.meets(bounds), |found| {
            let object = found.object();
            if wants(found) && let Some(way) = way_out(shape, place, &object.shape(), &object.place()) {
                ways.add(way);
            }
        });
    }
    ways
}

fn deeper(one: Option<WayOut>, other: Option<WayOut>) -> Option<WayOut> {
    match (one, other) {
        (Some(one), Some(other)) if other.is_deeper_than(&one) => Some(other),
        (one, other) => one.or(other),
    }
}
