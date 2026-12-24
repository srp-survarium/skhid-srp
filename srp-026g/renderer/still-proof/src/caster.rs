// SPDX-License-Identifier: GPL-3.0-or-later
//! What a ray through the middle of a pixel meets, in 64-bit numbers, and how far from an edge.
//!
//! It shares nothing with the renderer but the scene: the camera's axes, the projection, the side of a triangle and the
//! holes are worked out here once more.

use frame::Size;
use scene::Map;
use scene::ids::Id;
use shaders::seen::Side;
use shaders::surface::Sides;
use shaders::view::Depth;

use crate::footprint::{Footprint, Holes, Surfaces};
use crate::outline::{Corner, Outline};
use crate::tree::Tree;
use crate::triangles::Triangle;
use crate::vector::{Vector, cross, dot, minus, unit};

/// From where a picture is taken.
#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub at: [f32; 3],
    /// Of any length.
    pub look: [f64; 3],
    /// From the lower to the upper edge, in degrees.
    pub fov: f64,
}

pub struct Caster<'here> {
    pub map: &'here Map,
    triangles: &'here [Triangle],
    tree: &'here Tree,
    pub surfaces: &'here Surfaces,
    at: Vector,
    /// Right, up, ahead.
    axes: [Vector; 3],
    size: [f64; 2],
    /// How far a pixel's side is, a metre ahead.
    pixel: f64,
}

/// A surface that a ray through a pixel meets, or passes by less than [`NEAR_MISS`].
pub struct Hit {
    /// Its triangle's number.
    pub triangle: u32,
    pub still: u32,
    pub side: Side,
    /// 1 / the depth ahead, in 1 / metres.
    pub nearness: f64,
    /// By how much a card's may differ.
    pub bound: f64,
    /// To the nearest edge in pixels: above 0 inside of the triangle, below 0 outside.
    pub inside: f64,
    pub holes: Holes,
}

/// In pixels.
pub const NEAR_MISS: f64 = 1.0;

/// A card moves a corner to the next 1/256 of a pixel. How fine that is WebGPU leaves to the card: lavapipe and what
/// players have keep 8 bits.
const SNAP: f64 = 1.0 / 256.0;

impl<'here> Caster<'here> {
    pub fn new(
        map: &'here Map,
        triangles: &'here [Triangle],
        tree: &'here Tree,
        surfaces: &'here Surfaces,
        pose: &Pose,
        size: Size,
    ) -> Self {
        let ahead = unit(pose.look);
        let right = unit(cross([0.0, 1.0, 0.0], ahead));
        let size = [size.width, size.height].map(|side| f64::from(side.get()));
        Self {
            map,
            triangles,
            tree,
            surfaces,
            at: pose.at.map(f64::from),
            axes: [right, cross(ahead, right), ahead],
            size,
            pixel: 2.0 * (pose.fov.to_radians() / 2.0).tan() / size[1],
        }
    }

    pub fn triangle(&self, hit: &Hit) -> &'here Triangle {
        &self.triangles[hit.triangle as usize]
    }

    /// All that is met up to the first surface that a pixel certainly shows, in no order.
    pub fn cast(&self, pixel: [u32; 2], hits: &mut Vec<Hit>) {
        hits.clear();
        let at = pixel.map(|number| f64::from(number) + 0.5);
        let ray = self.ray(at);
        let [right, up, ahead] = self.axes;
        let along = std::array::from_fn(|i| right[i] * ray[0] + up[i] * ray[1] + ahead[i]);
        // Of the pixel's own size at the picture's corner, where one is seen longest.
        let width = (NEAR_MISS + 0.5) * self.pixel;
        // Nothing with less nearness matters.
        let mut covered = 0.0_f64;
        self.tree.along(self.at, along, width, |number| {
            if let Some(hit) = self.hit(number, at, ray, covered) {
                if hit.inside >= NEAR_MISS && hit.holes == Holes::None {
                    covered = covered.max(hit.nearness - hit.bound);
                }
                hits.push(hit);
            }
            1.0 / covered
        });
        hits.retain(|hit| hit.nearness + hit.bound >= covered);
    }

    /// The direction in view space through a place of the picture, 1 long ahead.
    fn ray(&self, at: [f64; 2]) -> Vector {
        [
            (at[0] - self.size[0] / 2.0) * self.pixel,
            (self.size[1] / 2.0 - at[1]) * self.pixel,
            1.0,
        ]
    }

    fn hit(&self, number: u32, at: [f64; 2], ray: Vector, covered: f64) -> Option<Hit> {
        let triangle = &self.triangles[number as usize];
        let side = if dot(triangle.front, minus(triangle.corners[0], self.at)) < 0.0 {
            Side::Front
        } else {
            Side::Back
        };
        if side == Side::Back && triangle.sides == Sides::One {
            return None;
        }
        let corners = self.seen(triangle);
        let near = f64::from(Depth::NEAR);
        let mut outline = Outline::default();
        for i in 0..3 {
            let (here, next) = (corners[i], corners[(i + 1) % 3]);
            if here[2] >= near {
                outline.push(self.picture(here));
            }
            if (here[2] >= near) != (next[2] >= near) {
                let share = (near - here[2]) / (next[2] - here[2]);
                let cut = std::array::from_fn(|i| here[i] + (next[i] - here[i]) * share);
                outline.push(self.picture(cut));
            }
        }
        let inside = outline.inside(at)?;
        if inside < -NEAR_MISS {
            return None;
        }

        // 1 / z is a plane over the picture.
        let across = cross(minus(corners[1], corners[0]), minus(corners[2], corners[0]));
        let from_plane = dot(across, corners[0]);
        let nearnesses = outline.corners().iter().map(|corner| corner.nearness);
        let (least, most) =
            (nearnesses.clone()).fold((f64::INFINITY, 0.0_f64), |(a, b), x| (a.min(x), b.max(x)));
        // Seen along its plane, it is where its outline is.
        let nearness = (dot(across, ray) / from_plane).clamp(least, most);
        let slope = across[0].hypot(across[1]) * self.pixel / from_plane.abs();

        // The largest number that a card adds up on the way to view space, of which it keeps 24 bits: a place, its
        // model's place or the eye. Three bits are for the additions.
        const KEPT: f64 = 1.0 / (1u32 << 21) as f64;
        let model = self.map.stills().world[triangle.still].rows();
        let model = model.map(|row| f64::from(row[3]));
        let numbers = triangle
            .corners
            .iter()
            .flatten()
            .chain(&self.at)
            .chain(&model);
        let moved = numbers.fold(0.0_f64, |most, x| most.max(x.abs())) * KEPT;
        let beside = slope * (SNAP + (-inside).max(0.0) + moved * nearness / self.pixel);
        let bound = beside.min(most - least) + moved * nearness * nearness;
        let bound = bound + outline.within(self.size).rounded(at);
        if nearness + bound < covered {
            return None;
        }
        let holes = (self.surfaces).holes(self.map, triangle, || self.footprint(corners, at));
        Some(Hit {
            triangle: number,
            still: triangle.still.row() as u32,
            side,
            nearness,
            bound,
            inside,
            holes,
        })
    }

    /// 1 / the depth that the plane of a hit's triangle has at a pixel, at or beside the hit's own.
    pub fn plane(&self, hit: &Hit, [x, y]: [f64; 2]) -> f64 {
        let corners = self.seen(self.triangle(hit));
        let across = cross(minus(corners[1], corners[0]), minus(corners[2], corners[0]));
        dot(across, self.ray([x + 0.5, y + 0.5])) / dot(across, corners[0])
    }

    /// Where a hit's pixel lies on its triangle.
    pub fn footprint_of(&self, hit: &Hit, pixel: [u32; 2]) -> Footprint {
        let corners = self.seen(self.triangle(hit));
        self.footprint(corners, pixel.map(|number| f64::from(number) + 0.5))
    }

    /// Its corners in view space.
    fn seen(&self, triangle: &Triangle) -> [Vector; 3] {
        triangle.corners.map(|corner| {
            let from_eye = minus(corner, self.at);
            self.axes.map(|axis| dot(axis, from_eye))
        })
    }

    fn footprint(&self, corners: [Vector; 3], at: [f64; 2]) -> Footprint {
        let across = cross(minus(corners[1], corners[0]), minus(corners[2], corners[0]));
        let whole = dot(across, across);
        // The shares of the three corners at a place of the picture. `None`: the plane is not ahead there.
        let shares = |at: [f64; 2]| -> Option<Vector> {
            let ray = self.ray(at);
            let ahead = dot(across, corners[0]) / dot(across, ray);
            let place = ray.map(|x| x * ahead);
            let of =
                |b: Vector, c: Vector| dot(cross(minus(b, place), minus(c, place)), across) / whole;
            let [a, b, c] = corners;
            (ahead > 0.0 && ahead.is_finite()).then(|| [of(b, c), of(c, a), of(a, b)])
        };
        let [x, y] = at;
        let around = [[-1.0, -1.0], [1.0, -1.0], [-1.0, 1.0], [1.0, 1.0]];
        Footprint {
            middle: shares(at),
            around: around.map(|[right, down]| shares([x + right, y + down])),
        }
    }

    /// Where a place of view space is in the picture, and its nearness.
    fn picture(&self, [x, y, z]: Vector) -> Corner {
        let place = [
            x / z / self.pixel + self.size[0] / 2.0,
            self.size[1] / 2.0 - y / z / self.pixel,
        ];
        Corner {
            place,
            nearness: 1.0 / z,
        }
    }
}
