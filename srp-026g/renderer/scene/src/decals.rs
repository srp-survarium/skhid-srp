// SPDX-License-Identifier: GPL-3.0-or-later
//! What the map paints onto its still models before they are lit, and the numbers and textures it paints with. The numbers
//! are those that the effect `decals_default` makes of a material's stage `decals` (0x1E3070).

use game_files::TextureName;
use game_files::material::{Decal, DecalAmount};
use shaders::decal::{BySlot, DecalRow, Lies, LookRow, NormalBy, Slot};

use crate::ids::{Column, DecalId, LookId, TextureId};
use crate::material::{NoLight, light_of};
use crate::space::WorldBoxes;

/// Those that lie on still models. Both columns and the boxes are of the same ones.
///
/// A later one is painted over an earlier one: they are sorted by their priority, and where that is equal they are in the
/// project's order. The game sorts them anew where the list changes, and not stably (0x179650), so there the order of
/// equal ones is any.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Decals {
    pub boxes: WorldBoxes<DecalId>,
    /// As they lie on the card.
    pub rows: Column<DecalId, DecalRow>,
    pub looks: Column<DecalId, LookId>,
}

/// The materials of the decals. Both columns are of the same ones.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Looks {
    /// As they lie on the card.
    pub numbers: Column<LookId, LookRow>,
    /// A slot without one has its [neutral texture](Slot::neutral).
    pub textures: Column<LookId, BySlot<Option<TextureId>>>,
}

pub fn numbers(decal: &Decal<'_>) -> Result<LookRow, NoLight> {
    Ok(LookRow {
        base: light_of(decal.base.colour)?,
        alpha: decal.base.colour.0[3],
        // Without a normal map the program multiplies nothing.
        normal_scale: (decal.normal.as_ref()).map_or([1.0; 3], |_| decal.normal_multiplier),
        colour_alpha: decal.alpha,
        fresnel: factor(&decal.fresnel),
        roughness: factor(&decal.smoothness),
        params_alpha: factor(&decal.specular),
        lies: if decal.on_the_geometry {
            Lies::OnTheSurface
        } else {
            Lies::Flat
        },
        normal_by: match decal.normal_mask {
            Some(_) => NormalBy::Mask,
            None => NormalBy::Alpha,
        },
        unused: Default::default(),
        unused_too: Default::default(),
        unused_as_well: Default::default(),
    })
}

/// The texture alone says it, or the number alone.
fn factor(amount: &DecalAmount<'_>) -> f32 {
    match amount {
        DecalAmount::Same(number) => *number,
        DecalAmount::Mapped(_) => 1.0,
    }
}

/// The files that the slots ask for.
pub fn textures<'decal, 'bytes>(
    decal: &'decal Decal<'bytes>,
) -> BySlot<Option<&'decal TextureName<'bytes>>> {
    let map = |amount: &'decal DecalAmount<'bytes>| match amount {
        DecalAmount::Same(_) => None,
        DecalAmount::Mapped(texture) => Some(texture),
    };
    BySlot::new(|slot| match slot {
        Slot::Base => decal.base.texture.as_ref(),
        Slot::Normal => decal.normal.as_ref(),
        Slot::NormalMask => decal.normal_mask.as_ref(),
        Slot::Roughness => map(&decal.smoothness),
        Slot::Fresnel => map(&decal.fresnel),
        Slot::ParamsMask => map(&decal.specular),
    })
}
