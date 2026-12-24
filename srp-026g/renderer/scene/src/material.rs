// SPDX-License-Identifier: GPL-3.0-or-later
//! What a solid surface looks like: the key, the numbers and the textures that `shaders` draws one with, made of a
//! material's stage `g_stage` (shaders.md, 3.6). The numbers are those that the effect's compile function makes
//! (0x1DDD50).
//!
//! Each of [`key`], [`numbers`], [`textures`] and [`undrawn`] has an answer for every [`Surface`], but for a colour that
//! is no light.

use game_files::TextureName;
pub use game_files::material::Casts;
use game_files::material::{self as file, Amount, Flicker, Layers, Mapped, Surface, Weight, Wind};
use game_files::space::{Authored, Hertz};
use shaders::surface::{
    BySlot, Form, FromRange, LinearRgb, Mask, Radians, Sides, Slot, SurfaceKey, SurfaceRow, Turned,
};
use thiserror::Error;

use crate::ids::{Column, MaterialId, TextureId};
use crate::{Part, TooMany};

/// The materials of a map's solid surfaces. All columns are of the same ones.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Materials {
    pub keys: Column<MaterialId, SurfaceKey>,
    /// As they lie on the card.
    pub numbers: Column<MaterialId, SurfaceRow>,
    /// A slot without one has its [neutral texture](Slot::neutral).
    pub textures: Column<MaterialId, BySlot<Option<TextureId>>>,
    pub casts: Column<MaterialId, Casts>,
}

const _: () = assert!(size_of::<BySlot<Option<TextureId>>>() == 44);

impl Materials {
    pub(crate) fn push(
        &mut self,
        key: SurfaceKey,
        numbers: SurfaceRow,
        textures: BySlot<Option<TextureId>>,
        casts: Casts,
    ) -> Result<MaterialId, TooMany> {
        self.keys.push(key)?;
        self.numbers.push(numbers)?;
        self.textures.push(textures)?;
        self.casts.push(casts)
    }
}

pub fn key(surface: &Surface<'_>) -> SurfaceKey {
    let form = match (&surface.layers, surface.cut.below) {
        (Layers::One, None) => Form::Whole,
        (Layers::One, Some(_)) => Form::Cut,
        (Layers::Two(_), None) => Form::TwoLayers,
        (Layers::Two(_), Some(below)) if below.of_both_layers => Form::TwoLayersCutByWeight,
        (Layers::Two(_), Some(_)) => Form::TwoLayersCut,
        (Layers::Torn(_), None) => Form::Torn,
        (Layers::Torn(_), Some(_)) => Form::TornAndCut,
    };
    let sides = match surface.sides {
        file::Sides::One => Sides::One,
        file::Sides::Two => Sides::Two,
    };
    SurfaceKey { form, sides }
}

/// A colour with a share of light that is negative or no finite number.
#[derive(Clone, Copy, Debug, PartialEq, Error)]
#[error("a colour whose light is {0:?}, which is none")]
pub struct NoLight(pub [f32; 3]);

pub(crate) fn light(shares: [f32; 3]) -> Result<LinearRgb, NoLight> {
    LinearRgb::new(shares).ok_or(NoLight(shares))
}

/// The game raises what the author saw to 2.2 (0x1BFCB0).
pub(crate) fn light_of(Authored([red, green, blue, _]): Authored) -> Result<LinearRgb, NoLight> {
    // Of a number less than 0 the power is no number.
    light([red, green, blue].map(|share| f64::from(share).powf(2.2) as f32))
}

pub fn numbers(surface: &Surface<'_>) -> Result<SurfaceRow, NoLight> {
    let (colour, multiplier) = &surface.specular;
    let (second_tile, second_normal) = match &surface.layers {
        Layers::Two(second) => (second.tile, if second.normal.is_some() { 1.0 } else { 0.0 }),
        Layers::One | Layers::Torn(_) => (1.0, 0.0),
    };
    // Without a weight the first layer covers all, and the numbers of one are not read.
    let weight = weight(surface);
    let tiled = weight.and_then(|weight| weight.mask.as_ref());
    let (emission, flicker) = match &surface.emission {
        None => (LinearRgb::BLACK, None),
        Some(emission) => {
            let colour = light_of(emission.paint.colour)?.shares();
            (
                light(colour.map(|share| share * emission.multiplier))?,
                emission.flicker,
            )
        }
    };
    let Flicker {
        frequency: Hertz(flicker_hertz),
        intensity: flicker_intensity,
    } = flicker.unwrap_or(Flicker {
        frequency: Hertz(0.0),
        intensity: 1.0,
    });
    let detail = details(surface);
    Ok(SurfaceRow {
        base: light_of(surface.base.colour)?,
        alpha_cut: surface.cut.below.map_or(0.0, |below| below.alpha),
        emission,
        flicker_hertz,
        roughness: range(&surface.roughness, |x| x.0),
        fresnel: range(&surface.fresnel, |x| x.0),
        specular: (surface.specular_map.as_ref()).map_or(FromRange::same(1.0), |map| {
            FromRange::between(map.from, map.to)
        }),
        specular_scale: light_of(*colour)?.shares()[0] * multiplier[0],
        flicker_intensity,
        detail_scale: detail.map_or(0.0, |detail| detail.scale),
        detail_tile: detail.map_or(1.0, |detail| detail.tile),
        second_tile,
        second_normal,
        weight_falloff: weight.map_or(1.0, |weight| weight.falloff),
        weight_strength: weight.map_or(1.0, |weight| weight.strength),
        mask: tiled.map_or(Mask::Alpha, |_| Mask::Tiled),
        unused: Default::default(),
        mask_place: tiled.map_or(Turned::new(1.0, Radians(0.0)), |mask| {
            Turned::new(mask.scale, Radians(f64::from(mask.turn.0).to_radians()))
        }),
    })
}

fn range<T: Copy>(amount: &Amount<'_, T>, number: impl Fn(T) -> f32) -> FromRange {
    match amount {
        Amount::Same(same) => FromRange::same(number(*same)),
        Amount::Mapped(map) => FromRange::between(number(map.from), number(map.to)),
    }
}

fn weight<'surface, 'bytes>(
    surface: &'surface Surface<'bytes>,
) -> Option<&'surface Weight<'bytes>> {
    match &surface.layers {
        Layers::One => None,
        Layers::Two(second) => Some(&second.weight),
        Layers::Torn(weight) => Some(weight),
    }
}

/// The program adds them to the normal map's normal: without that map there are none (`gbuffer_pass.ps`).
fn details<'surface, 'bytes>(
    surface: &'surface Surface<'bytes>,
) -> Option<&'surface file::DetailNormal<'bytes>> {
    (surface.detail_normal.as_ref()).filter(|_| surface.normal.is_some())
}

/// The files that the slots ask for. One that changes nothing is not asked for.
pub fn textures<'surface, 'bytes>(
    surface: &'surface Surface<'bytes>,
) -> BySlot<Option<&'surface TextureName<'bytes>>> {
    let second = match &surface.layers {
        Layers::Two(second) => Some(second),
        Layers::One | Layers::Torn(_) => None,
    };
    BySlot::new(|slot| match slot {
        Slot::Base => surface.base.texture.as_ref(),
        Slot::Normal => surface.normal.as_ref(),
        Slot::Roughness => map_of(&surface.roughness),
        Slot::Fresnel => map_of(&surface.fresnel),
        Slot::Specular => surface.specular_map.as_ref().and_then(needed),
        Slot::DetailNormal => details(surface).map(|detail| &detail.texture),
        Slot::Translucency => surface.translucency.as_ref(),
        Slot::Emission => {
            (surface.emission.as_ref()).and_then(|emission| emission.paint.texture.as_ref())
        }
        Slot::SecondBase => second.map(|second| &second.base),
        Slot::SecondNormal => second.and_then(|second| second.normal.as_ref()),
        Slot::Mask => {
            (weight(surface).and_then(|weight| weight.mask.as_ref())).map(|mask| &mask.texture)
        }
    })
}

fn map_of<'surface, 'bytes, T: PartialEq>(
    amount: &'surface Amount<'bytes, T>,
) -> Option<&'surface TextureName<'bytes>> {
    match amount {
        Amount::Same(_) => None,
        Amount::Mapped(map) => needed(map),
    }
}

/// The program computes `from + (to - from) * texture`, so a range of nothing is one number and needs no texture.
fn needed<'surface, 'bytes, T: PartialEq>(
    map: &'surface Mapped<'bytes, T>,
) -> Option<&'surface TextureName<'bytes>> {
    (map.from != map.to).then_some(&map.texture)
}

/// What a surface asks for and `shaders` has no program for. It is drawn without it.
pub fn undrawn(surface: &Surface<'_>) -> impl Iterator<Item = Part> {
    // Without `..`, so that a new thing of a material cannot be forgotten here.
    let Surface {
        sides: _,
        base: _,
        tint,
        cut,
        layers: _,
        roughness: _,
        fresnel: _,
        specular: _,
        specular_map: _,
        normal: _,
        detail_normal: _,
        detail_colour,
        translucency: _,
        emission: _,
        rim,
        drift,
        relief,
        wind,
        skin,
        blended_over,
        waves,
        sequence,
        displacement,
    } = surface;
    [
        (tint.is_some(), Part::Tint),
        (cut.pattern.is_some(), Part::Pattern),
        (detail_colour.is_some(), Part::DetailColour),
        (rim.is_some(), Part::Rim),
        (drift.is_some(), Part::Drift),
        (relief.is_some(), Part::Relief),
        (blended_over.is_some(), Part::BlendedOver),
        (waves.is_some(), Part::Waves),
        (sequence.is_some(), Part::Sequence),
        (displacement.is_some(), Part::Displacement),
        (*wind != Wind::Still, Part::Wind),
        (skin.is_some(), Part::Skin),
    ]
    .into_iter()
    .filter_map(|(asked, what)| asked.then_some(what))
}
