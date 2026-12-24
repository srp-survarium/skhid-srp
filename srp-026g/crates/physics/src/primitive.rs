//! A box, a ball, a cylinder or a capsule as the game makes one, scales it and asks how hard it is to turn: Bullet 2.79's
//! constructors, `setLocalScaling` and `calculateLocalInertia`, in the order of operations of 0.26g.

use crate::bounds::{AXES, Bounds};
use crate::pair_detector::{Axis, Vec3};
use crate::ray::ConvexShape;

/// `CONVEX_DISTANCE_MARGIN` (0xA2D7DC): what a shape has around it that counts as it, m.
const MARGIN_M: f32 = 0.04;
/// The most of it that a small shape has: this part of its smallest half (`setSafeMargin` 0xA8CA0).
const MOST: f32 = 0.1;

// The executable has one twelfth twice, a bit apart.
const TWELFTH: f32 = 0.083_333_336;
const CAPSULES_TWELFTH: f32 = 0.083_333_33;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Box,
    Ball,
    /// Along y, as every cylinder and capsule the game makes.
    Cylinder,
    Capsule,
}

/// What a primitive's shape keeps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Primitive {
    pub kind: Kind,
    pub scaling: Vec3,
    /// Its scaled halves less the margin. Of a ball its radius, unscaled, and two zeros. Of a capsule the radius and,
    /// along y, half the way between the middles of its two ends, with nothing taken off either.
    pub implicit: Vec3,
    pub margin: f32,
}

impl Primitive {
    /// A box (0xA96D0) or a cylinder (0xA9D40) by its halves.
    fn edged(kind: Kind, half: Vec3) -> Primitive {
        let [x, y, z] = half;
        let smallest = if y > x {
            if z > x { x } else { z }
        } else if z > y {
            y
        } else {
            z
        };
        let most = smallest * MOST;
        let margin = if MARGIN_M > most { most } else { MARGIN_M };
        Primitive { kind, scaling: [1.0; 3], implicit: half.map(|a| a - margin), margin }
    }

    pub fn new_box(half: Vec3) -> Primitive {
        Primitive::edged(Kind::Box, half)
    }

    pub fn cylinder(half: Vec3) -> Primitive {
        Primitive::edged(Kind::Cylinder, half)
    }

    /// 0x74210.
    pub fn ball(radius: f32) -> Primitive {
        Primitive { kind: Kind::Ball, scaling: [1.0; 3], implicit: [radius, 0.0, 0.0], margin: radius }
    }

    /// 0xA5E20; `height` is between the middles of its two ends.
    pub fn capsule(radius: f32, height: f32) -> Primitive {
        Primitive {
            kind: Kind::Capsule,
            scaling: [1.0; 3],
            implicit: [radius, height * 0.5, radius],
            margin: MARGIN_M,
        }
    }

    /// The same one `scaling` times its first size (0xA9BE0, a ball's 0x8DEF0).
    pub fn scaled(&self, scaling: Vec3) -> Primitive {
        let scaling = scaling.map(f32::abs);
        let implicit = match self.kind {
            Kind::Ball => self.implicit,
            Kind::Box | Kind::Cylinder | Kind::Capsule => AXES.map(|k| {
                let unscaled = (self.implicit[k] + self.margin) / self.scaling[k];
                scaling[k] * unscaled - self.margin
            }),
        };
        Primitive { scaling, implicit, ..*self }
    }

    /// As it is met.
    pub fn outline(&self) -> ConvexShape {
        let Primitive { implicit, margin, scaling, .. } = *self;
        match self.kind {
            Kind::Box => ConvexShape::Box { implicit, margin },
            Kind::Ball => ConvexShape::sphere(implicit[0], scaling[0]),
            Kind::Cylinder => ConvexShape::CylinderY { implicit, margin },
            Kind::Capsule => ConvexShape::Capsule { implicit, scaling, margin, up: Axis::Y },
        }
    }

    /// How hard it is to turn about each of its axes, when it weighs `mass` (0xA9990, 0xA6C10, 0xA9E30, 0xA6400).
    pub fn inertia(&self, mass: f32) -> Vec3 {
        let half = self.implicit.map(|a| a + self.margin);
        match self.kind {
            Kind::Box => of_a_box(half.map(|a| a * 2.0), |sum| (sum * mass) * TWELFTH),
            Kind::Ball => {
                let radius = self.implicit[0] * self.scaling[0];
                [((radius * radius) * mass) * 0.4; 3]
            }
            Kind::Cylinder => {
                let [radius, height] = [half[0] * half[0], (half[1] * half[1]) * 4.0];
                let across = height * (mass * TWELFTH) + radius * (mass * 0.25);
                [across, radius * (mass * 0.5), across]
            }
            Kind::Capsule => {
                let [radius, along, _] = self.implicit;
                let whole = [radius, along + radius, radius].map(|a| (a + MARGIN_M) * 2.0);
                let share = mass * CAPSULES_TWELFTH;
                of_a_box(whole, |sum| sum * share)
            }
        }
    }
}

/// Of a box by its sides: about an axis, `weigh` of the sum of the squares of the other two.
fn of_a_box(sides: Vec3, weigh: impl Fn(f32) -> f32) -> Vec3 {
    let [x, y, z] = sides.map(|a| a * a);
    [y + z, x + z, x + y].map(weigh)
}

/// How hard a compound is to turn: as the box around it (0x8AC50).
pub fn compound_inertia(around: &Bounds, mass: f32) -> Vec3 {
    let sides = AXES.map(|k| ((around.max[k] - around.min[k]) * 0.5) * 2.0);
    of_a_box(sides, |sum| (sum * mass) * TWELFTH)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pair_detector::Transform;

    const HERE: Transform = Transform { basis: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], origin: [0.0; 3] };

    fn close(one: Vec3, other: Vec3) -> bool {
        AXES.iter().all(|&k| (one[k] - other[k]).abs() < 1e-5)
    }

    #[test]
    fn a_shape_is_as_big_as_it_was_asked_to_be() {
        for made in [Primitive::new_box, Primitive::cylinder] {
            for half in [[1.0, 2.0, 3.0], [0.01, 2.0, 3.0], [0.3, 0.2, 0.3], [5.0, 5.0, 0.02]] {
                let (_, max) = made(half).outline().aabb(&HERE);
                assert!(close(max, half), "{half:?} {max:?}");
                let (_, max) = made(half).scaled([2.0, 1.0, -0.5]).outline().aabb(&HERE);
                assert!(close(max, [half[0] * 2.0, half[1], half[2] * 0.5]), "{half:?} {max:?}");
            }
        }
        let (_, max) = Primitive::ball(0.5).scaled([3.0, 1.0, 1.0]).outline().aabb(&HERE);
        assert!(close(max, [1.5; 3]));
    }

    #[test]
    fn only_a_small_shape_has_less_margin() {
        assert_eq!(Primitive::new_box([1.0; 3]).margin, MARGIN_M);
        assert_eq!(Primitive::new_box([1.0, 1.0, 0.1]).margin, 0.1 * MOST);
        assert_eq!(Primitive::cylinder([0.1, 0.2, 0.3]).margin, 0.1 * MOST);
        assert_eq!(Primitive::cylinder([0.3, 0.1, 0.3]).margin, 0.1 * MOST);
    }

    #[test]
    fn a_cube_turns_the_same_every_way() {
        let own = Primitive::new_box([1.0; 3]).inertia(6.0);
        assert!(close(own, [4.0; 3]), "{own:?}");
        let around = compound_inertia(&Bounds { min: [-1.0; 3], max: [1.0; 3] }, 6.0);
        assert!(close(around, own));
    }
}
