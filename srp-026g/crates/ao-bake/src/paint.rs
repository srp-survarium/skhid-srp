//! What a face gives back of the light that falls on it: its material's colour as the game's G-buffer programs mix it
//! (`gbuffer_pass.ps`, `terrain_gbuffer_pass.ps`; a detail texture's mean is 1, so it is left out), linear, one a face: its
//! brightness, and its tint beside that.

use std::f32::consts::PI;
use std::sync::LazyLock;

use bytemuck::{Pod, Zeroable};

use crate::bvh::{AlphaMap, Mix, Skin, across};
use crate::math::Vec3;

/// How a texture keeps its colours: the byte after its file's picture (0x3BD25F).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Curve {
    Plain,
    Srgb,
}

impl Curve {
    /// What a program that samples the texture gets of a byte.
    pub fn sampled(self, byte: u8) -> f32 {
        match self {
            Self::Plain => f32::from(byte) / 255.0,
            Self::Srgb => SRGB[usize::from(byte)],
        }
    }

    fn stored(self, sampled: f32) -> u8 {
        let stored = match self {
            Self::Plain => sampled,
            Self::Srgb if sampled <= 0.003_130_8 => sampled * 12.92,
            Self::Srgb => 1.055 * sampled.powf(1.0 / 2.4) - 0.055,
        };
        (stored * 255.0).round() as u8
    }
}

static SRGB: LazyLock<[f32; 256]> = LazyLock::new(|| {
    core::array::from_fn(|byte| {
        let stored = byte as f32 / 255.0;
        if stored <= 0.040_45 {
            stored / 12.92
        } else {
            linear(stored)
        }
    })
});

/// A texture's colours (red, green, blue, alpha) at a small mip level.
pub struct Picture {
    width: usize,
    texels: Vec<[u8; 4]>,
    curve: Curve,
}

impl Picture {
    /// `None` unless `texels` are whole rows of `width`, at least one.
    pub fn new(width: usize, texels: Vec<[u8; 4]>, curve: Curve) -> Option<Self> {
        (width > 0 && !texels.is_empty() && texels.len().is_multiple_of(width)).then_some(Self {
            width,
            texels,
            curve,
        })
    }

    /// The same at most `side` texels long, each the mean light of those it is made of by their opacity.
    pub fn by_opacity(&self, side: usize) -> Self {
        let height = self.texels.len() / self.width;
        let step = self.width.max(height).div_ceil(side);
        let [across, down] = [self.width, height].map(|side| (side / step).max(1));
        let texel = |index: usize| {
            let part = |at: usize, of: usize, whole: usize| at * whole / of..(at + 1) * whole / of;
            let rows = part(index / across, down, height);
            let texels = rows.flat_map(|row| {
                let columns = part(index % across, across, self.width);
                &self.texels[row * self.width..][columns]
            });
            let (mut light, mut opacity, mut count) = ([0.0; 3], 0.0, 0);
            for &[r, g, b, alpha] in texels {
                // What is cut away everywhere has a colour too: a weight next to none.
                let weight = f32::from(alpha).max(1e-3);
                for (light, value) in light.iter_mut().zip([r, g, b]) {
                    *light += weight * self.curve.sampled(value);
                }
                opacity += weight;
                count += 1;
            }
            let [r, g, b] = light.map(|light| self.curve.stored(light / opacity));
            [r, g, b, (opacity / count as f32).round() as u8]
        };
        Self {
            width: across,
            texels: (0..across * down).map(texel).collect(),
            curve: self.curve,
        }
    }

    /// What a program gets at a texture coordinate; the texture repeats.
    fn at(&self, [u, v]: [f32; 2]) -> [f32; 4] {
        let height = self.texels.len() / self.width;
        let texel = |coordinate: f32, side: usize| {
            (((coordinate - coordinate.floor()) * side as f32) as usize).min(side - 1)
        };
        let [r, g, b, alpha] = self.texels[texel(v, height) * self.width + texel(u, self.width)];
        let [r, g, b] = [r, g, b].map(|byte| self.curve.sampled(byte));
        [r, g, b, f32::from(alpha) / 255.0]
    }
}

/// `gamma_correction.h`, convert_to_linear_space
fn linear(encoded: f32) -> f32 {
    ((encoded + 0.055) / 1.055).powf(2.4)
}

/// A colour's brightness.
pub fn brightness([r, g, b]: [f32; 3]) -> f32 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// A material's colour; its textures are numbers of the scene's pictures and maps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Paint {
    Surface {
        /// `solid_color_specular`.
        base: [f32; 3],
        /// None for a material with no diffuse texture.
        diffuse: Option<u32>,
        tint: Option<Tint>,
        second: Option<Second>,
        /// The texture (its red) of the share of the light on one side that is seen on the other: leaves.
        translucency: Option<u32>,
    },
    /// The four layers by the mask's channels, each with how often it repeats.
    Ground {
        mask: u32,
        layers: [(u32, f32); 4],
        detail: Option<Detail>,
    },
}

/// The texture that goes over the whole ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Detail {
    pub picture: u32,
    pub tile: f32,
    pub over: Over,
}

/// `terrain_blend_mode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Over {
    /// 0: half of each.
    Half,
    /// 1: under a half it darkens the layers, over it it lightens them.
    Overlay,
}

impl Over {
    fn of(self, layers: f32, detail: f32) -> f32 {
        match self {
            Self::Half => 0.5 * (layers + detail),
            Self::Overlay if detail < 0.5 => 2.0 * layers * detail,
            Self::Overlay => 1.0 - 2.0 * (1.0 - detail) * (1.0 - layers),
        }
    }
}

/// Another colour where a mask (a map's red) says.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tint {
    pub mask: u32,
    pub by: TintBy,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TintBy {
    /// What the colour is multiplied by.
    Colour([f32; 3]),
    /// `hue_matrix_component_x`, whose parts the matrix's other two rows have in another order.
    Hue([f32; 3]),
}

impl TintBy {
    /// The colour's hue turned by so many half turns (0x1DF03C).
    pub fn hue(half_turns: f32) -> Self {
        let (sine, cosine) = (half_turns * PI).sin_cos();
        let row = Vec3::new(cosine, 1.0 - cosine - sine, 1.0 - cosine + sine);
        Self::Hue((row * (1.0 / row.dot(row).sqrt())).array())
    }

    fn of(self, [r, g, b]: [f32; 3]) -> [f32; 3] {
        match self {
            Self::Colour([x, y, z]) => [r * x, g * y, b * z],
            Self::Hue([x, y, z]) => [
                r * x + g * z + b * y,
                r * y + g * x + b * z,
                r * z + g * y + b * x,
            ],
        }
    }
}

/// The second texture a material's vertices' weights mix in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Second {
    pub picture: u32,
    /// How often it repeats where the first does once.
    pub tile: f32,
    pub mix: Mix,
}

/// The shares of the light that falls on a face's one side which leave it: from that side, and from the other.
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
#[repr(C)]
pub struct Gives {
    pub back: f32,
    pub through: f32,
    /// The red, green and blue of what leaves, for a brightness of 1.
    pub tint: Vec3,
}

impl Gives {
    /// Of a surface of this colour, which lets `passes` of what it gives back through as well.
    fn of(colour: [f32; 3], passes: f32) -> Self {
        let bright = brightness(colour);
        let back = bright.min(1.0);
        let [r, g, b] = colour;
        Self {
            back,
            through: back * passes,
            tint: Vec3::new(r, g, b) * (1.0 / bright.max(f32::MIN_POSITIVE)),
        }
    }
}

impl Paint {
    /// Of a face with these texture coordinates and blend weights at its corners, the mean over what is drawn of it.
    pub fn gives(
        &self,
        pictures: &[Picture],
        maps: &[AlphaMap],
        uv: [[f32; 2]; 3],
        weights: [f32; 3],
        skin: &Skin,
    ) -> Gives {
        /// The places looked at: the middles of this many rows of a face's smaller triangles.
        const ROWS: usize = 6;
        let (mut sum, mut count) = (Gives::default(), 0.0);
        for row in 0..ROWS {
            for place in 0..ROWS - row {
                let [u, v] = [row, place].map(|at| (at as f32 + 1.0 / 3.0) / ROWS as f32);
                if skin.passes(maps, u, v) {
                    continue;
                }
                let at = [0, 1].map(|k| across(uv.map(|corner| corner[k]), u, v));
                let one = self.at(pictures, maps, at, across(weights, u, v));
                sum.back += one.back;
                sum.through += one.through;
                sum.tint = sum.tint + one.tint * one.back;
                count += 1.0;
            }
        }
        // Nothing of a face with a hole at each of the places is likely to be met.
        let scale = 1.0 / f32::max(count, 1.0);
        Gives {
            back: sum.back * scale,
            through: sum.through * scale,
            tint: sum.tint * (1.0 / sum.back.max(f32::MIN_POSITIVE)),
        }
    }

    fn at(&self, pictures: &[Picture], maps: &[AlphaMap], uv: [f32; 2], weight: f32) -> Gives {
        let tiled = |tile: f32| uv.map(|coordinate| coordinate * tile);
        match self {
            Self::Surface {
                base,
                diffuse,
                tint,
                second,
                translucency,
            } => {
                let picture = |picture: u32, uv| {
                    let [r, g, b, _] = pictures[picture as usize].at(uv);
                    [r, g, b]
                };
                let red = |map: u32| f32::from(maps[map as usize].at(uv)) / 255.0;
                let mix = |from: [f32; 3], to: [f32; 3], share: f32| {
                    core::array::from_fn(|at| from[at] + (to[at] - from[at]) * share)
                };
                let diffuse = diffuse.map_or([1.0; 3], |diffuse| picture(diffuse, uv));
                let mut colour = core::array::from_fn(|at| base[at] * diffuse[at]);
                if let Some(Tint { mask, by }) = tint {
                    colour = mix(colour, by.of(colour), red(*mask));
                }
                if let Some(second) = second {
                    let weight = second.mix.weight(maps, weight, uv);
                    let other = picture(second.picture, tiled(second.tile));
                    colour = mix(other, colour, weight);
                }
                // What the G-buffer's colour holds.
                let colour = colour.map(|part| part.abs().min(1.0));
                Gives::of(colour, translucency.map_or(0.0, red))
            }
            Self::Ground {
                mask,
                layers,
                detail,
            } => {
                let shares = pictures[*mask as usize].at(uv);
                let whole = shares.iter().sum::<f32>().max(1e-3);
                let mut colour = [0.0; 3];
                for (share, (picture, tile)) in shares.iter().zip(layers) {
                    let layer = pictures[*picture as usize].at(tiled(*tile));
                    for (colour, layer) in colour.iter_mut().zip(layer) {
                        *colour += share / whole * layer;
                    }
                }
                if let Some(Detail {
                    picture,
                    tile,
                    over,
                }) = detail
                {
                    let detail = pictures[*picture as usize].at(tiled(*tile));
                    for (colour, detail) in colour.iter_mut().zip(detail) {
                        *colour = over.of(*colour, detail);
                    }
                }
                Gives::of(colour.map(linear), 0.0)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cut_outs_small_picture_has_the_colour_of_what_is_drawn() {
        let (leaf, gap) = ([180, 200, 60, 255], [0, 0, 0, 0]);
        let row = |at: usize| {
            (0..8).map(move |x| {
                if (x + at).is_multiple_of(4) {
                    leaf
                } else {
                    gap
                }
            })
        };
        let picture = Picture::new(8, (0..8).flat_map(row).collect(), Curve::Srgb).unwrap();
        let small = picture.by_opacity(2);
        assert_eq!((small.width, small.texels.len()), (2, 4));
        assert!(
            small
                .texels
                .iter()
                .all(|&texel| texel == [180, 200, 60, 64]),
            "{:?}",
            small.texels
        );
    }

    #[test]
    fn a_mask_says_where_the_other_colour_is() {
        let near = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-5);
        let colour = [0.3, 0.6, 0.9];
        assert!(near(TintBy::hue(0.0).of(colour), colour));
        // Half a turn: a third of each part less than two thirds of the other two.
        assert!(near(TintBy::hue(1.0).of(colour), [0.9, 0.6, 0.3]));
        let maps = [AlphaMap::new(1, 1, vec![51]).unwrap()];
        let by = TintBy::Colour([0.0, 0.5, 1.0]);
        let paint = Paint::Surface {
            base: [0.4; 3],
            diffuse: None,
            tint: Some(Tint { mask: 0, by }),
            second: None,
            translucency: None,
        };
        let gives = paint.gives(&[], &maps, [[0.0; 2]; 3], [1.0; 3], &Skin::Solid);
        let colour = (gives.tint * gives.back).array();
        assert!(near(colour, [0.32, 0.36, 0.4]), "{gives:?}");
    }

    #[test]
    fn a_detail_texture_darkens_and_lightens_the_ground() {
        assert_eq!(Over::Half.of(0.5, 0.25), 0.375);
        assert_eq!(Over::Overlay.of(0.5, 0.25), 0.25);
        assert_eq!(Over::Overlay.of(0.5, 0.75), 0.75);
        assert_eq!(Over::Overlay.of(0.25, 0.75), 0.625);
    }

    #[test]
    fn a_face_gives_back_its_materials_brightness() {
        let pictures = [
            Picture::new(1, vec![[255, 255, 255, 255]], Curve::Srgb).unwrap(),
            Picture::new(2, vec![[0, 0, 0, 255], [188, 188, 188, 255]], Curve::Srgb).unwrap(),
        ];
        let maps = [AlphaMap::new(1, 1, vec![51]).unwrap()];
        let paint = Paint::Surface {
            base: [0.5; 3],
            diffuse: Some(1),
            tint: None,
            second: None,
            translucency: Some(0),
        };
        // 188 of 255 is half the light; the face lies in the texture's right half.
        let uv = [[0.6, 0.0], [0.9, 0.0], [0.6, 1.0]];
        let gives = paint.gives(&pictures, &maps, uv, [1.0; 3], &Skin::Solid);
        assert!((gives.back - 0.25).abs() < 0.002, "{gives:?}");
        assert!((gives.through - 0.05).abs() < 0.001, "{gives:?}");
        assert!(
            gives
                .tint
                .array()
                .iter()
                .all(|part| (part - 1.0).abs() < 1e-3),
            "{gives:?}"
        );
        // All of the second texture where the vertices' weight is 0.
        let mix = Mix {
            mask: None,
            alpha: None,
            falloff: 1.0,
            strength: 1.0,
        };
        let paint = Paint::Surface {
            base: [0.5; 3],
            diffuse: Some(1),
            tint: None,
            second: Some(Second {
                picture: 0,
                tile: 1.0,
                mix,
            }),
            translucency: None,
        };
        let gives = paint.gives(&pictures, &maps, uv, [0.0; 3], &Skin::Solid);
        assert!((gives.back - 1.0).abs() < 1e-3, "{gives:?}");
        // The second texture in its right half where it repeats twice, in its left where it repeats once.
        let across = |tile: f32| Paint::Surface {
            base: [1.0; 3],
            diffuse: None,
            tint: None,
            second: Some(Second {
                picture: 1,
                tile,
                mix,
            }),
            translucency: None,
        };
        let uv = [[0.26, 0.0], [0.49, 0.0], [0.26, 1.0]];
        let back = |tile| {
            across(tile)
                .gives(&pictures, &maps, uv, [0.0; 3], &Skin::Solid)
                .back
        };
        assert!(back(1.0) < 0.001 && (back(2.0) - 0.5).abs() < 0.005);
        // Half black and half red: the red's tint.
        let pictures =
            [Picture::new(2, vec![[0, 0, 0, 255], [255, 0, 0, 255]], Curve::Srgb).unwrap()];
        let paint = Paint::Surface {
            base: [1.0; 3],
            diffuse: Some(0),
            tint: None,
            second: None,
            translucency: None,
        };
        let uv = [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]];
        let gives = paint.gives(&pictures, &[], uv, [1.0; 3], &Skin::Solid);
        assert!((0.03..0.1).contains(&gives.back), "{gives:?}");
        assert!((gives.tint.x - 1.0 / 0.2126).abs() < 0.06, "{gives:?}");
        assert!(gives.tint.y < 0.02 && gives.tint.z < 0.02, "{gives:?}");
    }
}
