//! A bounding volume hierarchy over a scene's faces, for the nearest one a short ray meets.

use crate::math::Vec3;

/// A texture's alpha, for the faces drawn through an alpha test.
#[derive(Clone)]
pub struct AlphaMap {
    width: u32,
    height: u32,
    alpha: Vec<u8>,
}

impl AlphaMap {
    /// `None` unless `alpha` is `width * height` texels, rows from the top, and there is at least one.
    pub fn new(width: u32, height: u32, alpha: Vec<u8>) -> Option<Self> {
        (width > 0 && height > 0 && alpha.len() == width as usize * height as usize).then_some(
            Self {
                width,
                height,
                alpha,
            },
        )
    }

    /// The alpha at a texture coordinate; the texture repeats.
    pub fn at(&self, [u, v]: [f32; 2]) -> u8 {
        let texel = |coordinate: f32, side: u32| {
            (((coordinate - coordinate.floor()) * side as f32) as u32).min(side - 1)
        };
        self.alpha[(texel(v, self.height) * self.width + texel(u, self.width)) as usize]
    }

    /// Its lowest alpha: at or over a material's reference, the alpha test cuts nothing.
    pub fn lowest(&self) -> u8 {
        self.alpha.iter().copied().min().unwrap_or(255)
    }

    pub fn texels(&self) -> &[u8] {
        &self.alpha
    }

    /// Its width in texels (its height is its texels over this).
    pub fn width(&self) -> u32 {
        self.width
    }
}

/// How a face stops a ray.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Skin {
    Solid,
    /// Only where its texture's alpha (map `map` of the scene's) is at least `reference`, as the game's alpha test draws it.
    Cutout {
        uv: [[f32; 2]; 3],
        map: u32,
        reference: u8,
    },
}

impl Skin {
    /// Whether a ray that meets the face at the weights `u` and `v` of its second and third corners goes on through it.
    /// The one place that says so: both walks (this module's and `beam`'s) ask it.
    #[inline(always)]
    pub fn passes(&self, maps: &[AlphaMap], u: f32, v: f32) -> bool {
        match self {
            Self::Solid => false,
            Self::Cutout { uv, map, reference } => {
                let w = 1.0 - u - v;
                let at = [
                    w * uv[0][0] + u * uv[1][0] + v * uv[2][0],
                    w * uv[0][1] + u * uv[1][1] + v * uv[2][1],
                ];
                maps[*map as usize].at(at) < *reference
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face {
    /// Its normal `(b - a) × (c - a)` faces out of the model.
    pub corners: [Vec3; 3],
    pub skin: Skin,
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
}

pub struct Bvh {
    pub(crate) nodes: Vec<Node>,
    pub(crate) triangles: Vec<Triangle>,
    pub(crate) maps: Vec<AlphaMap>,
}

/// The nearest face a ray meets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub distance: f32,
    /// Whether the ray runs along the face's normal: it met the face from inside its model.
    pub from_inside: bool,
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
    pub fn build(faces: &[Face], maps: Vec<AlphaMap>) -> Self {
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
                } = faces[face as usize];
                Triangle {
                    a,
                    edge1: b - a,
                    edge2: c - a,
                    skin,
                }
            })
            .collect();
        Self {
            nodes: builder.nodes,
            triangles,
            maps,
        }
    }

    pub fn len(&self) -> usize {
        self.triangles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.triangles.is_empty()
    }

    /// Whether a face's box touches the one from `low` to `high`, or nearly (a leaf's box is taken for its faces').
    pub fn touches(&self, low: [f32; 3], high: [f32; 3]) -> bool {
        let mut stack = vec![0u32];
        while let Some(index) = stack.pop() {
            let Some(node) = self.nodes.get(index as usize) else {
                continue;
            };
            if (0..3).any(|axis| node.max[axis] < low[axis] || node.min[axis] > high[axis]) {
                continue;
            }
            if node.count > 0 {
                return true;
            }
            stack.extend([index + 1, node.at]);
        }
        false
    }

    /// The nearest face the ray from `origin` along the unit `direction` meets within `reach`.
    pub fn nearest(&self, origin: Vec3, direction: Vec3, reach: f32) -> Option<Hit> {
        self.walk(origin, direction, reach, false, 0.0)
    }

    /// As [`Bvh::nearest`], passing through the backs of faces nearer than `skip`.
    pub fn nearest_past(
        &self,
        origin: Vec3,
        direction: Vec3,
        reach: f32,
        skip: f32,
    ) -> Option<Hit> {
        self.walk(origin, direction, reach, false, skip)
    }

    /// Whether the ray meets any face within `reach`.
    pub fn any(&self, origin: Vec3, direction: Vec3, reach: f32) -> bool {
        self.walk(origin, direction, reach, true, 0.0).is_some()
    }

    /// Where the ray enters node `index`'s box, when it does before `best`.
    fn entry(&self, index: u32, from: [f32; 3], inverse: [f32; 3], best: f32) -> Option<f32> {
        let node = &self.nodes[index as usize];
        let (mut near, mut far) = (0.0f32, best);
        for axis in 0..3 {
            let t0 = (node.min[axis] - from[axis]) * inverse[axis];
            let t1 = (node.max[axis] - from[axis]) * inverse[axis];
            near = near.max(t0.min(t1));
            far = far.min(t0.max(t1));
        }
        (near <= far).then_some(near)
    }

    /// The nearest face the ray meets within `reach`, or with `first` the first one the walk finds. The nearer of
    /// a node's two children is walked first, so a far box is seldom opened once a near face is found.
    fn walk(
        &self,
        origin: Vec3,
        direction: Vec3,
        reach: f32,
        first: bool,
        skip: f32,
    ) -> Option<Hit> {
        if self.nodes.is_empty() {
            return None;
        }
        let from = origin.array();
        let inverse = direction.array().map(|d| 1.0 / d);
        let mut best = reach;
        let mut hit = None;
        let mut stack = [(0u32, 0.0f32); STACK];
        let mut depth = 0;
        if let Some(near) = self.entry(0, from, inverse, best) {
            stack[0] = (0, near);
            depth = 1;
        }
        while depth > 0 {
            depth -= 1;
            let (index, near) = stack[depth];
            if near >= best {
                continue;
            }
            let node = &self.nodes[index as usize];
            if node.count == 0 {
                let (left, right) = (index + 1, node.at);
                match (
                    self.entry(left, from, inverse, best),
                    self.entry(right, from, inverse, best),
                ) {
                    (Some(a), Some(b)) => {
                        let (nearer, farther) = if a <= b {
                            ((left, a), (right, b))
                        } else {
                            ((right, b), (left, a))
                        };
                        stack[depth] = farther;
                        stack[depth + 1] = nearer;
                        depth += 2;
                    }
                    (Some(a), None) => {
                        stack[depth] = (left, a);
                        depth += 1;
                    }
                    (None, Some(b)) => {
                        stack[depth] = (right, b);
                        depth += 1;
                    }
                    (None, None) => {}
                }
                continue;
            }
            for triangle in &self.triangles[node.at as usize..(node.at + node.count) as usize] {
                // Möller-Trumbore. det = edge1 · (direction × edge2) = -direction · (edge1 × edge2): negative when the
                // ray runs along the normal.
                let p = direction.cross(triangle.edge2);
                let det = triangle.edge1.dot(p);
                if det.abs() < 1e-12 {
                    continue;
                }
                let inv = 1.0 / det;
                let s = origin - triangle.a;
                let u = s.dot(p) * inv;
                if !(0.0..=1.0).contains(&u) {
                    continue;
                }
                let q = s.cross(triangle.edge1);
                let v = direction.dot(q) * inv;
                if v < 0.0 || u + v > 1.0 {
                    continue;
                }
                let t = triangle.edge2.dot(q) * inv;
                if t <= 0.0 || t >= best || (det < 0.0 && t < skip) {
                    continue;
                }
                if triangle.skin.passes(&self.maps, u, v) {
                    continue;
                }
                best = t;
                hit = Some(Hit {
                    distance: t,
                    from_inside: det < 0.0,
                });
                if first {
                    return hit;
                }
            }
        }
        hit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A unit square in the plane z = 1 whose normal `(b - a) × (c - a)` points to +z, its texture coordinates its x and y.
    fn square(skin: fn([[f32; 2]; 3]) -> Skin) -> Vec<Face> {
        let corner = |x: f32, y: f32| Vec3::new(x, y, 1.0);
        let face = |a: [f32; 2], b: [f32; 2], c: [f32; 2]| Face {
            corners: [corner(a[0], a[1]), corner(b[0], b[1]), corner(c[0], c[1])],
            skin: skin([a, b, c]),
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
        let bvh = Bvh::build(&faces, Vec::new());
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

    #[test]
    fn a_ray_passes_where_the_alpha_test_cuts() {
        // A 2 x 2 texture: opaque on the left half (u < 0.5), clear on the right.
        let map = AlphaMap::new(2, 2, vec![255, 0, 255, 0]).unwrap();
        let faces = square(|uv| Skin::Cutout {
            uv,
            map: 0,
            reference: 128,
        });
        let bvh = Bvh::build(&faces, vec![map]);
        let up = Vec3::new(0.0, 0.0, 1.0);
        assert!(bvh.nearest(Vec3::new(0.25, 0.4, 0.0), up, 10.0).is_some());
        assert!(bvh.nearest(Vec3::new(0.25, 0.8, 0.0), up, 10.0).is_some());
        assert_eq!(bvh.nearest(Vec3::new(0.75, 0.4, 0.0), up, 10.0), None);
        assert_eq!(bvh.nearest(Vec3::new(0.75, 0.8, 0.0), up, 10.0), None);
    }
}
