//! What a round shape passes over on a straight way, seen along the world's up axis: a disc moved along a segment. A
//! mesh's triangle that is clear of it is not cast at.
//!
//! A mesh's tree offers every triangle whose box the shape's box meets on its way. Of a round shape that is more than
//! the shape meets: what lies under the corners of its box, and beside its way. Each of those costs a whole cast
//! ([`crate::cast::time_of_impact_within`]), most of a walk step's time, to end in a miss.
//!
//! # Why a clear triangle's cast is a miss
//!
//! A cast reports a hit only where its detector's distance is at most 0.001 m, at some share of the way from 0 to 1.
//! That distance is never under the true one but by rounding: the detector's closest vector is a point of its simplex,
//! whose corners are differences of the two shapes' own points, and its length less the margins is the distance of the
//! shapes as they are with their margins. It goes on to the penetration solver, whose answer could be another, only
//! where that vector is under 0.01 m long, or no vector at all.
//!
//! A triangle is left out when it is over [`CLEAR_M`] from the swath across the up axis, so over that from the shape at
//! every share of its way: the shape does not turn ([`Swath::of`] is of such a one alone), and stays within its radius of
//! its axis. Where the mesh is on the cast's way is not quite where it stands: its basis goes through a quaternion at
//! each round ([`crate::motion::Way`]), which moves a triangle by what the basis is short of a rotation. A mesh that
//! could move over [`DRIFT_M`] that way, or that turns, has no triangle left out ([`Swath::over`]). Rounding in this
//! test and in the cast is under a millimetre for a map's coordinates. So every round of a clear triangle's cast sees
//! over 0.014 m, takes no other way through the detector, and the cast leaves by a miss, which nothing else is told of.
//!
//! The same holds for a box, a ball, a cylinder or a capsule that stands in the world ([`Swath::clear_of_primitive`]):
//! it is left out when the box around it, as the detector's supports and margin make it, is that far from the swath.

// `!(a > b)` and `a <= b` differ on a number that is none: each comparison here is the one that then leaves nothing out.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use crate::bounds::Bounds;
use crate::cast::{Cast, Standing};
use crate::motion::is_identity;
use crate::pair_detector::{Axis, Transform, Triangle, Vec3, WorldShape};

/// How far past the shape's reach a triangle is before it is left out, m.
const CLEAR_M: f32 = 0.02;
/// How far a mesh's triangle may be from where it stands, on a cast's way, for the mesh's triangles to be left out, m.
const DRIFT_M: f32 = 0.005;

/// A point across the up axis: its x and its z.
type Flat = [f32; 2];

/// The swath of a cast: where its shape's axis starts, its way, and how far the shape reaches from its axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swath {
    from: Flat,
    way: Flat,
    radius: f32,
}

/// A swath over a mesh that stands still: its triangles are asked in the mesh's own frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OverMesh {
    swath: Swath,
    /// The rows of the mesh's place that give a point's x and z in the world, and its origin's.
    rows: [Vec3; 2],
    origin: Flat,
    /// The swath's reach with the mesh's margin and [`CLEAR_M`], squared.
    reach2: f32,
}

impl Swath {
    /// Of a shape that is round about the world's up axis and does not turn on its way: a sphere, an upright capsule or
    /// cylinder under the identity's basis. None of any other: nothing is left out for it.
    pub fn of(cast: &Cast<WorldShape>) -> Option<Swath> {
        let (from, motion) = (&cast.sweep.from, &cast.sweep.motion);
        if !is_identity(&from.basis) || motion.turns() {
            return None;
        }
        // The shape without its margin, and the margin the detector puts around it.
        let core = match cast.shape {
            WorldShape::Sphere => 0.0,
            // Its support reaches `scaling * radius - margin` from the axis, along x and along z (0x8DAE4).
            WorldShape::Capsule { radius, scaling, margin, up: Axis::Y, .. } => {
                let (x, z) = ((scaling[0] * radius - margin).abs(), (scaling[2] * radius - margin).abs());
                if x > z { x } else { z }
            }
            // Its support is a round one's, by the half extent on x (0x8D816).
            WorldShape::Cylinder { half_extents, up: Axis::Y } => half_extents[0].abs(),
            WorldShape::Capsule { .. } | WorldShape::Cylinder { .. } | WorldShape::Box { .. } | WorldShape::Triangle(_) => {
                return None;
            }
        };
        let swath = Swath {
            from: [from.origin[0], from.origin[2]],
            way: [motion.linear[0], motion.linear[2]],
            radius: core + cast.margin,
        };
        // a cast of numbers that are none ends as it ends: nothing is said of it
        let numbers = from.origin.iter().chain(&motion.linear).all(|n| n.is_finite());
        (numbers && swath.radius.is_finite() && swath.radius >= 0.0).then_some(swath)
    }

    /// The swath over a mesh of triangles within `bounds` (its own frame) and of `margin`, where it stands. None over a
    /// mesh that does not stay there on a cast's way.
    pub fn over(&self, standing: &Standing, bounds: &Bounds, margin: f32) -> Option<OverMesh> {
        // a side that is no number stays
        let farther = |far: f32, side: &f32| if side.abs() > far || side.is_nan() { side.abs() } else { far };
        let far = bounds.min.iter().chain(&bounds.max).fold(0.0f32, farther);
        let reach = (self.radius + margin) + CLEAR_M;
        let Transform { basis, origin } = standing.place();
        let stays = standing.drift(far) <= DRIFT_M;
        (stays && reach.is_finite() && margin >= 0.0).then_some(OverMesh {
            swath: *self,
            rows: [basis[0], basis[2]],
            origin: [origin[0], origin[2]],
            reach2: reach * reach,
        })
    }
}

impl Swath {
    /// Whether a primitive that stands in the world is clear of the swath: its cast is a miss. `margin` is the
    /// detector's for it. No primitive that does not stay where it stands is.
    pub fn clear_of_primitive(&self, shape: &WorldShape, margin: f32, standing: &Standing) -> bool {
        let Some(half) = half_box(shape, margin) else { return false };
        let far = half.iter().fold(0.0f32, |far, side| if *side > far || side.is_nan() { *side } else { far });
        let reach = self.radius + CLEAR_M;
        if !(standing.drift(far) <= DRIFT_M) || !reach.is_finite() {
            return false;
        }
        // across the up axis: the box's middle from where the shape's axis starts, and its three sides' halves
        let Transform { basis, origin } = standing.place();
        let middle = [origin[0] - self.from[0], origin[2] - self.from[1]];
        let sides = [0, 1, 2].map(|k| [basis[0][k] * half[k], basis[2][k] * half[k]]);
        // One line that has the box wholly on a side and the way on the other, over `reach` apart, is enough: the
        // lines along the box's sides, the one along the way, and the one across the nearest way from the way to the
        // box's middle.
        let along = if self.way == [0.0, 0.0] { 0.0 } else { middle[0] * self.way[0] + middle[1] * self.way[1] };
        let length2 = self.way[0] * self.way[0] + self.way[1] * self.way[1];
        let share = if along > 0.0 && length2 > 0.0 { if along < length2 { along / length2 } else { 1.0 } } else { 0.0 };
        let nearest = [middle[0] - self.way[0] * share, middle[1] - self.way[1] * share];
        let across = |side: Flat| [-side[1], side[0]];
        let lines = [nearest, across(self.way), across(sides[0]), across(sides[1]), across(sides[2])];
        lines.iter().any(|line| {
            // along the line: the way from 0 to `end`, the box about `at` by `wide`; all times the line's length
            let (at, end) = (middle[0] * line[0] + middle[1] * line[1], self.way[0] * line[0] + self.way[1] * line[1]);
            let wide = sides.iter().fold(0.0, |wide, side| wide + (side[0] * line[0] + side[1] * line[1]).abs());
            let (first, last) = if end < 0.0 { (end, 0.0) } else { (0.0, end) };
            let gap = if at > last { (at - wide) - last } else { first - (at + wide) };
            let length = line[0] * line[0] + line[1] * line[1];
            gap > 0.0 && gap * gap > (reach * reach) * length && length.is_finite()
        })
    }
}

/// Half the sides of a box around a primitive as the detector has it: its supports' farthest points
/// ([`crate::pair_detector::support_world_shape`]) with `margin` around them. None of a triangle.
fn half_box(shape: &WorldShape, margin: f32) -> Option<Vec3> {
    let core = match *shape {
        WorldShape::Triangle(_) => return None,
        WorldShape::Box { half_extents } => half_extents.map(f32::abs),
        WorldShape::Sphere => [0.0; 3],
        // round by the half extent on its first radial axis, whatever the other is (0x8D816)
        WorldShape::Cylinder { half_extents, up } => {
            let radius = half_extents[if up == Axis::X { 1 } else { 0 }].abs();
            let mut half = [radius; 3];
            half[up.index()] = half_extents[up.index()].abs();
            half
        }
        // `scaling * radius - margin` each way from an end of its axis (0x8DAE4)
        WorldShape::Capsule { radius, half_height, scaling, margin: own, up } => {
            let mut half = scaling.map(|scale| (scale * radius - own).abs());
            half[up.index()] += half_height.abs();
            half
        }
    };
    (margin >= 0.0).then_some(core.map(|side| side + margin))
}

impl OverMesh {
    /// Whether a triangle of the mesh is clear of the swath: its cast is a miss (this module's words say why).
    #[inline]
    pub fn clear_of(&self, triangle: &Triangle) -> bool {
        // a corner that is no number, along any axis, is clear of nothing
        let [a, b, c] = &triangle.0;
        let all = ((a[0] + a[1]) + (a[2] + b[0])) + ((b[1] + b[2]) + (c[0] + c[1])) + c[2];
        if !all.is_finite() {
            return false;
        }
        // across the up axis, from where the shape's axis starts
        let flat = |corner: &Vec3| -> Flat {
            let along = |row: &Vec3, origin: f32| ((row[0] * corner[0] + row[1] * corner[1]) + row[2] * corner[2]) + origin;
            [
                along(&self.rows[0], self.origin[0]) - self.swath.from[0],
                along(&self.rows[1], self.origin[1]) - self.swath.from[1],
            ]
        };
        let corners = [flat(&triangle.0[0]), flat(&triangle.0[1]), flat(&triangle.0[2])];
        clear(&corners, self.swath.way, self.reach2)
    }
}

fn cross(o: Flat, p: Flat, q: Flat) -> f32 {
    (p[0] - o[0]) * (q[1] - o[1]) - (p[1] - o[1]) * (q[0] - o[0])
}

/// Whether a point is in a triangle or on its edge. Of a triangle without area this is no answer: its edges are asked
/// after it, each as a segment.
fn holds(t: &[Flat; 3], x: Flat) -> bool {
    let (a, b, c) = (cross(t[0], t[1], x), cross(t[1], t[2], x), cross(t[2], t[0], x));
    (a >= 0.0 && b >= 0.0 && c >= 0.0) || (a <= 0.0 && b <= 0.0 && c <= 0.0)
}

/// How far a point is from a segment, squared.
fn apart2(from: Flat, to: Flat, x: Flat) -> f32 {
    let (way, there) = ([to[0] - from[0], to[1] - from[1]], [x[0] - from[0], x[1] - from[1]]);
    let length2 = way[0] * way[0] + way[1] * way[1];
    let along = way[0] * there[0] + way[1] * there[1];
    let share = if along > 0.0 && length2 > 0.0 { if along < length2 { along / length2 } else { 1.0 } } else { 0.0 };
    let (x, z) = (there[0] - way[0] * share, there[1] - way[1] * share);
    x * x + z * z
}

/// Whether a triangle is everywhere over the square root of `reach2` from the segment from the origin to `way`. Every
/// comparison is written so that a number that is none says no.
fn clear(t: &[Flat; 3], way: Flat, reach2: f32) -> bool {
    let start = [0.0, 0.0];
    let moves = way != start;
    if holds(t, start) || (moves && holds(t, way)) {
        return false;
    }
    for (from, to) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
        if !(apart2(from, to, start) > reach2) {
            return false;
        }
        if moves {
            // the way goes across the edge, or comes near it with an end of either
            let (one, other) = (cross(start, way, from), cross(start, way, to));
            let (first, second) = (cross(from, to, start), cross(from, to, way));
            let across = !(one * other > 0.0) && !(first * second > 0.0);
            if across || !(apart2(from, to, way) > reach2) || !(apart2(start, way, from) > reach2) {
                return false;
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    extern crate std;
    use std::vec::Vec;

    use super::*;
    use crate::cast::{CastEnd, Sweep, cast_triangle};
    use crate::motion::IDENTITY;
    use crate::pair_detector::CastShape;

    /// Numbers in order, the same on every run.
    struct Dice(u64);

    impl Dice {
        fn unit(&mut self) -> f32 {
            self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (self.0 >> 40) as f32 / (1u64 << 24) as f32
        }

        fn within(&mut self, low: f32, high: f32) -> f32 {
            low + (high - low) * self.unit()
        }

        fn pick<T: Copy>(&mut self, of: &[T]) -> T {
            of[(self.unit() * of.len() as f32) as usize % of.len()]
        }
    }

    /// How near a triangle comes to a way across the up axis, by trying many places of both.
    fn nearest(t: &[Flat; 3], way: Flat) -> f32 {
        let mut least = f32::MAX;
        for i in 0..=40 {
            for j in 0..=(40 - i) {
                let (u, v) = (i as f32 / 40.0, j as f32 / 40.0);
                let x = [0, 1].map(|k| t[0][k] + (t[1][k] - t[0][k]) * u + (t[2][k] - t[0][k]) * v);
                least = least.min(apart2([0.0, 0.0], way, x).sqrt());
            }
        }
        least
    }

    #[test]
    fn what_is_clear_is_far_and_what_is_far_is_mostly_clear() {
        let mut dice = Dice(7);
        let (mut cleared, mut far) = (0, 0);
        for _ in 0..40_000 {
            let size = dice.pick(&[0.05, 0.3, 1.0, 4.0]);
            let middle = [dice.within(-2.0, 2.0), dice.within(-2.0, 2.0)];
            let mut t = [[0.0; 2]; 3];
            for corner in &mut t {
                *corner = [middle[0] + dice.within(-size, size), middle[1] + dice.within(-size, size)];
            }
            let any = [dice.within(-1.0, 1.0), dice.within(-1.0, 1.0)];
            let way = dice.pick(&[[0.0, 0.0], [0.3, 0.0], any]);
            let reach = dice.pick(&[0.0, 0.1, 0.42]);
            let near = nearest(&t, way);
            if clear(&t, way, reach * reach) {
                cleared += 1;
                assert!(near > reach, "{t:?} {way:?} {reach}: {near}");
            }
            // the places tried are no farther apart than a fortieth of the triangle's sides
            if near > reach + 0.3 * size {
                far += 1;
                assert!(clear(&t, way, reach * reach), "{t:?} {way:?} {reach}: {near}");
            }
        }
        assert!(cleared > 10_000 && far > 5_000, "{cleared} {far}");
    }

    #[test]
    fn numbers_that_are_none_are_not_clear() {
        let far = [[50.0, 50.0], [51.0, 50.0], [50.0, 51.0]];
        assert!(clear(&far, [0.3, 0.0], 0.2));
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            for corner in 0..3 {
                for part in 0..2 {
                    let mut t = far;
                    t[corner][part] = bad;
                    assert!(!clear(&t, [0.3, 0.0], 0.2), "{t:?}");
                    assert!(!clear(&t, [0.0, 0.0], 0.2), "{t:?}");
                }
            }
        }
        // a swath's own numbers are held to be numbers when it is made; none of them clears anything
        assert!(!clear(&far, [f32::NAN, 0.0], 0.2) && !clear(&far, [0.3, f32::NAN], 0.2));
        assert!(!clear(&far, [0.3, 0.0], f32::NAN) && !clear(&far, [0.3, 0.0], f32::INFINITY));
        // a corner whose height is none: the test across the up axis does not see it
        let sweep = Sweep::along([0.0, 1.0, 0.0], [0.3, 0.0, 0.0]);
        let round = WorldShape::capsule([0.38, 0.52, 0.38], [1.0; 3], 0.04, Axis::Y);
        let swath = Swath::of(&Cast { shape: round, margin: 0.04, sweep }).unwrap();
        let over = swath.over(&Standing::at(&IDENTITY), &Bounds { min: [-60.0; 3], max: [60.0; 3] }, 0.0).unwrap();
        assert!(over.clear_of(&Triangle([[50.0, 0.0, 50.0], [51.0, 0.0, 50.0], [50.0, 0.0, 51.0]])));
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert!(!over.clear_of(&Triangle([[50.0, bad, 50.0], [51.0, 0.0, 50.0], [50.0, 0.0, 51.0]])), "{bad}");
            assert!(!over.clear_of(&Triangle([[50.0, 0.0, 50.0], [51.0, 0.0, 50.0], [50.0, -bad, 51.0]])), "{bad}");
            let off = Sweep::along([0.0, bad, 0.0], [0.3, 0.0, 0.0]);
            assert!(Swath::of(&Cast { shape: round, margin: 0.04, sweep: off }).is_none(), "{bad}");
            let off = Sweep::along([0.0, 1.0, 0.0], [0.3, bad, 0.0]);
            assert!(Swath::of(&Cast { shape: round, margin: 0.04, sweep: off }).is_none(), "{bad}");
        }
    }

    /// The walking body's shapes, cast at triangles near their ways: none that the swath leaves out is hit, and it does
    /// leave some out.
    #[test]
    fn no_triangle_left_out_is_hit() {
        let mut dice = Dice(473);
        let capsule = (CastShape::capsule([0.38, 0.52, 0.38], [1.0; 3], 0.04, Axis::Y), 0.04);
        let shapes = [capsule, (CastShape::cylinder([0.3, 0.5, 0.3], Axis::Y), 0.05), (CastShape::Sphere, 0.25)];
        let quarter = [[0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]];
        let leaning = crate::motion::through_quaternion(&[[0.36, 0.48, -0.8], [-0.8, 0.6, 0.0], [0.48, 0.64, 0.6]]);
        let (mut left_out, mut hits) = (0, 0);
        let mut ends = Vec::new();
        for _ in 0..30_000 {
            let (shape, margin) = dice.pick(&shapes);
            let from = [dice.within(-300.0, 300.0), dice.within(-20.0, 20.0), dice.within(-300.0, 300.0)];
            let [x, y, z] = [dice.within(-0.4, 0.4), dice.within(-0.4, 0.4), dice.within(-0.4, 0.4)];
            let down = dice.within(0.01, 0.6);
            let by = dice.pick(&[[0.0, -down, 0.0], [0.0, down, 0.0], [x, 0.0, z], [x, y, z]]);
            let off = [dice.within(-30.0, 30.0), dice.within(-3.0, 3.0), dice.within(-30.0, 30.0)];
            let place = Transform {
                basis: dice.pick(&[IDENTITY.basis, IDENTITY.basis, quarter, leaning]),
                origin: [from[0] + off[0], from[1] + off[1], from[2] + off[2]],
            };
            // a triangle near the shape's way, in the mesh's frame: world = basis * local + origin
            let size = dice.pick(&[0.1, 0.5, 2.0]);
            let share = dice.unit();
            let mut near = [0.0; 3];
            for k in 0..3 {
                near[k] = from[k] + by[k] * share + dice.within(-0.9, 0.9);
            }
            let mut world = [[0.0; 3]; 3];
            for corner in &mut world {
                for k in 0..3 {
                    corner[k] = near[k] + dice.within(-size, size);
                }
            }
            let local = world.map(|p| {
                let d = [0, 1, 2].map(|k| p[k] - place.origin[k]);
                [0, 1, 2].map(|c| (d[0] * place.basis[0][c] + d[1] * place.basis[1][c]) + d[2] * place.basis[2][c])
            });
            let triangle = Triangle(local);
            let tri_margin = dice.pick(&[0.0, 0.0, 0.04]);
            let cast = Cast { shape, margin, sweep: Sweep::along(from, by) };
            let asked = Cast { shape: WorldShape::from(shape), margin, sweep: cast.sweep };
            let end = cast_triangle(&cast, &triangle, tri_margin, &place, 0.0, 1.0);
            let bounds = Bounds { min: [-400.0; 3], max: [400.0; 3] };
            let over = Swath::of(&asked).expect("a round shape that does not turn").over(&Standing::at(&place), &bounds, tri_margin);
            let clear = over.expect("a mesh that stands").clear_of(&triangle);
            hits += usize::from(matches!(end, CastEnd::Hit { .. }));
            left_out += usize::from(clear);
            assert!(!(clear && matches!(end, CastEnd::Hit { .. })), "{cast:?} {triangle:?} {place:?}: {end:?}");
            ends.push(end);
        }
        assert!(left_out > 3_000 && hits > 3_000, "{left_out} left out, {hits} hits of {}", ends.len());
    }

    /// The same for what stands in the world as a box, a ball, a cylinder or a capsule.
    #[test]
    fn no_primitive_left_out_is_hit() {
        use crate::cast::cast_convex;
        let mut dice = Dice(474);
        let capsule = (CastShape::capsule([0.38, 0.52, 0.38], [1.0; 3], 0.04, Axis::Y), 0.04);
        let shapes = [capsule, (CastShape::cylinder([0.3, 0.5, 0.3], Axis::Y), 0.05), (CastShape::Sphere, 0.25)];
        let quarter = [[0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]];
        let leaning = crate::motion::through_quaternion(&[[0.36, 0.48, -0.8], [-0.8, 0.6, 0.0], [0.48, 0.64, 0.6]]);
        let eighth = crate::motion::through_quaternion(&[[0.70710677, 0.0, 0.70710677], [0.0, 1.0, 0.0], [-0.70710677, 0.0, 0.70710677]]);
        let (mut left_out, mut hits) = (0, 0);
        for _ in 0..30_000 {
            let (shape, margin) = dice.pick(&shapes);
            let from = [dice.within(-300.0, 300.0), dice.within(-20.0, 20.0), dice.within(-300.0, 300.0)];
            let [x, y, z] = [dice.within(-0.4, 0.4), dice.within(-0.4, 0.4), dice.within(-0.4, 0.4)];
            let down = dice.within(0.01, 0.6);
            let by = dice.pick(&[[0.0, -down, 0.0], [0.0, down, 0.0], [x, 0.0, z], [x, y, z]]);
            let size = dice.pick(&[0.1, 0.4, 1.5]);
            let [a, b, c] = [dice.within(0.02, size), dice.within(0.02, size), dice.within(0.02, size)];
            let (other, other_margin) = dice.pick(&[
                (WorldShape::Box { half_extents: [a, b, c] }, 0.04),
                (WorldShape::Sphere, a),
                (WorldShape::cylinder([a, b, a], Axis::Y), 0.04),
                (WorldShape::cylinder([a, b, c], Axis::Y), 0.04),
                (WorldShape::capsule([a, b, a], [1.0; 3], 0.04, Axis::Y), 0.04),
                (WorldShape::capsule([b, a, a], [1.0, 0.5, 2.0], 0.04, Axis::X), 0.04),
            ]);
            let share = dice.unit();
            let mut origin = [0.0; 3];
            for k in 0..3 {
                origin[k] = from[k] + by[k] * share + dice.within(-0.5 - size, 0.5 + size);
            }
            let place = Transform { basis: dice.pick(&[IDENTITY.basis, quarter, leaning, eighth]), origin };
            let cast = Cast { shape: WorldShape::from(shape), margin, sweep: Sweep::along(from, by) };
            let end = cast_convex(&cast, &other, other_margin, &place, 0.0, 1.0);
            let swath = Swath::of(&cast).expect("a round shape that does not turn");
            let clear = swath.clear_of_primitive(&other, other_margin, &Standing::at(&place));
            hits += usize::from(matches!(end, CastEnd::Hit { .. }));
            left_out += usize::from(clear);
            assert!(!(clear && matches!(end, CastEnd::Hit { .. })), "{cast:?} {other:?} {place:?}: {end:?}");
        }
        assert!(left_out > 3_000 && hits > 3_000, "{left_out} left out, {hits} hits");
    }

    #[test]
    fn a_shape_that_turns_or_is_not_round_has_no_swath() {
        let sweep = Sweep::along([1.0, 2.0, 3.0], [0.2, 0.0, 0.1]);
        let round = WorldShape::capsule([0.38, 0.52, 0.38], [1.0; 3], 0.04, Axis::Y);
        assert!(Swath::of(&Cast { shape: round, margin: 0.04, sweep }).is_some());
        let lying = WorldShape::capsule([0.52, 0.38, 0.38], [1.0; 3], 0.04, Axis::X);
        assert!(Swath::of(&Cast { shape: lying, margin: 0.04, sweep }).is_none());
        assert!(Swath::of(&Cast { shape: WorldShape::Box { half_extents: [0.3; 3] }, margin: 0.04, sweep }).is_none());
        let quarter = Transform { basis: [[0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]], origin: [1.0, 2.0, 3.0] };
        let turned = Sweep::between(&quarter, &quarter);
        assert!(Swath::of(&Cast { shape: round, margin: 0.04, sweep: turned }).is_none());
        let turning = Sweep::between(&IDENTITY, &quarter);
        assert!(Swath::of(&Cast { shape: round, margin: 0.04, sweep: turning }).is_none());
    }

    /// A mesh whose basis is far from a rotation is not where it stands on a cast's way: none of its triangles is left
    /// out.
    #[test]
    fn a_mesh_that_does_not_stay_has_no_triangle_left_out() {
        let sweep = Sweep::along([1.0, 2.0, 3.0], [0.2, 0.0, 0.1]);
        let round = WorldShape::capsule([0.38, 0.52, 0.38], [1.0; 3], 0.04, Axis::Y);
        let swath = Swath::of(&Cast { shape: round, margin: 0.04, sweep }).unwrap();
        let bounds = Bounds { min: [-50.0; 3], max: [50.0; 3] };
        let sheared = Transform { basis: [[1.0, 0.01, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], origin: [0.0; 3] };
        assert!(swath.over(&Standing::at(&sheared), &bounds, 0.0).is_none());
        assert!(swath.over(&Standing::at(&IDENTITY), &bounds, 0.0).is_some());
        let small = Bounds { min: [-0.1; 3], max: [0.1; 3] };
        assert!(swath.over(&Standing::at(&sheared), &small, 0.0).is_some());
    }
}
