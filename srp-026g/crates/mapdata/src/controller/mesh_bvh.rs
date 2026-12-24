//! [L36] The order the game's mesh tree offers a mesh's triangles to a sweep (exactness
//! `grid/rig/s7-20261114/L36-tie-order.md` §2). The tree is [`MeshTree`], which the game itself uses.

use physics::bounds::Bounds;
use physics::mesh_tree::MeshTree;
use physics::pair_detector::Triangle;

type V3 = [f32; 3];

/// The shape's local box (+10h, +20h): the scaled corners' extremes, the mesh's margin 0 (exactness: equal to the captured bits
/// on every mesh checked). None with no triangle or a corner that is not a finite number.
pub(super) fn local_box(corners: &[[V3; 3]]) -> Option<(V3, V3)> {
    if corners.is_empty() || corners.iter().flatten().flatten().any(|c| !c.is_finite()) {
        return None;
    }
    let mut lo = [f32::INFINITY; 3];
    let mut hi = [f32::NEG_INFINITY; 3];
    for v in corners.iter().flatten() {
        for k in 0..3 {
            lo[k] = lo[k].min(v[k]);
            hi[k] = hi[k].max(v[k]);
        }
    }
    Some((lo, hi))
}

/// The place of each triangle of a mesh in the order its tree offers them: `rank[t]` for the triangle `t` of the buffer
/// (`corners`: each triangle's corners scaled, in the mesh's own frame, in buffer order). None when a corner is not a finite
/// number (the port does not follow the exe's arithmetic on those).
pub(super) fn offering_ranks(corners: &[[V3; 3]]) -> Option<Vec<u32>> {
    let (min, max) = local_box(corners)?;
    let tree = MeshTree::new(&Bounds { min, max }, corners.iter().map(|&corners| Triangle(corners)));
    let mut rank = vec![0u32; corners.len()];
    for (place, triangle) in (0..).zip(tree.triangles()) {
        rank[triangle as usize] = place;
    }
    Some(rank)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A strip of triangles along x, in buffer order 0..n, all on one plane: every split is along x, the centres over the mean
    /// go first, so the offering order is not the buffer order.
    #[test]
    fn a_strip_is_offered_in_the_trees_order() {
        let tri = |x: f32| [[x, 0.0, 0.0], [x + 1.0, 0.0, 0.0], [x, 0.0, 1.0]];
        let corners: Vec<_> = (0..8).map(|i| tri(i as f32)).collect();
        let rank = offering_ranks(&corners).expect("finite");
        let mut order = vec![0u32; rank.len()];
        for (t, &r) in rank.iter().enumerate() {
            order[r as usize] = t as u32;
        }
        let mut sorted = order.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, (0..8).collect::<Vec<_>>(), "a permutation");
        assert_ne!(order, (0..8).collect::<Vec<_>>(), "the tree's order is not the buffer's");
    }

    #[test]
    fn a_corner_that_is_no_number_gives_no_order() {
        assert!(offering_ranks(&[[[0.0, 0.0, 0.0], [f32::NAN, 0.0, 0.0], [0.0, 0.0, 1.0]]]).is_none());
    }
}
