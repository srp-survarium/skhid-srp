// SPDX-License-Identifier: GPL-3.0-or-later
//! The numbers of a surface, as the effect's compile function makes them (0x1DDD50).

use game_files::material::{Amount, Flicker, Layers, Reflectance, Roughness, Surface, Weight};
use game_files::space::{Authored, Degrees, Hertz};

use crate::shared::Shared;
use crate::{choice, shared};

shared! {
    /// One material on the card. What a surface has not is a number that changes nothing, together with the texture that
    /// [`textures`](super::textures) names for it.
    pub struct SurfaceRow: 112 {
        /// Times the texture.
        pub base: LinearRgb,
        /// Holes are where the alpha is less. Read only in a [`Form`](super::Form) that is cut by alpha.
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
        pub mask_scale: f32,
        /// Turns the uv about its middle.
        pub mask_turn: SinCos,
        unused: [f32; 2],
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

/// Red, green and blue as light, which can be added and multiplied. None is negative.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(transparent)]
pub struct LinearRgb([f32; 3]);

impl LinearRgb {
    pub const BLACK: Self = Self([0.0; 3]);

    /// The game's (0x1BFCB0), which computes with 24 bits: rounded once here.
    pub fn of(Authored([red, green, blue, _]): Authored) -> Self {
        Self([red, green, blue].map(|x| f64::from(x.max(0.0)).powf(2.2) as f32))
    }

    pub fn rgb(self) -> [f32; 3] {
        self.0
    }

    /// `factor` is not negative.
    fn times(self, factor: f32) -> Self {
        Self(self.0.map(|x| x * factor))
    }
}

/// A number that a texture moves: `from` where it is 0, `from + range` where it is 1.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(transparent)]
pub struct FromRange([f32; 2]);

impl FromRange {
    fn same(number: f32) -> Self {
        Self([number, 0.0])
    }

    fn between(from: f32, to: f32) -> Self {
        Self([from, to - from])
    }

    fn of<T: Copy>(amount: &Amount<'_, T>, number: impl Fn(T) -> f32) -> Self {
        match amount {
            Amount::Same(same) => Self::same(number(*same)),
            Amount::Mapped(mapped) => Self::between(number(mapped.from), number(mapped.to)),
        }
    }

    pub fn from_and_range(self) -> [f32; 2] {
        self.0
    }
}

/// The sine and the cosine of one angle.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(transparent)]
pub struct SinCos([f32; 2]);

impl SinCos {
    /// The angle in the game's steps of 32 bits (0xA2D7E8, 0x9CC970): at a large scale the last bit moves a texture by a
    /// hundredth of a texel.
    fn of(Degrees(degrees): Degrees) -> Self {
        let angle = degrees * (1.0 / 180.0) * std::f32::consts::PI;
        let (sine, cosine) = f64::from(angle).sin_cos();
        Self([sine as f32, cosine as f32])
    }

    pub fn sine_and_cosine(self) -> [f32; 2] {
        self.0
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

wrapped!(LinearRgb: [f32; 3], FromRange: [f32; 2], SinCos: [f32; 2]);

impl SurfaceRow {
    pub fn of(surface: &Surface<'_>) -> Self {
        let (colour, multiplier) = &surface.specular;
        let (second_tile, second_normal) = match &surface.layers {
            Layers::Two(second) => (second.tile, if second.normal.is_some() { 1.0 } else { 0.0 }),
            Layers::One | Layers::Torn(_) => (1.0, 0.0),
        };
        let weight = Numbers::of(match &surface.layers {
            Layers::One => None,
            Layers::Two(second) => Some(&second.weight),
            Layers::Torn(weight) => Some(weight),
        });
        let (emission, flicker) = match &surface.emission {
            None => (LinearRgb::BLACK, None),
            Some(emission) => (
                LinearRgb::of(emission.paint.colour).times(emission.multiplier),
                emission.flicker,
            ),
        };
        let Flicker {
            frequency: Hertz(flicker_hertz),
            intensity: flicker_intensity,
        } = flicker.unwrap_or(Flicker {
            frequency: Hertz(0.0),
            intensity: 1.0,
        });
        // The details are part of the normal map's branch (gbuffer_pass.ps): without that map there are none.
        let detail = (surface.detail_normal.as_ref()).filter(|_| surface.normal.is_some());
        Self {
            base: LinearRgb::of(surface.base.colour),
            alpha_cut: surface.cut.below.map_or(0.0, |below| below.alpha),
            emission,
            flicker_hertz,
            roughness: FromRange::of(&surface.roughness, |Roughness(x)| x),
            fresnel: FromRange::of(&surface.fresnel, |Reflectance(x)| x),
            specular: (surface.specular_map.as_ref()).map_or(FromRange::same(1.0), |map| {
                FromRange::between(map.from, map.to)
            }),
            specular_scale: LinearRgb::of(*colour).rgb()[0] * multiplier[0],
            flicker_intensity,
            detail_scale: detail.map_or(0.0, |detail| detail.scale),
            detail_tile: detail.map_or(1.0, |detail| detail.tile),
            second_tile,
            second_normal,
            weight_falloff: weight.falloff,
            weight_strength: weight.strength,
            mask: weight.mask,
            mask_scale: weight.mask_scale,
            mask_turn: weight.mask_turn,
            unused: [0.0; 2],
        }
    }
}

struct Numbers {
    falloff: f32,
    strength: f32,
    mask: Mask,
    mask_scale: f32,
    mask_turn: SinCos,
}

impl Numbers {
    /// Without a weight the first layer covers all: the numbers are not read.
    fn of(weight: Option<&Weight<'_>>) -> Self {
        let tiled = weight.and_then(|weight| weight.mask.as_ref());
        Self {
            falloff: weight.map_or(1.0, |weight| weight.falloff),
            strength: weight.map_or(1.0, |weight| weight.strength),
            mask: tiled.map_or(Mask::Alpha, |_| Mask::Tiled),
            mask_scale: tiled.map_or(1.0, |mask| mask.scale),
            mask_turn: SinCos::of(tiled.map_or(Degrees(0.0), |mask| mask.turn)),
        }
    }
}
