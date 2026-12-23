// SPDX-License-Identifier: GPL-3.0-or-later
//! What a solid surface looks like: the numbers and textures of a material's stage `g_stage` (shaders.md, 3.6).
//!
//! Colours are light and textures are ids; else it is what `game_files::Material` says, and its types where they name no
//! file. How a card gets it is not said here.

pub use game_files::material::{
    Bending, Casts, CutBelow, Drift, Flicker, Reflectance, Rim, Roughness, Sides, Wind,
};
use game_files::space::Degrees;

use crate::ids::TextureId;

#[derive(Clone, Debug, PartialEq)]
pub struct Material {
    pub sides: Sides,
    pub casts: Casts,
    pub base: Base,
    pub tint: Option<Tint>,
    pub cut: Cut,
    pub layers: Layers,
    /// From the texture's green.
    pub roughness: Amount<Roughness>,
    /// From the texture's green.
    pub fresnel: Amount<Reflectance>,
    /// Multiplies the specular light: the red of the material's colour, as light, times its multiplier (0x1E00A8).
    pub specular: f32,
    /// Multiplies it too, from the texture's red.
    pub specular_map: Option<Mapped<f32>>,
    pub normal: Option<TextureId>,
    pub detail_normal: Option<DetailNormal>,
    pub detail_colour: Option<DetailColour>,
    /// Its red is the share of light that comes through from behind.
    pub translucency: Option<TextureId>,
    pub emission: Option<Emission>,
    pub rim: Option<Rim>,
    pub drift: Option<Drift>,
    pub relief: Option<Relief>,
    pub wind: Wind,
    pub blended_over: Option<BlendedOver>,
    pub waves: Option<Waves>,
}

/// What of a material asks for a program or a state of its own, and not for another number (shaders.md, 2.2). Every
/// combination is possible.
///
/// The order puts surfaces without holes first: a pass that writes only depth needs none of their textures.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Shape {
    pub has_holes: bool,
    pub two_layers: bool,
    pub has_relief: bool,
    /// The normal laid over by the colour's alpha, or waves.
    pub is_rare: bool,
    pub two_sided: bool,
}

impl Material {
    pub fn shape(&self) -> Shape {
        Shape {
            has_holes: self.cut.below.is_some()
                || self.cut.pattern.is_some()
                || matches!(self.layers, Layers::Torn(_)),
            two_layers: matches!(self.layers, Layers::Two(_)),
            has_relief: self.relief.is_some(),
            is_rare: self.blended_over.is_some() || self.waves.is_some(),
            two_sided: self.sides == Sides::Two,
        }
    }
}

/// Red, green and blue as light, which can be added and multiplied. Each is a finite number and not negative.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light([f32; 3]);

impl Light {
    /// `None`: this is no light.
    pub fn new(shares: [f32; 3]) -> Option<Self> {
        let whole = shares
            .iter()
            .all(|share| share.is_finite() && *share >= 0.0);
        whole.then_some(Self(shares))
    }

    pub fn shares(self) -> [f32; 3] {
        self.0
    }
}

/// The texture, or white, times the numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Base {
    pub texture: Option<TextureId>,
    pub colour: Light,
    pub alpha: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Amount<T> {
    Same(T),
    Mapped(Mapped<T>),
}

/// `from` where the texture is 0, `to` where it is 1. `from` can be the greater.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mapped<T> {
    pub texture: TextureId,
    pub from: T,
    pub to: T,
}

/// A second colour where the mask's red says.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tint {
    pub mask: TextureId,
    pub by: TintBy,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TintBy {
    Colour(Light),
    /// The base colour's hue turned, in half turns (0x1DE474..0x1DE49C).
    Hue(f32),
}

/// What cuts holes. The materials combine the two.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cut {
    /// Nothing is drawn where the base's alpha is less. Some materials have about -21,000 and cut nothing.
    pub below: Option<CutBelow>,
    /// A texture whose alpha is a pattern of holes.
    pub pattern: Option<TextureId>,
}

/// By a weight a vertex. Which number of the vertex that is, [`Colours`](crate::geometry::Colours) says.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Layers {
    One,
    Two(Second),
    /// The surface has a hole where the weight is small.
    Torn(Weight),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Second {
    pub base: TextureId,
    pub normal: Option<TextureId>,
    pub tile: f32,
    pub weight: Weight,
}

/// `saturate(pow(|w|, (1 - mask)² · falloff) · strength)`. Some materials have a strength of about -21,000 or -3.4e7.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weight {
    pub falloff: f32,
    pub strength: f32,
    pub mask: Option<TiledMask>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TiledMask {
    pub texture: TextureId,
    pub scale: f32,
    pub turn: Degrees,
}

/// Added to the normal's x and y, times `(1 - roughness)²`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DetailNormal {
    pub texture: TextureId,
    pub scale: f32,
    pub tile: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DetailColour {
    pub texture: TextureId,
    /// The game reads the texture at (0, 0) on a still surface and at no other place.
    pub tile: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Emission {
    /// `None` is white.
    pub texture: Option<TextureId>,
    /// The colour, as light, times its multiplier.
    pub light: Light,
    pub flicker: Option<Flicker>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Relief {
    pub heights: TextureId,
    pub scale: f32,
}

/// A second pair of textures laid over by the alpha of the vertex's colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlendedOver {
    pub normal: TextureId,
    pub base: TextureId,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Waves {
    pub texture: TextureId,
    pub speed: f32,
    pub intensity: f32,
    pub tile: f32,
}
