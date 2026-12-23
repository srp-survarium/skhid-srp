//! Patch 473: which triangles of a mesh and which children of a compound a ray or a sweep is offered, and in which
//! order, by `crates/physics` in place of the game's Bullet (docs/PLAN-RUST-ENGINE.md, part 1b). The same leaves in the
//! same order: check_shape_trees_026g.py runs both.

#![forbid(unsafe_code)]

use physics::trees::{Bounds, Ray, walk_children, walk_mesh};

use crate::vostok::OrigWalkMeshForShapeTreesOnWalkMesh as OriginalMesh;
use crate::vostok::OrigWalkRayChildrenForShapeTreesOnWalkRayChildren as OriginalRay;
use crate::vostok::OrigWalkSweepChildrenForShapeTreesOnWalkSweepChildren as OriginalSweep;
use crate::vostok::shape_trees::{ChildTree, MeshTree, MeshVisitor, QueryBox, RayTester, TreePoint, VolumeTester};

/// The triangles of a mesh on the way of a ray, or of a box swept along it.
#[allow(clippy::too_many_arguments)]
pub fn on_walk_mesh(
    _original: &OriginalMesh,
    tree: &mut MeshTree<'_>,
    visitor: &mut MeshVisitor<'_>,
    from: &mut TreePoint<'_>,
    to: &mut TreePoint<'_>,
    swept_min: &mut TreePoint<'_>,
    swept_max: &mut TreePoint<'_>,
    count: u32,
) {
    let Some(nodes) = tree.nodes(count) else { return };
    let swept = Bounds { min: swept_min.read(), max: swept_max.read() };
    walk_mesh(
        &tree.grid(),
        (from.read(), to.read()),
        &swept,
        nodes.count(),
        |at| nodes.node(at),
        |part, triangle| visitor.visit(part, triangle),
    );
}

/// The children of a compound on a ray's way.
pub fn on_walk_ray_children(
    _original: &OriginalRay,
    to: &mut TreePoint<'_>,
    root: &mut ChildTree<'_>,
    from: &mut TreePoint<'_>,
    tester: &mut RayTester<'_>,
) {
    let ray = Ray::between(from.read(), to.read());
    walk_children(root.root(), |at| at.read(), |bounds| ray.meets(bounds), |child| tester.visit(child));
}

/// The children of a compound a sweep's box meets.
pub fn on_walk_sweep_children(
    _original: &OriginalSweep,
    query: &mut QueryBox<'_>,
    root: &mut ChildTree<'_>,
    tester: &mut VolumeTester<'_>,
) {
    let query = query.read();
    walk_children(root.root(), |at| at.read(), |bounds| query.meets(bounds), |child| tester.visit(child));
}
