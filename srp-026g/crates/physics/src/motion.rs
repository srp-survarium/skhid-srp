//! How a body moves in a step: its velocity between two places (`btTransformUtil::calculateVelocity` 0x72EB0 over
//! `calculateDiffAxisAngle` 0x72FB0) and its place along it (`integrateTransform` 0x8B2D0), with the quaternions they
//! turn it by.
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
//! # Exactness
//!
//! As in [`crate::pair_detector`]: scalar SSE `f32` in the executable's grouping, x87 sums, products, quotients and
//! square roots of floats at 24-bit precision, each an `f32`. The sine, the cosine and the arccosine are our own
//! ([`engine_math::trig::angle`]), so that every machine has the same; the executable's round to the same float but for
//! about one input in a million.

// The exe's comparisons are ported as written: `!(a > b)` and `a > b` differ on NaN, as `comiss` branches do.
#![allow(clippy::neg_cmp_op_on_partial_ord)]
use engine_math::trig::angle;

use crate::pair_detector::{Transform, Vec3};
use crate::sqrt;

/// 0xA70884: 1.0.
const ONE: f32 = 1.0;
/// 0x927A44: 0.5.
const HALF: f32 = 0.5;
/// 0x9CC87C: 2.0, `setRotation`'s numerator.
const TWO: f32 = 2.0;
/// 0xA0D984: 0.0, `getRotation`'s bound on the trace.
const ZERO: f32 = 0.0;
/// 0xA2DA9C: `SIMD_EPSILON * SIMD_EPSILON` 2^-46, the squared length under which a turn has no axis of its own.
const NO_AXIS: f32 = f32::from_bits(0x2880_0000);
/// 0x9CBF98: `ANGULAR_MOTION_THRESHOLD`, a quarter of pi: the most a body is turned in one step.
const LARGEST_TURN: f32 = f32::from_bits(0x3F49_0FDB);
/// 0x91A8F0: 0.001 radians a second, under which the sine is its series.
const SLOW_TURN: f32 = f32::from_bits(0x3A83_126F);
/// 0xA2DB4C: 1 / 48, the series' second term.
const SERIES: f32 = f32::from_bits(0x3CAA_AAAB);

/// The identity transform.
pub const IDENTITY: Transform =
    Transform { basis: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], origin: [0.0, 0.0, 0.0] };

/// A body's velocity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    /// Metres a second.
    pub linear: Vec3,
    /// The axis it turns about times radians a second.
    pub angular: Vec3,
}

impl Motion {
    /// 0x72EB0 `calculateVelocity` (ECX's place at [ebp+8]: `from`, EAX `to`, EDX the linear velocity out, ESI the
    /// angular one, stack: the time step): the velocity that takes a body from one place to the other in `time_step`.
    pub fn between(from: &Transform, to: &Transform, time_step: f32) -> Motion {
        let (a, b) = (from.origin, to.origin);
        let inverse = ONE / time_step;
        let angular = if is_identity(&from.basis) && is_identity(&to.basis) {
            [0.0; 3]
        } else {
            turning(&from.basis, &to.basis, inverse)
        };
        Motion { linear: [(b[0] - a[0]) * inverse, (b[1] - a[1]) * inverse, (b[2] - a[2]) * inverse], angular }
    }

    /// Whether the body turns.
    #[inline]
    pub fn turns(&self) -> bool {
        self.angular != [0.0; 3]
    }
}

/// Whether a basis is the identity's bits: the character controllers', and most of a map's meshes'. The turn from it to
/// itself is none and a step brings it back as it is (this module's tests), so neither is computed.
#[inline]
pub(crate) fn is_identity(basis: &[[f32; 3]; 3]) -> bool {
    let same = |r: usize, c: usize| basis[r][c].to_bits() == IDENTITY.basis[r][c].to_bits();
    let row = |r: usize| same(r, 0) && same(r, 1) && same(r, 2);
    row(0) && row(1) && row(2)
}

/// The angular velocity from a basis to another in the time whose inverse is given (0x72F3B..0x72F93).
fn turning(from: &[[f32; 3]; 3], to: &[[f32; 3]; 3], inverse_time: f32) -> Vec3 {
    let (axis, turn) = axis_and_angle(from, to);
    axis.map(|component| (component * turn) * inverse_time)
}

/// 0x72FB0 `calculateDiffAxisAngle` (ECX the first transform, EAX the second, EDI the axis out, stack: the angle out):
/// the one turn from a basis to another, `to * inverse(from)`.
fn axis_and_angle(from: &[[f32; 3]; 3], to: &[[f32; 3]; 3]) -> (Vec3, f32) {
    let (m, t) = (from, to);
    // 0x72FBA..0x7302E: the first row of the inverse's cofactors, as the determinant takes them.
    let c0 = m[1][1] * m[2][2] - m[1][2] * m[2][1];
    let c1 = m[2][0] * m[1][2] - m[1][0] * m[2][2];
    let c2 = m[1][0] * m[2][1] - m[2][0] * m[1][1];
    // 0x73037..0x73057.
    let s = ONE / ((m[0][0] * c0 + m[0][1] * c1) + c2 * m[0][2]);
    // 0x7305B..0x73148: `btMatrix3x3::inverse`.
    let inverse = [
        [c0 * s, (m[0][2] * m[2][1] - m[0][1] * m[2][2]) * s, (m[0][1] * m[1][2] - m[0][2] * m[1][1]) * s],
        [c1 * s, (m[0][0] * m[2][2] - m[0][2] * m[2][0]) * s, (m[0][2] * m[1][0] - m[0][0] * m[1][2]) * s],
        [c2 * s, (m[0][1] * m[2][0] - m[0][0] * m[2][1]) * s, (m[0][0] * m[1][1] - m[0][1] * m[1][0]) * s],
    ];
    // ORDER (asm 0x7313D..0x732F2): rows 1 and 2 are (y + z) + x, row 0 is (x + z) + y; the source's dots are x, y, z.
    let product = core::array::from_fn(|r| {
        core::array::from_fn(|c| {
            let [x, y, z] = core::array::from_fn(|k| t[r][k] * inverse[k][c]);
            if r == 0 { (x + z) + y } else { (y + z) + x }
        })
    });
    // 0x7335F, and 0x73364..0x733EF: the quaternion made unit, ((x*x + y*y) + z*z) + w*w.
    let q = get_rotation(&product);
    let r = ONE / sqrt(((q.x * q.x + q.y * q.y) + q.z * q.z) + q.w * q.w);
    let axis = [q.x * r, q.y * r, q.z * r];
    let w = q.w * r;
    // 0x733D4..0x73402: past either end it is 1, no turn.
    let w = if -ONE > w || w > ONE { ONE } else { w };
    // 0x73410..0x73429: twice the arccosine.
    let turn = (2.0 * angle::acos(f64::from(w))) as f32;
    // 0x7345E..0x73517: the axis made unit, x when there is none.
    let length2 = (axis[0] * axis[0] + axis[1] * axis[1]) + axis[2] * axis[2];
    if NO_AXIS > length2 {
        return ([ONE, 0.0, 0.0], turn);
    }
    let r = ONE / sqrt(length2);
    (axis.map(|component| component * r), turn)
}

/// 0x8B2D0 `integrateTransform` (ECX the transform, EAX the linear velocity, EDI the angular one, stack: the step, the
/// transform out): where the body is `step` later. The basis goes through a quaternion even when the body does not
/// turn: the identity comes back as itself, another with other bits.
pub fn integrate(at: &Transform, motion: &Motion, step: f32) -> Transform {
    let (o, v) = (at.origin, motion.linear);
    let origin = [o[0] + v[0] * step, o[1] + v[1] * step, o[2] + v[2] * step];
    let still = !motion.turns() && is_identity(&at.basis);
    Transform { basis: if still { at.basis } else { turned(&at.basis, motion.angular, step) }, origin }
}

/// The steps at which a body that does not turn has one basis: over 0, where the series' own step is no less than 0, and
/// far under where its cube is no number any more. A cast's are all of them: a share of its way.
const ONCE: core::ops::RangeInclusive<f32> = f32::MIN_POSITIVE..=1.0;

/// A body's way from a place: [`integrate`] at any step of it, with what no step changes found once.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Way {
    from: Transform,
    motion: Motion,
    turn: Turn,
}

/// What becomes of a body's basis on its way.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Turn {
    /// It neither turns nor goes through a quaternion: the identity's, at every step.
    Kept,
    /// It does not turn, and comes out of the quaternion the same at every step of [`ONCE`]: with no turn the step's own
    /// quaternion is (0, 0, 0, 1) there, each zero with the sign the turn's has, whatever the step is.
    Once([[f32; 3]; 3]),
    /// It turns: each step has its own.
    ByStep,
}

impl Way {
    pub fn of(from: &Transform, motion: &Motion) -> Way {
        let turn = match motion.turns() {
            false if is_identity(&from.basis) => Turn::Kept,
            false => Turn::Once(turned(&from.basis, motion.angular, 1.0)),
            true => Turn::ByStep,
        };
        Way { from: *from, motion: *motion, turn }
    }

    /// How far the basis the body has on its way is from the one it starts with, at most, in any of their nine numbers:
    /// infinitely for one that turns.
    pub(crate) fn off(&self) -> f32 {
        match self.turn {
            Turn::Kept => 0.0,
            Turn::Once(basis) => {
                let mut most = 0.0f32;
                for (row, from) in basis.iter().zip(&self.from.basis) {
                    for (one, other) in row.iter().zip(from) {
                        let off = (one - other).abs();
                        // one that is no number stays
                        if off > most || off.is_nan() {
                            most = off;
                        }
                    }
                }
                most
            }
            Turn::ByStep => f32::INFINITY,
        }
    }

    /// Where the body is `step` later.
    #[inline]
    pub fn at(&self, step: f32) -> Transform {
        let (o, v) = (self.from.origin, self.motion.linear);
        let origin = [o[0] + v[0] * step, o[1] + v[1] * step, o[2] + v[2] * step];
        let basis = match self.turn {
            Turn::Kept => self.from.basis,
            Turn::Once(basis) if ONCE.contains(&step) => basis,
            Turn::Once(_) | Turn::ByStep => turned(&self.from.basis, self.motion.angular, step),
        };
        Transform { basis, origin }
    }
}

/// The basis turned for `step` (0x8B34B..0x8B634).
fn turned(basis: &[[f32; 3]; 3], turn: Vec3, step: f32) -> [[f32; 3]; 3] {
    // 0x8B34B..0x8B3B0: the speed of the turn, held to a quarter of pi in the step.
    let speed = sqrt((turn[0] * turn[0] + turn[1] * turn[1]) + turn[2] * turn[2]);
    let speed = if speed * step > LARGEST_TURN { LARGEST_TURN / step } else { speed };
    let half_turn = f64::from((speed * step) * HALF);
    // The axis' share of the step's quaternion: sin(half the turn) / speed.
    let share = if SLOW_TURN > speed {
        // 0x8B3CB..0x8B3F1: the series, step / 2 - step^3 speed^2 / 48.
        step * HALF - ((((step * step) * step) * speed) * speed) * SERIES
    } else {
        // 0x8B43A..0x8B451: `fsin; fdiv`, rounded once.
        (angle::sin(half_turn) / f64::from(speed)) as f32
    };
    let by = Quaternion {
        x: turn[0] * share,
        y: turn[1] * share,
        z: turn[2] * share,
        // 0x8B492..0x8B4A9.
        w: angle::cos(half_turn) as f32,
    };
    set_rotation(normalize(multiply(by, get_rotation(basis))))
}

/// A quaternion (x, y, z, w), as `btQuaternion` keeps it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Quaternion {
    x: f32,
    y: f32,
    z: f32,
    w: f32,
}

/// 0x72B90 `btMatrix3x3::getRotation` (ESI the matrix, stack: the quaternion out; `ret 4`).
fn get_rotation(m: &[[f32; 3]; 3]) -> Quaternion {
    // 0x72BA2..0x72BAE: (m00 + m11) + m22, the source's order.
    let trace = (m[0][0] + m[1][1]) + m[2][2];
    if trace > ZERO {
        // 0x72BB8..0x72C0D: x87 sqrt (24-bit), stored as f32 (0x72BCB), times 0.5; 0.5 / s in SSE.
        let s = sqrt(trace + ONE);
        let w = s * HALF;
        let r = HALF / s;
        return Quaternion {
            x: (m[2][1] - m[1][2]) * r,
            y: (m[0][2] - m[2][0]) * r,
            z: (m[1][0] - m[0][1]) * r,
            w,
        };
    }
    // 0x72C16..0x72C33: the largest diagonal element (the first of equal ones, as Bullet's `<` chain picks it).
    let i = if m[1][1] > m[0][0] {
        if m[2][2] > m[1][1] {
            2
        } else {
            1
        }
    } else if m[2][2] > m[0][0] {
        2
    } else {
        0
    };
    let j = (i + 1) % 3;
    let k = (i + 2) % 3;
    // 0x72C50..0x72C88: ((m[i][i] - m[j][j]) - m[k][k]) + 1, the source's order.
    let s = sqrt(((m[i][i] - m[j][j]) - m[k][k]) + ONE);
    let r = HALF / s;
    let mut t = [0.0f32; 3];
    t[i] = s * HALF;
    t[j] = (m[j][i] + m[i][j]) * r;
    t[k] = (m[k][i] + m[i][k]) * r;
    Quaternion { x: t[0], y: t[1], z: t[2], w: (m[k][j] - m[j][k]) * r }
}

/// 0x72A50 `btMatrix3x3::setRotation` (ECX the quaternion, EAX the matrix out).
fn set_rotation(q: Quaternion) -> [[f32; 3]; 3] {
    // 0x72A66..0x72A8A: ((x*x + y*y) + z*z) + w*w, the source's order.
    let d = ((q.x * q.x + q.y * q.y) + q.z * q.z) + q.w * q.w;
    let s = TWO / d;
    let xs = q.x * s;
    let ys = q.y * s;
    let zs = q.z * s;
    let wx = q.w * xs;
    let wy = q.w * ys;
    let wz = q.w * zs;
    let xx = q.x * xs;
    let xy = q.x * ys;
    let xz = q.x * zs;
    let yy = q.y * ys;
    let yz = q.y * zs;
    let zz = q.z * zs;
    [
        [ONE - (yy + zz), xy - wz, xz + wy],
        [xy + wz, ONE - (xx + zz), yz - wx],
        [xz - wy, yz + wx, ONE - (xx + yy)],
    ]
}

/// The quaternion product `d * o` (Bullet's `operator*`), inlined in 0x8B2D0 (0x8B4BA..0x8B595).
fn multiply(d: Quaternion, o: Quaternion) -> Quaternion {
    Quaternion {
        // ORDER (asm 0x8B4D8..0x8B506): ((o.z*d.y + o.w*d.x) + d.w*o.x) - o.y*d.z; the source's is
        // ((d.w*o.x + d.x*o.w) + d.y*o.z) - d.z*o.y.
        x: ((o.z * d.y + o.w * d.x) + d.w * o.x) - o.y * d.z,
        // ORDER (asm 0x8B4F7..0x8B536): ((o.y*d.w + o.w*d.y) + d.z*o.x) - o.z*d.x; the source's is
        // ((d.w*o.y + d.y*o.w) + d.z*o.x) - d.x*o.z.
        y: ((o.y * d.w + o.w * d.y) + d.z * o.x) - o.z * d.x,
        // ORDER (asm 0x8B53A..0x8B595): ((o.z*d.w + o.y*d.x) + o.w*d.z) - d.y*o.x; the source's is
        // ((d.w*o.z + d.z*o.w) + d.x*o.y) - d.y*o.x.
        z: ((o.z * d.w + o.y * d.x) + o.w * d.z) - d.y * o.x,
        // 0x8B555..0x8B586: ((o.w*d.w - d.x*o.x) - o.y*d.y) - o.z*d.z, the source's order.
        w: ((o.w * d.w - d.x * o.x) - o.y * d.y) - o.z * d.z,
    }
}

/// `btQuaternion::normalize`, inlined in 0x8B2D0 (0x8B58A..0x8B62E).
fn normalize(q: Quaternion) -> Quaternion {
    // ORDER (asm 0x8B58A..0x8B5C9): ((w*w + z*z) + y*y) + x*x; the source's is ((x*x + y*y) + z*z) + w*w.
    let len2 = ((q.w * q.w + q.z * q.z) + q.y * q.y) + q.x * q.x;
    // x87 at 24-bit precision: 1 / sqrt, stored as f32 (0x8B5EA), then each component times it in SSE.
    let r = ONE / sqrt(len2);
    Quaternion { x: q.x * r, y: q.y * r, z: q.z * r, w: q.w * r }
}

/// A basis sent through a quaternion and back (`getRotation` 0x72B90, `setRotation` 0x72A50), as the down sweep's
/// second look at a round shape reads its rotation (0x84190, 0x848C7).
pub fn through_quaternion(basis: &[[f32; 3]; 3]) -> [[f32; 3]; 3] {
    set_rotation(get_rotation(basis))
}

/// The rotation the down sweep's second look reads of a compound's child (0x84190, then `setRotation` 0x72A50 at
/// 0x848C7): the child's quaternion times the object's in Bullet's `operator*`, `R_child R_object`, as the exe has it
/// (not the child's world rotation `R_object R_child`), in the asm's order of operations (0x841F4..0x842B0), not
/// normalised. Bit for bit with the exe's own 0x84190 and 0x72A50 run in Unicorn on the 4,933 small round children the
/// walker meets on the eight maps and on 5,000 made pairs.
pub fn child_hit_rotation(object: &[[f32; 3]; 3], child: &[[f32; 3]; 3]) -> [[f32; 3]; 3] {
    let (o, c) = (get_rotation(object), get_rotation(child));
    set_rotation(Quaternion {
        x: ((c.y * o.z + o.w * c.x) + o.x * c.w) - c.z * o.y,
        y: ((c.y * o.w + c.z * o.x) + o.y * c.w) - o.z * c.x,
        z: ((c.z * o.w + o.y * c.x) + o.z * c.w) - c.y * o.x,
        w: ((o.w * c.w - o.x * c.x) - o.y * c.y) - c.z * o.z,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A way's place at a step is [`integrate`]'s, to the bit: of a body that turns, of one that does not, of
    /// the identity, at steps in a cast's range and out of it.
    #[test]
    fn a_way_is_each_step_by_itself() {
        let bits = |t: Transform| (t.basis.map(|row| row.map(f32::to_bits)), t.origin.map(f32::to_bits));
        let leaning = through_quaternion(&[[0.36, 0.48, -0.8], [-0.8, 0.6, 0.0], [0.48, 0.64, 0.6]]);
        let quarter = [[0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]];
        let flat = [[1.0, 0.0, 0.0], [0.0, -0.0, -1.0], [0.0, 1.0, -0.0]];
        let turns = [[0.0; 3], [-0.0; 3], [0.0, -0.0, 0.0], [1e-9, 0.0, 0.0], [0.3, -2.0, 0.7], [f32::NAN, 0.0, 0.0]];
        let steps = [1e-45, f32::MIN_POSITIVE, 1e-30, 1e-6, 0.25, 0.999, 1.0, 1.5, 0.0, -0.0, -0.5, 1e30, f32::INFINITY, f32::NAN];
        for basis in [IDENTITY.basis, leaning, quarter, flat] {
            for angular in turns {
                for linear in [[0.0; 3], [-0.0, 0.0, -0.0], [0.5, -3.0, 2.0]] {
                    let at = Transform { basis, origin: [-130.1, -0.0, 77.7] };
                    let motion = Motion { linear, angular };
                    let way = Way::of(&at, &motion);
                    for step in steps {
                        let (one, other) = (bits(way.at(step)), bits(integrate(&at, &motion, step)));
                        // which not-a-number an operation makes is the machine's own business
                        let same = |a: u32, b: u32| a == b || (f32::from_bits(a).is_nan() && f32::from_bits(b).is_nan());
                        assert!(one.0.as_flattened().iter().zip(other.0.as_flattened()).all(|(&a, &b)| same(a, b)), "{basis:?} {angular:?} {step}");
                        assert!(one.1.iter().zip(&other.1).all(|(&a, &b)| same(a, b)), "{basis:?} {linear:?} {step}");
                    }
                }
            }
        }
    }

    /// What [`is_identity`] leaves out gives what it is left out for, to the bit.
    #[test]
    fn the_identity_does_not_turn() {
        let bits = |basis: [[f32; 3]; 3]| basis.map(|row| row.map(f32::to_bits));
        let none = turning(&IDENTITY.basis, &IDENTITY.basis, 1.0);
        assert_eq!(none.map(f32::to_bits), [0; 3]);
        for step in [0.0, f32::MIN_POSITIVE, 1e-20, 1e-6, 0.1, 0.333, 0.999, 1.0] {
            assert_eq!(bits(turned(&IDENTITY.basis, none, step)), bits(IDENTITY.basis), "{step}");
        }
    }
}
