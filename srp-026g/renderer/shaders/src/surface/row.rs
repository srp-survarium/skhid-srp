// SPDX-License-Identifier: GPL-3.0-or-later
//! The numbers of a surface.

use crate::shared::{Shared, Unused};
use crate::{choice, shared};

shared! {
    /// One material on the card. What a surface has not is a number that changes nothing, together with the
    /// [neutral texture](super::Slot::neutral) in its slot.
    pub struct SurfaceRow: 112 {
        /// Times the texture.
        pub base: LinearRgb,
        /// Holes are where the texture's alpha is less. Read only in a [`Form`](super::Form) that is cut by alpha.
        pub alpha_cut: f32,
        /// Times the texture and the flicker.
        pub emission: LinearRgb,
        pub flicker_hertz: f32,
        /// Along the texture's green.
        pub roughness: FromRange,
        /// Along the texture's green.
        pub fresnel: FromRange,
        /// Along the texture's red.
        pub specular: FromRange,
        pub specular_scale: f32,
        pub flicker_intensity: f32,
        /// Times the detail normal's x and y.
        pub detail_scale: f32,
        pub detail_tile: f32,
        pub second_tile: f32,
        /// 1 where the second layer has a normal of its own, 0 where the first layer's stays on both.
        pub second_normal: f32,
        pub weight_falloff: f32,
        pub weight_strength: f32,
        pub mask: Mask,
        pub unused: Unused,
        /// Where a uv lies on the texture of [`Mask::Tiled`].
        pub mask_place: Turned,
    }
}

choice! {
    /// What the weight of the first layer is sharpened by.
    pub enum Mask: MASK {
        /// The alpha of the first layer's texture.
        Alpha = ALPHA,
        /// The red of a texture with its own scale and turn.
        Tiled = TILED,
    }
}

/// Red, green and blue as light, which can be added and multiplied. Each is a finite number and not negative.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(transparent)]
pub struct LinearRgb([f32; 3]);

impl LinearRgb {
    pub const BLACK: Self = Self([0.0; 3]);

    /// `None`: this is no light.
    pub fn new(shares: [f32; 3]) -> Option<Self> {
        let whole = (shares.iter()).all(|share| share.is_finite() && *share >= 0.0);
        whole.then_some(Self(shares))
    }

    pub fn shares(self) -> [f32; 3] {
        self.0
    }
}

/// A number that a texture moves: `from` where it is 0, `from + range` where it is 1.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(transparent)]
pub struct FromRange([f32; 2]);

impl FromRange {
    pub fn same(number: f32) -> Self {
        Self([number, 0.0])
    }

    pub fn between(from: f32, to: f32) -> Self {
        Self([from, to - from])
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Radians(pub f64);

/// Where a uv lies on a texture that is turned about the uv's middle, (0.5, 0.5), and then scaled:
/// `(u x - v y, u y + v x) + (z, w)`.
///
/// The game computes that in the shader, one step after another (`psf_rotate_tc`). The four numbers made here, each
/// rounded once, take fewer steps there and end nearer to the place that the author's numbers name (shaders.md, 6.4).
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(transparent)]
pub struct Turned([f32; 4]);

impl Turned {
    pub fn new(scale: f32, Radians(turn): Radians) -> Self {
        let scale = f64::from(scale);
        let (sine, cosine) = turn.sin_cos();
        let (x, y) = (scale * cosine, scale * sine);
        let middle = scale * 0.5;
        Self([x, y, middle - (x - y) * 0.5, middle - (x + y) * 0.5].map(|x| x as f32))
    }
}

macro_rules! wrapped {
    ($($type:ty: $inner:ty),*) => {$(
        impl Shared for $type {
            const WGSL: &'static str = <$inner>::WGSL;
            const ALIGN: usize = <$inner>::ALIGN;

            fn put(&self, words: &mut [u32]) {
                self.0.put(words);
            }
        }
    )*};
}

wrapped!(LinearRgb: [f32; 3], FromRange: [f32; 2], Turned: [f32; 4]);
