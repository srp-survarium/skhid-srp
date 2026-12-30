//! A bone's place and turn as four rows of four lanes, for what is worked out of a pose after it is made. Every matrix
//! here only turns and moves: a pose the picture is made of has no clip's scale, and a gun's locators have none. So it is
//! undone by its transpose, and the last column is known.

use core::simd::num::SimdFloat;
use core::simd::{f32x4, simd_swizzle};

use crate::matrix::Matrix;
use crate::sqrt;

/// A turn: where it brings each axis.
#[derive(Clone, Copy, Debug)]
pub(super) struct Turn([f32x4; 3]);

#[derive(Clone, Copy, Debug)]
pub(super) struct Rigid {
    pub turn: Turn,
    pub place: f32x4,
}

#[inline(always)]
pub(super) fn dot(a: f32x4, b: f32x4) -> f32 {
    (a * b).reduce_sum()
}

#[inline(always)]
fn cross(a: f32x4, b: f32x4) -> f32x4 {
    simd_swizzle!(a, [1, 2, 0, 3]) * simd_swizzle!(b, [2, 0, 1, 3]) - simd_swizzle!(a, [2, 0, 1, 3]) * simd_swizzle!(b, [1, 2, 0, 3])
}

/// Some direction across `v`: from the axis `v` goes along least.
pub(super) fn across(v: f32x4) -> f32x4 {
    let [x, y, z, _] = v.abs().to_array();
    let axis = if x <= y && x <= z {
        [1.0, 0.0, 0.0, 0.0]
    } else if y <= z {
        [0.0, 1.0, 0.0, 0.0]
    } else {
        [0.0, 0.0, 1.0, 0.0]
    };
    cross(v, f32x4::from_array(axis))
}

/// One matrix into another, a row at a time.
#[inline(always)]
pub(super) fn copy(from: &Matrix, to: &mut Matrix) {
    for (from, to) in from.0.iter().zip(&mut to.0) {
        f32x4::from_slice(from).copy_to_slice(to);
    }
}

impl Turn {
    const NONE: Self = Self([
        f32x4::from_array([1.0, 0.0, 0.0, 0.0]),
        f32x4::from_array([0.0, 1.0, 0.0, 0.0]),
        f32x4::from_array([0.0, 0.0, 1.0, 0.0]),
    ]);

    /// The shortest turn of `from`'s direction into `to`'s, without an angle. Of a direction that is none: no turn.
    pub fn between(from: f32x4, to: f32x4) -> Self {
        /// Less than this, squared, is no direction: a hundredth of a millimetre by as much.
        const NOTHING: f32 = 1.0e-20;
        /// A cosine this near -1: they are opposite, and any axis across them will do.
        const OPPOSITE: f32 = 1.0e-6;
        let lengths = dot(from, from) * dot(to, to);
        if lengths <= NOTHING {
            return Self::NONE;
        }
        let by = 1.0 / sqrt(lengths);
        let cosine = dot(from, to) * by;
        if 1.0 + cosine <= OPPOSITE {
            let axis = across(from);
            return Self::half_about(axis, 2.0 / dot(axis, axis));
        }
        let axis = cross(from, to) * f32x4::splat(by);
        let [x, y, z, _] = axis.to_array();
        let part = f32x4::splat(1.0 / (1.0 + cosine)) * axis;
        Self([
            f32x4::splat(x) * part + f32x4::from_array([cosine, z, -y, 0.0]),
            f32x4::splat(y) * part + f32x4::from_array([-z, cosine, x, 0.0]),
            f32x4::splat(z) * part + f32x4::from_array([y, -x, cosine, 0.0]),
        ])
    }

    /// Half a turn about an axis, `by` two over its length squared.
    fn half_about(axis: f32x4, by: f32) -> Self {
        let [x, y, z, _] = axis.to_array();
        let part = f32x4::splat(by) * axis;
        let [i, j, k] = Self::NONE.0;
        Self([f32x4::splat(x) * part - i, f32x4::splat(y) * part - j, f32x4::splat(z) * part - k])
    }

    /// Where it brings `v`.
    #[inline(always)]
    pub fn of(&self, v: f32x4) -> f32x4 {
        let Self([i, j, k]) = *self;
        simd_swizzle!(v, [0, 0, 0, 0]) * i + simd_swizzle!(v, [1, 1, 1, 1]) * j + simd_swizzle!(v, [2, 2, 2, 2]) * k
    }

    /// This and then `next`.
    pub fn then(&self, next: &Self) -> Self {
        Self(self.0.map(|row| next.of(row)))
    }

    /// What undoes it.
    pub fn back(&self) -> Self {
        let Self([i, j, k]) = *self;
        let (low, high) = i.interleave(k);
        let (middle_low, middle_high) = j.interleave(f32x4::splat(0.0));
        let (first, second) = low.interleave(middle_low);
        Self([first, second, high.interleave(middle_high).0])
    }

    /// Into a matrix, whose place stays.
    #[inline(always)]
    pub fn write(&self, to: &mut Matrix) {
        for (row, to) in self.0.iter().zip(&mut to.0) {
            row.copy_to_slice(to);
        }
    }
}

impl Rigid {
    pub const NONE: Self = Self { turn: Turn::NONE, place: f32x4::from_array([0.0, 0.0, 0.0, 1.0]) };

    #[inline(always)]
    pub fn of(Matrix([i, j, k, place]): &Matrix) -> Self {
        let row = |row: &[f32; 4]| f32x4::from_slice(row);
        Self { turn: Turn([row(i), row(j), row(k)]), place: row(place) }
    }

    #[inline(always)]
    pub fn write(&self, to: &mut Matrix) {
        self.turn.write(to);
        self.place.copy_to_slice(&mut to.0[3]);
    }

    pub fn matrix(&self) -> Matrix {
        let mut matrix = Matrix::IDENTITY;
        self.write(&mut matrix);
        matrix
    }

    /// This and then `next`.
    pub fn then(&self, next: &Self) -> Self {
        Self { turn: self.turn.then(&next.turn), place: next.turn.of(self.place) + next.place }
    }

    /// This as `base` sees it: this and then what undoes `base`.
    pub fn against(&self, base: &Self) -> Self {
        let back = base.turn.back();
        Self { turn: self.turn.then(&back), place: back.of(self.place - base.place) + Self::NONE.place }
    }
}

/// Whether every number of it is one.
#[cfg(test)]
pub(super) fn finite(matrix: &Matrix) -> bool {
    matrix.0.as_flattened().iter().all(|value| value.is_finite())
}
