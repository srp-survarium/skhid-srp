// SPDX-License-Identifier: GPL-3.0-or-later
//! The textures of a surface.

use game_files::TextureName;
use game_files::material::{Amount, Layers, Surface, Weight};

/// A place for a texture in the material's group.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Slot {
    Base,
    Normal,
    Roughness,
    Fresnel,
    Specular,
    DetailNormal,
    Translucency,
    Emission,
    SecondBase,
    SecondNormal,
    Mask,
}

impl Slot {
    pub const ALL: [Self; 11] = [
        Self::Base,
        Self::Normal,
        Self::Roughness,
        Self::Fresnel,
        Self::Specular,
        Self::DetailNormal,
        Self::Translucency,
        Self::Emission,
        Self::SecondBase,
        Self::SecondNormal,
        Self::Mask,
    ];

    /// In WGSL.
    pub fn name(self) -> &'static str {
        match self {
            Self::Base => "t_base",
            Self::Normal => "t_normal",
            Self::Roughness => "t_roughness",
            Self::Fresnel => "t_fresnel",
            Self::Specular => "t_specular",
            Self::DetailNormal => "t_detail_normal",
            Self::Translucency => "t_translucency",
            Self::Emission => "t_emission",
            Self::SecondBase => "t_second_base",
            Self::SecondNormal => "t_second_normal",
            Self::Mask => "t_mask",
        }
    }
}

/// What lies in a slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Reads<'surface, 'bytes> {
    File(&'surface TextureName<'bytes>),
    /// The surface has no such texture.
    Neutral(Neutral),
}

/// A texture of one texel. As `rgba16float` it holds each of the three exactly; 8 bits have no 0.5.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Neutral {
    Black,
    Half,
    White,
}

impl Neutral {
    pub const ALL: [Self; 3] = [Self::Black, Self::Half, Self::White];

    pub fn texel(self) -> [f32; 4] {
        [match self {
            Self::Black => 0.0,
            Self::Half => 0.5,
            Self::White => 1.0,
        }; 4]
    }
}

/// By [`Slot`]'s numbers.
pub fn textures<'surface, 'bytes>(
    surface: &'surface Surface<'bytes>,
) -> [Reads<'surface, 'bytes>; Slot::ALL.len()] {
    let mapped = |texture| (texture, Neutral::Black);
    let second = match &surface.layers {
        Layers::Two(second) => Some(second),
        Layers::One | Layers::Torn(_) => None,
    };
    let weight: Option<&Weight<'_>> = match &surface.layers {
        Layers::One => None,
        Layers::Two(second) => Some(&second.weight),
        Layers::Torn(weight) => Some(weight),
    };
    Slot::ALL.map(|slot| {
        let (file, neutral) = match slot {
            Slot::Base => (surface.base.texture.as_ref(), Neutral::White),
            // x and y are 0 and z is 1.
            Slot::Normal => (surface.normal.as_ref(), Neutral::Half),
            Slot::Roughness => mapped(file_of(&surface.roughness)),
            Slot::Fresnel => mapped(file_of(&surface.fresnel)),
            Slot::Specular => mapped(surface.specular_map.as_ref().map(|map| &map.texture)),
            Slot::DetailNormal => (
                surface.detail_normal.as_ref().map(|detail| &detail.texture),
                Neutral::Half,
            ),
            Slot::Translucency => (surface.translucency.as_ref(), Neutral::Black),
            Slot::Emission => (
                (surface.emission.as_ref()).and_then(|emission| emission.paint.texture.as_ref()),
                Neutral::White,
            ),
            Slot::SecondBase => (second.map(|second| &second.base), Neutral::White),
            Slot::SecondNormal => (
                second.and_then(|second| second.normal.as_ref()),
                Neutral::Half,
            ),
            Slot::Mask => (
                (weight.and_then(|weight| weight.mask.as_ref())).map(|mask| &mask.texture),
                Neutral::Black,
            ),
        };
        file.map_or(Reads::Neutral(neutral), Reads::File)
    })
}

fn file_of<'surface, 'bytes, T>(
    amount: &'surface Amount<'bytes, T>,
) -> Option<&'surface TextureName<'bytes>> {
    match amount {
        Amount::Same(_) => None,
        Amount::Mapped(mapped) => Some(&mapped.texture),
    }
}
