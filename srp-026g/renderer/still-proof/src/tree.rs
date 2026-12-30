// SPDX-License-Identifier: GPL-3.0-or-later
//! Boxes in boxes over the triangles, to find those near a ray.

use crate::triangles::Triangle;
use crate::vector::Vector;

pub struct Tree {
    nodes: Vec<Node>,
    /// The triangles' numbers, in the order of the leaves.
    order: Vec<u32>,
}

struct Node {
    least: Vector,
    most: Vector,
    what: What,
}

enum What {
    /// The one half is the next node, the other this one.
    Halves(u32),
    Leaf {
        first: u32,
        count: u32,
    },
}

const LEAF: usize = 4;

impl Tree {
    pub fn new(triangles: &[Triangle]) -> Self {
        let mut tree = Self {
            nodes: Vec::with_capacity(triangles.len()),
            order: (0..triangles.len() as u32).collect(),
        };
        if !triangles.is_empty() {
            tree.grow(triangles, 0, triangles.len());
        }
        tree
    }

    fn grow(&mut self, triangles: &[Triangle], first: usize, end: usize) {
        let (mut least, mut most) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for &number in &self.order[first..end] {
            for corner in &triangles[number as usize].corners {
                for i in 0..3 {
                    least[i] = least[i].min(corner[i]);
                    most[i] = most[i].max(corner[i]);
                }
            }
        }
        let node = self.nodes.len();
        let count = end - first;
        self.nodes.push(Node {
            least,
            most,
            what: What::Leaf {
                first: first as u32,
                count: count as u32,
            },
        });
        if count <= LEAF {
            return;
        }
        let axis = (0..3)
            .max_by(|&a, &b| (most[a] - least[a]).total_cmp(&(most[b] - least[b])))
            .expect("there are three");
        let middle = |number: u32| -> f64 {
            (triangles[number as usize].corners.iter())
                .map(|corner| corner[axis])
                .sum()
        };
        self.order[first..end]
            .select_nth_unstable_by(count / 2, |&a, &b| middle(a).total_cmp(&middle(b)));
        self.grow(triangles, first, first + count / 2);
        self.nodes[node].what = What::Halves(self.nodes.len() as u32);
        self.grow(triangles, first + count / 2, end);
    }

    /// Calls `near` with every triangle that may come within `width` times its distance of the ray, roughly the nearest
    /// first. `near` returns how far along the ray it still has to be asked for.
    pub fn along(&self, from: Vector, ray: Vector, width: f64, mut near: impl FnMut(u32) -> f64) {
        let inverse = ray.map(|x| 1.0 / x);
        let enter = |node: &Node| -> Option<f64> {
            let far: f64 = (0..3)
                .map(|i| {
                    let side = (node.least[i] - from[i])
                        .abs()
                        .max((node.most[i] - from[i]).abs());
                    side * side
                })
                .sum();
            let wider = far.sqrt() * width;
            let (mut enter, mut leave) = (0.0_f64, f64::INFINITY);
            for i in 0..3 {
                let one = (node.least[i] - wider - from[i]) * inverse[i];
                let other = (node.most[i] + wider - from[i]) * inverse[i];
                enter = enter.max(one.min(other));
                leave = leave.min(one.max(other));
            }
            (enter <= leave).then_some(enter)
        };
        let mut still_to_ask = f64::INFINITY;
        let mut open = Vec::with_capacity(64);
        open.extend(self.nodes.first().and_then(enter).map(|at| (at, 0)));
        while let Some((at, number)) = open.pop() {
            if at > still_to_ask {
                continue;
            }
            match self.nodes[number].what {
                What::Leaf { first, count } => {
                    for &triangle in &self.order[first as usize..(first + count) as usize] {
                        still_to_ask = near(triangle);
                    }
                }
                What::Halves(other) => {
                    let halves = [number + 1, other as usize]
                        .map(|half| enter(&self.nodes[half]).map(|at| (at, half)));
                    match halves {
                        [Some(one), Some(other)] if one.0 < other.0 => open.extend([other, one]),
                        _ => open.extend(halves.into_iter().flatten()),
                    }
                }
            }
        }
    }
}
