//! A tree of boxes that things join, leave and move in: Bullet 2.79's `btDbvt` as 0.26g has it (`insertleaf` 0xAA180,
//! `removeleaf` 0xAA330), sums and comparisons in the executable's order. The bots find a compound's children in the
//! game's own order by it, and a world finds what is in it ([`crate::space`]).

use alloc::vec::Vec;

use crate::pair_detector::Vec3;
use crate::trees::{Bounds, Node, NodeKind, walk};

const AXES: [usize; 3] = [0, 1, 2];

/// A leaf of a tree, for as long as it is in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Leaf(u32);

#[derive(Debug)]
pub struct BoxTree<L> {
    nodes: Vec<Option<Node<u32, L>>>,
    /// The places of `nodes` that hold none.
    free: Vec<u32>,
    root: Option<u32>,
}

impl<L> Default for BoxTree<L> {
    fn default() -> Self {
        BoxTree { nodes: Vec::new(), free: Vec::new(), root: None }
    }
}

/// How far apart the middles of two boxes are, for `Select`: twice the sum over the axes, in its order.
fn apart(one: &Bounds, other: &Bounds) -> f32 {
    let [x, y, z] = AXES.map(|k| ((one.min[k] + one.max[k]) - (other.min[k] + other.max[k])).abs());
    (x + z) + y
}

/// The box around two, by `minps` and `maxps`.
fn around(one: &Bounds, other: &Bounds) -> Bounds {
    let lower = |a: f32, b: f32| if a < b { a } else { b };
    let higher = |a: f32, b: f32| if a > b { a } else { b };
    Bounds {
        min: AXES.map(|k| lower(one.min[k], other.min[k])),
        max: AXES.map(|k| higher(one.max[k], other.max[k])),
    }
}

fn holds(outer: &Bounds, inner: &Bounds) -> bool {
    AXES.iter().all(|&k| outer.min[k] <= inner.min[k] && inner.max[k] <= outer.max[k])
}

fn parted(one: Vec3, other: Vec3) -> bool {
    AXES.iter().any(|&k| one[k] != other[k])
}

impl<L> BoxTree<L> {
    pub fn insert(&mut self, bounds: Bounds, held: L) -> Leaf {
        let leaf = self.add(Node { bounds, parent: None, kind: NodeKind::Leaf(held) });
        self.link(leaf);
        Leaf(leaf)
    }

    /// Takes a leaf out; what it held.
    pub fn remove(&mut self, leaf: Leaf) -> L {
        self.unlink(leaf.0);
        match self.take(leaf.0).kind {
            NodeKind::Leaf(held) => held,
            NodeKind::Inner { .. } => unreachable!("box_tree: a leaf"),
        }
    }

    /// Gives a leaf another box (`btDbvt::update` 0xAA710): out, and in again from the root.
    pub fn update(&mut self, leaf: Leaf, bounds: Bounds) {
        self.unlink(leaf.0);
        self.at_mut(leaf.0).bounds = bounds;
        self.link(leaf.0);
    }

    pub fn bounds(&self, leaf: Leaf) -> Bounds {
        self.at(leaf.0).bounds
    }

    pub fn held(&self, leaf: Leaf) -> &L {
        match &self.at(leaf.0).kind {
            NodeKind::Leaf(held) => held,
            NodeKind::Inner { .. } => unreachable!("box_tree: a leaf"),
        }
    }

    pub fn held_mut(&mut self, leaf: Leaf) -> &mut L {
        match &mut self.at_mut(leaf.0).kind {
            NodeKind::Leaf(held) => held,
            NodeKind::Inner { .. } => unreachable!("box_tree: a leaf"),
        }
    }

    /// Offers `visit` what every leaf holds whose box, and whose ancestors' boxes, `meets` answers yes to, in the order
    /// of the original's walks.
    pub fn walk<'a>(&'a self, meets: impl Fn(&Bounds) -> bool, visit: impl FnMut(&'a L)) {
        let Some(root) = self.root else { return };
        let node = |at: u32| {
            let Node { bounds, parent, kind } = self.at(at);
            let kind = match kind {
                NodeKind::Leaf(held) => NodeKind::Leaf(held),
                &NodeKind::Inner { first, second } => NodeKind::Inner { first, second },
            };
            Node { bounds: *bounds, parent: *parent, kind }
        };
        walk(root, node, meets, visit);
    }

    fn at(&self, at: u32) -> &Node<u32, L> {
        self.nodes[at as usize].as_ref().expect("box_tree: a node of the tree")
    }

    fn at_mut(&mut self, at: u32) -> &mut Node<u32, L> {
        self.nodes[at as usize].as_mut().expect("box_tree: a node of the tree")
    }

    fn children(&self, at: u32) -> Option<[u32; 2]> {
        match self.at(at).kind {
            NodeKind::Inner { first, second } => Some([first, second]),
            NodeKind::Leaf(_) => None,
        }
    }

    fn add(&mut self, node: Node<u32, L>) -> u32 {
        if let Some(at) = self.free.pop() {
            self.nodes[at as usize] = Some(node);
            return at;
        }
        self.nodes.push(Some(node));
        (self.nodes.len() - 1) as u32
    }

    fn take(&mut self, at: u32) -> Node<u32, L> {
        self.free.push(at);
        self.nodes[at as usize].take().expect("box_tree: a node of the tree")
    }

    /// Puts `new` where `old` was under `parent`, or at the root.
    fn replace(&mut self, parent: Option<u32>, old: u32, new: u32) {
        match parent {
            Some(parent) => match &mut self.at_mut(parent).kind {
                NodeKind::Inner { second, .. } if *second == old => *second = new,
                NodeKind::Inner { first, .. } => *first = new,
                NodeKind::Leaf(_) => unreachable!("box_tree: a parent is an inner node"),
            },
            None => self.root = Some(new),
        }
        self.at_mut(new).parent = parent;
    }

    /// `insertleaf`, from the root: down to the leaf whose way was the nearer at every fork, and a new node of both.
    fn link(&mut self, leaf: u32) {
        let bounds = self.at(leaf).bounds;
        let Some(mut beside) = self.root else {
            self.root = Some(leaf);
            self.at_mut(leaf).parent = None;
            return;
        };
        while let Some([first, second]) = self.children(beside) {
            let nearer = apart(&bounds, &self.at(second).bounds) <= apart(&bounds, &self.at(first).bounds);
            beside = if nearer { second } else { first };
        }
        let above = self.at(beside).parent;
        let both = around(&bounds, &self.at(beside).bounds);
        let node =
            self.add(Node { bounds: both, parent: above, kind: NodeKind::Inner { first: beside, second: leaf } });
        self.replace(above, beside, node);
        self.at_mut(beside).parent = Some(node);
        self.at_mut(leaf).parent = Some(node);
        let (mut at, mut above) = (node, above);
        while let Some(up) = above {
            if holds(&self.at(up).bounds, &self.at(at).bounds) {
                break;
            }
            self.fit(up);
            (at, above) = (up, self.at(up).parent);
        }
    }

    /// `removeleaf`: its brother takes their parent's place.
    fn unlink(&mut self, leaf: u32) {
        let Some(parent) = self.at_mut(leaf).parent.take() else {
            self.root = None;
            return;
        };
        let Some([first, second]) = self.children(parent) else { unreachable!("box_tree: a parent is an inner node") };
        let brother = if second == leaf { first } else { second };
        let mut above = self.take(parent).parent;
        self.replace(above, parent, brother);
        while let Some(up) = above {
            let was = self.at(up).bounds;
            self.fit(up);
            let is = self.at(up).bounds;
            if !parted(was.min, is.min) && !parted(was.max, is.max) {
                break;
            }
            above = self.at(up).parent;
        }
    }

    /// Makes an inner node's box the one around its two.
    fn fit(&mut self, at: u32) {
        if let Some([first, second]) = self.children(at) {
            self.at_mut(at).bounds = around(&self.at(first).bounds, &self.at(second).bounds);
        }
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use std::vec::Vec;

    use super::*;

    fn unit(at: Vec3) -> Bounds {
        Bounds { min: at, max: at.map(|a| a + 1.0) }
    }

    fn all(tree: &BoxTree<u32>) -> Vec<u32> {
        let mut out = Vec::new();
        tree.walk(|_| true, |&n| out.push(n));
        out
    }

    #[test]
    fn the_later_of_two_is_offered_first() {
        let mut tree = BoxTree::default();
        tree.insert(unit([0.0; 3]), 1);
        tree.insert(unit([5.0; 3]), 2);
        assert_eq!(all(&tree), [2, 1]);
    }

    /// Things that come, go and move at random: a walk finds what a look at each box finds, and every node's box holds
    /// its children's.
    #[test]
    fn a_walk_finds_what_is_there() {
        let mut state = 7u32;
        let mut random = |most: u32| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 8) % most
        };
        let mut tree = BoxTree::default();
        let mut there: Vec<(Leaf, Bounds, u32)> = Vec::new();
        for n in 0..4_000 {
            let bounds = unit([random(40) as f32, random(6) as f32, random(40) as f32]);
            match random(3) {
                0 if !there.is_empty() => {
                    let (leaf, _, held) = there.swap_remove(random(there.len() as u32) as usize);
                    assert_eq!(tree.remove(leaf), held);
                }
                1 if !there.is_empty() => {
                    let at = random(there.len() as u32) as usize;
                    there[at].1 = bounds;
                    tree.update(there[at].0, bounds);
                    assert_eq!((tree.bounds(there[at].0), *tree.held(there[at].0)), (bounds, there[at].2));
                }
                _ => there.push((tree.insert(bounds, n), bounds, n)),
            }
            let low = [random(40) as f32, random(6) as f32, random(40) as f32];
            let asked = Bounds { min: low, max: low.map(|a| a + 4.0) };
            let mut found = Vec::new();
            tree.walk(|b| b.meets(&asked), |&held| found.push(held));
            let mut expected: Vec<u32> = there.iter().filter(|t| t.1.meets(&asked)).map(|t| t.2).collect();
            found.sort_unstable();
            expected.sort_unstable();
            assert_eq!(found, expected);
            assert_eq!(tree.nodes.len() - tree.free.len(), (2 * there.len()).saturating_sub(1));
        }
        for at in 0..tree.nodes.len() as u32 {
            if tree.nodes[at as usize].is_some()
                && let Some(children) = tree.children(at)
            {
                assert!(children.iter().all(|&c| holds(&tree.at(at).bounds, &tree.at(c).bounds)));
                assert!(children.iter().all(|&c| tree.at(c).parent == Some(at)));
            }
        }
    }
}
