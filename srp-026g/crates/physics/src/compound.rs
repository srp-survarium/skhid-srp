//! Shapes put together into one, each at a place of its own: Bullet 2.79's `btCompoundShape`, as far as its boxes go.
//! Which children a ray, a sweep or a box is offered, and in which order: the order decides which of two equally near
//! hits counts.

use alloc::vec::Vec;

use crate::bounds::Bounds;
use crate::box_tree::{BoxTree, Leaf};

/// The boxes of a compound's children, each child by its number in it.
#[derive(Debug, Default)]
pub struct Children {
    tree: BoxTree<u32>,
    leaves: Vec<Leaf>,
}

impl Children {
    /// The next child (`addChildShape` 0x8A3E0).
    pub fn add(&mut self, bounds: Bounds) {
        self.leaves.push(self.tree.insert(bounds, self.leaves.len() as u32));
    }

    /// A child has another box: it was moved or scaled (`updateChildTransform` 0x8A620).
    pub fn moved(&mut self, child: u32, bounds: Bounds) {
        self.tree.update(self.leaves[child as usize], bounds);
    }

    /// Takes a child out; the last one gets its number (`removeChildShapeByIndex` 0x8A6F0).
    pub fn remove(&mut self, child: u32) {
        self.tree.remove(self.leaves.swap_remove(child as usize));
        if let Some(&last) = self.leaves.get(child as usize) {
            *self.tree.held_mut(last) = child;
        }
    }

    /// The box around them all, None when there are none (`recalculateLocalAabb` 0x8A7C0).
    pub fn around(&self) -> Option<Bounds> {
        self.leaves.iter().map(|&leaf| self.tree.bounds(leaf)).reduce(|around, one| around.with(&one))
    }

    /// Offers `visit` the children whose boxes `meets` answers yes to.
    pub fn walk(&self, meets: impl Fn(&Bounds) -> bool, mut visit: impl FnMut(u32)) {
        self.tree.walk(meets, |&child| visit(child));
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use std::vec::Vec;

    use super::*;

    fn unit(x: f32) -> Bounds {
        Bounds { min: [x, 0.0, 0.0], max: [x + 1.0, 1.0, 1.0] }
    }

    fn at(children: &Children, x: f32) -> Vec<u32> {
        let mut found = Vec::new();
        children.walk(|bounds| bounds.meets(&Bounds { min: [x, 0.5, 0.5], max: [x, 0.5, 0.5] }), |n| found.push(n));
        found
    }

    #[test]
    fn a_child_is_found_where_it_is_by_its_number() {
        let mut children = Children::default();
        assert_eq!(children.around(), None);
        for n in 0..5 {
            children.add(unit(10.0 * n as f32));
        }
        assert_eq!(at(&children, 20.5), [2]);
        children.moved(2, unit(70.0));
        assert_eq!((at(&children, 20.5), at(&children, 70.5)), (Vec::new(), std::vec![2]));
        assert_eq!(children.around(), Some(Bounds { min: [0.0; 3], max: [71.0, 1.0, 1.0] }));
        children.remove(1);
        assert_eq!((at(&children, 10.5), at(&children, 40.5)), (Vec::new(), std::vec![1]));
        children.remove(3);
        assert_eq!((at(&children, 30.5), at(&children, 70.5)), (Vec::new(), std::vec![2]));
    }
}
