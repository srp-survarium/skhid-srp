//! Four turns side by side, each with the bits [`Quaternion`] gives one.

use core::simd::num::SimdFloat;

use engine_math::trig;

use crate::lanes::{Lanes, ONE, ZERO};
use crate::quaternion::Quaternion;

#[derive(Clone, Copy)]
pub(crate) struct Turns {
    pub(crate) x: Lanes,
    pub(crate) y: Lanes,
    pub(crate) z: Lanes,
    pub(crate) w: Lanes,
}

impl Turns {
    pub(crate) const NONE: Self = Self { x: ZERO, y: ZERO, z: ZERO, w: ONE };

    /// Of the angles clips keep ([`Quaternion::from_angles`]).
    #[optimize(speed)]
    pub(crate) fn from_angles(angles: [Lanes; 3]) -> Self {
        Self::of_waves(angles.map(|angles| {
            let (sines, cosines) = trig::sine_cosine_four(angles * Lanes::splat(0.5));
            (sines.cast(), cosines.cast())
        }))
    }

    /// Of the sines and the cosines of half of each of those angles.
    #[inline(always)]
    pub(crate) fn of_waves([(sx, cx), (sy, cy), (sz, cz)]: [(Lanes, Lanes); 3]) -> Self {
        let (cs, cc, ss, sc) = (cy * sx, cx * cy, sy * sx, sy * cx);
        Self { x: -(cz * cs) - sz * sc, y: sz * cs - cz * sc, z: -(sz * cc) - cz * ss, w: sz * ss - cz * cc }
    }

    pub(crate) fn lane(&self, lane: usize) -> Quaternion {
        Quaternion { x: self.x[lane], y: self.y[lane], z: self.z[lane], w: self.w[lane] }
    }

    #[inline(always)]
    pub(crate) fn dot(self, other: Self) -> Lanes {
        other.y * self.y + other.z * self.z + other.w * self.w + other.x * self.x
    }

    #[inline(always)]
    pub(crate) fn each(self, other: Self, of: impl Fn(Lanes, Lanes) -> Lanes) -> Self {
        Self { x: of(self.x, other.x), y: of(self.y, other.y), z: of(self.z, other.z), w: of(self.w, other.w) }
    }

    /// The turn of a layer upon this one ([`Quaternion::joined`]).
    #[inline(always)]
    pub(crate) fn joined(self, layer: Self) -> Self {
        let (a, l) = (self, layer);
        Self {
            x: a.w * l.x + a.y * l.z + a.x * l.w - a.z * l.y,
            y: a.w * l.y - a.x * l.z + a.z * l.x + a.y * l.w,
            z: a.w * l.z + a.x * l.y - a.y * l.x + a.z * l.w,
            w: a.w * l.w - a.x * l.x - a.y * l.y - a.z * l.z,
        }
    }
}
