//! The parts of the game's shapes, each with its place: what a question about contacts asks one by one
//! (`physics::overlap`), for patches 474 (world_tick) and 475 (world_questions).
//!
//! A mesh is only ever what a primitive is in: nothing that is a mesh is pushed or thrown, and the original has no test
//! of two meshes.

#![forbid(unsafe_code)]

use physics::cast::compose;
use physics::overlap::{self, First, Held, Reach, WayOut, WaysOut};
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

/// What a part is of, as far as it decides which of two shapes a test starts from.
#[derive(Clone, Copy)]
pub struct Whole {
    from_origin_squared: f32,
    is_compound: bool,
}

impl Whole {
    pub fn alone(place: &Transform) -> Whole {
        let [x, y, z] = place.origin;
        Whole { from_origin_squared: x * x + y * y + z * z, is_compound: false }
    }

    fn of(shape: &Shape<'_>, place: &Transform) -> Whole {
        Whole { is_compound: matches!(shape, Shape::Compound(_)), ..Whole::alone(place) }
    }

    /// The object nearer the world's origin (the near callback 0x8F860, which the game has of its own: so every game
    /// starts from the same one), but a compound's part before a whole; of two compounds the farther one's.
    fn first(&self, there: &Whole) -> First {
        let is_nearer = self.from_origin_squared < there.from_origin_squared;
        match (self.is_compound, there.is_compound) {
            (false, false) if is_nearer => First::One,
            (true, true) if !is_nearer => First::One,
            (true, false) => First::One,
            _ => First::Other,
        }
    }
}

/// The deepest that something held, itself or a part of `whole`, is in the parts of a shape at `place`.
pub fn deepest(held: Held<'_>, whole: Whole, reach: &Reach, shape: &Shape<'_>, place: &Transform) -> Option<WayOut> {
    let first = whole.first(&Whole::of(shape, place));
    let mut deepest = None;
    within(shape, place, reach, &mut |part| deepest = deeper(deepest, overlap::way_out(held, part.held(), first)));
    deepest
}

/// How a shape gets out of another: the way out of where it is the deepest in it.
pub fn way_out(shape: &Shape<'_>, place: &Transform, other: &Shape<'_>, there: &Transform) -> Option<WayOut> {
    let (whole, mut out) = (Whole::of(shape, place), None);
    primitives(shape, place, &mut |primitive, place| {
        let side = primitive.side();
        let held = Held { shape: &side.shape, margin: side.margin, place };
        out = deeper(out, deepest(held, whole, &Reach::of(primitive.outline(), *place), other, there));
    });
    out
}

/// How deep a shape may be in another and still be only on it, metres: what is pushed out by all its depth is on either
/// side of the surface by the rounding, and by up to this much by [`physics::penetration`]'s steps.
const ONLY_ON_IT_M: f32 = 1.0e-4;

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
            if wants(found) {
                way_out(shape, place, &object.shape(), &object.place())
                    .filter(|way| way.depth > ONLY_ON_IT_M)
                    .into_iter()
                    .for_each(|way| ways.add(way));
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
