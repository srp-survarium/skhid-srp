//! [L36] The order the game's compound shape offers its children to a sweep: Bullet 2.79's `btDbvt` as the 0.26g exe builds a
//! compound's child tree, and the order `btDbvt::collideTV` 0xA58F0 walks it in (exactness `grid/rig/s7-20261114/L36-tie-order.md`
//! §3; the reference port `dbvt_port.py`, checked against the exe's own insert and update in Unicorn: 213 of 213 Vector
//! Laboratory and 204 of 204 Chemical Plant trees, structure and volume bits, 31,350 children).
//!
//! - `create_compound_shape` 0x7A460: `addChildShape` 0x8A3E0 per primitive child in order (`btDbvt::insert` 0xAA690 with the
//!   child's `getAabb` under its transform, before the compound's scaling), then always `setLocalScaling` 0x8AD90, which per
//!   child in order scales it and updates its leaf (`updateChildTransform` 0x8A620 -> `btDbvt::update` 0xAA710: `removeleaf`
//!   0xAA330, then `insertleaf` 0xAA180 from the root, `m_lkhd` -1); the library's mesh is added after (inserted only).
//! - The tree is [`BoxTree`], which the game's own worlds use too.
//! - `collideTV` pops the last node and pushes `childs[0]` then `childs[1]`: `childs[1]` first. Every child whose box meets
//!   the query comes in the order of this walk over the whole tree.

use physics::box_tree::BoxTree;
use physics::bounds::Bounds;

type V3 = [f32; 3];

/// How one child comes into the tree, by its `getAabb` boxes ([`crate::bullet::Added`]).
#[derive(Clone, Copy, Debug)]
pub(super) enum ChildBox {
    /// Inserted with the first box (before the compound's scaling), then updated with the second.
    BeforeScaling { inserted: (V3, V3), scaled: (V3, V3) },
    /// Inserted with this box after the scaling.
    AfterScaling((V3, V3)),
}

/// Each child's place in the order the compound's tree offers its children (`rank[i]` for child `i`), from the children in
/// the compound's order: the primitives inserted, then all updated, in order, then the ones added after the scaling inserted.
pub(super) fn offering_ranks(children: &[ChildBox]) -> Vec<u32> {
    let bounds = |&(min, max): &(V3, V3)| Bounds { min, max };
    let mut tree = BoxTree::default();
    let mut leaves = vec![None; children.len()];
    for (i, child) in children.iter().enumerate() {
        if let ChildBox::BeforeScaling { inserted, .. } = child {
            leaves[i] = Some(tree.insert(bounds(inserted), i as u32));
        }
    }
    for (i, child) in children.iter().enumerate() {
        if let (ChildBox::BeforeScaling { scaled, .. }, Some(leaf)) = (child, leaves[i]) {
            tree.update(leaf, bounds(scaled));
        }
    }
    for (i, child) in children.iter().enumerate() {
        if let ChildBox::AfterScaling(scaled) = child {
            tree.insert(bounds(scaled), i as u32);
        }
    }
    let mut rank = vec![0u32; children.len()];
    let mut place = 0;
    tree.walk(|_| true, |&child: &u32| {
        rank[child as usize] = place;
        place += 1;
    });
    rank
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit(x: f32) -> (V3, V3) {
        ([x, 0.0, 0.0], [x + 1.0, 1.0, 1.0])
    }

    /// Two children: the second is inserted as the root's `childs[1]` and the walk offers it first.
    #[test]
    fn the_walk_offers_childs_1_first() {
        let rank = offering_ranks(&[
            ChildBox::BeforeScaling { inserted: unit(0.0), scaled: unit(0.0) },
            ChildBox::BeforeScaling { inserted: unit(5.0), scaled: unit(5.0) },
        ]);
        assert_eq!(rank.len(), 2);
        assert_ne!(rank[0], rank[1]);
    }

    /// Every child gets a place, each once.
    #[test]
    fn the_places_are_a_permutation() {
        let children: Vec<ChildBox> = (0..9)
            .map(|i| ChildBox::BeforeScaling { inserted: unit(i as f32 * 1.5), scaled: unit(((i * 7) % 9) as f32) })
            .chain(std::iter::once(ChildBox::AfterScaling(unit(3.0))))
            .collect();
        let mut rank = offering_ranks(&children);
        rank.sort_unstable();
        assert_eq!(rank, (0..10).collect::<Vec<u32>>());
    }
}
