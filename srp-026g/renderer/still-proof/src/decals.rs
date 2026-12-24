// SPDX-License-Identifier: GPL-3.0-or-later
//! What the map's decals make of a pixel: each in its turn over what was there, worked out in 64-bit numbers and
//! without a box being drawn. As the card is free in how it filters, every number is a range.

use scene::Map;
use scene::ids::LookId;
use shaders::decal::{DecalRow, Lies, NormalBy, Slot};

use game_files::texture::Encoding;

use crate::footprint::{
    Footprint, Steps, Surfaces, both_ends, bumped, encoded, filtered, linear_from_srgb,
};
use crate::texels::{Past, Range};
use crate::triangles::Triangle;
use crate::vector::{Vector, angle, cross, dot, minus, unit};

/// What is held to the picture. The others are wrong, and a picture that agrees with one of them as well as with the
/// first proves nothing of that.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Expected {
    AsTheMapSays,
    /// Those that lie at the top are painted first.
    LastFirst,
    UpsideDown,
    /// Each paints all that is before or behind it, on whatever still model.
    WithoutDepth,
}

impl Expected {
    pub const WRONG: [Self; 3] = [Self::LastFirst, Self::UpsideDown, Self::WithoutDepth];
}

pub struct Decals<'here> {
    map: &'here Map,
    surfaces: &'here Surfaces,
    placed: Vec<Placed>,
}

struct Placed {
    row: DecalRow,
    /// Right, up, ahead.
    axes: [Vector; 3],
    at: Vector,
    look: LookId,
}

/// What a pixel holds.
#[derive(Clone, Copy, Debug)]
pub struct Pixel {
    /// In steps of 8 bits, each between two numbers.
    pub albedo: [[f64; 2]; 3],
    /// A direction, and by how many degrees another may differ.
    pub normal: (Vector, f64),
}

/// Where a pixel lies on what it shows.
pub struct Place {
    middle: Vector,
    /// One pixel to each side, in the order of [`Footprint::around`].
    around: [Vector; 4],
    /// By how many metres a card's may lie off.
    off: f64,
    steps: Steps,
}

impl Place {
    pub fn new(triangle: &Triangle, footprint: &Footprint, off: f64, steps: Steps) -> Option<Self> {
        let at = |shares: Vector| -> Vector {
            std::array::from_fn(|i| (0..3).map(|k| shares[k] * triangle.corners[k][i]).sum())
        };
        let [a, b, c, d] = footprint.around;
        Some(Self {
            middle: at(footprint.middle?),
            around: [at(a?), at(b?), at(c?), at(d?)],
            off,
            steps,
        })
    }
}

/// Whether something is so, as far as the ranges say.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Sure {
    No,
    Perhaps,
    Yes,
}

impl Sure {
    /// That all of `margins` are above 0, where each may be off by its second number.
    fn above(margins: &[(f64, f64)]) -> Self {
        if margins.iter().any(|(margin, off)| *margin < -off) {
            Self::No
        } else if margins.iter().all(|(margin, off)| margin > off) {
            Self::Yes
        } else {
            Self::Perhaps
        }
    }
}

impl<'here> Decals<'here> {
    pub fn new(map: &'here Map, surfaces: &'here Surfaces) -> Self {
        let decals = map.decals();
        let placed = (decals.rows.iter()).map(|(decal, row)| {
            let (right, up) = (row.right.map(f64::from), row.up.map(f64::from));
            Placed {
                row: *row,
                axes: [right, up, cross(right, up)],
                at: row.at.map(f64::from),
                look: decals.looks[decal],
            }
        });
        Self {
            map,
            surfaces,
            placed: placed.collect(),
        }
    }

    /// `under` with all decals over it, and how many surely cover some of it. `None`: some texture's range says nothing.
    pub fn over(&self, place: &Place, under: Pixel, expected: Expected) -> Option<(Pixel, u32)> {
        let (mut now, mut covering) = (under, 0);
        let mut paint = |placed: &Placed| -> Option<()> {
            let (after, covers) = placed.over(self, place, under.normal, now, expected)?;
            covering += u32::from(covers);
            now = after;
            Some(())
        };
        match expected {
            Expected::LastFirst => self.placed.iter().rev().try_for_each(&mut paint)?,
            _ => self.placed.iter().try_for_each(&mut paint)?,
        }
        Some((now, covering))
    }
}

impl Placed {
    /// x and y from -1 to 1 over the picture, z from 0 where the box begins to 1 where it ends.
    fn in_box(&self, place: Vector) -> Vector {
        let away = minus(place, self.at);
        let [x, y, z] = self.axes.map(|axis| dot(axis, away));
        let begins = f64::from(DecalRow::BEGINS);
        let [half_width, half_height, depth] = self.sizes();
        [x / half_width, y / half_height, (z - begins) / depth]
    }

    fn sizes(&self) -> Vector {
        let begins = f64::from(DecalRow::BEGINS);
        [
            f64::from(self.row.width) / 2.0,
            f64::from(self.row.height) / 2.0,
            f64::from(self.row.depth) - begins,
        ]
    }

    fn uv(&self, [x, y, z]: Vector, expected: Expected) -> [f64; 2] {
        let y = if expected == Expected::UpsideDown {
            y
        } else {
            -y
        };
        let far = (z - 0.5).clamp(0.0, 1.0).powi(3);
        let from_middle = x.hypot(y).max(1e-9);
        [x, y].map(|across| across / 2.0 + 0.5 + across / from_middle * far)
    }

    fn over(
        &self,
        of: &Decals<'_>,
        place: &Place,
        surface: (Vector, f64),
        now: Pixel,
        expected: Expected,
    ) -> Option<(Pixel, bool)> {
        let [x, y, z] = self.in_box(place.middle);
        // A place moves along the ray to the eye, which may lie along any axis of the box.
        let off = self.sizes().map(|size| place.off / size);
        let sides = [
            (1.0 - x.abs(), off[0]),
            (1.0 - y.abs(), off[1]),
            (z, off[2]),
            (1.0 - z, off[2]),
        ];
        let sides = match expected {
            Expected::WithoutDepth => &sides[..2],
            _ => &sides[..],
        };
        let inside = Sure::above(sides);
        if inside == Sure::No {
            return Some((now, false));
        }

        let (normal, apart) = surface;
        let from_out = angle(normal, self.axes[2].map(|x| -x));
        let [least, most] = [from_out + apart, from_out - apart]
            .map(|degrees| degrees.clamp(0.0, 180.0).to_radians().cos());
        let clip = f64::from(self.row.clip);
        let turned = if least > clip {
            Sure::Yes
        } else if most > clip {
            Sure::Perhaps
        } else {
            return Some((now, false));
        };
        let strength = [least, most].map(|x| (x - f64::from(self.row.fade)).clamp(0.0, 1.0));

        let looks = of.map.looks();
        let (look, textures) = (&looks.numbers[self.look], &looks.textures[self.look]);
        let around = place
            .around
            .map(|place| self.uv(self.in_box(place), expected));
        let read = |slot: Slot| -> Option<(Range, Encoding)> {
            let Some(id) = textures[slot] else {
                return Some((Range::only(slot.neutral().texel()), Encoding::Linear));
            };
            let texture = &of.surfaces.textures[id];
            Some((
                filtered(texture, around, Past::Edge, place.steps)?,
                texture.encoding,
            ))
        };
        let (base, encoding) = read(Slot::Base)?;
        let alpha = base.of(3).map(|x| x * f64::from(look.alpha));
        let covers = |by: [f64; 2]| -> [f64; 2] {
            [strength[0] * by[0], strength[1] * by[1]].map(|x| x.clamp(0.0, 1.0))
        };
        let colour_covers = covers(alpha.map(|x| x * f64::from(look.colour_alpha)));
        let normal_covers = covers(match look.normal_by {
            NormalBy::Alpha => alpha,
            NormalBy::Mask => read(Slot::NormalMask)?.0.of(3),
        });

        let shares = look.base.shares().map(f64::from);
        let mut albedo = now.albedo;
        for (i, under) in albedo.iter_mut().enumerate() {
            let paint = base.of(i).map(|x| {
                let linear = match encoding {
                    Encoding::Linear => x,
                    Encoding::Srgb => linear_from_srgb(x),
                };
                (encoded(linear * shares[i]) * 255.0).clamp(0.0, 255.0)
            });
            let mixed =
                |of: usize| colour_covers.map(|by| under[of] + (paint[of] - under[of]) * by);
            // The target rounds to a step, and lavapipe blends in 8 bits: half a step for the paint, half for how much
            // it covers, at a difference of all steps.
            const ROUNDED: f64 = 1.5;
            let after = both_ends(mixed(0).into_iter().chain(mixed(1)));
            *under = [after[0] - ROUNDED, after[1] + ROUNDED];
        }

        let out = match look.lies {
            Lies::Flat => self.axes[2].map(|x| -x),
            Lies::OnTheSurface => normal,
        };
        let binormal = cross(self.axes[0], out).map(|x| -x);
        let axes = [cross(binormal, out), binormal, out];
        let (bump, widest) = bumped(
            axes,
            look.normal_scale.map(f64::from),
            &read(Slot::Normal)?.0,
        );
        let widest = match look.lies {
            Lies::Flat => widest,
            Lies::OnTheSurface => widest + apart,
        };
        let normal = mixed_normals(now.normal, (bump, widest), normal_covers);

        let mut after = Pixel { albedo, normal };
        if inside == Sure::Perhaps || turned == Sure::Perhaps {
            for (after, now) in after.albedo.iter_mut().zip(now.albedo) {
                *after = both_ends(after.iter().copied().chain(now));
            }
            after.normal.1 += angle(after.normal.0, now.normal.0) + now.normal.1;
            return Some((after, false));
        }
        Some((after, colour_covers[0] > 0.05 || normal_covers[0] > 0.05))
    }
}

/// Between two directions that are mixed on the octahedron, the second with a share in `covers`.
fn mixed_normals(
    (under, under_off): (Vector, f64),
    (paint, paint_off): (Vector, f64),
    covers: [f64; 2],
) -> (Vector, f64) {
    let whole = angle(under, paint);
    let share = (covers[0] + covers[1]) / 2.0;
    let (from, to) = (unit(under), unit(paint));
    let middle = std::array::from_fn(|i| from[i] * (1.0 - share) + to[i] * share);
    // A straight line on the octahedron is no even turn. The direction halfway is off by up to half of the whole angle,
    // and at the two ends by nothing.
    let bent = 2.0 * share * (1.0 - share);
    let uneven = whole * ((covers[1] - covers[0]) / 2.0 + bent);
    (middle, under_off + paint_off + uneven)
}
