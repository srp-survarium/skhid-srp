//! What a shape that is held somewhere is in, or near: a thrown thing at the end of a step ([`crate::thrown`]), the ball
//! of a blast, a trap before it is put down, a sensor.
//!
//! Derived from Bullet Continuous Collision Detection and Physics Library,
//! Copyright (c) 2003-2006 Erwin Coumans http://continuousphysics.com/Bullet/
//!
//! This software is provided 'as-is', without any express or implied warranty. In no event will the authors
//! be held liable for any damages arising from the use of this software. Permission is granted to anyone to
//! use this software for any purpose, including commercial applications, and to alter it and redistribute it
//! freely, subject to the following restrictions:
//!
//! 1. The origin of this software must not be misrepresented; you must not claim that you wrote the original
//!    software. If you use this software in a product, an acknowledgment in the product documentation would
//!    be appreciated but is not required.
//! 2. Altered source versions must be plainly marked as such, and must not be misrepresented as being the
//!    original software.
//! 3. This notice may not be removed or altered from any source distribution.
//!
//! This file is an altered version.

use engine_math::Vec3;

use crate::cast::compose;
use crate::closest_points::{Contact, closest_points};
use crate::formulas::{Ball, Block, Capsule, ball_out_of_ball, box_out_of_box, capsule_out_of_capsule};
use crate::pair_detector::{ClosestPointInput, Detector, Margins, Penetration, Transform, WorldShape};
use crate::penetration::Convex;
use crate::ray::{ConvexShape, inverse};
use crate::bounds::Bounds;

/// `gContactBreakingThreshold`, metres: by how much every box in the world is larger than what is in it (0x9FF67).
const CONTACT_M: f32 = 0.02;

/// Where to look for what a shape may touch. What is near but not asked for is not touched, and the original asks each
/// kind of thing its own way.
#[derive(Clone, Copy, Debug)]
pub struct Reach {
    shape: ConvexShape,
    place: Transform,
}

impl Reach {
    pub fn of(shape: ConvexShape, place: Transform) -> Reach {
        Reach { shape, place }
    }

    /// The box that meets the box of what the shape may touch, in the world.
    pub fn in_world(&self) -> Bounds {
        self.about(&self.place, CONTACT_M)
    }

    /// The box that meets a child's box, in the frame of a compound at `place` (`btCompoundCollisionAlgorithm`).
    pub fn in_compound(&self, place: &Transform) -> Bounds {
        self.about(&self.seen_from(place), 0.0)
    }

    /// The box that meets a triangle's box, in the frame of a mesh at `place` (`setTimeStepAndCounters` 0xC5710). A
    /// triangle's box is without the mesh's margin: so a thing that comes down on a floor touches it when it is in the
    /// margin, not when it is only near.
    pub fn in_mesh(&self, place: &Transform, margin: f32) -> Bounds {
        self.about(&self.seen_from(place), margin)
    }

    fn seen_from(&self, place: &Transform) -> Transform {
        compose(&inverse(place), &self.place)
    }

    fn about(&self, place: &Transform, around: f32) -> Bounds {
        let (min, max) = self.shape.aabb(place);
        Bounds { min: min.map(|low| low - around), max: max.map(|high| high + around) }
    }
}

/// A shape with its margin, at its place.
#[derive(Clone, Copy, Debug)]
pub struct Held<'a> {
    pub shape: &'a WorldShape,
    pub margin: f32,
    pub place: &'a Transform,
}

impl Held<'_> {
    /// As it is where it meets `other`: a ball meets a triangle itself, not its margin (`SphereTriangleDetector`).
    fn beside(self, other: &WorldShape) -> Self {
        match (self.shape, other) {
            (WorldShape::Triangle(_), WorldShape::Sphere) => Held { margin: 0.0, ..self },
            _ => self,
        }
    }

    fn ball(&self) -> Ball {
        Ball { middle: Vec3::from_array(self.place.origin), radius: self.margin }
    }

    fn block(&self, half: &[f32; 3]) -> Block {
        Block::new(half.map(|half| half + self.margin), self.place)
    }
}

/// How a shape gets out of what it is in: the shortest way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WayOut {
    pub normal: Vec3,
    /// Metres, more than 0.
    pub depth: f32,
}

impl WayOut {
    /// None when the two are `distance` from each other and not in each other.
    pub(crate) fn of(normal: Vec3, distance: f32) -> Option<WayOut> {
        (distance < 0.0).then_some(WayOut { normal, depth: -distance })
    }

    pub fn push(&self) -> Vec3 {
        self.normal * self.depth
    }

    /// Whether this one is deeper. Of two as deep the normals decide: the answer must not hang on the order in which the
    /// two were found, which is not the same in every game.
    pub fn is_deeper_than(&self, other: &WayOut) -> bool {
        let key = |way: &WayOut| [way.depth, way.normal.x, way.normal.y, way.normal.z];
        key(self).iter().zip(key(other)).map(|(a, b)| a.total_cmp(&b)).find(|o| o.is_ne()).is_some_and(|o| o.is_gt())
    }
}

/// The ways out of everything a shape is in, one a thing, the deepest first. Beyond [`WaysOut::MOST`] the shallowest are
/// left out: what is added in another order makes the same.
#[derive(Clone, Copy, Debug, Default)]
pub struct WaysOut {
    ways: [Option<WayOut>; WaysOut::MOST],
}

impl WaysOut {
    pub const MOST: usize = 8;

    pub fn add(&mut self, mut way: WayOut) {
        for held in &mut self.ways {
            match held {
                None => {
                    *held = Some(way);
                    return;
                }
                Some(other) if way.is_deeper_than(other) => core::mem::swap(other, &mut way),
                Some(_) => {}
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.ways[0].is_none()
    }

    /// Where a shape at `from` is when it went all of them.
    pub fn push(&self, from: [f32; 3]) -> [f32; 3] {
        self.ways.iter().flatten().fold(Vec3::from_array(from), |at, way| at + way.push()).to_array()
    }
}

/// Which of two shapes the test starts from: with a round one in it the answer is not the same the other way round.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum First {
    One,
    Other,
}

/// How `one` gets out of `other`; none when it is not in it. A triangle is never first.
pub fn way_out(one: Held<'_>, other: Held<'_>, first: First) -> Option<WayOut> {
    match (first, other.shape) {
        (First::One, _) | (_, WorldShape::Triangle(_)) => first_out_of_second(one, other),
        (First::Other, _) => first_out_of_second(other, one).map(|way| WayOut { normal: -way.normal, ..way }),
    }
}

fn first_out_of_second(first: Held<'_>, second: Held<'_>) -> Option<WayOut> {
    match (first.shape, second.shape) {
        (WorldShape::Sphere, WorldShape::Sphere) => ball_out_of_ball(first.ball(), second.ball()),
        (WorldShape::Box { half_extents: one }, WorldShape::Box { half_extents: other }) => {
            box_out_of_box(first.block(one), second.block(other))
        }
        (
            &WorldShape::Capsule { radius, half_height, up, .. },
            &WorldShape::Capsule { radius: other_radius, half_height: other_half, up: other_up, .. },
        ) => capsule_out_of_capsule(
            Capsule::new(radius, half_height, up, first.place),
            Capsule::new(other_radius, other_half, other_up, second.place),
        ),
        _ => nearest(first, second, 0.0)
            .and_then(|contact| WayOut::of(Vec3::from_array(contact.normal_on_b), contact.distance)),
    }
}

/// The nearest points of two shapes, if they are no farther than `near` from each other.
pub(crate) fn nearest(one: Held<'_>, other: Held<'_>, near: f32) -> Option<Contact> {
    let (one, other) = (one.beside(other.shape), other.beside(one.shape));
    let detector = Detector {
        margins: Margins::Applied { a: one.margin, b: other.margin },
        penetration: Penetration::Solver { catch_degeneracies: true },
    };
    let reach = (one.margin + other.margin) + near;
    let input = ClosestPointInput {
        transform_a: *one.place,
        transform_b: *other.place,
        maximum_distance_squared: reach * reach,
    };
    let one = Convex { shape: one.shape, margin: one.margin };
    let other = Convex { shape: other.shape, margin: other.margin };
    closest_points(&detector, one, other, &input).contact.filter(|contact| contact.distance <= near)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion::IDENTITY;

    fn at(x: f32, y: f32, z: f32) -> Transform {
        Transform { origin: [x, y, z], ..IDENTITY }
    }

    #[test]
    fn a_ball_in_a_box_gets_out_by_the_nearest_side() {
        let (ball, block) = (WorldShape::Sphere, WorldShape::Box { half_extents: [1.0, 1.0, 1.0] });
        let (there, here) = (at(0.0, 1.3, 0.0), at(0.0, 0.0, 0.0));
        let ball = Held { shape: &ball, margin: 0.5, place: &there };
        let floor = Held { shape: &block, margin: 0.0, place: &here };
        let [way, other] = [First::One, First::Other].map(|first| way_out(ball, floor, first).unwrap());
        assert!((way.push() - other.push()).length() < 1e-5, "{way:?} {other:?}");
        assert!((way.depth - 0.2).abs() < 1e-5, "{way:?}");
        assert!((way.push() - Vec3::new(0.0, 0.2, 0.0)).length() < 1e-5, "{way:?}");
        let away = at(0.0, 1.6, 0.0);
        assert_eq!(way_out(Held { place: &away, ..ball }, floor, First::One), None);
    }

    #[test]
    fn ways_out_do_not_hang_on_the_order_they_are_found_in() {
        let ways: [WayOut; 11] = core::array::from_fn(|at| WayOut {
            normal: Vec3::new(0.3 * at as f32, 1.0, -0.7),
            depth: 0.1 + (at * 7 % 11) as f32 / 30.0,
        });
        let (mut one, mut other) = (WaysOut::default(), WaysOut::default());
        assert!(one.is_empty());
        ways.iter().for_each(|way| one.add(*way));
        ways.iter().rev().for_each(|way| other.add(*way));
        assert!(!one.is_empty());
        assert_eq!(one.push([1.0, 2.0, 3.0]).map(f32::to_bits), other.push([1.0, 2.0, 3.0]).map(f32::to_bits));
    }

    #[test]
    fn one_of_two_ways_as_deep_is_always_the_deeper() {
        let way = |x: f32, depth: f32| WayOut { normal: Vec3::new(x, 1.0, 0.0), depth };
        assert!(way(0.0, 2.0).is_deeper_than(&way(5.0, 1.0)));
        assert_ne!(way(1.0, 1.0).is_deeper_than(&way(-1.0, 1.0)), way(-1.0, 1.0).is_deeper_than(&way(1.0, 1.0)));
        assert!(!way(1.0, 1.0).is_deeper_than(&way(1.0, 1.0)));
    }
}
