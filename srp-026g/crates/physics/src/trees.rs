//! The walks through Bullet 2.79's two trees of boxes, as 0.26g does them: a mesh's triangles (`btQuantizedBvh`) and a
//! compound's children (`btDbvt`). Which leaves a ray or a sweep is offered, and in which order: the order decides which
//! of two equally near hits counts.
//!
//! - `btQuantizedBvh::walkStacklessQuantizedTreeAgainstRay` 0xC2FF0: [`walk_mesh`], for a ray (no box) and a sweep.
//! - `btDbvt::rayTest` 0xA54A0: [`walk_children`] with [`Ray::meets`].
//! - `btDbvt::collideTV` 0xA58F0: [`walk_children`] with [`Bounds::meets`].
//!
//! The trees stay where their owner keeps them: a walk is given a function that reads one node.

use crate::pair_detector::Vec3;
use crate::sqrt;

/// `BT_LARGE_FLOAT` (0xA2D990): one over a direction's zero.
const LARGE: f32 = 1e18;
/// `getTriangleIndex`'s bits of a leaf's number; the part of the mesh is above them.
const TRIANGLE_BITS: u32 = 21;

const AXES: [usize; 3] = [0, 1, 2];

/// A box: its lowest and its highest corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub min: Vec3,
    pub max: Vec3,
}

impl Bounds {
    /// No box: what a ray moves along its way.
    pub const NONE: Bounds = Bounds { min: [0.0; 3], max: [0.0; 3] };

    /// Whether two boxes meet; touching counts (`Intersect`, 0xA596A).
    pub fn meets(&self, other: &Bounds) -> bool {
        !AXES.iter().any(|&k| other.max[k] < self.min[k] || self.max[k] < other.min[k])
    }
}

/// A ray as `btRayAabb2` takes it.
#[derive(Clone, Copy, Debug)]
pub struct Ray {
    from: Vec3,
    /// One over each part of its direction.
    inverse: Vec3,
    length: f32,
}

impl Ray {
    pub fn between(from: Vec3, to: Vec3) -> Ray {
        let way = AXES.map(|k| to[k] - from[k]);
        let scale = 1.0 / sqrt((way[1] * way[1] + way[2] * way[2]) + way[0] * way[0]);
        let direction = way.map(|w| w * scale);
        Ray {
            from,
            inverse: direction.map(|d| if d == 0.0 { LARGE } else { 1.0 / d }),
            length: (direction[2] * way[2] + direction[1] * way[1]) + direction[0] * way[0],
        }
    }

    /// The part of the ray between a box's two planes across an axis.
    fn between_planes(&self, bounds: &Bounds, axis: usize) -> (f32, f32) {
        let (near, far) = if self.inverse[axis] < 0.0 { (bounds.max, bounds.min) } else { (bounds.min, bounds.max) };
        ((near[axis] - self.from[axis]) * self.inverse[axis], (far[axis] - self.from[axis]) * self.inverse[axis])
    }

    /// Whether the ray goes through a box (`btRayAabb2`). A number that is not one compares false, as in the original:
    /// so no comparison here may be turned around.
    pub fn meets(&self, bounds: &Bounds) -> bool {
        let (mut enters, mut leaves) = self.between_planes(bounds, 0);
        for axis in [1, 2] {
            let (near, far) = self.between_planes(bounds, axis);
            if enters > far || near > leaves {
                return false;
            }
            if near > enters {
                enters = near;
            }
            if leaves > far {
                leaves = far;
            }
        }
        self.length > enters && leaves > 0.0
    }
}

/// How a mesh's tree writes a corner in 16 bits a part.
#[derive(Clone, Copy, Debug)]
pub struct Grid {
    pub bounds: Bounds,
    /// Steps a metre.
    pub scale: Vec3,
}

impl Grid {
    /// `quantizeWithClamp`, before the step is made even or odd.
    fn steps(&self, point: Vec3) -> Vec3 {
        AXES.map(|k| {
            let raised = if self.bounds.min[k] > point[k] { self.bounds.min[k] } else { point[k] };
            let kept = if raised > self.bounds.max[k] { self.bounds.max[k] } else { raised };
            (kept - self.bounds.min[k]) * self.scale[k]
        })
    }

    fn lowest(&self, point: Vec3) -> [u16; 3] {
        self.steps(point).map(|s| truncate(s) & 0xFFFE)
    }

    fn highest(&self, point: Vec3) -> [u16; 3] {
        self.steps(point).map(|s| truncate(s + 1.0) | 1)
    }

    /// `unQuantize`, by one over the scale as the walk does it (0xC3546).
    fn corner(&self, steps: [u16; 3]) -> Vec3 {
        AXES.map(|k| self.bounds.min[k] + f32::from(steps[k]) * (1.0 / self.scale[k]))
    }
}

/// `cvttss2si`'s low 16 bits: what does not fit an `i32` is its lowest number.
fn truncate(value: f32) -> u16 {
    let whole = if (-2_147_483_648.0..2_147_483_648.0).contains(&value) { value as i32 } else { i32::MIN };
    whole as u16
}

/// A node of a mesh's tree. The nodes lie in the order of the walk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MeshNode {
    pub min: [u16; 3],
    pub max: [u16; 3],
    pub kind: MeshNodeKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeshNodeKind {
    Leaf {
        part: u32,
        triangle: u32,
    },
    /// Its subtree is the nodes up to this many further on.
    Inner {
        nodes: u32,
    },
}

impl MeshNodeKind {
    /// `m_escapeIndexOrTriangleIndex`: a leaf's number, or an inner node's count below zero.
    pub fn from_number(number: i32) -> MeshNodeKind {
        match u32::try_from(number) {
            Ok(leaf) => {
                MeshNodeKind::Leaf { part: leaf >> TRIANGLE_BITS, triangle: leaf & ((1 << TRIANGLE_BITS) - 1) }
            }
            Err(_) => MeshNodeKind::Inner { nodes: number.unsigned_abs() },
        }
    }
}

/// Offers `leaf` the part and number of every triangle whose box the ray from `from` to `to` meets, in the tree's order.
/// `swept` is the box that moves along the ray, about its own origin: for a bare ray both corners are zero.
pub fn walk_mesh(
    grid: &Grid,
    (from, to): (Vec3, Vec3),
    swept: &Bounds,
    count: u32,
    node: impl Fn(u32) -> MeshNode,
    mut leaf: impl FnMut(u32, u32),
) {
    let ray = Ray::between(from, to);
    let lowest = grid.lowest(AXES.map(|k| (if from[k] > to[k] { to[k] } else { from[k] }) + swept.min[k]));
    let highest = grid.highest(AXES.map(|k| (if to[k] > from[k] { to[k] } else { from[k] }) + swept.max[k]));
    let mut at = 0;
    while at < count {
        let MeshNode { min, max, kind } = node(at);
        let met = AXES.iter().all(|&k| lowest[k] <= max[k] && min[k] <= highest[k]) && {
            let (low, high) = (grid.corner(min), grid.corner(max));
            ray.meets(&Bounds {
                min: AXES.map(|k| low[k] - swept.max[k]),
                max: AXES.map(|k| high[k] - swept.min[k]),
            })
        };
        at += match kind {
            MeshNodeKind::Leaf { part, triangle } => {
                if met {
                    leaf(part, triangle);
                }
                1
            }
            MeshNodeKind::Inner { .. } if met => 1,
            MeshNodeKind::Inner { nodes } => nodes,
        };
    }
}

/// A node of a compound's tree; `N` names one.
#[derive(Clone, Copy, Debug)]
pub struct ChildNode<N> {
    pub bounds: Bounds,
    /// None at the root.
    pub parent: Option<N>,
    pub kind: ChildNodeKind<N>,
}

#[derive(Clone, Copy, Debug)]
pub enum ChildNodeKind<N> {
    /// The compound's child of this number.
    Leaf(u32),
    /// The original puts both on a stack, so it takes the second first.
    Inner { first: N, second: N },
}

/// Offers `leaf` every child whose box `meets` answers yes to, and whose ancestors' boxes it does too, in the
/// original's order. It goes back up by the nodes' parents, where the original keeps a stack on the heap: so it needs
/// no memory and knows no deepest tree.
pub fn walk_children<N: Copy + PartialEq>(
    root: N,
    node: impl Fn(N) -> ChildNode<N>,
    meets: impl Fn(&Bounds) -> bool,
    mut leaf: impl FnMut(u32),
) {
    let mut at = root;
    loop {
        let here = node(at);
        if meets(&here.bounds) {
            match here.kind {
                ChildNodeKind::Leaf(child) => leaf(child),
                ChildNodeKind::Inner { second, .. } => {
                    at = second;
                    continue;
                }
            }
        }
        let Some(next) = after(root, at, here.parent, &node) else { return };
        at = next;
    }
}

/// The next subtree after the one at `at`: the first child of the nearest ancestor (`at` too) that is a second child's.
fn after<N: Copy + PartialEq>(
    root: N,
    mut at: N,
    mut parent: Option<N>,
    node: &impl Fn(N) -> ChildNode<N>,
) -> Option<N> {
    while at != root {
        let up = parent?;
        let above = node(up);
        match above.kind {
            ChildNodeKind::Inner { first, second } if at == second => return Some(first),
            _ => (at, parent) = (up, above.parent),
        }
    }
    None
}

#[cfg(test)]
mod tests {
    extern crate std;
    use std::vec;
    use std::vec::Vec;

    use super::*;

    const EVERYWHERE: Bounds = Bounds { min: [-1e6; 3], max: [1e6; 3] };

    /// A tree given as each inner node's two children; the leaves are the numbers no row names.
    fn tree(rows: &[(usize, [usize; 2])], nodes: usize) -> Vec<ChildNode<usize>> {
        (0..nodes)
            .map(|n| ChildNode {
                bounds: EVERYWHERE,
                parent: rows.iter().find(|(_, two)| two.contains(&n)).map(|(up, _)| *up),
                kind: match rows.iter().find(|(up, _)| *up == n) {
                    Some((_, [first, second])) => ChildNodeKind::Inner { first: *first, second: *second },
                    None => ChildNodeKind::Leaf(n as u32),
                },
            })
            .collect()
    }

    /// The original's walk: a stack that both children go on.
    fn by_stack(nodes: &[ChildNode<usize>], meets: impl Fn(&Bounds) -> bool) -> Vec<u32> {
        let (mut stack, mut out) = (vec![0], vec![]);
        while let Some(at) = stack.pop() {
            if meets(&nodes[at].bounds) {
                match nodes[at].kind {
                    ChildNodeKind::Leaf(child) => out.push(child),
                    ChildNodeKind::Inner { first, second } => stack.extend([first, second]),
                }
            }
        }
        out
    }

    #[test]
    fn the_children_come_in_the_stacks_order() {
        let mut nodes = tree(&[(0, [1, 2]), (1, [3, 4]), (2, [5, 6]), (6, [7, 8]), (4, [9, 10])], 11);
        let query = Bounds { min: [0.0; 3], max: [1.0; 3] };
        // every choice of nodes out of the query's reach
        for away in 0..1u32 << nodes.len() {
            for (n, node) in nodes.iter_mut().enumerate() {
                node.bounds.min = if away >> n & 1 == 1 { [2.0; 3] } else { [-1e6; 3] };
            }
            let mut offered = vec![];
            walk_children(0, |n| nodes[n], |b| query.meets(b), |child| offered.push(child));
            assert_eq!(offered, by_stack(&nodes, |b| query.meets(b)));
        }
    }

    #[test]
    fn a_lone_leaf_is_a_tree() {
        let nodes = tree(&[], 1);
        let mut offered = vec![];
        walk_children(0, |n| nodes[n], |_| true, |child| offered.push(child));
        assert_eq!(offered, [0]);
    }

    #[test]
    fn a_ray_meets_the_boxes_on_its_way_only() {
        let ray = Ray::between([0.0; 3], [10.0, 0.0, 0.0]);
        let at = |x: f32, y: f32| Bounds { min: [x, y - 0.5, -0.5], max: [x + 1.0, y + 0.5, 0.5] };
        assert!(ray.meets(&at(4.0, 0.0)));
        assert!(!ray.meets(&at(4.0, 3.0)), "beside it");
        assert!(!ray.meets(&at(11.0, 0.0)), "past its end");
        assert!(!ray.meets(&at(-3.0, 0.0)), "behind it");
    }

    #[test]
    fn a_leafs_number_holds_its_part_and_triangle() {
        assert_eq!(MeshNodeKind::from_number((3 << 21) | 5), MeshNodeKind::Leaf { part: 3, triangle: 5 });
        assert_eq!(MeshNodeKind::from_number(-7), MeshNodeKind::Inner { nodes: 7 });
    }
}
