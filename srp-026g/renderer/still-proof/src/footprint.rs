// SPDX-License-Identifier: GPL-3.0-or-later
//! What a surface can look like at a pixel. The card is free in how it filters, so each number is a range: of all
//! texels that any filter could take.

use scene::Map;
use scene::ids::{Column, MaterialId, TextureId};
use shaders::shared::words;
use shaders::surface::{Form, Mask, Slot, SurfaceRow};

use game_files::texture::Encoding;

use crate::texels::{Past, Range, Texels};
use crate::triangles::{Normals, Triangle};
use crate::vector::{Vector, angle};

/// A pixel on a triangle, as the shares that its three corners have: at the pixel's middle, and one pixel to the left
/// and right, up and down of it. `None` where the triangle's plane is not ahead of the eye.
pub struct Footprint {
    pub middle: Option<Vector>,
    pub around: [Option<Vector>; 4],
}

/// Whether the surface is there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holes {
    /// It is.
    None,
    /// It is not.
    One,
    /// That is left to the card's filter.
    Perhaps,
}

/// How far the next pixel's place in a texture is, which chooses the mips.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Steps {
    AsFar,
    /// It was taken from something else beside the surface, so it can be of any length.
    OfAnother,
}

/// A texture's place: how much it is scaled, turned and moved from the surface's UV.
type Turned = [f64; 4];

const AS_IT_IS: Turned = [1.0, 0.0, 0.0, 0.0];

/// How far a card's filter and its 8 bits of a texture's number may go past the texels.
const FILTER: f64 = 1.0 / 255.0;

pub struct Surfaces {
    pub textures: Column<TextureId, Texels>,
}

impl Surfaces {
    pub fn holes(
        &self,
        map: &Map,
        triangle: &Triangle,
        footprint: impl FnOnce() -> Footprint,
    ) -> Holes {
        let form = map.materials().keys[triangle.material].form;
        if matches!(form, Form::Whole | Form::TwoLayers) {
            return Holes::None;
        }
        let row = &map.materials().numbers[triangle.material];
        let between = || -> Option<([f64; 2], f64)> {
            let at = At::new(map, triangle, &footprint())?;
            let texel = self.look(map, triangle.material, Slot::Base, &at, AS_IT_IS)?;
            let alpha = texel.of(3);
            let cut = f64::from(row.alpha_cut);
            let weight = || self.weight(map, triangle.material, row, &at, alpha);
            Some(match form {
                Form::Whole | Form::TwoLayers => unreachable!("asked above"),
                Form::Cut | Form::TwoLayersCut => (alpha, cut),
                Form::Torn => (weight()?, 0.4),
                Form::TornAndCut => {
                    let weight = weight()?;
                    ([weight[0] * alpha[0], weight[1] * alpha[1]], cut)
                }
                Form::TwoLayersCutByWeight => {
                    let weight = weight()?;
                    let both = |alpha: f64, weight: f64| 1.0 + weight * (alpha - 1.0);
                    ([both(alpha[0], weight[1]), both(alpha[1], weight[0])], cut)
                }
            })
        };
        match between() {
            Some(([least, _], cut)) if least >= cut + FILTER => Holes::None,
            Some(([_, most], cut)) if most < cut - FILTER => Holes::One,
            _ => Holes::Perhaps,
        }
    }

    /// Of the first layer over the second.
    fn weight(
        &self,
        map: &Map,
        material: MaterialId,
        row: &SurfaceRow,
        at: &At,
        alpha: [f64; 2],
    ) -> Option<[f64; 2]> {
        let mask = match row.mask {
            Mask::Alpha => alpha,
            Mask::Tiled => {
                let place = words(&row.mask_place);
                let place = std::array::from_fn(|i| f64::from(f32::from_bits(place[i])));
                self.look(map, material, Slot::Mask, at, place)?.of(0)
            }
        };
        let (falloff, strength) = (
            f64::from(row.weight_falloff),
            f64::from(row.weight_strength),
        );
        let of = |vertex: f64, mask: f64| {
            if vertex <= 0.0 {
                return 0.0;
            }
            let power = (1.0 - mask) * (1.0 - mask) * falloff;
            (vertex.powf(power) * strength).clamp(0.0, 1.0)
        };
        let ends = at
            .vertex_alpha
            .map(|vertex| mask.map(|mask| of(vertex, mask)));
        Some(both_ends(ends.into_iter().flatten()))
    }

    /// What the texture of a slot has where a card looks. White without one, which only the base may lack.
    fn look(
        &self,
        map: &Map,
        material: MaterialId,
        slot: Slot,
        at: &At,
        [x, y, right, down]: Turned,
    ) -> Option<Range> {
        let textures = &map.materials().textures[material];
        let Some(texture) = textures[slot] else {
            return Some(Range::only([1.0; 4]));
        };
        let turn = |[u, v]: [f64; 2]| [u * x - v * y + right, u * y + v * x + down];
        let around = at.uv.map(turn);
        filtered(&self.textures[texture], around, Past::Again, Steps::AsFar)
    }

    /// Between what the albedo lies at this pixel, in steps of its 8 bits. `None`: that would say nothing.
    pub fn albedo(
        &self,
        map: &Map,
        triangle: &Triangle,
        footprint: &Footprint,
    ) -> Option<[[f64; 2]; 3]> {
        let at = At::new(map, triangle, footprint)?;
        let of = map.materials();
        let row = &of.numbers[triangle.material];
        let linear = |slot: Slot, at: &At, turned: Turned| -> Option<[[f64; 2]; 3]> {
            let range = self.look(map, triangle.material, slot, at, turned)?;
            let texture = of.textures[triangle.material][slot];
            let encoding = texture.map_or(Encoding::Linear, |id| self.textures[id].encoding);
            Some(std::array::from_fn(|i| {
                range.of(i).map(|x| match encoding {
                    Encoding::Linear => x,
                    Encoding::Srgb => linear_from_srgb(x),
                })
            }))
        };
        let base = row.base.shares().map(f64::from);
        let mut colour = linear(Slot::Base, &at, AS_IT_IS)?;
        for (colour, base) in colour.iter_mut().zip(base) {
            *colour = colour.map(|x| x * base);
        }
        let form = of.keys[triangle.material].form;
        if matches!(
            form,
            Form::TwoLayers | Form::TwoLayersCut | Form::TwoLayersCutByWeight
        ) {
            let tile = f64::from(row.second_tile);
            let second = linear(Slot::SecondBase, &at, [tile, 0.0, 0.0, 0.0])?;
            for (colour, second) in colour.iter_mut().zip(second) {
                *colour = both_ends(colour.iter().chain(&second).copied());
            }
        }
        Some(colour.map(|ends| ends.map(|x| (encoded(x) * 255.0).clamp(0.0, 255.0))))
    }

    /// The direction that the surface has in the world, and by how many degrees a card's may differ. `None` where more
    /// than the author's vertices and one normal map make it.
    pub fn normal(
        &self,
        map: &Map,
        normals: &Normals<'_>,
        triangle: &Triangle,
        footprint: &Footprint,
        turned: bool,
    ) -> Option<(Vector, f64)> {
        let of = map.materials();
        let textures = &of.textures[triangle.material];
        let one_layer = matches!(
            of.keys[triangle.material].form,
            Form::Whole | Form::Cut | Form::Torn | Form::TornAndCut
        );
        if !one_layer || textures[Slot::DetailNormal].is_some() {
            return None;
        }
        let shares = footprint.middle?;
        let axis = |which: usize| -> Vector {
            let of = triangle
                .vertices
                .map(|vertex| normals.of(triangle.still, vertex, which));
            std::array::from_fn(|i| (0..3).map(|corner| shares[corner] * of[corner][i]).sum())
        };
        let (mut normal, tangent, binormal) = (axis(0), axis(1), axis(2));
        if turned {
            normal = normal.map(|x| -x);
        }
        // What the target's halves and an interpolation in 32 bits round away.
        const ROUNDED: f64 = 0.2;
        if textures[Slot::Normal].is_none() {
            return Some((normal, ROUNDED));
        }
        let at = At::new(map, triangle, footprint)?;
        let range = self.look(map, triangle.material, Slot::Normal, &at, AS_IT_IS)?;
        let (middle, widest) = bumped([tangent, binormal, normal], [1.0; 3], &range);
        Some((middle, widest + ROUNDED))
    }
}

/// What a triangle's vertices give a pixel.
struct At {
    /// One pixel to each side, in the order of [`Footprint::around`].
    uv: [[f64; 2]; 4],
    vertex_alpha: [f64; 2],
}

impl At {
    fn new(map: &Map, triangle: &Triangle, footprint: &Footprint) -> Option<Self> {
        let geometry = map.geometry();
        let uvs = triangle.vertices.map(|vertex| {
            let rest = &geometry.rest[vertex as usize];
            [12, 14].map(|at| half(u16::from_le_bytes([rest[at], rest[at + 1]])))
        });
        let alphas = triangle.vertices.map(|vertex| {
            let colour = geometry.colours.get(vertex as usize);
            colour.map_or(1.0, |colour| f64::from(colour[3]) / 255.0)
        });
        let mix = |of: Vector, shares: Vector| -> f64 { (0..3).map(|i| of[i] * shares[i]).sum() };
        let [one, two, three, four] = footprint.around;
        let around = [one?, two?, three?, four?];
        let (least, most) = alphas
            .iter()
            .fold((1.0_f64, 0.0_f64), |(a, b), x| (a.min(*x), b.max(*x)));
        let [first, last] = both_ends(around.into_iter().map(|shares| mix(alphas, shares)));
        let slack = (last - first) / 16.0;
        let middle = mix(alphas, footprint.middle?);
        Some(Self {
            uv: around.map(|shares| [0, 1].map(|i| mix(uvs.map(|uv| uv[i]), shares))),
            vertex_alpha: [middle - slack, middle + slack].map(|x| x.clamp(least, most)),
        })
    }
}

/// The direction in the middle of all that a normal map's texels in `range` stand for, over the axes of its x, y and z,
/// and by how many degrees another of them differs at most.
pub fn bumped(axes: [Vector; 3], scale: Vector, range: &Range) -> (Vector, f64) {
    // x lies in alpha, and y in green pointing down.
    let [x, y] = [range.of(3), range.of(1)]
        .map(|[least, most]| [least - FILTER, most + FILTER].map(|x| x * 2.0 - 1.0));
    let of = |right: f64, down: f64| -> Vector {
        let (x, y) = (x[0] + (x[1] - x[0]) * right, -(y[0] + (y[1] - y[0]) * down));
        let own = [x, y, (1.0 - x * x - y * y).max(0.0).sqrt()];
        std::array::from_fn(|i| {
            (0..3)
                .map(|axis| axes[axis][i] * own[axis] * scale[axis])
                .sum()
        })
    };
    let middle = of(0.5, 0.5);
    // The farthest direction lies on the range's border, and not always at a corner.
    const STEPS: u32 = 16;
    let border = (0..=STEPS).flat_map(|step| {
        let along = f64::from(step) / f64::from(STEPS);
        [(along, 0.0), (along, 1.0), (0.0, along), (1.0, along)]
    });
    let widest = (border.map(|(right, down)| angle(middle, of(right, down)))).fold(0.0, f64::max);
    (middle, widest)
}

/// Of all texels that any filter could take for a pixel. `around` are the places in the texture one pixel to each side, in
/// the order of [`Footprint::around`].
pub fn filtered(
    texture: &Texels,
    around: [[f64; 2]; 4],
    past: Past,
    steps: Steps,
) -> Option<Range> {
    let along = |i: usize| around.map(|uv| uv[i]).into_iter();
    let (u, v) = (both_ends(along(0)), both_ends(along(1)));
    // How many texels a step of a pixel is long along the shorter and the longer axis of the pixel's place.
    let sides = [texture.mips[0].width, texture.mips[0].height].map(f64::from);
    let [one, two, three, four] = around;
    let step = |i: usize| {
        [
            (two[i] + four[i] - one[i] - three[i]) / 4.0 * sides[i],
            (three[i] + four[i] - one[i] - two[i]) / 4.0 * sides[i],
        ]
    };
    let ([a, b], [c, d]) = (step(0), step(1));
    let (squares, whole) = (a * a + b * b + c * c + d * d, (a * d - b * c).abs());
    let root = (squares * squares - 4.0 * whole * whole).max(0.0).sqrt();
    let longer = ((squares + root) / 2.0).sqrt();
    let shorter = if longer > 0.0 { whole / longer } else { 0.0 };
    // The filter's own steps between them, and that each two by two pixels have one step, differ by less than half
    // a mip.
    let last = texture.mips.len() as u32 - 1;
    let mip = |texels: f64| (texels.max(1.0).log2()).clamp(0.0, f64::from(last));
    let mips = match steps {
        Steps::AsFar => {
            let first = (mip(shorter) - 0.5).max(0.0).floor() as u32;
            first..=((mip(longer) + 0.5).ceil() as u32).min(last)
        }
        Steps::OfAnother => 0..=last,
    };
    texture.range([[u[0], v[0]], [u[1], v[1]]], past, mips)
}

pub fn both_ends(numbers: impl Iterator<Item = f64>) -> [f64; 2] {
    numbers.fold([f64::INFINITY, f64::NEG_INFINITY], |[a, b], x| {
        [a.min(x), b.max(x)]
    })
}

/// A 16-bit float.
pub fn half(bits: u16) -> f64 {
    let sign = if bits >> 15 == 0 { 1.0 } else { -1.0 };
    let (power, part) = (i32::from(bits >> 10 & 31), f64::from(bits & 1023) / 1024.0);
    sign * match power {
        0 => part * 2.0_f64.powi(-14),
        31 => f64::NAN,
        _ => (1.0 + part) * 2.0_f64.powi(power - 15),
    }
}

pub fn linear_from_srgb(x: f64) -> f64 {
    if x <= 0.04045 {
        x / 12.92
    } else {
        ((x + 0.055) / 1.055).powf(2.4)
    }
}

/// The game's own way for a screen, without the straight part near black.
pub fn encoded(linear: f64) -> f64 {
    1.055 * linear.powf(1.0 / 2.4) - 0.055
}
