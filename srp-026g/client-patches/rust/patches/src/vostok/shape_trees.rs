//! Bullet's two trees of boxes as patch 473 (shape_trees) walks them: a mesh's (0xC2FF0) and a compound's (0xA54A0 for
//! a ray, 0xA58F0 for a sweep), and the game's own code that is given each leaf. Everything stays in Bullet's frame
//! (z negated).

use core::marker::PhantomData;

use physics::pair_detector::Vec3;
use physics::trees::{Bounds, ChildNode, ChildNodeKind, Grid, MeshNode, MeshNodeKind};

use super::hook::{Handle, Thread};
use super::world::{floats, read};
use crate::raw;

super::convex_cast::handles! {
    /// A mesh's tree (a btQuantizedBvh).
    MeshTree(BtQuantizedBvh);
    /// Who is given a mesh's triangles (a btNodeOverlapCallback).
    MeshVisitor(BtNodeOverlapCallback);
    /// An end of the way, or a corner of the box moved along it.
    TreePoint(BtVector3);
    /// The root of a compound's tree.
    ChildTree(BtDbvtNode);
    /// The box of a whole sweep, in the compound's frame.
    QueryBox(BtDbvtVolume);
    /// Who is given the children a ray meets (rayTestSingle's RayTester).
    RayTester(BtRayTester);
    /// Who is given the children a sweep's box meets (objectQuerySingle's own).
    VolumeTester(BtVolumeTester);
}

impl TreePoint<'_> {
    pub fn read(&self) -> Vec3 {
        // SAFETY: a vector the game handed the call, alive while it runs.
        unsafe { floats(self.raw().xyz()) }
    }
}

/// The nodes of a mesh's tree, in the order they lie in.
pub struct MeshNodes<'a> {
    first: raw::BtQuantizedNode,
    count: u32,
    _tree: PhantomData<&'a ()>,
}

impl MeshTree<'_> {
    pub fn grid(&self) -> Grid {
        let native = self.raw();
        // SAFETY: the tree the game walks, alive and unchanged while the call runs.
        unsafe {
            Grid {
                bounds: Bounds { min: floats(native.lowest()), max: floats(native.highest()) },
                scale: floats(native.scale()),
            }
        }
    }

    /// Its first `count` nodes (the game asks for all it has); None for a tree with none.
    pub fn nodes(&self, count: u32) -> Option<MeshNodes<'_>> {
        // SAFETY: as in `grid`.
        let first = unsafe { self.raw().nodes() }?;
        Some(MeshNodes { first, count: count.min(i32::MAX as u32), _tree: PhantomData })
    }
}

impl MeshNodes<'_> {
    pub fn count(&self) -> u32 {
        self.count
    }

    /// The node at `at`, which must be under [`MeshNodes::count`].
    pub fn node(&self, at: u32) -> MeshNode {
        assert!(at < self.count);
        // SAFETY: the game gave the tree with its count of nodes, and `at` is under it.
        unsafe {
            let node = self.first.at(at as usize);
            MeshNode {
                min: node.lowest().cast::<[u16; 3]>().read(),
                max: node.highest().cast::<[u16; 3]>().read(),
                kind: MeshNodeKind::from_number(read(node.number())),
            }
        }
    }
}

impl MeshVisitor<'_> {
    /// Hands a triangle on (the callback's own processNode).
    pub fn visit(&mut self, part: u32, triangle: u32) {
        // SAFETY: the callback the game handed the call.
        unsafe { raw::engine_visit_mesh_node(Some(self.raw()), part, triangle) }
    }
}

/// A node of a compound's tree, alive as long as the walk's call.
#[derive(Clone, Copy, PartialEq)]
pub struct TreeNode<'a> {
    native: raw::BtDbvtNode,
    _tree: PhantomData<&'a ()>,
}

/// A box of a compound's tree.
///
/// # Safety
/// `native` is alive.
unsafe fn bounds(native: raw::BtDbvtVolume) -> Bounds {
    unsafe { Bounds { min: floats(native.lowest()), max: floats(native.highest()) } }
}

impl ChildTree<'_> {
    pub fn root(&self) -> TreeNode<'_> {
        TreeNode { native: self.raw(), _tree: PhantomData }
    }
}

impl<'a> TreeNode<'a> {
    pub fn read(self) -> ChildNode<TreeNode<'a>> {
        let near = |native| TreeNode { native, _tree: PhantomData };
        // SAFETY: a node reached from the root the game handed the call; nothing changes the tree while it runs.
        unsafe {
            ChildNode {
                bounds: bounds(self.native.volume()),
                parent: self.native.parent().map(near),
                kind: match (self.native.first(), self.native.second()) {
                    (Some(first), Some(second)) => ChildNodeKind::Inner { first: near(first), second: near(second) },
                    _ => ChildNodeKind::Leaf(read(self.native.child())),
                },
            }
        }
    }
}

impl QueryBox<'_> {
    pub fn read(&self) -> Bounds {
        // SAFETY: the box the game handed the call, alive while it runs.
        unsafe { bounds(self.raw()) }
    }
}

impl RayTester<'_> {
    /// Tries the ray at a child (the tester's own Process).
    pub fn visit(&mut self, child: u32) {
        // SAFETY: the tester the game handed the call, and a child its compound's tree names.
        unsafe { raw::engine_visit_ray_child(Some(self.raw()), child) }
    }
}

impl VolumeTester<'_> {
    /// Sweeps at a child (the tester's own Process).
    pub fn visit(&mut self, child: u32) {
        // SAFETY: as in `RayTester::visit`.
        unsafe { raw::engine_visit_sweep_child(Some(self.raw()), child) }
    }
}
