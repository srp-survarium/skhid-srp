//! Boxes, and a ray through them, as Bullet 2.79 has them in 0.26g. [`crate::box_tree`] and [`crate::mesh_tree`] keep
//! many of them.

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

#[cfg(test)]
mod tests {
    use super::*;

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
