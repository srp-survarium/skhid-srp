//! A bounding volume hierarchy over a scene's faces, for the nearest one a short ray meets.

use std::io::Write;

pub use surface_data::{Cut, Layer, Picture, There};

use crate::math::Vec3;

/// The scene's surfaces with holes: where each is there, and the pictures that say so.
#[derive(Clone, Debug, Default)]
pub struct Holes {
    pub pictures: Vec<Picture>,
    pub cuts: Vec<Cut>,
}

impl Holes {
    pub fn new(pictures: Vec<Picture>, cuts: Vec<Cut>) -> Self {
        Self { pictures, cuts }
    }
}

/// How a face stops a ray.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Skin {
    Solid,
    /// Where cut `cut` of the scene's is there, as much as it stops there.
    Cut {
        cut: u32,
        uv: [[f32; 2]; 3],
        /// Each corner's painted weight.
        weights: [f32; 3],
        /// A number of its own: by it a face that stops a part of the light stops some of the directions and not others
        /// ([`Ray::Light`]).
        number: u32,
    },
}

/// What looks along a ray: whether a face that stops a part of the light is in the way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ray {
    /// An eye: only what stops all of it.
    Eye,
    /// The light by a point's direction of this number: as many of the directions as the face stops of the light, by a number
    /// that each direction and face have together.
    Light(u32),
}

impl Ray {
    /// Whether a face of `number` that stops so much is in the way (`look.comp`, in_the_way).
    fn stopped(self, stops: f32, number: u32) -> bool {
        stops >= 1.0
            || match self {
                Self::Eye => false,
                Self::Light(direction) => stops > share_of(direction, number),
            }
    }
}

/// From 0 to under 1: over a face's directions as even as can be, over their first 2^k too, and by another face as if it
/// had been drawn apart: the directions in an order of the face's own, and their even sequence scrambled by it (Owen's
/// scramble by Laine and Karras's hash).
fn share_of(direction: u32, number: u32) -> f32 {
    let hash = |value: u32, seed: u32| {
        [0x6C50_B47C, 0xB82F_1E52, 0xC7AF_E638, 0x8D22_F6E6]
            .into_iter()
            .fold(value.wrapping_add(seed), |mixed: u32, times: u32| {
                mixed ^ mixed.wrapping_mul(times)
            })
    };
    let [order, scramble] = [0x9E37_79B9, 0x85EB_CA6B].map(|times: u32| number.wrapping_mul(times));
    let turn = hash(direction.reverse_bits(), order).reverse_bits();
    (hash(turn, scramble).reverse_bits() >> 8) as f32 / (1 << 24) as f32
}

/// Which sides of a face the game draws (the material's `two_sided`).
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(u8)]
pub enum Sides {
    /// The one its normal faces.
    Front,
    Both,
    /// The one its normal faces, and its material says that it casts no shadow (`is_cast_shadow`): dirt, moss or a stain
    /// that lies some centimetres over what it is on, and is no thing of its own. No light that comes from behind it stops
    /// at it, or what it lies on would be dark under it.
    Paint,
}

impl Sides {
    pub fn count(self) -> usize {
        match self {
            Self::Front | Self::Paint => 1,
            Self::Both => 2,
        }
    }
}

/// A corner's value carried to the weights `u` and `v` of the second and third corners.
pub(crate) fn across(corners: [f32; 3], u: f32, v: f32) -> f32 {
    (1.0 - u - v) * corners[0] + u * corners[1] + v * corners[2]
}

impl Skin {
    /// How much of a ray's light the face stops at the weights `u` and `v` of its second and third corners, 0 to 1. The card
    /// does the same (`look.comp`, stops).
    #[inline(always)]
    pub fn stops(&self, holes: &Holes, u: f32, v: f32) -> f32 {
        match self {
            Self::Solid => 1.0,
            Self::Cut {
                cut, uv, weights, ..
            } => {
                let at = [0, 1].map(|k| across(uv.map(|corner| corner[k]), u, v));
                holes.cuts[*cut as usize].stops(&holes.pictures, across(*weights, u, v), at)
            }
        }
    }

    /// Whether what looks along a ray that meets the face there does not look past it; `behind`: it meets paint from behind.
    #[inline(always)]
    fn in_the_way(&self, holes: &Holes, behind: bool, ray: Ray, u: f32, v: f32) -> bool {
        // An eye looks back along its ray: what it meets from behind shows it its front.
        if behind && ray != Ray::Eye {
            return false;
        }
        match self {
            Self::Solid => true,
            Self::Cut { number, .. } => ray.stopped(self.stops(holes, u, v), *number),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face {
    /// Its normal `(b - a) × (c - a)` faces out of the model.
    pub corners: [Vec3; 3],
    pub skin: Skin,
    pub sides: Sides,
}

/// A face's number ([`Skin::Cut`]), from where it lies: the same in every project that has the face there, whatever else
/// stands in it.
pub fn number_of(corners: &[Vec3; 3]) -> u32 {
    (corners.iter().flat_map(|corner| corner.array())).fold(0x811C_9DC5, |mixed: u32, value| {
        (mixed.rotate_left(5) ^ value.to_bits()).wrapping_mul(0x9E37_79B1)
    })
}

/// Writes all a face is, for a digest. It takes the face apart whole, so that a field added to one has to be written
/// here.
pub(crate) fn write_face(face: &Face, file: &mut impl Write) -> std::io::Result<()> {
    let Face {
        corners,
        skin,
        sides,
    } = face;
    for value in corners.iter().flat_map(|corner| corner.array()) {
        file.write_all(&value.to_le_bytes())?;
    }
    file.write_all(&[*sides as u8])?;
    match skin {
        Skin::Solid => file.write_all(&[0]),
        Skin::Cut {
            cut,
            uv,
            weights,
            number: _,
        } => {
            file.write_all(&[1])?;
            file.write_all(&cut.to_le_bytes())?;
            (uv.iter().flatten().chain(weights))
                .try_for_each(|value| file.write_all(&value.to_le_bytes()))
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Node {
    pub(crate) min: [f32; 3],
    pub(crate) max: [f32; 3],
    /// A leaf's first triangle, or an inner node's right child (its left child is the next node).
    pub(crate) at: u32,
    /// A leaf's triangle count; 0 for an inner node.
    pub(crate) count: u32,
}

/// A face as the hit test wants it: a corner and two edges.
#[derive(Clone, Copy)]
pub(crate) struct Triangle {
    pub(crate) a: Vec3,
    pub(crate) edge1: Vec3,
    pub(crate) edge2: Vec3,
    pub(crate) skin: Skin,
    pub(crate) sides: Sides,
    /// Its index in the list the tree was built from.
    pub(crate) face: u32,
}

pub struct Bvh {
    pub(crate) nodes: Vec<Node>,
    pub(crate) triangles: Vec<Triangle>,
    pub(crate) holes: Holes,
}

/// The nearest face a ray meets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub distance: f32,
    /// Whether the ray runs along the face's normal: it met the face from inside its model.
    pub from_inside: bool,
}

/// A face a ray crosses.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crossing {
    pub distance: f32,
    /// Its index in the list the tree was built from.
    pub face: u32,
    pub sides: Sides,
    /// A corner of it, and its normal (not unit).
    pub at: Vec3,
    pub normal: Vec3,
}

impl Crossing {
    /// Whether the game draws the face to an eye there.
    pub fn drawn_to(&self, eye: Vec3) -> bool {
        self.sides == Sides::Both || (eye - self.at).dot(self.normal) > 0.0
    }
}

const LEAF: usize = 4;
const BINS: usize = 16;
/// Past this depth a node splits at its middle face, which halves it: the walk's stack holds the depth this allows.
const SAH_DEPTH: usize = 48;
const STACK: usize = 128;

#[derive(Clone, Copy)]
struct Bounds {
    min: [f32; 3],
    max: [f32; 3],
}

impl Bounds {
    const EMPTY: Self = Self {
        min: [f32::INFINITY; 3],
        max: [f32::NEG_INFINITY; 3],
    };

    fn add(&mut self, other: &Self) {
        for axis in 0..3 {
            self.min[axis] = self.min[axis].min(other.min[axis]);
            self.max[axis] = self.max[axis].max(other.max[axis]);
        }
    }

    fn area(&self) -> f32 {
        let d: [f32; 3] = core::array::from_fn(|axis| (self.max[axis] - self.min[axis]).max(0.0));
        d[0] * d[1] + d[1] * d[2] + d[2] * d[0]
    }
}

struct Builder {
    bounds: Vec<Bounds>,
    centres: Vec<[f32; 3]>,
    nodes: Vec<Node>,
}

impl Builder {
    /// Makes the node of the faces `order` (which start at `first` of the final list) and returns its index.
    fn split(&mut self, order: &mut [u32], first: usize, depth: usize) -> usize {
        let mut all = Bounds::EMPTY;
        let mut centres = Bounds::EMPTY;
        for &face in order.iter() {
            all.add(&self.bounds[face as usize]);
            let centre = self.centres[face as usize];
            centres.add(&Bounds {
                min: centre,
                max: centre,
            });
        }
        let index = self.nodes.len();
        self.nodes.push(Node {
            min: all.min,
            max: all.max,
            at: first as u32,
            count: order.len() as u32,
        });
        if order.len() <= LEAF {
            return index;
        }
        let middle = match self.cheapest(order, &centres).filter(|_| depth < SAH_DEPTH) {
            Some((axis, edge)) => {
                // Partition in place: the faces whose centre is under the edge first.
                let mut left = 0;
                for at in 0..order.len() {
                    if self.centres[order[at] as usize][axis] < edge {
                        order.swap(left, at);
                        left += 1;
                    }
                }
                left
            }
            None => 0,
        };
        let middle = if middle == 0 || middle == order.len() {
            let axis = (0..3)
                .max_by(|&a, &b| {
                    (centres.max[a] - centres.min[a]).total_cmp(&(centres.max[b] - centres.min[b]))
                })
                .unwrap();
            let middle = order.len() / 2;
            let centres = &self.centres;
            order.select_nth_unstable_by(middle, |&a, &b| {
                centres[a as usize][axis].total_cmp(&centres[b as usize][axis])
            });
            middle
        } else {
            middle
        };
        let (left, right) = order.split_at_mut(middle);
        self.split(left, first, depth + 1);
        let right = self.split(right, first + middle, depth + 1);
        self.nodes[index].at = right as u32;
        self.nodes[index].count = 0;
        index
    }

    /// The axis and the edge between two of [`BINS`] bins whose split costs a ray least by the surface area rule;
    /// `None` when the faces' centres are one point.
    fn cheapest(&self, order: &[u32], centres: &Bounds) -> Option<(usize, f32)> {
        let mut best: Option<(f32, usize, f32)> = None;
        for axis in 0..3 {
            let (low, high) = (centres.min[axis], centres.max[axis]);
            if high - low < 1e-6 {
                continue;
            }
            let scale = BINS as f32 / (high - low);
            let mut bins = [(Bounds::EMPTY, 0usize); BINS];
            for &face in order {
                let bin =
                    (((self.centres[face as usize][axis] - low) * scale) as usize).min(BINS - 1);
                bins[bin].0.add(&self.bounds[face as usize]);
                bins[bin].1 += 1;
            }
            let mut right = [(0.0f32, 0usize); BINS];
            let (mut bounds, mut count) = (Bounds::EMPTY, 0);
            for bin in (1..BINS).rev() {
                bounds.add(&bins[bin].0);
                count += bins[bin].1;
                right[bin] = (bounds.area(), count);
            }
            let (mut bounds, mut count) = (Bounds::EMPTY, 0);
            for bin in 0..BINS - 1 {
                bounds.add(&bins[bin].0);
                count += bins[bin].1;
                let (right_area, right_count) = right[bin + 1];
                if count == 0 || right_count == 0 {
                    continue;
                }
                let cost = bounds.area() * count as f32 + right_area * right_count as f32;
                if best.is_none_or(|(least, _, _)| cost < least) {
                    best = Some((cost, axis, low + (bin + 1) as f32 / scale));
                }
            }
        }
        best.map(|(_, axis, edge)| (axis, edge))
    }
}

impl Bvh {
    pub fn build(faces: &[Face], holes: Holes) -> Self {
        let bounds: Vec<Bounds> = faces
            .iter()
            .map(|face| {
                let mut bounds = Bounds::EMPTY;
                for corner in face.corners {
                    bounds.add(&Bounds {
                        min: corner.array(),
                        max: corner.array(),
                    });
                }
                bounds
            })
            .collect();
        let centres = bounds
            .iter()
            .map(|b| core::array::from_fn(|axis| 0.5 * (b.min[axis] + b.max[axis])))
            .collect();
        let mut builder = Builder {
            bounds,
            centres,
            nodes: Vec::with_capacity(faces.len() / 2 + 1),
        };
        let mut order: Vec<u32> = (0..faces.len() as u32).collect();
        if !order.is_empty() {
            builder.split(&mut order, 0, 0);
        }
        let triangles = order
            .iter()
            .map(|&face| {
                let Face {
                    corners: [a, b, c],
                    skin,
                    sides,
                } = faces[face as usize];
                Triangle {
                    a,
                    edge1: b - a,
                    edge2: c - a,
                    skin,
                    sides,
                    face,
                }
            })
            .collect();
        Self {
            nodes: builder.nodes,
            triangles,
            holes,
        }
    }

    pub fn len(&self) -> usize {
        self.triangles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.triangles.is_empty()
    }

    /// The nearest face the ray from `origin` along the unit `direction` meets within `reach`.
    pub fn nearest(&self, origin: Vec3, direction: Vec3, reach: f32) -> Option<Hit> {
        let mut hit = None;
        self.each(
            origin,
            direction,
            reach,
            Ray::Eye,
            |distance, _, from_inside| {
                hit = Some(Hit {
                    distance,
                    from_inside,
                });
                distance
            },
        );
        hit
    }

    /// A border point is placed on a face only when its front is the nearest. The order of the tree can
    /// decide that for two faces at the same distance. Check all the way through that distance, padding
    /// the boxes too in case rounding at a boundary hid a candidate from the original walk.
    pub(crate) fn uncertain(
        &self,
        origin: Vec3,
        direction: Vec3,
        reach: f32,
        hit: Option<Hit>,
    ) -> bool {
        let mut uncertain = false;
        let limit = hit.map_or(reach, |hit| hit.distance.next_up());
        self.each_with_margin(
            origin,
            direction,
            limit,
            Ray::Eye,
            |t, _, inside| {
                if hit.is_none_or(|hit| t != hit.distance || inside != hit.from_inside) {
                    uncertain = true;
                    return 0.0;
                }
                limit
            },
            0.0001,
        );
        uncertain
    }

    /// Whether the ray meets any face within `reach`.
    pub fn any(&self, origin: Vec3, direction: Vec3, reach: f32, ray: Ray) -> bool {
        let mut met = false;
        self.each(origin, direction, reach, ray, |_, _, _| {
            met = true;
            0.0
        });
        met
    }

    /// Calls `met` with every face the ray crosses nearer than `reach` and whether it runs along the face's normal, in
    /// no order; what `met` returns is the reach from then on.
    fn each(
        &self,
        origin: Vec3,
        direction: Vec3,
        reach: f32,
        ray: Ray,
        met: impl FnMut(f32, &Triangle, bool) -> f32,
    ) {
        self.each_with_margin(origin, direction, reach, ray, met, 0.0);
    }
    fn each_with_margin(
        &self,
        origin: Vec3,
        direction: Vec3,
        reach: f32,
        ray: Ray,
        mut met: impl FnMut(f32, &Triangle, bool) -> f32,
        pad: f32,
    ) {
        if self.nodes.is_empty() {
            return;
        }
        let (from, inverse) = (origin.array(), direction.array().map(|d| 1.0 / d));
        let mut best = reach;
        let mut stack = [(0u32, 0.0f32); STACK];
        let mut depth = 1;
        while depth > 0 {
            depth -= 1;
            let (index, near) = stack[depth];
            if near >= best {
                continue;
            }
            let node = &self.nodes[index as usize];
            if node.count == 0 {
                // The nearer child on top, to be walked first.
                let mut push = |child: u32, near: Option<f32>| {
                    if let Some(near) = near {
                        stack[depth] = (child, near);
                        depth += 1;
                    }
                };
                let (left, right) = (index + 1, node.at);
                let [a, b] = [left, right].map(|child| self.entry(child, from, inverse, best, pad));
                if a.unwrap_or(0.0) <= b.unwrap_or(0.0) {
                    push(right, b);
                    push(left, a);
                } else {
                    push(left, a);
                    push(right, b);
                }
                continue;
            }
            for triangle in &self.triangles[node.at as usize..(node.at + node.count) as usize] {
                let p = direction.cross(triangle.edge2);
                let det = triangle.edge1.dot(p);
                if det.abs() < 1e-12 {
                    continue;
                }
                let inv = 1.0 / det;
                let s = origin - triangle.a;
                let u = s.dot(p) * inv;
                let q = s.cross(triangle.edge1);
                let v = direction.dot(q) * inv;
                let t = triangle.edge2.dot(q) * inv;
                if u >= 0.0
                    && v >= 0.0
                    && u + v <= 1.0
                    && t > 0.0
                    && t < best
                    && triangle.skin.in_the_way(
                        &self.holes,
                        triangle.sides == Sides::Paint && det < 0.0,
                        ray,
                        u,
                        v,
                    )
                {
                    best = met(t, triangle, det < 0.0);
                }
            }
        }
    }

    /// The faces in the way of what looks along the ray, nearer than `reach`, the nearest first.
    pub fn crossings(
        &self,
        origin: Vec3,
        direction: Vec3,
        reach: f32,
        ray: Ray,
        out: &mut Vec<Crossing>,
    ) {
        out.clear();
        self.each(origin, direction, reach, ray, |distance, triangle, _| {
            out.push(Crossing {
                distance,
                face: triangle.face,
                sides: triangle.sides,
                at: triangle.a,
                normal: triangle.edge1.cross(triangle.edge2),
            });
            reach
        });
        out.sort_by(|a, b| a.distance.total_cmp(&b.distance));
    }

    /// How far along the ray an eye that looks back along it still sees its origin: up to the nearest face that is
    /// drawn to one beyond it, but the backs nearer than `skip`.
    pub fn hidden_from(&self, origin: Vec3, direction: Vec3, reach: f32, skip: f32) -> f32 {
        let mut end = reach;
        self.each(
            origin,
            direction,
            reach,
            Ray::Eye,
            |distance, triangle, back| {
                if (back && distance >= skip) || (!back && triangle.sides == Sides::Both) {
                    end = distance;
                }
                end
            },
        );
        end
    }

    /// Where the ray enters node `index`'s box, when it does before `best`.
    fn entry(
        &self,
        index: u32,
        from: [f32; 3],
        inverse: [f32; 3],
        best: f32,
        pad: f32,
    ) -> Option<f32> {
        let node = &self.nodes[index as usize];
        let (mut near, mut far) = (0.0f32, best);
        for axis in 0..3 {
            let t0 = (node.min[axis] - from[axis] - pad) * inverse[axis];
            let t1 = (node.max[axis] - from[axis] + pad) * inverse[axis];
            near = near.max(t0.min(t1));
            far = far.min(t0.max(t1));
        }
        (near <= far).then_some(near)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scene with one cut.
    fn holes(pictures: Vec<Picture>, layers: Vec<Layer>, there: Vec<There>) -> Holes {
        Holes::new(pictures, vec![Cut { layers, there }])
    }

    fn square(skin: fn([[f32; 2]; 3]) -> Skin) -> Vec<Face> {
        let corner = |x: f32, y: f32| Vec3::new(x, y, 1.0);
        let face = |a: [f32; 2], b: [f32; 2], c: [f32; 2]| Face {
            corners: [corner(a[0], a[1]), corner(b[0], b[1]), corner(c[0], c[1])],
            skin: skin([a, b, c]),
            sides: Sides::Front,
        };
        vec![
            face([0.0, 0.0], [1.0, 0.0], [1.0, 1.0]),
            face([0.0, 0.0], [1.0, 1.0], [0.0, 1.0]),
        ]
    }

    fn moved(faces: Vec<Face>, by: Vec3) -> impl Iterator<Item = Face> {
        faces.into_iter().map(move |face| Face {
            corners: face.corners.map(|corner| corner + by),
            skin: face.skin,
            sides: face.sides,
        })
    }

    #[test]
    fn a_ray_finds_the_nearest_face_and_its_side() {
        let solid = |_| Skin::Solid;
        let mut faces = square(solid);
        // A second square behind the first, 200 more beside them so the tree has depth.
        faces.extend(moved(square(solid), Vec3::new(0.0, 0.0, 1.0)));
        for step in 0..200 {
            faces.extend(moved(square(solid), Vec3::new(2.0 + step as f32, 0.0, 0.0)));
        }
        let bvh = Bvh::build(&faces, Holes::default());
        let from_below = bvh
            .nearest(Vec3::new(0.25, 0.5, 0.0), Vec3::new(0.0, 0.0, 1.0), 10.0)
            .unwrap();
        assert!((from_below.distance - 1.0).abs() < 1e-6);
        assert!(from_below.from_inside);
        let from_above = bvh
            .nearest(Vec3::new(0.25, 0.5, 3.0), Vec3::new(0.0, 0.0, -1.0), 10.0)
            .unwrap();
        assert!((from_above.distance - 1.0).abs() < 1e-6);
        assert!(!from_above.from_inside);
        assert_eq!(
            bvh.nearest(Vec3::new(0.25, 0.5, 0.0), Vec3::new(0.0, 0.0, 1.0), 0.5),
            None
        );
        assert_eq!(
            bvh.nearest(Vec3::new(1.5, 0.5, 0.0), Vec3::new(0.0, 0.0, 1.0), 10.0),
            None
        );
        let far = bvh
            .nearest(Vec3::new(150.25, 0.5, 0.0), Vec3::new(0.0, 0.0, 1.0), 10.0)
            .unwrap();
        assert!((far.distance - 1.0).abs() < 1e-6);
    }

    /// Faces of the first cut, with weights as their texture coordinates' u.
    fn cut(uv: [[f32; 2]; 3]) -> Skin {
        Skin::Cut {
            cut: 0,
            uv,
            weights: uv.map(|[u, _]| u),
            number: 7,
        }
    }

    #[test]
    fn a_ray_passes_where_a_surface_has_a_hole() {
        // A 2 x 2 texture: opaque on the left half (u < 0.5), clear on the right.
        let picture = Picture::new(2, 2, vec![255, 0, 255, 0]).unwrap();
        let all = There {
            from: 0.0,
            to: 1.0,
            stops: 1.0,
        };
        let mut there = vec![There::NOWHERE; 256];
        there[255] = all;
        let bvh = Bvh::build(
            &square(cut),
            holes(vec![picture], vec![Layer::plain(0)], there),
        );
        let up = Vec3::new(0.0, 0.0, 1.0);
        assert!(bvh.nearest(Vec3::new(0.25, 0.4, 0.0), up, 10.0).is_some());
        assert!(bvh.nearest(Vec3::new(0.25, 0.8, 0.0), up, 10.0).is_some());
        assert_eq!(bvh.nearest(Vec3::new(0.75, 0.4, 0.0), up, 10.0), None);
        assert_eq!(bvh.nearest(Vec3::new(0.75, 0.8, 0.0), up, 10.0), None);
        // Torn by its painted weight alone: there from 0.3 to 0.6.
        let painted = There {
            from: 0.3,
            to: 0.6,
            stops: 1.0,
        };
        let bvh = Bvh::build(&square(cut), holes(Vec::new(), Vec::new(), vec![painted]));
        let met = |x: f32| bvh.any(Vec3::new(x, 0.9, 0.0), up, 10.0, Ray::Eye);
        assert_eq!(
            [0.29, 0.31, 0.59, 0.61].map(met),
            [false, true, true, false]
        );
    }

    #[test]
    fn paint_is_not_there_from_behind_but_to_an_eye() {
        // Its front looks down.
        let there = holes(Vec::new(), Vec::new(), vec![There::always(1.0)]);
        let met = |sides: Sides, up: f32, ray: Ray| {
            [cut as fn(_) -> _, |_| Skin::Solid].map(|skin| {
                let of = |face: Face| Face { sides, ..face };
                let faces: Vec<Face> = square(skin).into_iter().map(of).collect();
                let bvh = Bvh::build(&faces, there.clone());
                let from = Vec3::new(0.25, 0.4, 1.0 - up);
                let mut crossings = Vec::new();
                bvh.crossings(from, Vec3::new(0.0, 0.0, up), 10.0, ray, &mut crossings);
                !crossings.is_empty()
            })
        };
        let light = Ray::Light(0);
        assert_eq!(met(Sides::Paint, 1.0, light), [false; 2], "from behind");
        assert_eq!(met(Sides::Paint, -1.0, light), [true; 2], "from its front");
        assert_eq!(met(Sides::Paint, 1.0, Ray::Eye), [true; 2]);
        for sides in [Sides::Front, Sides::Both] {
            assert_eq!(met(sides, 1.0, light), [true; 2], "what casts a shadow");
        }
    }

    #[test]
    fn a_pane_stops_its_share_of_the_light_and_no_eye() {
        let holes = holes(Vec::new(), Vec::new(), vec![There::always(0.45)]);
        let of = |number: u32| -> Vec<Face> {
            let numbered = |face: Face| Face {
                skin: match face.skin {
                    Skin::Cut {
                        cut, uv, weights, ..
                    } => Skin::Cut {
                        cut,
                        uv,
                        weights,
                        number,
                    },
                    Skin::Solid => Skin::Solid,
                },
                ..face
            };
            let behind = Vec3::new(0.0, 0.0, number as f32);
            moved(square(cut), behind).map(numbered).collect()
        };
        let stopped = |faces: &[Face], seen: &dyn Fn(u32) -> Ray| {
            let bvh = Bvh::build(faces, holes.clone());
            let mut crossings = Vec::new();
            let (from, up) = (Vec3::new(0.25, 0.4, 0.0), Vec3::new(0.0, 0.0, 1.0));
            let met = |direction: &u32| {
                bvh.crossings(from, up, 100.0, seen(*direction), &mut crossings);
                !crossings.is_empty()
            };
            (0..256).filter(met).count() as f32 / 256.0
        };
        let light = |direction: u32| Ray::Light(direction);
        for number in 0..40 {
            let share = stopped(&of(number), &light);
            assert!((share - 0.45).abs() < 0.005, "{number}: {share}");
        }
        // Behind one another each takes its share of what is left.
        let two = |number: u32| stopped(&[of(number), of(number + 1)].concat(), &light);
        let shares: Vec<f32> = (0..40).map(two).collect();
        let (both, mean) = (1.0 - 0.55 * 0.55, shares.iter().sum::<f32>() / 40.0);
        assert!((mean - both).abs() < 0.015, "{mean}");
        assert!(
            shares.iter().all(|share| (share - both).abs() < 0.12),
            "{shares:?}"
        );
        assert_eq!(stopped(&[of(0), of(1)].concat(), &|_| Ray::Eye), 0.0);
        // By the numbers faces get from where they lie (a row of cards a centimetre apart), as by any.
        let card = |at: u32| {
            let aside = Vec3::new(0.01 * at as f32, 0.0, 0.0);
            number_of(&square(cut)[0].corners.map(|corner| corner + aside))
        };
        let numbers: Vec<u32> = (0..41).map(card).collect();
        let kinds: std::collections::BTreeSet<&u32> = numbers.iter().collect();
        assert_eq!((kinds.len(), card(7)), (41, numbers[7]));
        let pair = |two: &[u32]| {
            let at = |depth: f32, number: u32| {
                of(number).into_iter().map(move |face| Face {
                    corners: (face.corners).map(|corner| Vec3::new(corner.x, corner.y, depth)),
                    ..face
                })
            };
            let faces: Vec<Face> = at(1.0, two[0]).chain(at(2.0, two[1])).collect();
            stopped(&faces, &light)
        };
        let mean = numbers.windows(2).map(pair).sum::<f32>() / 40.0;
        assert!((mean - both).abs() < 0.015, "{mean}");
    }
}
