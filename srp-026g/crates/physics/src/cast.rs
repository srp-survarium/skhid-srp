//! The time of impact of a moving shape and a standing one, as Survarium 0.26g's executable casts it: a port of its
//! statically linked Bullet `btContinuousConvexCollision::calcTimeOfImpact` (0xB9320) over `computeClosestPoints`
//! (0xB8900), the bodies' [`motion`](crate::motion) and their [closest points](crate::closest_points); and on top of it
//! `btTriangleConvexcastCallback::processTriangle` (0xB8670) for a mesh's triangle and the parts of
//! `btCollisionWorld::objectQuerySingle` (0xA14E0): its convex branch, and a sweep as a mesh's and a compound's tree
//! are asked for it.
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
//! This file is an altered version: a Rust port following the order of operations of one compiled build
//! (the 0.26g executable; addresses are its virtual addresses, image base 0x10000).
//!
//! # Who moves
//!
//! `calcTimeOfImpact` takes both shapes' transforms at the start and the end. Both its callers hand the standing
//! shape's one transform twice (0xB876D, 0xA15D4), so shape B is one place here. The moving shape goes along a
//! [`Sweep`]: the character controllers' never turn and have the identity's basis ([`Sweep::along`]), the physics
//! world's `object_query` (0x76920) takes any two places ([`Sweep::between`]).
//!
//! The result's `m_debugDrawer` (+B4h) is null in both callers and its `DebugDraw` and `reportFailure` (vtable +0, +8)
//! are the base class's empty functions: nothing is lost with them.

// The exe's comparisons are ported as written: `!(a > b)` and `a > b` differ on NaN, as `comiss` branches do.
#![allow(clippy::neg_cmp_op_on_partial_ord)]
use crate::closest_points::{Contact, closest_points};
use crate::motion::{IDENTITY, Motion, Way, through_quaternion};
use crate::pair_detector::{
    CastShape, ClosestPointInput, Detector, Margins, Penetration, Support, Transform, Triangle, Vec3, WorldShape,
};
use crate::penetration::Convex;
use crate::ray::{Basis, ConvexShape, inverse};
use crate::sqrt;
use crate::bounds::{Bounds, axes};

/// 0xA2DA0C: `SIMD_EPSILON` 2^-23.
const SIMD_EPSILON: f32 = f32::from_bits(0x3400_0000);
/// 0x91A8F0: 0.001, the distance at which the cast counts as touching (`radius` in Bullet's source).
const TOUCHING: f32 = f32::from_bits(0x3A83_126F);
/// 0xA2D990: `BT_LARGE_FLOAT` 1e18: the detector's largest distance squared, and the empty point collector's distance.
const BT_LARGE_FLOAT: f32 = f32::from_bits(0x5D5E_0B6B);
/// 0xA2D840: 1e-4, the least squared length of a hit's normal `processTriangle` reports.
const SHORT_NORMAL: f32 = f32::from_bits(0x38D1_B717);
/// `MAX_ITERATIONS`: the immediate 0x40 at 0xB97AD.
const MAX_ITERATIONS: u32 = 64;
/// 0xA70884: 1.0.
const ONE: f32 = 1.0;
/// 0x927A44: 0.5.
const HALF: f32 = 0.5;
/// 0xB9320 / 0xB9352: `fld1`, the time step `calcTimeOfImpact` gives `calculateVelocity`: the way takes one second, so
/// a time on it is a share of it.
const TIME_STEP: f32 = 1.0;

/// The way a shape is cast along: where it starts, and its motion over the one second the way takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sweep {
    pub from: Transform,
    pub motion: Motion,
}

impl Sweep {
    /// From one place to another, turning on the way if they are turned differently.
    pub fn between(from: &Transform, to: &Transform) -> Sweep {
        Sweep { from: *from, motion: Motion::between(from, to, TIME_STEP) }
    }

    /// A straight way of a shape that is not turned, as the character controllers sweep: `by` is the end's origin minus
    /// the start's, subtracted in `f32` (a caller that has the start and a displacement makes the end first and
    /// subtracts again, as the executable's callers do). What [`Sweep::between`] gives for the two places, to the bit.
    pub fn along(from: Vec3, by: Vec3) -> Sweep {
        Sweep {
            from: Transform { basis: IDENTITY.basis, origin: from },
            motion: Motion { linear: by, angular: [0.0; 3] },
        }
    }
}

/// A shape cast along a way: the shape, its margin as the detector takes it (`getMargin`, vtable +28h: the collision
/// margin of a capsule, a cylinder or a box, the radius of a sphere), and the way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cast<S = CastShape> {
    pub shape: S,
    pub margin: f32,
    pub sweep: Sweep,
}

impl Cast {
    /// The moving shape by its own numbers, as its `getAabb` reads it.
    pub fn outline(&self) -> ConvexShape {
        match self.shape {
            CastShape::Sphere => ConvexShape::Sphere { margin: self.margin },
            CastShape::Capsule { radius, half_height, scaling, margin, up } => {
                let mut implicit = [radius; 3];
                implicit[up.index()] = half_height;
                ConvexShape::Capsule { implicit, scaling, margin, up }
            }
            // `btTransformAabb` 0xA97B0 of the half extents on each axis, whatever the up axis.
            CastShape::Cylinder { half_extents, .. } => ConvexShape::CylinderY { implicit: half_extents, margin: self.margin },
        }
    }
}

/// A shape that can turn.
pub trait Turning: Support {
    /// `getAngularMotionDisc` (vtable +0Ch, 0x8E570): how far the shape reaches from its own origin at most, its margin
    /// included.
    fn motion_disc(&self, margin: f32) -> f32;
}

/// 0x8E570 over `getBoundingSphere` (0x8E400): the ball around a box, seen from the origin: the length to its centre
/// ((x*x + y*y) + z*z) plus half its diagonal ((z*z + y*y) + x*x).
fn disc_of(low: Vec3, high: Vec3) -> f32 {
    let d = [high[0] - low[0], high[1] - low[1], high[2] - low[2]];
    let radius = sqrt((d[2] * d[2] + d[1] * d[1]) + d[0] * d[0]) * HALF;
    let c = [(low[0] + high[0]) * HALF, (low[1] + high[1]) * HALF, (low[2] + high[2]) * HALF];
    sqrt((c[0] * c[0] + c[1] * c[1]) + c[2] * c[2]) + radius
}

/// The disc of a shape whose box (`getAabb`, vtable +4, under the identity) stands around the origin.
fn disc_around(half: Vec3) -> f32 {
    disc_of(half.map(|h| -h), half)
}

impl Turning for Triangle {
    /// Its box is `getAabbSlow`'s (0x74170 -> 0x8DF60): the farthest corner each way with the margin, which that
    /// function adds a second time.
    fn motion_disc(&self, margin: f32) -> f32 {
        let [a, b, c] = self.0;
        let end = |pick: fn(f32, f32) -> f32, margin: f32| {
            core::array::from_fn(|i| (pick(pick(a[i], b[i]), c[i]) + margin) + margin)
        };
        disc_of(end(f32::min, -margin), end(f32::max, margin))
    }
}

impl Turning for WorldShape {
    fn motion_disc(&self, margin: f32) -> f32 {
        match *self {
            WorldShape::Triangle(ref triangle) => triangle.motion_disc(margin),
            WorldShape::Sphere => CastShape::Sphere.motion_disc(margin),
            WorldShape::Cylinder { half_extents, up } => {
                CastShape::Cylinder { half_extents, up }.motion_disc(margin)
            }
            WorldShape::Capsule { radius, half_height, scaling, margin: own, up } => {
                CastShape::Capsule { radius, half_height, scaling, margin: own, up }.motion_disc(margin)
            }
            // 0xA97B0.
            WorldShape::Box { half_extents: h } => disc_around([h[0] + margin, h[1] + margin, h[2] + margin]),
        }
    }
}

impl Turning for CastShape {
    fn motion_disc(&self, margin: f32) -> f32 {
        match *self {
            // 0xA6B50.
            CastShape::Sphere => disc_around([margin; 3]),
            // 0xA97B0.
            CastShape::Cylinder { half_extents, .. } => disc_around(half_extents.map(|h| h + margin)),
            // 0xA5B10.
            CastShape::Capsule { radius, half_height, up, .. } => {
                let mut half = [radius + margin; 3];
                half[up.index()] = (half_height + radius) + margin;
                disc_around(half)
            }
        }
    }
}

/// What stands still under a cast, placed once for every cast at it (a mesh's triangles are all at their mesh's place):
/// `calcTimeOfImpact` works out its motion from its one place to the same place at every call (0xB9370), and puts it
/// where that motion takes it at every round (0xB96D9).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Standing {
    place: Transform,
    /// None, but for a turn made of rounding when its basis is far from a rotation.
    motion: Motion,
    way: Way,
}

impl Standing {
    pub fn at(place: &Transform) -> Standing {
        let motion = Motion::between(place, place, TIME_STEP);
        Standing { place: *place, motion, way: Way::of(place, &motion) }
    }

    pub fn place(&self) -> &Transform {
        &self.place
    }

    /// How far from where it stands a point of it can be while a cast has it on its way (m), at most: a point no farther
    /// than `far` from its origin along any axis of its own frame. A cast puts it through a quaternion at each round, which
    /// moves a point by what the basis is short of a rotation; one that turns, or whose place is no number, is anywhere.
    pub fn drift(&self, far: f32) -> f32 {
        let still = self.motion.linear.iter().all(|&speed| speed == 0.0);
        // three numbers of a row at most that far off, times a point's three, along each of three axes
        if still { 6.0 * self.way.off() * far } else { f32::INFINITY }
    }
}

/// Why `calcTimeOfImpact` returns false (AL 0).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Miss {
    /// 0xB94B7: the relative velocity's length plus the angular bound is 0: nothing moves.
    NoMotion,
    /// 0xB9520: the first closest-point call left the collector empty.
    NoClosestPoints,
    /// 0xB9595 (at the start) or 0xB9652 (on the way): the relative velocity along the normal, plus the angular bound,
    /// is at most `SIMD_EPSILON`: a move away from the contact normal.
    Receding,
    /// 0xB966B: lambda went over 1: the way ends first.
    PastTheEnd,
    /// [bot CPU] Not the exe's: lambda went over the caller's bound ([`time_of_impact_within`]) before the contact. Lambda
    /// only grows (a step that does not grow it is [`Miss::NoProgress`]), so the hit it could still end in is past the
    /// bound too.
    PastTheBound,
    /// 0xB9677: lambda went under 0.
    BeforeTheStart,
    /// 0xB9686: lambda is not past the last one.
    NoProgress,
    /// 0xB978C: a later closest-point call left the collector empty; the result's `reportFailure(-1, numIter)`
    /// (0xB9846), and the function leaves at 0xB985A.
    LostContact,
    /// 0xB97CF: more than 64 rounds; the result's `reportFailure(-2, numIter)` (0xB982F).
    IterationLimit,
}

impl Miss {
    /// The `ret 14h` the exe leaves by: 0xB985A after `reportFailure(-1)`, 0xB9843 for every other false.
    pub fn exit(self) -> u32 {
        match self {
            Miss::LostContact => 0xB985A,
            _ => 0xB9843,
        }
    }
}

/// What `calcTimeOfImpact` leaves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Toi {
    /// AL 1 (0xB982C): the result's `m_fraction` (+B0h), `m_normal` (+90h: the closest points' normal on B, as the
    /// collector holds it, not yet made unit by any caller) and `m_hitPoint` (+A0h: the point on B), in world space.
    Hit { fraction: f32, normal: Vec3, point: Vec3 },
    /// AL 0, and why; the result is not written.
    Miss(Miss),
}

/// What the cast of one triangle ends in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CastEnd {
    /// `processTriangle` reports the hit (`reportHit`, vtable +8): the share of the way, the unit normal on the triangle
    /// toward the shape, and the point on the triangle, in world space.
    Hit { fraction: f32, normal: Vec3, point: Vec3 },
    /// No report: no approach along the contact normal, the way ends first, the iteration ran out, the normal is too
    /// short, or the hit is not under the fraction the callback began with.
    Miss,
}

/// 0xB8900 `btContinuousConvexCollision::computeClosestPoints` (EDI transform A, ESI transform B, stack: the caster,
/// the point collector): the simplex solver reset, a detector of the two shapes with each one's own `getMargin`
/// (vtable +28h), the caster's penetration solver and `m_catchDegeneracies` 1, the largest distance squared 1e18;
/// then the collector's `addContactPoint` (0xB88B0), which keeps a point closer than what it holds (1e18 when new).
/// Where the detector goes on to the penetration-depth solver (the shapes' cores overlap, or are within 0.01 m on a
/// degenerate simplex) the contact is the solver's ([`physics::penetration`]: the exe's bits on 6,146 recorded calls).
#[optimize(speed)]
fn closest<A: Support, B: Support>(
    cast: &Cast<A>,
    transform_a: Transform,
    other: &B,
    margin_b: f32,
    transform_b: Transform,
) -> Collector {
    let detector = Detector {
        margins: Margins::Applied { a: cast.margin, b: margin_b },
        penetration: Penetration::Solver { catch_degeneracies: true },
    };
    let input = ClosestPointInput { transform_a, transform_b, maximum_distance_squared: BT_LARGE_FLOAT };
    let a = Convex { shape: &cast.shape, margin: cast.margin };
    let b = Convex { shape: other, margin: margin_b };
    match closest_points(&detector, a, b, &input).contact {
        // 0xB88BB: `comiss m_distance, depth; jna`: kept when 1e18 > depth.
        Some(Contact { normal_on_b: normal, point_on_b: point, distance }) if BT_LARGE_FLOAT > distance => {
            Collector::Point { normal, point, distance }
        }
        _ => Collector::Empty,
    }
}

/// The point collector (`btPointCollector`) after one closest-point call.
enum Collector {
    /// `m_hasResult` (+34h) set: `m_normalOnBInWorld` (+10h), `m_pointInWorld` (+20h), `m_distance` (+30h).
    Point { normal: Vec3, point: Vec3, distance: f32 },
    /// `m_hasResult` clear.
    Empty,
}

/// 0xB9320 `btContinuousConvexCollision::calcTimeOfImpact(fromA, toA, fromB, toB, result)` for shape A cast along its
/// way and shape B standing still (`fromB == toB == transform_b`): `other` with its detector margin `margin_b` (its
/// `getMargin`, vtable +28h: 0 for the controller's meshes' triangles, the collision margin +30h of a box or a cylinder,
/// the radius of a sphere), and the result's `m_allowedPenetration` (+B8h).
pub fn time_of_impact<A: Turning, B: Turning>(
    cast: &Cast<A>,
    other: &B,
    margin_b: f32,
    transform_b: &Transform,
    allowed_penetration: f32,
) -> Toi {
    time_of_impact_within(cast, other, margin_b, &Standing::at(transform_b), allowed_penetration, ONE)
}

/// [bot CPU] [`time_of_impact`] that gives up ([`Miss::PastTheBound`]) once lambda is over `upto`: for a caller that keeps
/// only a hit at or under `upto` (the closest one so far), the same answer for each hit it keeps. At `upto` 1 (or over) it
/// is [`time_of_impact`] step for step.
#[optimize(speed)]
pub fn time_of_impact_within<A: Turning, B: Turning>(
    cast: &Cast<A>,
    other: &B,
    margin_b: f32,
    standing: &Standing,
    allowed_penetration: f32,
    upto: f32,
) -> Toi {
    let (from_a, a) = (cast.sweep.from, cast.sweep.motion);
    // 0xB9370: B's own velocity: none, but for a turn made of rounding when its basis is far from a rotation.
    let (transform_b, b) = (&standing.place, standing.motion);
    // made for the first round that needs it: most casts end before one
    let mut way_a = None;
    // 0xB93A5..0xB9467: how fast a point of either shape can go by turning, B's part first. A disc is asked for only
    // where the shape turns: times no turn it is +0.
    let turning = |turns: bool, length2: f32, disc: &dyn Fn() -> f32| if turns { sqrt(length2) * disc() } else { 0.0 };
    let (u, v) = (a.angular, b.angular);
    // ORDER (asm): A's (z*z + x*x) + y*y, B's (y*y + z*z) + x*x.
    let max_angular = turning(b.turns(), (v[1] * v[1] + v[2] * v[2]) + v[0] * v[0], &|| other.motion_disc(margin_b))
        + turning(a.turns(), (u[2] * u[2] + u[0] * u[0]) + u[1] * u[1], &|| cast.shape.motion_disc(cast.margin));
    // 0xB942D..0xB945E: relLinVel = linVelB - linVelA.
    let rel = [b.linear[0] - a.linear[0], b.linear[1] - a.linear[1], b.linear[2] - a.linear[2]];
    // 0xB946B..0xB94B7: (relLinVel's length + the angular bound) == 0: nothing moves. ORDER (asm): (x*x + z*z) + y*y.
    if sqrt((rel[0] * rel[0] + rel[2] * rel[2]) + rel[1] * rel[1]) + max_angular == 0.0 {
        return Toi::Miss(Miss::NoMotion);
    }
    // ORDER (asm 0xB952F..0xB957E, 0xB9615..0xB9641): relLinVel . n is (n.y*r.y + n.x*r.x) + n.z*r.z, then the bound.
    let projected = |n: Vec3| ((n[1] * rel[1] + n[0] * rel[0]) + n[2] * rel[2]) + max_angular;

    let mut lambda = 0.0f32;
    let mut last_lambda = lambda;
    let mut iterations = 0u32;
    // 0xB9504: the closest points at the start, of fromA and fromB as the caller passed them.
    let (mut n, mut c, mut dist) = match closest(cast, from_a, other, margin_b, *transform_b) {
        // 0xB9541: dist = the allowed penetration + the distance.
        Collector::Point { normal, point, distance } => (normal, point, allowed_penetration + distance),
        Collector::Empty => return Toi::Miss(Miss::NoClosestPoints),
    };
    // 0xB9584: no report for a move away from the contact normal.
    if SIMD_EPSILON >= projected(n) {
        return Toi::Miss(Miss::Receding);
    }
    while dist > TOUCHING {
        let p = projected(n);
        if SIMD_EPSILON >= p {
            return Toi::Miss(Miss::Receding);
        }
        lambda += dist / p;
        if lambda > ONE {
            return Toi::Miss(Miss::PastTheEnd);
        }
        if lambda > upto {
            return Toi::Miss(Miss::PastTheBound);
        }
        if 0.0 > lambda {
            return Toi::Miss(Miss::BeforeTheStart);
        }
        if last_lambda >= lambda {
            return Toi::Miss(Miss::NoProgress);
        }
        last_lambda = lambda;
        // 0xB96B0, 0xB96D9: both shapes at lambda; B's basis goes through the quaternion round trip.
        let at_a = way_a.get_or_insert_with(|| Way::of(&from_a, &a)).at(lambda);
        let at_b = standing.way.at(lambda);
        match closest(cast, at_a, other, margin_b, at_b) {
            Collector::Point { normal, point, distance } => {
                dist = allowed_penetration + distance;
                c = point;
                n = normal;
            }
            Collector::Empty => return Toi::Miss(Miss::LostContact),
        }
        iterations += 1;
        if iterations > MAX_ITERATIONS {
            return Toi::Miss(Miss::IterationLimit);
        }
    }
    // 0xB97DE..0xB981C: the result's fraction, normal and hit point.
    Toi::Hit { fraction: lambda, normal: n, point: c }
}

/// 0xB8670 `btTriangleConvexcastCallback::processTriangle` for one triangle: the cast (0xB9320) of the callback's
/// shape against the triangle (its corners in the mesh's frame, `m_triangleCollisionMargin` +D4h its margin, the
/// mesh's `m_triangleToWorld` +90h its transform, `m_allowedPenetration` +D8h the result's), then the report of a hit
/// under `hit_fraction` (the fraction the callback holds, `m_hitFraction` +D0h) with its normal made unit.
pub fn cast_triangle<A: Turning>(
    cast: &Cast<A>,
    triangle: &Triangle,
    margin: f32,
    transform: &Transform,
    allowed_penetration: f32,
    hit_fraction: f32,
) -> CastEnd {
    cast_triangle_within(cast, triangle, margin, transform, allowed_penetration, hit_fraction, ONE)
}

/// [bot CPU] [`cast_triangle`] whose cast gives up past `upto` ([`time_of_impact_within`]): every hit at or under `upto`
/// as [`cast_triangle`] reports it, none over.
pub fn cast_triangle_within<A: Turning>(
    cast: &Cast<A>,
    triangle: &Triangle,
    margin: f32,
    transform: &Transform,
    allowed_penetration: f32,
    hit_fraction: f32,
    upto: f32,
) -> CastEnd {
    cast_triangle_of(cast, triangle, margin, &Standing::at(transform), allowed_penetration, hit_fraction, upto)
}

/// [`cast_triangle_within`] for a triangle of a mesh that is placed already: one [`Standing`] serves all of them.
#[optimize(speed)]
pub fn cast_triangle_of<A: Turning>(
    cast: &Cast<A>,
    triangle: &Triangle,
    margin: f32,
    mesh: &Standing,
    allowed_penetration: f32,
    hit_fraction: f32,
    upto: f32,
) -> CastEnd {
    let (fraction, n, point) = match time_of_impact_within(cast, triangle, margin, mesh, allowed_penetration, upto) {
        Toi::Hit { fraction, normal, point } => (fraction, normal, point),
        Toi::Miss(_) => return CastEnd::Miss,
    };
    // 0xB877A..0xB87D2: the normal's squared length over 1e-4 (ORDER (asm): (y*y + z*z) + x*x) and the fraction under
    // the callback's.
    let len2 = (n[1] * n[1] + n[2] * n[2]) + n[0] * n[0];
    if !(len2 > SHORT_NORMAL) || !(hit_fraction > fraction) {
        return CastEnd::Miss;
    }
    // 0xB87D4..0xB882B: x87 at 24-bit precision, 1 / sqrt, then each component times it.
    let rlen = ONE / sqrt(len2);
    CastEnd::Hit { fraction, normal: [n[0] * rlen, n[1] * rlen, n[2] * rlen], point }
}

/// 0xA14E0 `btCollisionWorld::objectQuerySingle`'s convex branch (shape type under 20; after the cast's return at
/// 0xA15D8) for one convex shape B: a box, a sphere, a cylinder or a capsule, the object's own shape or a compound's
/// child under [`compose`]d transforms. The cast (0xB9320) with the shape's own margin, then the report of a hit under
/// `closest_fraction` (the callback's `m_closestHitFraction`) with its normal made unit: the callback's
/// `addSingleResult` gets a `LocalConvexResult` without shape info (0x9FC20 with a null `m_localShapeInfo`),
/// `normalInWorldSpace` true.
pub fn cast_convex<A: Turning, B: Turning>(
    cast: &Cast<A>,
    other: &B,
    margin: f32,
    transform: &Transform,
    allowed_penetration: f32,
    closest_fraction: f32,
) -> CastEnd {
    cast_convex_within(cast, other, margin, transform, allowed_penetration, closest_fraction, ONE)
}

/// [bot CPU] [`cast_convex`] whose cast gives up past `upto` ([`time_of_impact_within`]): every hit at or under `upto` as
/// [`cast_convex`] reports it, none over.
pub fn cast_convex_within<A: Turning, B: Turning>(
    cast: &Cast<A>,
    other: &B,
    margin: f32,
    transform: &Transform,
    allowed_penetration: f32,
    closest_fraction: f32,
    upto: f32,
) -> CastEnd {
    cast_convex_of(cast, other, margin, &Standing::at(transform), allowed_penetration, closest_fraction, upto)
}

/// [`cast_convex_within`] at a shape that is placed already.
pub fn cast_convex_of<A: Turning, B: Turning>(
    cast: &Cast<A>,
    other: &B,
    margin: f32,
    standing: &Standing,
    allowed_penetration: f32,
    closest_fraction: f32,
    upto: f32,
) -> CastEnd {
    let (fraction, n, point) = match time_of_impact_within(cast, other, margin, standing, allowed_penetration, upto) {
        Toi::Hit { fraction, normal, point } => (fraction, normal, point),
        Toi::Miss(_) => return CastEnd::Miss,
    };
    // 0xA15E0..0xA1622: the normal's squared length over 1e-4, in the source's order here ((x*x + y*y) + z*z);
    // 0xA1628..0xA1635: the callback's fraction over the hit's.
    let len2 = (n[0] * n[0] + n[1] * n[1]) + n[2] * n[2];
    if !(len2 > SHORT_NORMAL) || !(closest_fraction > fraction) {
        return CastEnd::Miss;
    }
    // 0xA163B..0xA1684: x87 at 24-bit precision, 1 / sqrt, then each component times it.
    let rlen = ONE / sqrt(len2);
    CastEnd::Hit { fraction, normal: [n[0] * rlen, n[1] * rlen, n[2] * rlen], point }
}

/// A sweep as a mesh's tree is asked for it, in the mesh's frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LocalSweep {
    /// The origin's way.
    pub from: Vec3,
    pub to: Vec3,
    /// The moving shape's box around its origin, turned as at the end.
    pub around: Bounds,
}

/// `objectQuerySingle`'s mesh branch before the walk (0xA16D5..0xA1B95): the mesh's inverse, both origins and the
/// shape's `getAabb` (vtable +4) under the inverse's basis times the end's.
pub fn sweep_in_mesh(from: &Transform, to: &Transform, shape: &ConvexShape, mesh: &Transform) -> LocalSweep {
    let inv = inverse(mesh);
    let (i, o) = (&inv.basis, inv.origin);
    let [x, y, z] = from.origin;
    LocalSweep {
        // ORDER (asm 0xA16FE..0xA1812): each row of the start another; the end in the source's.
        from: [
            ((i[0][1] * y + i[0][2] * z) + i[0][0] * x) + o[0],
            ((i[1][2] * z + i[1][0] * x) + i[1][1] * y) + o[1],
            ((i[2][0] * x + i[2][1] * y) + i[2][2] * z) + o[2],
        ],
        to: placed(&inv, to.origin),
        around: box_of(shape, axes(|r| axes(|c| in_order(i[r], column(&to.basis, c))))),
    }
}

/// `objectQuerySingle`'s compound branch before the walk (0xA22F7..0xA29C5): the box of the whole sweep in the
/// compound's frame.
pub fn sweep_in_compound(from: &Transform, to: &Transform, shape: &ConvexShape, compound: &Transform) -> Bounds {
    let inv = inverse(compound);
    let (start, end) = (placed(&inv, from.origin), placed(&inv, to.origin));
    // ORDER (asm 0xA25D4..0xA2605, 0xA26DE..0xA271E, 0xA275A..0xA2783): the first column's own first product last.
    let turned = axes(|r| {
        let i = inv.basis[r];
        let b = column(&to.basis, 0);
        let first = (i[1] * b[1] + i[2] * b[2]) + i[0] * b[0];
        [first, in_order(i, column(&to.basis, 1)), in_order(i, column(&to.basis, 2))]
    });
    let around = box_of(shape, turned);
    // 0xA2858..0xA2915: the start, but for the end where it is past it.
    let least = axes(|k| if start[k] > end[k] { end[k] } else { start[k] });
    let most = axes(|k| if end[k] > start[k] { end[k] } else { start[k] });
    Bounds {
        min: axes(|k| around.min[k] + least[k]),
        max: axes(|k| around.max[k] + most[k]),
    }
}

/// The box a cast shape stays in about its origin while it turns on its way, as the world's objects are asked for it
/// (`convexSweepTest` 0xA37FC..0xA38AD with `calculateTemporalAabb` 0x8E5D0): `outline` is the shape's own.
pub fn box_about_the_way<A: Turning>(cast: &Cast<A>, outline: &ConvexShape) -> Bounds {
    let Motion { angular: [x, y, z], .. } = cast.sweep.motion;
    let turning = cast.sweep.motion.turns();
    let reach = if turning { sqrt((x * x + y * y) + z * z) * cast.shape.motion_disc(cast.margin) } else { 0.0 };
    let around = box_of(outline, through_quaternion(&cast.sweep.from.basis));
    Bounds { min: around.min.map(|low| low - reach), max: around.max.map(|high| high + reach) }
}

/// A point placed, in the source's order.
#[inline]
fn placed(at: &Transform, p: Vec3) -> Vec3 {
    axes(|r| in_order(at.basis[r], p) + at.origin[r])
}

#[inline]
fn in_order(a: Vec3, b: Vec3) -> f32 {
    (a[0] * b[0] + a[1] * b[1]) + a[2] * b[2]
}

#[inline]
fn column(m: &Basis, c: usize) -> Vec3 {
    [m[0][c], m[1][c], m[2][c]]
}

fn box_of(shape: &ConvexShape, basis: Basis) -> Bounds {
    let (min, max) = shape.aabb(&Transform { basis, origin: [0.0; 3] });
    Bounds { min, max }
}

/// 0xA2C30 (`btCompoundLeafCallback::Process`): a compound's child placed in the world, `world * child`, in the
/// order of operations of its inlined `btTransform::operator*` (row 0 and the origin's x in the source's order; rows
/// 1 and 2 and the origin's y and z with the first column's product added last). Bit for bit the transform B of the
/// 260 distinct children the recorded casts met (`docs/notes/exactness_rig.md`).
pub fn compose(world: &Transform, child: &Transform) -> Transform {
    let (w, c) = (&world.basis, &child.basis);
    let (wo, co) = (&world.origin, &child.origin);
    let mut basis = [[0.0f32; 3]; 3];
    for (r, row) in basis.iter_mut().enumerate() {
        for (col, value) in row.iter_mut().enumerate() {
            *value = if r == 0 {
                // 0xA2E65..0xA2F11.
                (w[0][0] * c[0][col] + w[0][1] * c[1][col]) + w[0][2] * c[2][col]
            } else {
                // 0xA2D82..0xA2E5B (row 1), 0xA2CFD..0xA2D87 (row 2).
                (w[r][1] * c[1][col] + w[r][2] * c[2][col]) + c[0][col] * w[r][0]
            };
        }
    }
    let origin = [
        // 0xA2C70..0xA2C8D.
        ((w[0][0] * co[0] + w[0][1] * co[1]) + w[0][2] * co[2]) + wo[0],
        // 0xA2C9C..0xA2CBF.
        ((w[1][1] * co[1] + w[1][2] * co[2]) + w[1][0] * co[0]) + wo[1],
        // 0xA2CCA..0xA2CE9.
        ((w[2][1] * co[1] + w[2][2] * co[2]) + w[2][0] * co[0]) + wo[2],
    ];
    Transform { basis, origin }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pair_detector::Axis;

    fn capsule(from: Vec3, to: Vec3) -> Cast {
        let by = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
        Cast { shape: CastShape::capsule([0.38, 0.52, 0.38], [1.0; 3], 0.04, Axis::Y), margin: 0.04, sweep: Sweep::along(from, by) }
    }

    fn floor() -> Triangle {
        Triangle([[-5.0, 0.0, -5.0], [5.0, 0.0, -5.0], [0.0, 0.0, 5.0]])
    }

    /// A standing capsule dropped onto a floor stops with its bottom the touching distance over it.
    #[test]
    fn a_capsule_dropped_on_a_floor_stops_at_the_touching_distance() {
        let end = cast_triangle(&capsule([0.0, 2.0, 0.0], [0.0, 0.0, 0.0]), &floor(), 0.0, &IDENTITY, 0.0, 1.0);
        let CastEnd::Hit { fraction, normal, point } = end else { panic!("{end:?}") };
        // The centre starts 2 m up and the bottom is 0.9 under it: 1.1 m of 2 m to the floor.
        assert!((fraction - 0.55).abs() < 1e-3, "{fraction}");
        assert!((normal[1] - 1.0).abs() < 1e-6 && normal[0].abs() < 1e-3 && normal[2].abs() < 1e-3, "{normal:?}");
        assert!(point[1].abs() < 1e-6, "{point:?}");
    }

    /// A move along the floor, or away from it, reports nothing; neither does a hit at or past the callback's fraction.
    #[test]
    fn no_approach_and_a_later_hit_are_misses() {
        let f = floor();
        let miss = |from, to, hit_fraction| cast_triangle(&capsule(from, to), &f, 0.0, &IDENTITY, 0.0, hit_fraction);
        assert_eq!(miss([0.0, 2.0, 0.0], [1.0, 2.0, 0.0], 1.0), CastEnd::Miss);
        assert_eq!(miss([0.0, 2.0, 0.0], [0.0, 3.0, 0.0], 1.0), CastEnd::Miss);
        assert_eq!(miss([0.0, 2.0, 0.0], [0.0, 2.0, 0.0], 1.0), CastEnd::Miss);
        assert_eq!(miss([0.0, 2.0, 0.0], [0.0, 0.0, 0.0], 0.5), CastEnd::Miss);
        assert_eq!(
            time_of_impact(&capsule([0.0, 2.0, 0.0], [0.0, 2.0, 0.0]), &f, 0.0, &IDENTITY, 0.0),
            Toi::Miss(Miss::NoMotion)
        );
    }

    /// The identity goes through the quaternion round trip with its own bits, at any step.
    #[test]
    fn the_identity_comes_back_from_a_step() {
        let t = Transform { basis: IDENTITY.basis, origin: [1.0, 2.0, 3.0] };
        let at = crate::motion::integrate(&t, &Motion { linear: [0.5, 0.0, -1.0], angular: [0.0; 3] }, 0.25);
        assert_eq!(at.basis.map(|r| r.map(f32::to_bits)), IDENTITY.basis.map(|r| r.map(f32::to_bits)));
        assert_eq!(at.origin, [1.125, 2.0, 2.75]);
    }

    /// A floor rotated a quarter turn about y is the same floor: the hit is where the world-space one is.
    #[test]
    fn a_rotated_standing_floor_is_met_where_the_world_one_is() {
        let quarter = Transform { basis: [[0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]], origin: [0.0; 3] };
        let cast = capsule([0.0, 2.0, 0.0], [0.0, 0.0, 0.0]);
        let world = time_of_impact(&cast, &floor(), 0.0, &IDENTITY, 0.0);
        let turned = time_of_impact(&cast, &floor(), 0.0, &quarter, 0.0);
        let (Toi::Hit { fraction: f0, .. }, Toi::Hit { fraction: f1, .. }) = (world, turned) else {
            panic!("{world:?} {turned:?}")
        };
        assert!((f0 - f1).abs() < 1e-5, "{f0} {f1}");
    }

    /// A sphere dropped onto a box stands on its top face with its margin.
    #[test]
    fn a_sphere_dropped_on_a_box_stops_on_its_top() {
        let block = WorldShape::Box { half_extents: [1.0, 0.5, 1.0] };
        let at = Transform { basis: IDENTITY.basis, origin: [0.0, 1.0, 0.0] };
        let cast = Cast { shape: CastShape::Sphere, margin: 0.25, sweep: Sweep::along([0.0, 3.0, 0.0], [0.0, -2.0, 0.0]) };
        let Toi::Hit { fraction, normal, .. } = time_of_impact(&cast, &block, 0.04, &at, 0.0) else { panic!() };
        // From 3 down to 1 + 0.5 + 0.04 + 0.25 = 1.79: 1.21 of 2.
        assert!((fraction - 0.605).abs() < 1e-3, "{fraction}");
        assert!(normal[1] > 0.99, "{normal:?}");
    }

    /// A straight way is what the two places give, to the bit, and a standing body has no motion.
    #[test]
    fn a_way_along_is_the_way_between() {
        for (from, to) in [([1.0, 2.0, 3.0], [1.5, 2.0, -7.25]), ([-130.1, 8.3, 77.7], [-130.2, 8.1, 78.4])] {
            let by = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
            let place = |origin| Transform { basis: IDENTITY.basis, origin };
            assert_eq!(Sweep::between(&place(from), &place(to)), Sweep::along(from, by));
        }
        assert_eq!(Motion::between(&IDENTITY, &IDENTITY, 1.0), Motion { linear: [0.0; 3], angular: [0.0; 3] });
    }

    /// A long box over a floor that turns on end on the way meets the floor; one that does not turn never does.
    #[test]
    fn a_turning_box_meets_the_floor_with_its_end() {
        let plank = WorldShape::Box { half_extents: [0.96, 0.06, 0.06] };
        let flat = Transform { basis: IDENTITY.basis, origin: [0.0, 0.6, 0.0] };
        let on_end = Transform { basis: [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]], origin: flat.origin };
        let end = |to: &Transform| {
            let cast = Cast { shape: plank, margin: 0.04, sweep: Sweep::between(&flat, to) };
            time_of_impact(&cast, &floor(), 0.0, &IDENTITY, 0.0)
        };
        assert_eq!(end(&flat), Toi::Miss(Miss::NoMotion));
        let Toi::Hit { fraction, normal, .. } = end(&on_end) else { panic!("{:?}", end(&on_end)) };
        // Its end reaches 0.6 m down where sin t + 0.1 cos t = 0.6: 0.547 rad of a quarter turn.
        assert!((fraction - 0.547 / core::f32::consts::FRAC_PI_2).abs() < 0.01, "{fraction}");
        assert!(normal[1] > 0.99, "{normal:?}");
    }
}
