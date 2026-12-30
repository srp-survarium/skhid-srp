//! Boxes, and a ray through them, as Bullet 2.79 has them in 0.26g. [`crate::box_tree`] and [`crate::mesh_tree`] keep
//! many of them.

use core::simd::cmp::SimdPartialOrd;
use core::simd::{Select, f32x4, mask32x4};

use crate::pair_detector::{Transform, Vec3};
use crate::ray::inverse;
use crate::sqrt;

/// `BT_LARGE_FLOAT` (0xA2D990): one over a direction's zero.
const LARGE: f32 = 1e18;

pub(crate) const AXES: [usize; 3] = [0, 1, 2];

/// What `of` gives for each axis, in their order. An array's own `map` stays a call where the build is for size
/// (`walk-step-count`), and the trees ask at every node.
#[inline(always)]
pub(crate) fn axes<T>(mut of: impl FnMut(usize) -> T) -> [T; 3] {
    [of(0), of(1), of(2)]
}

/// A box: its lowest and its highest corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub min: Vec3,
    pub max: Vec3,
}

impl Bounds {
    /// No box: what a ray moves along its way.
    pub const NONE: Bounds = Bounds { min: [0.0; 3], max: [0.0; 3] };

    /// Whether two boxes meet; touching counts (`Intersect`, 0xA596A).
    #[inline]
    pub fn meets(&self, other: &Bounds) -> bool {
        let apart = |k: usize| other.max[k] < self.min[k] || self.max[k] < other.min[k];
        !(apart(0) || apart(1) || apart(2))
    }

    /// The box around both.
    #[inline]
    pub fn with(&self, other: &Bounds) -> Bounds {
        Bounds {
            min: axes(|k| self.min[k].min(other.min[k])),
            max: axes(|k| self.max[k].max(other.max[k])),
        }
    }

    /// The box around this one in the frame of what stands at `place`.
    pub fn seen_from(&self, place: &Transform) -> Bounds {
        let inverse = inverse(place);
        let half = axes(|k| (self.max[k] - self.min[k]) * 0.5);
        let middle = inverse.apply(axes(|k| self.min[k] + half[k]));
        let reach = inverse.basis.map(|row| axes(|k| row[k].abs() * half[k]).iter().sum::<f32>());
        Bounds { min: axes(|k| middle[k] - reach[k]), max: axes(|k| middle[k] + reach[k]) }
    }

    /// The box around this one, `margin` wider, of something that stands at `place` (`btTransformAabb`, in a mesh's
    /// `getAabb` 0xA79C0 and a compound's 0x8A900).
    pub fn of_what_stands_at(&self, place: &Transform, margin: f32) -> Bounds {
        let half = axes(|k| (self.max[k] - self.min[k]) * 0.5 + margin);
        let middle = place.apply(axes(|k| (self.max[k] + self.min[k]) * 0.5));
        let reach = place.basis.map(|row| {
            let [x, y, z] = axes(|k| row[k].abs() * half[k]);
            (y + z) + x
        });
        Bounds { min: axes(|k| middle[k] - reach[k]), max: axes(|k| middle[k] + reach[k]) }
    }

    /// Where the origin of a box that moves can be when the two meet: `swept` is that box about its origin.
    #[inline]
    pub fn reached_by(&self, swept: &Bounds) -> Bounds {
        Bounds { min: axes(|k| self.min[k] - swept.max[k]), max: axes(|k| self.max[k] - swept.min[k]) }
    }
}

/// A ray as `btRayAabb2` takes it.
#[derive(Clone, Copy, Debug)]
pub struct Ray {
    from: Vec3,
    /// One over each part of its direction.
    inverse: Vec3,
    length: f32,
}

impl Ray {
    /// As a mesh's and a compound's tree are asked.
    pub fn between(from: Vec3, to: Vec3) -> Ray {
        Ray::summed(from, to, |[x, y, z]| (y + z) + x)
    }

    /// As the world's objects are asked for a ray (`btSingleRayCallback`'s constructor 0xA3050).
    pub fn through_world(from: Vec3, to: Vec3) -> Ray {
        Ray::summed(from, to, |[x, y, z]| (y + x) + z)
    }

    /// As the world's objects are asked for a sweep (`btSingleSweepCallback`'s constructor 0xA3420).
    pub fn swept_through_world(from: Vec3, to: Vec3) -> Ray {
        Ray::summed(from, to, |[x, y, z]| (x + z) + y)
    }

    /// The executable adds three products in another order in each of its copies of this: `sum` is that order.
    fn summed(from: Vec3, to: Vec3, sum: fn(Vec3) -> f32) -> Ray {
        let way = axes(|k| to[k] - from[k]);
        let scale = 1.0 / sqrt(sum(way.map(|w| w * w)));
        let direction = way.map(|w| w * scale);
        Ray {
            from,
            inverse: direction.map(|d| if d == 0.0 { LARGE } else { 1.0 / d }),
            length: sum(axes(|k| direction[k] * way[k])),
        }
    }

    /// The part of the ray between a box's two planes across an axis.
    #[inline]
    fn between_planes(&self, bounds: &Bounds, axis: usize) -> (f32, f32) {
        let (near, far) = if self.inverse[axis] < 0.0 { (bounds.max, bounds.min) } else { (bounds.min, bounds.max) };
        ((near[axis] - self.from[axis]) * self.inverse[axis], (far[axis] - self.from[axis]) * self.inverse[axis])
    }

    /// Whether the ray goes through a box (`btRayAabb2`). A number that is not one compares false, as in the original:
    /// so no comparison here may be turned around.
    #[inline]
    pub fn meets(&self, bounds: &Bounds) -> bool {
        let (mut enters, mut leaves) = self.between_planes(bounds, 0);
        for axis in [1, 2] {
            let (near, far) = self.between_planes(bounds, axis);
            if enters > far || near > leaves {
                return false;
            }
            if near > enters {
                enters = near;
            }
            if leaves > far {
                leaves = far;
            }
        }
        self.length > enters && leaves > 0.0
    }
}

/// A ray and the box that moves along it: what a tree asks at each of its nodes on a sweep's way,
/// [`Ray::meets`] of the node's box as [`Bounds::reached_by`] widens it, with the three axes' sums and products in one
/// vector's lanes. A lane is the scalar's own arithmetic, so the answer is the same one, also where a number is none
/// (this module's test).
#[derive(Clone, Copy, Debug)]
pub struct SweptRay {
    from: f32x4,
    inverse: f32x4,
    /// The axes along which the ray goes back: a box's far side is met first there.
    back: mask32x4,
    swept_min: f32x4,
    swept_max: f32x4,
    length: f32,
}

/// A vector's three numbers in a vector's lanes, the fourth zero.
#[inline]
pub(crate) fn lanes(v: Vec3) -> f32x4 {
    f32x4::from_array([v[0], v[1], v[2], 0.0])
}

impl Ray {
    /// The ray with a box that moves along it, about its own origin.
    pub fn sweeping(&self, swept: &Bounds) -> SweptRay {
        let inverse = lanes(self.inverse);
        SweptRay {
            from: lanes(self.from),
            inverse,
            back: inverse.simd_lt(f32x4::splat(0.0)),
            swept_min: lanes(swept.min),
            swept_max: lanes(swept.max),
            length: self.length,
        }
    }
}

impl SweptRay {
    /// Whether the moving box meets a box on its way: `ray.meets(&bounds.reached_by(swept))`.
    #[inline]
    pub fn meets(&self, bounds: &Bounds) -> bool {
        self.meets_corners(lanes(bounds.min), lanes(bounds.max))
    }

    /// [`SweptRay::meets`] of a box by its two corners, the fourth lane of each zero.
    #[inline]
    pub fn meets_corners(&self, min: f32x4, max: f32x4) -> bool {
        let (low, high) = (min - self.swept_max, max - self.swept_min);
        let near = ((self.back.select(high, low) - self.from) * self.inverse).to_array();
        let far = ((self.back.select(low, high) - self.from) * self.inverse).to_array();
        let (mut enters, mut leaves) = (near[0], far[0]);
        for axis in [1, 2] {
            if enters > far[axis] || near[axis] > leaves {
                return false;
            }
            if near[axis] > enters {
                enters = near[axis];
            }
            if leaves > far[axis] {
                leaves = far[axis];
            }
        }
        self.length > enters && leaves > 0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The vector's answer is the scalar's, for boxes on the way, beside it and behind it, rays along an axis, and
    /// numbers that are none.
    #[test]
    fn a_swept_ray_answers_as_the_ray_and_the_reached_box() {
        let mut seed = 5u64;
        let mut next = move || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 40) as f32 / (1u64 << 24) as f32
        };
        let odd = [0.0, -0.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1e-30, 1e30, f32::MAX];
        let (mut met, mut missed) = (0, 0);
        for round in 0..200_000 {
            let mut number = |wide: f32| if round % 8 == 7 && next() < 0.15 { odd[(next() * 8.0) as usize % 8] } else { (next() - 0.5) * wide };
            let from = [number(40.0), number(40.0), number(40.0)];
            let along = if round % 5 == 0 { [0.0, number(3.0), 0.0] } else { [number(6.0), number(6.0), number(6.0)] };
            let to = [from[0] + along[0], from[1] + along[1], from[2] + along[2]];
            let share = number(2.0).abs();
            let at = [0, 1, 2].map(|k| from[k] + along[k] * share + number(3.0) - 1.0);
            let bounds = Bounds { min: at, max: [at[0] + number(4.0).abs(), at[1] + number(4.0).abs(), at[2] + number(4.0).abs()] };
            let from = if round % 16 == 3 { [bounds.min[0], from[1], from[2]] } else { from };
            let half = [number(2.0).abs(), number(2.0).abs(), number(2.0).abs()];
            let swept = if round % 3 == 0 { Bounds::NONE } else { Bounds { min: half.map(|h| -h), max: half } };
            for ray in [Ray::between(from, to), Ray::through_world(from, to), Ray::swept_through_world(from, to)] {
                let expected = ray.meets(&bounds.reached_by(&swept));
                assert_eq!(ray.sweeping(&swept).meets(&bounds), expected, "{ray:?} {bounds:?} {swept:?}");
                met += u32::from(expected);
                missed += u32::from(!expected);
            }
        }
        assert!(met > 50_000 && missed > 50_000, "{met} {missed}");
    }

    #[test]
    fn a_ray_meets_the_boxes_on_its_way_only() {
        let ray = Ray::between([0.0; 3], [10.0, 0.0, 0.0]);
        let at = |x: f32, y: f32| Bounds { min: [x, y - 0.5, -0.5], max: [x + 1.0, y + 0.5, 0.5] };
        assert!(ray.meets(&at(4.0, 0.0)));
        assert!(!ray.meets(&at(4.0, 3.0)), "beside it");
        assert!(!ray.meets(&at(11.0, 0.0)), "past its end");
        assert!(!ray.meets(&at(-3.0, 0.0)), "behind it");
        let swept = Bounds { min: [-1.0; 3], max: [1.0; 3] };
        assert!(!ray.meets(&at(4.0, 1.0)), "beside it by half a metre");
        assert!(ray.meets(&at(4.0, 1.0).reached_by(&swept)), "but not beside a box two metres wide");
    }

    #[test]
    fn a_box_is_seen_whole_from_a_turned_place() {
        // a quarter turn about y, x to -z, and 10 m along x
        let place = Transform { basis: [[0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]], origin: [10.0, 0.0, 0.0] };
        let seen = Bounds { min: [10.0, 1.0, -3.0], max: [12.0, 2.0, -1.0] }.seen_from(&place);
        assert_eq!(seen, Bounds { min: [1.0, 1.0, 0.0], max: [3.0, 2.0, 2.0] });
    }
}
