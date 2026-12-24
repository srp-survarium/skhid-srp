// SPDX-License-Identifier: GPL-3.0-or-later
//! The textures of a surface.

use std::ops::{Index, IndexMut};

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

    /// What lies in it where a surface has no such texture. Together with the numbers of such a surface's row the
    /// program computes what the game's program without the texture does.
    pub fn neutral(self) -> Neutral {
        match self {
            Self::Base | Self::Emission | Self::SecondBase => Neutral::White,
            // x and y are 0 and z is 1.
            Self::Normal | Self::DetailNormal | Self::SecondNormal => Neutral::Half,
            Self::Roughness | Self::Fresnel | Self::Specular | Self::Translucency | Self::Mask => {
                Neutral::Black
            }
        }
    }
}

/// One thing for each slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BySlot<T>([T; Slot::ALL.len()]);

impl<T> BySlot<T> {
    pub fn new(of: impl FnMut(Slot) -> T) -> Self {
        Self(Slot::ALL.map(of))
    }

    /// In the order of the slots, which is that of their bindings.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = (Slot, &T)> {
        Slot::ALL.into_iter().zip(&self.0)
    }
}

impl<T> Index<Slot> for BySlot<T> {
    type Output = T;

    fn index(&self, slot: Slot) -> &T {
        &self.0[slot as usize]
    }
}

impl<T> IndexMut<Slot> for BySlot<T> {
    fn index_mut(&mut self, slot: Slot) -> &mut T {
        &mut self.0[slot as usize]
    }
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
