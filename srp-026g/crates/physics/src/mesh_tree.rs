//! The boxes over a mesh's triangles, in a tree: Bullet 2.79's quantized `btOptimizedBvh`, as 0.26g builds it (`build`
//! 0xC06E0, `buildTree` 0xC1A60) and walks it (`walkStacklessQuantizedTreeAgainstRay` 0xC2FF0). Which triangles a ray, a
//! sweep or a box is offered, and in which order: the order decides which of two equally near hits counts.
//!
//! Derived from Bullet Continuous Collision Detection and Physics Library,
//! Copyright (c) 2003-2006 Erwin Coumans http://continuousphysics.com/Bullet/
//!
//! This software is provided 'as-is', without any express or implied warranty. In no event will the authors
//! be held liable for any damages arising from the use of this software. Permission is granted to anyone to
//! use this software for any purpose, including commercial applications, and to alter it and redistribute it
//! freely, subject to the following restrictions:
//!
//! 1. The origin of this software must not be misrepresented; you must not claim that you wrote the original
//!    software. If you use this software in a product, an acknowledgment in the product documentation would
//!    be appreciated but is not required.
//! 2. Altered source versions must be plainly marked as such, and must not be misrepresented as being the
//!    original software.
//! 3. This notice may not be removed or altered from any source distribution.
//!
//! This file is an altered version.

use alloc::vec::Vec;

use crate::pair_detector::{Triangle, Vec3};
use crate::bounds::{AXES, Bounds, Ray, axes, lanes};

/// How far the tree's own box reaches past the triangles', m.
const ROOM_M: f32 = 1.0;
/// The steps across that box.
const STEPS: f32 = 65533.0;
/// A box thinner than this is made thicker by [`THICKER_M`] on both sides, m.
const THIN_M: f32 = 0.002;
const THICKER_M: f32 = 0.001;

/// How the tree writes a corner in 16 bits a part.
#[derive(Clone, Copy, Debug)]
struct Grid {
    bounds: Bounds,
    /// Steps a metre.
    scale: Vec3,
    /// Metres a step: one over the scale, which a walk needs at every node.
    step: Vec3,
}

impl Grid {
    /// `setQuantizationValues` 0xC1810.
    fn over(triangles: &Bounds) -> Grid {
        let bounds = Bounds { min: triangles.min.map(|a| a - ROOM_M), max: triangles.max.map(|a| a + ROOM_M) };
        let scale = axes(|k| STEPS / (bounds.max[k] - bounds.min[k]));
        Grid { bounds, scale, step: scale.map(|steps| 1.0 / steps) }
    }

    #[inline]
    fn steps(&self, point: Vec3) -> Vec3 {
        axes(|k| (point[k] - self.bounds.min[k]) * self.scale[k])
    }

    #[inline]
    fn lowest(&self, point: Vec3) -> [u16; 3] {
        let steps = self.steps(point);
        axes(|k| truncate(steps[k]) & 0xFFFE)
    }

    #[inline]
    fn highest(&self, point: Vec3) -> [u16; 3] {
        let steps = self.steps(point);
        axes(|k| truncate(steps[k] + 1.0) | 1)
    }

    /// The nearest point within the grid (`quantizeWithClamp`).
    #[inline]
    fn within(&self, point: Vec3) -> Vec3 {
        axes(|k| {
            let raised = if self.bounds.min[k] > point[k] { self.bounds.min[k] } else { point[k] };
            if raised > self.bounds.max[k] { self.bounds.max[k] } else { raised }
        })
    }

    /// `unQuantize`, where the tree is built (0xC13E7).
    fn corner(&self, steps: [u16; 3]) -> Vec3 {
        axes(|k| f32::from(steps[k]) / self.scale[k] + self.bounds.min[k])
    }

    /// `unQuantize` by one over the scale, as the walk (0xC3546) and the loop over the variance (0xC24EE) have it.
    #[inline]
    fn corner_by_inverse(&self, steps: [u16; 3]) -> Vec3 {
        axes(|k| self.bounds.min[k] + f32::from(steps[k]) * self.step[k])
    }
}

/// `cvttss2si`'s low 16 bits: what does not fit an `i32` is its lowest number.
#[inline]
fn truncate(value: f32) -> u16 {
    let whole = if (-2_147_483_648.0..2_147_483_648.0).contains(&value) { value as i32 } else { i32::MIN };
    whole as u16
}

fn middle(min: Vec3, max: Vec3) -> Vec3 {
    axes(|k| (max[k] + min[k]) * 0.5)
}

/// A node, in the 16 bytes the original has for one: a game's address space is small, and a level has a million of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Node {
    min: [u16; 3],
    max: [u16; 3],
    /// Of a leaf its triangle; of another minus the count of its subtree's nodes, itself too.
    number: i32,
}

enum Kind {
    Leaf { triangle: u32 },
    Inner { nodes: usize },
}

impl Node {
    #[inline]
    fn kind(&self) -> Kind {
        match u32::try_from(self.number) {
            Ok(triangle) => Kind::Leaf { triangle },
            Err(_) => Kind::Inner { nodes: self.number.unsigned_abs() as usize },
        }
    }

    fn middle(&self, grid: &Grid) -> Vec3 {
        middle(grid.corner(self.min), grid.corner(self.max))
    }
}

/// The nodes lie in the order of the walk: a node, all under its first child, all under its second.
#[derive(Debug)]
pub struct MeshTree {
    grid: Grid,
    nodes: Vec<Node>,
}

impl MeshTree {
    /// `triangles` in the mesh's frame, all within `bounds`.
    pub fn new(bounds: &Bounds, triangles: impl ExactSizeIterator<Item = Triangle>) -> MeshTree {
        let grid = Grid::over(bounds);
        let mut leaves = Vec::with_capacity(triangles.len());
        for (triangle, corners) in (0..).zip(triangles) {
            let Bounds { min, max } = around(&corners);
            leaves.push(Node { min: grid.lowest(min), max: grid.highest(max), number: triangle });
        }
        let mut nodes = Vec::with_capacity((2 * leaves.len()).saturating_sub(1));
        build(&grid, &mut leaves, &mut nodes);
        MeshTree { grid, nodes }
    }

    /// Offers `leaf` every triangle whose box the ray from `from` to `to` meets, in the tree's order. `swept` is the box
    /// that moves along the ray, about its own origin: [`Bounds::NONE`] for a bare ray.
    #[inline]
    #[optimize(speed)]
    pub fn on_the_way(&self, (from, to): (Vec3, Vec3), swept: &Bounds, leaf: impl FnMut(u32)) {
        let ray = Ray::between(from, to).sweeping(swept);
        let around = Bounds {
            min: axes(|k| (if from[k] > to[k] { to[k] } else { from[k] }) + swept.min[k]),
            max: axes(|k| (if to[k] > from[k] { to[k] } else { from[k] }) + swept.max[k]),
        };
        // a node's corners as `corner_by_inverse` has them, each axis in a lane
        let (low, step) = (lanes(self.grid.bounds.min), lanes(self.grid.step));
        let corner = |steps: [u16; 3]| low + lanes([f32::from(steps[0]), f32::from(steps[1]), f32::from(steps[2])]) * step;
        let met = |node: &Node| ray.meets_corners(corner(node.min), corner(node.max));
        self.walk(&around, met, leaf);
    }

    /// Offers `leaf` every triangle whose box meets a box, in the tree's order.
    pub fn within(&self, within: &Bounds, leaf: impl FnMut(u32)) {
        self.walk(within, |_| true, leaf);
    }

    /// Every triangle, in the tree's order.
    pub fn triangles(&self) -> impl Iterator<Item = u32> {
        self.nodes.iter().filter_map(|node| match node.kind() {
            Kind::Leaf { triangle } => Some(triangle),
            Kind::Inner { .. } => None,
        })
    }

    #[inline]
    #[optimize(speed)]
    fn walk(&self, within: &Bounds, wanted: impl Fn(&Node) -> bool, mut leaf: impl FnMut(u32)) {
        let lowest = self.grid.lowest(self.grid.within(within.min));
        let highest = self.grid.highest(self.grid.within(within.max));
        let mut at = 0;
        while let Some(node) = self.nodes.get(at) {
            let within = |k: usize| lowest[k] <= node.max[k] && node.min[k] <= highest[k];
            let met = within(0) && within(1) && within(2) && wanted(node);
            at += match node.kind() {
                Kind::Leaf { triangle } => {
                    if met {
                        leaf(triangle);
                    }
                    1
                }
                Kind::Inner { .. } if met => 1,
                Kind::Inner { nodes } => nodes,
            };
        }
    }
}

/// The box around a triangle, as a leaf has it (0xC0F50).
fn around(Triangle([a, b, c]): &Triangle) -> Bounds {
    let mut bounds = Bounds {
        min: axes(|k| a[k].min(b[k]).min(c[k])),
        max: axes(|k| a[k].max(b[k]).max(c[k])),
    };
    for k in AXES {
        if bounds.max[k] - bounds.min[k] < THIN_M {
            bounds.max[k] += THICKER_M;
            bounds.min[k] -= THICKER_M;
        }
    }
    bounds
}

/// `buildTree` 0xC1A60: the leaves are put in the order of the walk, and their nodes after `nodes`. No part gets fewer
/// than a third of them, so the tree is not deep.
fn build(grid: &Grid, leaves: &mut [Node], nodes: &mut Vec<Node>) {
    match leaves {
        [] => {}
        [leaf] => nodes.push(*leaf),
        _ => {
            let split = split(grid, leaves, widest_axis(grid, leaves));
            let at = nodes.len();
            nodes.push(over(grid, leaves));
            let (first, second) = leaves.split_at_mut(split);
            build(grid, first, nodes);
            build(grid, second, nodes);
            nodes[at].number = -((nodes.len() - at) as i32);
        }
    }
}

/// A node whose box is around the leaves': each corner is read from the grid and written on it again, which can move it by
/// a step or two (`mergeInternalNodeAabb` 0xC14F0).
fn over(grid: &Grid, leaves: &[Node]) -> Node {
    let mut node = Node { min: grid.lowest(grid.bounds.max), max: grid.highest(grid.bounds.min), number: 0 };
    for leaf in leaves {
        let (min, max) = (grid.lowest(grid.corner(leaf.min)), grid.highest(grid.corner(leaf.max)));
        node.min = axes(|k| node.min[k].min(min[k]));
        node.max = axes(|k| node.max[k].max(max[k]));
    }
    node
}

fn mean(grid: &Grid, leaves: &[Node]) -> Vec3 {
    let mut sum = [0.0; 3];
    for leaf in leaves {
        let middle = leaf.middle(grid);
        sum = axes(|k| sum[k] + middle[k]);
    }
    let one_by = 1.0 / leaves.len() as f32;
    sum.map(|s| s * one_by)
}

/// The axis along which the leaves' middles vary the most (`calcSplittingAxis` 0xC22F0).
fn widest_axis(grid: &Grid, leaves: &[Node]) -> usize {
    let mean = mean(grid, leaves);
    let mut variance = [0.0; 3];
    for leaf in leaves {
        let middle = middle(grid.corner_by_inverse(leaf.min), grid.corner_by_inverse(leaf.max));
        let off = axes(|k| middle[k] - mean[k]);
        variance = axes(|k| variance[k] + off[k] * off[k]);
    }
    let one_by = 1.0 / (leaves.len() as f32 - 1.0);
    let [x, y, z] = variance.map(|v| v * one_by);
    if x < y {
        if y < z { 2 } else { 1 }
    } else if x < z {
        2
    } else {
        0
    }
}

/// Puts the leaves past the mean first; how many they are, or half of all when either part would be too small
/// (`sortAndCalcSplittingIndex` 0xC1F60).
fn split(grid: &Grid, leaves: &mut [Node], axis: usize) -> usize {
    let mean = mean(grid, leaves)[axis];
    let mut split = 0;
    for at in 0..leaves.len() {
        if leaves[at].middle(grid)[axis] > mean {
            leaves.swap(at, split);
            split += 1;
        }
    }
    let third = leaves.len() / 3;
    if split <= third || split >= leaves.len() - 1 - third { leaves.len() / 2 } else { split }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use std::vec::Vec;

    use super::*;

    /// A strip of triangles along x, all in one plane.
    fn strip(count: usize) -> MeshTree {
        let at = |n: usize| n as f32;
        let bounds = Bounds { min: [0.0; 3], max: [at(count), 0.0, 1.0] };
        let triangles = (0..count).map(|n| Triangle([[at(n), 0.0, 0.0], [at(n) + 1.0, 0.0, 0.0], [at(n), 0.0, 1.0]]));
        MeshTree::new(&bounds, triangles)
    }

    fn sorted(mut triangles: Vec<u32>) -> Vec<u32> {
        triangles.sort_unstable();
        triangles
    }

    #[test]
    fn every_triangle_is_in_the_tree_and_those_past_the_mean_first() {
        let order: Vec<u32> = strip(8).triangles().collect();
        assert_eq!(sorted(order.clone()), (0..8).collect::<Vec<_>>());
        assert!(order[..4].iter().all(|&t| t >= 4), "{order:?}");
    }

    #[test]
    fn a_node_reaches_around_all_under_it() {
        let tree = strip(100);
        assert_eq!(tree.nodes.len(), 199);
        for (at, node) in tree.nodes.iter().enumerate() {
            let Kind::Inner { nodes } = node.kind() else { continue };
            for under in &tree.nodes[at..at + nodes] {
                assert!(AXES.iter().all(|&k| node.min[k] <= under.min[k] && under.max[k] <= node.max[k]));
            }
        }
    }

    #[test]
    fn a_box_and_a_ray_are_offered_what_they_meet() {
        let tree = strip(100);
        let mut offered = Vec::new();
        tree.within(&Bounds { min: [20.2, -0.5, 0.2], max: [22.8, 0.5, 0.4] }, |t| offered.push(t));
        assert_eq!(sorted(offered), [20, 21, 22]);
        let mut offered = Vec::new();
        tree.on_the_way(([50.5, 3.0, 0.5], [50.5, -3.0, 0.5]), &Bounds::NONE, |t| offered.push(t));
        assert_eq!(offered, [50]);
        let mut offered = Vec::new();
        let ball = Bounds { min: [-1.0; 3], max: [1.0; 3] };
        tree.on_the_way(([50.5, 3.0, 0.5], [50.5, -3.0, 0.5]), &ball, |t| offered.push(t));
        assert_eq!(sorted(offered), [49, 50, 51]);
    }

    #[test]
    fn a_mesh_of_none_and_of_one() {
        assert_eq!(strip(0).triangles().count(), 0);
        assert_eq!(strip(1).triangles().collect::<Vec<_>>(), [0]);
    }
}
