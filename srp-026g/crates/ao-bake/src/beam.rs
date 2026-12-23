//! The rays of points beside each other, traced together: the same answers as [`Bvh::nearest_past`] and
//! [`Bvh::any`] give each ray, many at a time.
//!
//! The points of a patch of surface ask the same directions, so for one direction their rays run side by side. Up to
//! [`RAYS`] of them are a beam. The beam walks a tree of eight children a node, each node's eight boxes tested at
//! once against the space the whole beam sweeps; that test only ever says too much. At a leaf every ray is tested by
//! itself, eight at once, against the leaf's box and then its triangles, by the operations of [`Bvh::nearest_past`]
//! in their order. A ray that enters a leaf's box enters every box around it, so it meets here the triangles it
//! meets there. Of two faces at the very same distance (a sheet's two sides) it names the one that faces the ray,
//! where [`Bvh::nearest_past`] names the one its walk comes to first; nothing else differs.
//!
//! Before its directions, a patch finds the parts of the tree within reach of it and over its plane once
//! ([`Beam::new`]). With none, every ray of it is open.

use std::simd::cmp::{SimdPartialEq, SimdPartialOrd};
use std::simd::num::SimdFloat;
use std::simd::{Mask, Select, f32x8};
use std::sync::Arc;

use crate::bvh::{AlphaMap, Bvh, Crossing, Hit, Sides, Skin};
use crate::math::Vec3;

pub const WIDTH: usize = 8;
/// The most rays of a beam.
pub const RAYS: usize = 64;
pub const PACKETS: usize = RAYS / WIDTH;
/// The parts of the tree a patch starts from, at most.
const PARTS: usize = 64;
/// How much farther than a ray's nearest face a box is still opened, metres: over the rounding between a face's
/// distance and its box's, so that every face at the nearest distance is seen whatever the order.
const LEVEL: f32 = 0.0005;
/// What a beam's space is widened by, metres: over what rounding can move a box or a ray in a map.
const SLACK: f32 = 0.0005;

pub type Lanes = Mask<i32, WIDTH>;

/// A part of the tree.
#[derive(Clone, Copy, Default)]
pub enum Part {
    #[default]
    Empty,
    Node(u32),
    Leaf(u32),
}

/// A leaf: its box and its triangles.
struct Leaf {
    min: [f32; 3],
    max: [f32; 3],
    first: u32,
    count: u32,
}

/// Eight boxes and what is in each; one with nothing in it is met by no beam.
#[derive(Clone)]
struct Node {
    min: [f32x8; 3],
    max: [f32x8; 3],
    parts: [Part; WIDTH],
}

impl Node {
    const EMPTY: Self = Self {
        min: [f32x8::splat(f32::INFINITY); 3],
        max: [f32x8::splat(f32::NEG_INFINITY); 3],
        parts: [Part::Empty; WIDTH],
    };

    fn set(&mut self, lane: usize, held: &Held) {
        for axis in 0..3 {
            self.min[axis][lane] = held.min[axis];
            self.max[axis][lane] = held.max[axis];
        }
        self.parts[lane] = held.part;
    }

    fn get(&self, lane: usize) -> Held {
        Held {
            min: self.min.map(|side| side[lane]),
            max: self.max.map(|side| side[lane]),
            part: self.parts[lane],
        }
    }
}

/// A part with its box.
#[derive(Clone, Copy)]
struct Held {
    min: [f32; 3],
    max: [f32; 3],
    part: Part,
}

#[derive(Clone, Copy)]
struct Triangle {
    a: [f32; 3],
    edge1: [f32; 3],
    edge2: [f32; 3],
    solid: bool,
    sides: Sides,
    /// Its index in the list the tree was built from.
    face: u32,
}

/// The tree the beams walk: a [`Bvh`]'s leaves under nodes of eight.
pub struct Wide {
    nodes: Vec<Node>,
    leaves: Vec<Leaf>,
    triangles: Vec<Triangle>,
    skins: Vec<Skin>,
    maps: Arc<[AlphaMap]>,
}

impl Wide {
    pub fn new(bvh: &Bvh) -> Self {
        let mut wide = Self {
            nodes: Vec::with_capacity(bvh.nodes.len() / 8 + 1),
            leaves: Vec::with_capacity(bvh.nodes.len() / 2 + 1),
            triangles: bvh
                .triangles
                .iter()
                .map(|triangle| Triangle {
                    a: triangle.a.array(),
                    edge1: triangle.edge1.array(),
                    edge2: triangle.edge2.array(),
                    solid: triangle.skin == Skin::Solid,
                    sides: triangle.sides,
                    face: triangle.face,
                })
                .collect(),
            skins: bvh.triangles.iter().map(|triangle| triangle.skin).collect(),
            maps: bvh.maps.clone(),
        };
        if !bvh.nodes.is_empty() {
            wide.gather(bvh, 0);
        }
        wide
    }

    /// Makes the node of the binary node `top`: its descendants, the largest opened first, until there are eight.
    fn gather(&mut self, bvh: &Bvh, top: u32) -> u32 {
        let area = |index: u32| {
            let node = &bvh.nodes[index as usize];
            let d: [f32; 3] = core::array::from_fn(|axis| node.max[axis] - node.min[axis]);
            d[0] * d[1] + d[1] * d[2] + d[2] * d[0]
        };
        let mut found = vec![top];
        while found.len() < WIDTH {
            let Some(at) = (0..found.len())
                .filter(|&at| bvh.nodes[found[at] as usize].count == 0)
                .max_by(|&a, &b| area(found[a]).total_cmp(&area(found[b])))
            else {
                break;
            };
            let opened = found[at];
            // In the binary tree's order, left before right.
            found.splice(at..=at, [opened + 1, bvh.nodes[opened as usize].at]);
        }
        let index = self.nodes.len();
        self.nodes.push(Node::EMPTY);
        for (lane, &child) in found.iter().enumerate() {
            let node = &bvh.nodes[child as usize];
            let part = if node.count > 0 {
                self.leaves.push(Leaf {
                    min: node.min,
                    max: node.max,
                    first: node.at,
                    count: node.count,
                });
                Part::Leaf(self.leaves.len() as u32 - 1)
            } else {
                Part::Node(self.gather(bvh, child))
            };
            self.nodes[index].set(
                lane,
                &Held {
                    min: node.min,
                    max: node.max,
                    part,
                },
            );
        }
        index as u32
    }
}

impl Wide {
    /// The nearest face one ray meets nearer than `reach`. Of two at the same distance the one towards the ray, as for
    /// a beam's: [`Bvh::nearest`] takes the one its tree has first, which another scene's tree may not.
    pub fn nearest(
        &self,
        origin: Vec3,
        direction: Vec3,
        reach: f32,
        stack: &mut Stack,
    ) -> Option<Hit> {
        let mut rays = [Rays {
            distance: f32x8::splat(reach),
            ..Rays::one(direction)
        }];
        eight_wide(
            #[inline(always)]
            || Beam::once(self, &[origin]).walk::<false>(&mut rays, 0.0, stack),
        );
        let [ray] = rays;
        (ray.distance[0] < reach).then(|| Hit {
            distance: ray.distance[0],
            from_inside: ray.inside.test(0),
        })
    }

    /// Where a face hides a ray's origin from an eye `reach` along it, if one does: any that is drawn to an eye beyond
    /// it, but for the backs nearer than `skip`. There is one when [`Bvh::hidden_from`] is less than `reach`.
    #[inline(always)]
    pub fn hidden(
        &self,
        origin: Vec3,
        direction: Vec3,
        reach: f32,
        skip: f32,
        stack: &mut Stack,
    ) -> Option<f32> {
        let inverse = direction.array().map(|d| 1.0 / d);
        let ray = (origin, direction, inverse);
        let from = origin.array().map(f32x8::splat);
        let over = inverse.map(f32x8::splat);
        stack.clear();
        if !self.nodes.is_empty() {
            stack.push((Part::Node(0), 0.0));
        }
        while let Some((part, _)) = stack.pop() {
            match part {
                Part::Empty => {}
                Part::Node(index) => {
                    let node = &self.nodes[index as usize];
                    let (mut near, mut far) = (f32x8::splat(0.0), f32x8::splat(reach + LEVEL));
                    for axis in 0..3 {
                        let t0 = (node.min[axis] - from[axis]) * over[axis];
                        let t1 = (node.max[axis] - from[axis]) * over[axis];
                        near = larger(near, smaller(t0, t1));
                        far = smaller(far, larger(t0, t1));
                    }
                    push(near.simd_le(far).to_bitmask(), near, node, stack);
                }
                Part::Leaf(index) => {
                    let hidden = self.hidden_at(index, ray, reach, skip);
                    if hidden.is_some() {
                        return hidden;
                    }
                }
            }
        }
        None
    }

    /// The operations of [`Bvh::hidden_from`] at a leaf.
    #[inline(always)]
    fn hidden_at(
        &self,
        leaf: u32,
        (origin, direction, inverse): (Vec3, Vec3, [f32; 3]),
        reach: f32,
        skip: f32,
    ) -> Option<f32> {
        let leaf = &self.leaves[leaf as usize];
        let from = origin.array();
        let (mut near, mut far) = (0.0f32, reach);
        for axis in 0..3 {
            let t0 = (leaf.min[axis] - from[axis]) * inverse[axis];
            let t1 = (leaf.max[axis] - from[axis]) * inverse[axis];
            near = near.max(t0.min(t1));
            far = far.min(t0.max(t1));
        }
        if near > far {
            return None;
        }
        (leaf.first as usize..(leaf.first + leaf.count) as usize).find_map(|index| {
            let triangle = &self.triangles[index];
            let [edge1, edge2] = [triangle.edge1, triangle.edge2].map(Vec3::from_array);
            let p = direction.cross(edge2);
            let det = edge1.dot(p);
            let back = det < 0.0;
            if det.abs() < 1e-12 || (!back && triangle.sides == Sides::Front) {
                return None;
            }
            let inv = 1.0 / det;
            let s = origin - Vec3::from_array(triangle.a);
            let u = s.dot(p) * inv;
            if !(0.0..=1.0).contains(&u) {
                return None;
            }
            let q = s.cross(edge1);
            let v = direction.dot(q) * inv;
            let t = edge2.dot(q) * inv;
            let hides = v >= 0.0
                && u + v <= 1.0
                && t > 0.0
                && t < reach
                && (!back || t >= skip)
                && !self.skins[index].passes(&self.maps, u, v);
            hides.then_some(t)
        })
    }
}

/// Pushes the parts of `node` in the lanes `met`, the nearest last.
#[inline(always)]
fn push(mut met: u64, near: f32x8, node: &Node, stack: &mut Stack) {
    let first = stack.len();
    while met != 0 {
        let lane = met.trailing_zeros() as usize;
        met &= met - 1;
        let entry = (node.parts[lane], near[lane]);
        let mut at = stack.len();
        stack.push(entry);
        while at > first && stack[at - 1].1 <= entry.1 {
            stack[at] = stack[at - 1];
            at -= 1;
        }
        stack[at] = entry;
    }
}

/// Eight points, one a lane.
#[derive(Clone, Copy, Default)]
pub struct Eight {
    pub x: f32x8,
    pub y: f32x8,
    pub z: f32x8,
}

impl Eight {
    pub fn of(points: impl Iterator<Item = Vec3>) -> Self {
        let mut out = Self::default();
        for (lane, point) in points.enumerate() {
            out.x[lane] = point.x;
            out.y[lane] = point.y;
            out.z[lane] = point.z;
        }
        out
    }

    #[inline(always)]
    pub fn set(&mut self, lane: usize, value: Vec3) {
        (self.x[lane], self.y[lane], self.z[lane]) = (value.x, value.y, value.z);
    }

    #[inline(always)]
    pub fn get(&self, lane: usize) -> Vec3 {
        Vec3::new(self.x[lane], self.y[lane], self.z[lane])
    }

    #[inline(always)]
    fn axes(&self) -> [f32x8; 3] {
        [self.x, self.y, self.z]
    }

    #[inline(always)]
    pub fn dot(&self, other: &Self) -> f32x8 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    #[inline(always)]
    pub fn cross(&self, other: &Self) -> Self {
        Self {
            x: self.y * other.z - self.z * other.y,
            y: self.z * other.x - self.x * other.z,
            z: self.x * other.y - self.y * other.x,
        }
    }

    #[inline(always)]
    pub fn splat([x, y, z]: [f32; 3]) -> Self {
        Self {
            x: f32x8::splat(x),
            y: f32x8::splat(y),
            z: f32x8::splat(z),
        }
    }
}

/// `f32::max` and `f32::min` of numbers.
#[inline(always)]
fn larger(a: f32x8, b: f32x8) -> f32x8 {
    b.simd_gt(a).select(b, a)
}

#[inline(always)]
fn smaller(a: f32x8, b: f32x8) -> f32x8 {
    b.simd_lt(a).select(b, a)
}

/// A packet's rays along one direction a lane, and what they met.
#[derive(Clone, Copy)]
pub struct Rays {
    pub direction: Eight,
    /// The rays that are asked.
    pub asked: Lanes,
    /// The nearest face's distance; the reach, where none is met.
    pub distance: f32x8,
    /// Whether that face was met from inside its model.
    pub inside: Lanes,
}

/// The space one direction's rays sweep, for the nodes' test: along each axis, which of a box's sides the beam
/// passes first and the lines that pass each soonest and last.
struct Sweep {
    axes: [Axis; 3],
}

#[derive(Clone, Copy)]
struct Axis {
    way: Way,
    /// The origins' lowest and highest coordinate, and one over the directions' lowest and highest part.
    low: f32x8,
    high: f32x8,
    slowest: f32x8,
    fastest: f32x8,
}

#[derive(Clone, Copy)]
enum Way {
    Up,
    Down,
    /// Some rays go up the axis and some down.
    Both,
}

impl Sweep {
    #[inline(always)]
    fn new(low: [f32; 3], high: [f32; 3], packets: &[Rays]) -> Self {
        let mut least = [f32x8::splat(f32::INFINITY); 3];
        let mut most = [f32x8::splat(f32::NEG_INFINITY); 3];
        for rays in packets {
            for (axis, part) in rays.direction.axes().into_iter().enumerate() {
                least[axis] = smaller(least[axis], rays.asked.select(part, least[axis]));
                most[axis] = larger(most[axis], rays.asked.select(part, most[axis]));
            }
        }
        Self {
            axes: core::array::from_fn(|axis| {
                let (least, most) = (
                    least[axis]
                        .to_array()
                        .into_iter()
                        .fold(f32::INFINITY, |a, b| if b < a { b } else { a }),
                    most[axis]
                        .to_array()
                        .into_iter()
                        .fold(f32::NEG_INFINITY, |a, b| if b > a { b } else { a }),
                );
                let (way, least, most) = if least > 0.0 {
                    (Way::Up, least, most)
                } else if most < 0.0 {
                    (Way::Down, least, most)
                } else {
                    (Way::Both, least.min(-1e-20), most.max(1e-20))
                };
                Axis {
                    way,
                    low: f32x8::splat(low[axis]),
                    high: f32x8::splat(high[axis]),
                    slowest: f32x8::splat(1.0 / least),
                    fastest: f32x8::splat(1.0 / most),
                }
            }),
        }
    }

    /// Which of the node's boxes some ray may enter before `reach`, and where the first could. A ray is in a box's
    /// span of an axis from `min <= high + t * most` until `low + t * least <= max`.
    #[inline(always)]
    fn meets(&self, node: &Node, reach: f32) -> (u64, f32x8) {
        let (mut near, mut far) = (f32x8::splat(0.0), f32x8::splat(reach));
        for (axis, sweep) in self.axes.iter().enumerate() {
            let over_min = (node.min[axis] - sweep.high) * sweep.fastest;
            let under_max = (node.max[axis] - sweep.low) * sweep.slowest;
            match sweep.way {
                Way::Up => {
                    near = larger(near, over_min);
                    far = smaller(far, under_max);
                }
                Way::Down => {
                    near = larger(near, under_max);
                    far = smaller(far, over_min);
                }
                Way::Both => near = larger(near, larger(over_min, under_max)),
            }
        }
        (near.simd_le(far).to_bitmask(), near)
    }
}

/// Points beside each other whose rays go together, and the parts of the tree they can meet.
pub struct Beam<'a> {
    wide: &'a Wide,
    origins: Vec<Eight>,
    low: [f32; 3],
    high: [f32; 3],
    /// The parts within reach, eight a node.
    start: Vec<Node>,
}

/// What a walk has left to do: a part, and where the beam could enter it.
pub type Stack = Vec<(Part, f32)>;

impl<'a> Beam<'a> {
    /// Of the points `origins` (at most [`RAYS`]) whose rays look `reach` far. `over`: a direction and the least
    /// value along it that any point of any of their rays has.
    pub fn new(wide: &'a Wide, origins: &[Vec3], reach: f32, over: Option<(Vec3, f32)>) -> Self {
        let mut beam = Self::around(wide, origins);
        beam.find(reach + SLACK, over);
        beam
    }

    fn around(wide: &'a Wide, origins: &[Vec3]) -> Self {
        assert!(origins.len() <= RAYS);
        let (mut low, mut high) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for origin in origins {
            for (axis, value) in origin.array().into_iter().enumerate() {
                low[axis] = low[axis].min(value - SLACK);
                high[axis] = high[axis].max(value + SLACK);
            }
        }
        Self {
            wide,
            origins: origins
                .chunks(WIDTH)
                // A lane with no point of its own repeats the first: its rays are never asked.
                .map(|chunk| {
                    Eight::of((0..WIDTH).map(|lane| *chunk.get(lane).unwrap_or(&chunk[0])))
                })
                .collect(),
            low,
            high,
            start: Vec::new(),
        }
    }

    /// Of points whose rays each go their own way and are asked once: it starts at the top.
    pub fn once(wide: &'a Wide, origins: &[Vec3]) -> Self {
        let mut beam = Self::around(wide, origins);
        beam.start.extend(wide.nodes.first().cloned());
        beam
    }

    pub fn origins(&self) -> &[Eight] {
        &self.origins
    }

    /// Whether no ray of it can meet a face.
    pub fn is_clear(&self) -> bool {
        self.start.is_empty()
    }

    /// The parts of the tree within reach, opened from the top until there are [`PARTS`] or only leaves.
    fn find(&mut self, reach: f32, over: Option<(Vec3, f32)>) {
        if self.wide.nodes.is_empty() {
            return;
        }
        let within = |held: &Held| {
            let mut apart = 0.0f32;
            for axis in 0..3 {
                let gap = (held.min[axis] - self.high[axis])
                    .max(self.low[axis] - held.max[axis])
                    .max(0.0);
                apart += gap * gap;
            }
            apart <= reach * reach
                && over.is_none_or(|(normal, least)| {
                    let normal = normal.array();
                    (0..3)
                        .map(|axis| {
                            normal[axis]
                                * if normal[axis] > 0.0 {
                                    held.max[axis]
                                } else {
                                    held.min[axis]
                                }
                        })
                        .sum::<f32>()
                        >= least - SLACK
                })
        };
        let mut done: Vec<Held> = Vec::new();
        let mut open: std::collections::VecDeque<u32> = [0].into();
        while let Some(node) = open.pop_front() {
            let node = &self.wide.nodes[node as usize];
            for lane in 0..WIDTH {
                let held = node.get(lane);
                match held.part {
                    Part::Empty => {}
                    Part::Leaf(_) if within(&held) => done.push(held),
                    Part::Node(index) if within(&held) => {
                        // Room for what is still to be opened, each up to eight parts.
                        if done.len() + (open.len() + 1) * WIDTH <= PARTS {
                            open.push_back(index);
                        } else {
                            done.push(held);
                        }
                    }
                    _ => {}
                }
            }
        }
        self.start = done
            .chunks(WIDTH)
            .map(|chunk| {
                let mut node = Node::EMPTY;
                for (lane, held) in chunk.iter().enumerate() {
                    node.set(lane, held);
                }
                node
            })
            .collect();
    }

    /// Pushes the parts of `node` the beam may enter before `reach`, the nearest last.
    #[inline(always)]
    fn enter(sweep: &Sweep, node: &Node, reach: f32, stack: &mut Stack) {
        let (met, near) = sweep.meets(node, reach);
        push(met, near, node, stack);
    }

    /// The nearest face each asked ray meets within its `distance`, the backs of faces nearer than `skip` passed
    /// through; with `FIRST` any face, whose distance is not told: a ray that meets one is no longer asked.
    #[inline(always)]
    pub fn walk<const FIRST: bool>(&self, packets: &mut [Rays], skip: f32, stack: &mut Stack) {
        let sweep = Sweep::new(self.low, self.high, packets);
        // How far the rays that still ask look; `None` when none does.
        let farthest = |packets: &[Rays]| {
            if !packets.iter().any(|rays| rays.asked.any()) {
                return None;
            }
            let mut most = f32x8::splat(0.0);
            for rays in packets {
                most = larger(most, rays.asked.select(rays.distance, most));
            }
            Some(
                most.to_array()
                    .into_iter()
                    .fold(0.0f32, |a, b| if b > a { b } else { a }),
            )
        };
        let Some(far) = farthest(packets) else {
            return;
        };
        let mut reach = far + LEVEL;
        let inverse = inverses(packets);
        stack.clear();
        for node in &self.start {
            Self::enter(&sweep, node, reach, stack);
        }
        if self.start.len() > 1 {
            // Several nodes' parts: the nearest last.
            stack.sort_unstable_by(|a, b| b.1.total_cmp(&a.1));
        }
        while let Some((part, near)) = stack.pop() {
            if near > reach {
                continue;
            }
            match part {
                Part::Empty => {}
                Part::Node(index) => {
                    Self::enter(&sweep, &self.wide.nodes[index as usize], reach, stack);
                }
                Part::Leaf(index) => {
                    let leaf = &self.wide.leaves[index as usize];
                    let mut met = false;
                    for (at, rays) in packets.iter_mut().enumerate() {
                        met |=
                            self.leaf::<FIRST>(leaf, &self.origins[at], &inverse[at], rays, skip);
                    }
                    if met {
                        let Some(far) = farthest(packets) else {
                            return;
                        };
                        reach = far + LEVEL;
                    }
                }
            }
        }
    }

    /// The asked rays that enter a leaf's box nearer than `far`.
    #[inline(always)]
    fn entered(
        leaf: &Leaf,
        origin: &Eight,
        inverse: &[f32x8; 3],
        asked: Lanes,
        far: f32x8,
    ) -> Lanes {
        let (mut near, mut far) = (f32x8::splat(0.0), far);
        for (axis, (from, &inverse)) in origin.axes().into_iter().zip(inverse).enumerate() {
            let t0 = (f32x8::splat(leaf.min[axis]) - from) * inverse;
            let t1 = (f32x8::splat(leaf.max[axis]) - from) * inverse;
            near = larger(near, smaller(t0, t1));
            far = smaller(far, larger(t0, t1));
        }
        asked & near.simd_le(far)
    }

    /// Which of the rays `within` cross a triangle that `counts` by its distance and whether it is met from the back,
    /// and those two; the operations of `Bvh::walk`, in their order.
    #[inline(always)]
    fn crossed(
        &self,
        index: usize,
        origin: &Eight,
        direction: &Eight,
        within: Lanes,
        counts: impl Fn(f32x8, Lanes) -> Lanes,
    ) -> Option<(Lanes, f32x8, Lanes)> {
        let (zero, one) = (f32x8::splat(0.0), f32x8::splat(1.0));
        let triangle = &self.wide.triangles[index];
        let edge1 = Eight::splat(triangle.edge1);
        let edge2 = Eight::splat(triangle.edge2);
        let a = Eight::splat(triangle.a);
        let p = direction.cross(&edge2);
        let det = edge1.dot(&p);
        let inv = one / det;
        let s = Eight {
            x: origin.x - a.x,
            y: origin.y - a.y,
            z: origin.z - a.z,
        };
        let u = s.dot(&p) * inv;
        let mut met = within & u.simd_ge(zero) & u.simd_le(one);
        if !met.any() {
            return None;
        }
        let q = s.cross(&edge1);
        let v = direction.dot(&q) * inv;
        let t = edge2.dot(&q) * inv;
        let back = det.simd_lt(zero);
        met &= det.abs().simd_ge(f32x8::splat(1e-12))
            & v.simd_ge(zero)
            & (u + v).simd_le(one)
            & t.simd_gt(zero)
            & counts(t, back);
        if !triangle.solid && met.any() {
            let skin = &self.wide.skins[index];
            for lane in 0..WIDTH {
                if met.test(lane) && skin.passes(&self.wide.maps, u[lane], v[lane]) {
                    met.set(lane, false);
                }
            }
        }
        met.any().then_some((met, t, back))
    }

    /// One packet at a leaf; whether a ray met a face nearer than it had.
    #[inline(always)]
    fn leaf<const FIRST: bool>(
        &self,
        leaf: &Leaf,
        origin: &Eight,
        inverse: &[f32x8; 3],
        rays: &mut Rays,
        skip: f32,
    ) -> bool {
        let entered = Self::entered(
            leaf,
            origin,
            inverse,
            rays.asked,
            rays.distance + f32x8::splat(LEVEL),
        );
        if !entered.any() {
            return false;
        }
        let mut any = false;
        for index in leaf.first as usize..(leaf.first + leaf.count) as usize {
            let counts = |t: f32x8, back: Lanes| {
                (t.simd_lt(rays.distance) | (t.simd_eq(rays.distance) & rays.inside & !back))
                    & !(back & t.simd_lt(f32x8::splat(skip)))
            };
            let Some((met, t, back)) =
                self.crossed(index, origin, &rays.direction, entered & rays.asked, counts)
            else {
                continue;
            };
            any = true;
            if FIRST {
                rays.asked &= !met;
                if !rays.asked.any() {
                    break;
                }
            } else {
                rays.distance = met.select(t, rays.distance);
                rays.inside = (met & back) | (!met & rays.inside);
            }
        }
        any
    }

    /// Leaves asked the rays at whose ends an eye sees their origins: no face that is drawn to one beyond it lies nearer
    /// than their `distance`, but for the backs nearer than `skip`. The same as [`Bvh::hidden_from`] not less than it. A
    /// ray that is not asked any more has the distance of a face that hides its origin.
    #[inline(always)]
    pub fn seen(&self, packets: &mut [Rays], skip: f32, stack: &mut Stack) {
        let mut reach = f32::NEG_INFINITY;
        for rays in packets.iter() {
            for lane in (0..WIDTH).filter(|&lane| rays.asked.test(lane)) {
                reach = reach.max(rays.distance[lane]);
            }
        }
        if reach < 0.0 {
            return;
        }
        let reach = reach + LEVEL;
        let sweep = Sweep::new(self.low, self.high, packets);
        let inverse = inverses(packets);
        stack.clear();
        for node in &self.start {
            Self::enter(&sweep, node, reach, stack);
        }
        while let Some((part, _)) = stack.pop() {
            match part {
                Part::Empty => {}
                Part::Node(index) => {
                    Self::enter(&sweep, &self.wide.nodes[index as usize], reach, stack);
                }
                Part::Leaf(index) => {
                    let leaf = &self.wide.leaves[index as usize];
                    let mut met = false;
                    for (at, rays) in packets.iter_mut().enumerate() {
                        let (origin, far) = (&self.origins[at], rays.distance);
                        let entered = Self::entered(leaf, origin, &inverse[at], rays.asked, far);
                        if !entered.any() {
                            continue;
                        }
                        for index in leaf.first as usize..(leaf.first + leaf.count) as usize {
                            let both =
                                Lanes::splat(self.wide.triangles[index].sides == Sides::Both);
                            let drawn = |t: f32x8, back: Lanes| {
                                t.simd_lt(far)
                                    & (back | both)
                                    & !(back & t.simd_lt(f32x8::splat(skip)))
                            };
                            let within = entered & rays.asked;
                            if let Some((hidden, t, _)) =
                                self.crossed(index, origin, &rays.direction, within, drawn)
                            {
                                rays.asked &= !hidden;
                                rays.distance = hidden.select(t, rays.distance);
                                met = true;
                            }
                        }
                    }
                    if met && !packets.iter().any(|rays| rays.asked.any()) {
                        return;
                    }
                }
            }
        }
    }

    /// Every face each asked ray crosses nearer than `reach`, each told to `met` with the ray's number, in no order.
    #[inline(always)]
    pub fn crossings(
        &self,
        packets: &[Rays],
        reach: f32,
        stack: &mut Stack,
        mut met: impl FnMut(usize, Crossing),
    ) {
        if !packets.iter().any(|rays| rays.asked.any()) {
            return;
        }
        let sweep = Sweep::new(self.low, self.high, packets);
        let inverse = inverses(packets);
        stack.clear();
        for node in &self.start {
            Self::enter(&sweep, node, reach + LEVEL, stack);
        }
        while let Some((part, _)) = stack.pop() {
            match part {
                Part::Empty => {}
                Part::Node(index) => {
                    let node = &self.wide.nodes[index as usize];
                    Self::enter(&sweep, node, reach + LEVEL, stack);
                }
                Part::Leaf(index) => {
                    let leaf = &self.wide.leaves[index as usize];
                    for (at, rays) in packets.iter().enumerate() {
                        let (origin, far) = (&self.origins[at], f32x8::splat(reach));
                        let entered = Self::entered(leaf, origin, &inverse[at], rays.asked, far);
                        if !entered.any() {
                            continue;
                        }
                        for index in leaf.first as usize..(leaf.first + leaf.count) as usize {
                            let Some((lanes, t, _)) =
                                self.crossed(index, origin, &rays.direction, entered, |t, _| {
                                    t.simd_lt(far)
                                })
                            else {
                                continue;
                            };
                            let triangle = &self.wide.triangles[index];
                            let [edge1, edge2] =
                                [triangle.edge1, triangle.edge2].map(Vec3::from_array);
                            for lane in (0..WIDTH).filter(|&lane| lanes.test(lane)) {
                                met(
                                    at * WIDTH + lane,
                                    Crossing {
                                        distance: t[lane],
                                        face: triangle.face,
                                        sides: triangle.sides,
                                        at: Vec3::from_array(triangle.a),
                                        normal: edge1.cross(edge2),
                                    },
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}

/// One over each packet's directions.
#[inline(always)]
fn inverses(packets: &[Rays]) -> [[f32x8; 3]; PACKETS] {
    core::array::from_fn(|at| {
        packets.get(at).map_or([f32x8::splat(0.0); 3], |rays| {
            rays.direction.axes().map(|d| f32x8::splat(1.0) / d)
        })
    })
}

impl Rays {
    pub const NONE: Self = Self {
        direction: Eight {
            x: f32x8::splat(0.0),
            y: f32x8::splat(0.0),
            z: f32x8::splat(1.0),
        },
        asked: Lanes::splat(false),
        distance: f32x8::splat(0.0),
        inside: Lanes::splat(false),
    };

    /// One ray, in the first lane.
    pub fn one(direction: Vec3) -> Self {
        Self {
            direction: Eight::splat(direction.array()),
            asked: Lanes::from_array(core::array::from_fn(|lane| lane == 0)),
            ..Self::NONE
        }
    }
}

/// `work`, compiled for AVX2: the code of what it inlines is made eight lanes wide.
///
/// # Panics
/// On a processor without AVX2: the bake is written for eight lanes and would take days with fewer.
pub fn eight_wide<R>(work: impl FnOnce() -> R) -> R {
    #[target_feature(enable = "avx2")]
    fn run<R>(work: impl FnOnce() -> R) -> R {
        work()
    }
    assert!(
        std::arch::is_x86_feature_detected!("avx2"),
        "the bake needs a processor with AVX2"
    );
    // SAFETY: the processor has AVX2, by the line above; that is all `run` asks of its caller.
    #[allow(unsafe_code)]
    unsafe {
        run(work)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bvh::{Face, Sides};

    /// Numbers from 0 to 1, the same every run.
    fn random(seed: &mut u64) -> f32 {
        *seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (*seed >> 40) as f32 / (1u64 << 24) as f32
    }

    #[test]
    fn a_beams_rays_meet_what_each_meets_alone() {
        let mut seed = 7;
        let mut point = |around: Vec3, size: f32| {
            let mut part = || (random(&mut seed) - 0.5) * size;
            around + Vec3::new(part(), part(), part())
        };
        // 3000 triangles of up to a metre in a box of 12 m, every third cut out by a texture.
        let faces: Vec<Face> = (0..3000)
            .map(|index| {
                let middle = point(Vec3::new(100.0, 20.0, -300.0), 12.0);
                Face {
                    corners: [point(middle, 1.0), point(middle, 1.0), point(middle, 1.0)],
                    sides: Sides::Front,
                    skin: if index % 3 == 0 {
                        Skin::Cutout {
                            uv: [[0.0, 0.0], [3.0, 0.0], [0.0, 3.0]],
                            map: 0,
                            reference: 128,
                        }
                    } else {
                        Skin::Solid
                    },
                }
            })
            .collect();
        let checks = AlphaMap::new(2, 2, vec![255, 0, 0, 255]).unwrap();
        let bvh = Bvh::build(&faces, vec![checks]);
        let wide = Wide::new(&bvh);
        let mut stack = Stack::new();
        let (mut met, mut missed) = (0, 0);
        for patch in 0..200 {
            let middle = point(Vec3::new(100.0, 20.0, -300.0), 12.0);
            // 1 to 64 points in 40 cm, their rays along nearly the same direction or, at times, the same.
            let origins: Vec<Vec3> = (0..1 + patch * 7 % RAYS)
                .map(|_| point(middle, 0.4))
                .collect();
            let along = point(Vec3::default(), 2.0);
            let spread = if patch % 2 == 0 { 0.3 } else { 0.0 };
            let directions: Vec<Vec3> = origins
                .iter()
                .map(|_| {
                    let d = point(along, spread);
                    d * (1.0 / d.dot(d).sqrt())
                })
                .collect();
            let (reach, skip) = (2.0, if patch % 3 == 0 { 0.2 } else { 0.0 });
            let mut packets: Vec<Rays> = directions
                .chunks(WIDTH)
                .map(|chunk| Rays {
                    direction: Eight::of(
                        (0..WIDTH).map(|lane| *chunk.get(lane).unwrap_or(&chunk[0])),
                    ),
                    asked: Lanes::from_array(core::array::from_fn(|lane| lane < chunk.len())),
                    distance: f32x8::splat(reach),
                    inside: Lanes::splat(false),
                })
                .collect();
            let mut any = packets.clone();
            let beam = Beam::new(&wide, &origins, reach, None);
            eight_wide(|| {
                beam.walk::<false>(&mut packets, skip, &mut stack);
                beam.walk::<true>(&mut any, 0.0, &mut stack);
            });
            for (index, (&origin, &direction)) in origins.iter().zip(&directions).enumerate() {
                let (packet, lane) = (index / WIDTH, index % WIDTH);
                let rays = &packets[packet];
                match bvh.nearest_past(origin, direction, reach, skip) {
                    Some(hit) => {
                        met += 1;
                        assert_eq!(rays.distance[lane].to_bits(), hit.distance.to_bits());
                        assert_eq!(rays.inside.test(lane), hit.from_inside);
                    }
                    None => {
                        missed += 1;
                        assert_eq!(rays.distance[lane], reach);
                    }
                }
                assert_eq!(
                    any[packet].asked.test(lane),
                    !bvh.any(origin, direction, reach)
                );
            }
        }
        assert!(met > 1000 && missed > 1000, "{met} {missed}");
    }

    #[test]
    fn of_two_faces_at_one_place_the_one_towards_the_ray_is_met_whichever_is_first() {
        let v = Vec3::new;
        let [a, b, c] = [v(0.0, 0.0, 0.0), v(0.0, 0.0, 1.0), v(1.0, 0.0, 0.0)];
        let mut faces = [[a, b, c], [a, c, b]].map(|corners| Face {
            corners,
            skin: Skin::Solid,
            sides: Sides::Front,
        });
        for _ in 0..2 {
            let wide = Wide::new(&Bvh::build(&faces, Vec::new()));
            let (from, down) = (v(0.2, 0.5, 0.2), v(0.0, -1.0, 0.0));
            let hit = wide.nearest(from, down, 2.0, &mut Stack::new()).unwrap();
            assert_eq!((hit.distance, hit.from_inside), (0.5, false));
            assert!(wide.nearest(from, down, 0.5, &mut Stack::new()).is_none());
            faces.reverse();
        }
    }

    #[test]
    fn of_a_sheets_two_sides_the_one_towards_the_ray_is_met() {
        let v = Vec3::new;
        let corners = [v(-1.0, -1.0, 1.0), v(1.0, -1.0, 1.0), v(0.0, 1.0, 1.0)];
        let front = Face {
            corners,
            skin: Skin::Solid,
            sides: Sides::Front,
        };
        let back = Face {
            corners: [corners[0], corners[2], corners[1]],
            skin: Skin::Solid,
            sides: Sides::Front,
        };
        for faces in [[front, back], [back, front]] {
            let bvh = Bvh::build(&faces, Vec::new());
            let wide = Wide::new(&bvh);
            let at = [Vec3::default()];
            for toward in [1.0, -1.0] {
                let mut rays = [Rays {
                    direction: Eight::splat([0.0, 0.0, 1.0]),
                    asked: Lanes::from_array(core::array::from_fn(|lane| lane == 0)),
                    distance: f32x8::splat(3.0),
                    inside: Lanes::splat(false),
                }];
                rays[0].direction.z *= f32x8::splat(toward);
                let at = [at[0] + v(0.0, 0.0, 1.0 - toward)];
                Beam::new(&wide, &at, 3.0, None).walk::<false>(&mut rays, 0.0, &mut Stack::new());
                assert_eq!((rays[0].distance[0], rays[0].inside.test(0)), (1.0, false));
            }
        }
    }
}
