//! How deep two shapes are in each other, for the pairs Bullet has a formula for: two balls, two capsules, two boxes.
//! Every other pair is asked of its closest points ([`crate::closest_points`]).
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
//!
//! This file is an altered version: `btSphereSphereCollisionAlgorithm`, `capsuleCapsuleDistance` and `dBoxBox2`, of
//! whose contacts it keeps the deepest.

use engine_math::Vec3;

use crate::overlap::WayOut;
use crate::pair_detector::{Axis, Transform};
use crate::sqrt;

/// `SIMD_EPSILON`.
const EPSILON: f32 = f32::EPSILON;

/// How a ball gets out of another.
pub(crate) fn ball_out_of_ball(one: Ball, other: Ball) -> Option<WayOut> {
    let between = one.middle - other.middle;
    let (apart, touching) = (between.length(), one.radius + other.radius);
    let normal = if apart > EPSILON { between * (1.0 / apart) } else { Vec3::new(1.0, 0.0, 0.0) };
    WayOut::of(normal, apart - touching)
}

#[derive(Clone, Copy)]
pub(crate) struct Ball {
    pub middle: Vec3,
    pub radius: f32,
}

/// A capsule in the world: all that is no farther than `radius` from a line.
#[derive(Clone, Copy)]
pub(crate) struct Capsule {
    middle: Vec3,
    along: Vec3,
    half: f32,
    radius: f32,
}

impl Capsule {
    pub fn new(radius: f32, half: f32, up: Axis, place: &Transform) -> Capsule {
        Capsule { middle: Vec3::from_array(place.origin), along: axes(place)[up.index()], half, radius }
    }
}

/// How a capsule gets out of another.
pub(crate) fn capsule_out_of_capsule(one: Capsule, other: Capsule) -> Option<WayOut> {
    let between = other.middle - one.middle;
    let (level, on_one, on_other) = (one.along.dot(other.along), one.along.dot(between), other.along.dot(between));
    let across = 1.0 - level * level;
    let near_one = if across == 0.0 { 0.0 } else { within((on_one - on_other * level) / across, one.half) };
    let near_other = near_one * level - on_other;
    let kept = within(near_other, other.half);
    let near_one = if kept == near_other { near_one } else { within(kept * level + on_one, one.half) };
    let line = between - one.along * near_one + other.along * kept;
    let length_squared = line.dot(line);
    let normal = if length_squared <= EPSILON * EPSILON {
        beside(one.along)
    } else {
        line * -(1.0 / sqrt(length_squared))
    };
    WayOut::of(normal, sqrt(length_squared) - one.radius - other.radius)
}

fn within(along: f32, half: f32) -> f32 {
    if along < -half {
        -half
    } else if along > half {
        half
    } else {
        along
    }
}

/// A direction at right angles to `n` (`btPlaneSpace1`'s first).
fn beside(n: Vec3) -> Vec3 {
    if n.z.abs() > core::f32::consts::FRAC_1_SQRT_2 {
        let k = 1.0 / sqrt(n.y * n.y + n.z * n.z);
        Vec3::new(0.0, -n.z * k, n.y * k)
    } else {
        let k = 1.0 / sqrt(n.x * n.x + n.y * n.y);
        Vec3::new(-n.y * k, n.x * k, 0.0)
    }
}

/// A box in the world.
#[derive(Clone, Copy)]
pub(crate) struct Block {
    middle: Vec3,
    axes: [Vec3; 3],
    half: [f32; 3],
}

impl Block {
    pub fn new(half: [f32; 3], place: &Transform) -> Block {
        Block { middle: Vec3::from_array(place.origin), axes: axes(place), half }
    }
}

/// The two other axes of each.
const OTHERS: [(usize, usize); 3] = [(1, 2), (0, 2), (0, 1)];

/// What parts two boxes the least.
#[derive(Clone, Copy)]
enum Between {
    Face { of_first: bool, axis: usize },
    Edges,
}

/// How `first` gets out of `second`: along the one of the fifteen directions in which it is the least in it, as far as the
/// deepest of what touches is in.
pub(crate) fn box_out_of_box(first: Block, second: Block) -> Option<WayOut> {
    let apart = second.middle - first.middle;
    let on_first = first.axes.map(|axis| axis.dot(apart));
    let level = first.axes.map(|one| second.axes.map(|other| one.dot(other)));
    let steep = level.map(|row| row.map(f32::abs));
    let (a, b) = (first.half, second.half);

    let mut least = (f32::NEG_INFINITY, Vec3::ZERO, Between::Edges);
    let faces = [0, 1, 2].map(|i| {
        let reach = a[i] + b[0] * steep[i][0] + b[1] * steep[i][1] + b[2] * steep[i][2];
        (on_first[i], reach, first.axes[i], Between::Face { of_first: true, axis: i })
    });
    let others = [0, 1, 2].map(|j| {
        let reach = a[0] * steep[0][j] + a[1] * steep[1][j] + a[2] * steep[2][j] + b[j];
        (second.axes[j].dot(apart), reach, second.axes[j], Between::Face { of_first: false, axis: j })
    });
    for (along, reach, axis, between) in faces.into_iter().chain(others) {
        let gap = along.abs() - reach;
        if gap > 0.0 {
            return None;
        }
        if gap > least.0 {
            least = (gap, if along < 0.0 { -axis } else { axis }, between);
        }
    }
    let steep = steep.map(|row| row.map(|cosine| cosine + 1.0e-5));
    for (i, j) in (0..9).map(|at| (at / 3, at % 3)) {
        let ((lo, hi), (left, right)) = (OTHERS[i], OTHERS[j]);
        let (next, last) = ((i + 1) % 3, (i + 2) % 3);
        let along = on_first[last] * level[next][j] - on_first[next] * level[last][j];
        let reach = a[lo] * steep[hi][j] + a[hi] * steep[lo][j] + b[left] * steep[i][right] + b[right] * steep[i][left];
        let gap = along.abs() - reach;
        if gap > EPSILON {
            return None;
        }
        let length = sqrt(level[next][j] * level[next][j] + level[last][j] * level[last][j]);
        if length > EPSILON {
            let gap = gap / length;
            // two edges only when that is clearly less than any face
            if gap * 1.05 > least.0 {
                let axis = first.axes[next] * (-level[last][j] / length) + first.axes[last] * (level[next][j] / length);
                least = (gap, if along < 0.0 { -axis } else { axis }, Between::Edges);
            }
        }
    }

    let (gap, towards, between) = least;
    let depth = match between {
        Between::Edges => -gap,
        Between::Face { of_first: true, axis } => deepest_on_face(&first, axis, towards, &second)?,
        Between::Face { of_first: false, axis } => deepest_on_face(&second, axis, -towards, &first)?,
    };
    WayOut::of(-towards, -depth)
}

/// How deep the nearest face of `other` is under the face of `block` on its `axis`, to the side of `normal`: only what is
/// over that face counts.
fn deepest_on_face(block: &Block, axis: usize, normal: Vec3, other: &Block) -> Option<f32> {
    let facing = other.axes.map(|axis| axis.dot(normal));
    let flat = match facing.map(f32::abs) {
        [x, y, z] if y > x && y > z => 1,
        [x, y, z] if y <= x && x > z => 0,
        _ => 2,
    };
    let to_face = if facing[flat] < 0.0 { other.half[flat] } else { -other.half[flat] };
    let middle = other.middle - block.middle + other.axes[flat] * to_face;
    let ((along, across), (one, two)) = (OTHERS[axis], OTHERS[flat]);
    let (u, v) = (block.axes[along], block.axes[across]);
    let at = [middle.dot(u), middle.dot(v)];
    let [m11, m12] = [one, two].map(|k| u.dot(other.axes[k]));
    let [m21, m22] = [one, two].map(|k| v.dot(other.axes[k]));
    let (k1, k2, k3, k4) = (m11 * other.half[one], m21 * other.half[one], m12 * other.half[two], m22 * other.half[two]);
    let corners = [
        [at[0] - k1 - k3, at[1] - k2 - k4],
        [at[0] - k1 + k3, at[1] - k2 + k4],
        [at[0] + k1 + k3, at[1] + k2 + k4],
        [at[0] + k1 - k3, at[1] + k2 - k4],
    ];
    let whole = 1.0 / (m11 * m22 - m12 * m21);
    let [m11, m12, m21, m22] = [m11, m12, m21, m22].map(|m| m * whole);
    Outline::of(corners).cut([block.half[along], block.half[across]]).points().iter().fold(None, |deepest, point| {
        let [x, y] = [point[0] - at[0], point[1] - at[1]];
        let corner = middle + other.axes[one] * (m22 * x - m12 * y) + other.axes[two] * (m11 * y - m21 * x);
        let depth = block.half[axis] - normal.dot(corner);
        if depth >= 0.0 && deepest.is_none_or(|deepest| depth > deepest) { Some(depth) } else { deepest }
    })
}

/// The corners of a flat shape, eight at most.
#[derive(Clone, Copy)]
struct Outline {
    corners: [[f32; 2]; Outline::MOST],
    count: usize,
}

impl Outline {
    const MOST: usize = 8;

    fn of(corners: [[f32; 2]; 4]) -> Outline {
        corners.into_iter().fold(Outline { corners: [[0.0; 2]; Outline::MOST], count: 0 }, Outline::with)
    }

    fn points(&self) -> &[[f32; 2]] {
        &self.corners[..self.count]
    }

    /// With one corner more; the ninth of a shape that has no more than eight is a rounding's.
    fn with(mut self, corner: [f32; 2]) -> Outline {
        if self.count < Outline::MOST {
            self.corners[self.count] = corner;
            self.count += 1;
        }
        self
    }

    /// What of it is within `half` of the middle, on both axes (`intersectRectQuad2`).
    fn cut(self, half: [f32; 2]) -> Outline {
        [(0, -1.0), (0, 1.0), (1, -1.0), (1, 1.0)].into_iter().fold(self, |outline, (axis, side)| {
            let (points, inside) = (outline.points(), |point: &[f32; 2]| side * point[axis] < half[axis]);
            let nexts = points.iter().cycle().skip(1);
            points.iter().zip(nexts).fold(Outline { count: 0, ..outline }, |mut cut, (point, next)| {
                if inside(point) {
                    cut = cut.with(*point);
                }
                if inside(point) != inside(next) {
                    let (other, edge) = (1 - axis, side * half[axis]);
                    let mut crossing = [edge; 2];
                    crossing[other] = point[other]
                        + (next[other] - point[other]) / (next[axis] - point[axis]) * (edge - point[axis]);
                    cut = cut.with(crossing);
                }
                cut
            })
        })
    }
}

/// Where a place's three axes point.
fn axes(place: &Transform) -> [Vec3; 3] {
    let [x, y, z] = place.basis;
    [0, 1, 2].map(|axis| Vec3::new(x[axis], y[axis], z[axis]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion::IDENTITY;

    fn at(x: f32, y: f32, z: f32) -> Transform {
        Transform { origin: [x, y, z], ..IDENTITY }
    }

    #[test]
    fn a_box_on_the_edge_of_another_is_as_deep_as_what_is_over_it() {
        let floor = Block::new([1.0, 1.0, 1.0], &IDENTITY);
        let level = Block::new([0.5, 0.5, 0.5], &at(1.2, 1.45, 0.0));
        let way = box_out_of_box(level, floor).unwrap();
        assert!((way.push() - Vec3::new(0.0, 0.05, 0.0)).length() < 1e-5, "{way:?}");
        // leaning over the edge, its lowest corner is beside the floor
        let (sin, cos) = (0.1f32, 0.995f32);
        let lean = Transform { basis: [[cos, sin, 0.0], [-sin, cos, 0.0], [0.0, 0.0, 1.0]], origin: [1.2, 1.45, 0.0] };
        let way = box_out_of_box(Block::new([0.5, 0.5, 0.5], &lean), floor).unwrap();
        let lowest = 0.5 * cos + 0.5 * sin - 0.45;
        assert!(way.normal.y > 0.99 && way.depth > 0.0 && way.depth < lowest - 0.01, "{way:?} {lowest}");
        assert_eq!(box_out_of_box(Block::new([0.5; 3], &at(0.0, 1.6, 0.0)), floor), None);
    }

    #[test]
    fn capsules_and_balls_get_out_the_shortest_way() {
        let lying = Capsule::new(0.5, 2.0, Axis::X, &IDENTITY);
        let across = Capsule::new(0.25, 1.0, Axis::Z, &at(1.0, 0.7, 0.3));
        let way = capsule_out_of_capsule(across, lying).unwrap();
        assert!((way.push() - Vec3::new(0.0, 0.05, 0.0)).length() < 1e-5, "{way:?}");
        assert_eq!(capsule_out_of_capsule(Capsule::new(0.25, 1.0, Axis::Z, &at(2.8, 0.0, 0.0)), lying), None);
        let ball = |x: f32, radius: f32| Ball { middle: Vec3::new(x, 0.0, 0.0), radius };
        let way = ball_out_of_ball(ball(-1.0, 0.7), ball(0.0, 0.5)).unwrap();
        assert!((way.push() - Vec3::new(-0.2, 0.0, 0.0)).length() < 1e-5, "{way:?}");
        assert_eq!(ball_out_of_ball(ball(-1.3, 0.7), ball(0.0, 0.5)), None);
    }
}
