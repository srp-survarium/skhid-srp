//! What is in a physics world, found by the box around it: in place of Bullet's sweep of the axes and the two trees
//! beside it.
//!
//! What a question finds comes in the order it joined. The original's order was that of its tree, which it kept
//! reordering by where the heap had put each node, so of two things equally near, two players' games could meet
//! different ones.

use alloc::vec::Vec;

use crate::box_tree::{BoxTree, Leaf};
use crate::bounds::Bounds;

/// Room around the box of something that moved, m: it moves within it without a change of the tree (`setAabb` 0xB50E0).
const ROOM_M: f32 = 0.05;

/// How many things a question finds without asking for memory.
const FEW: usize = 12;

/// The things of a world; `T` names one.
#[derive(Debug)]
pub struct Space<T> {
    tree: BoxTree<Member<T>>,
    joined: u32,
}

#[derive(Debug)]
struct Member<T> {
    /// How many joined before it.
    number: u32,
    bounds: Bounds,
    what: T,
}

/// A thing's place in a space, from when it joined until it leaves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seat(Leaf);

impl<T> Default for Space<T> {
    fn default() -> Self {
        Space { tree: BoxTree::default(), joined: 0 }
    }
}

impl<T: Copy> Space<T> {
    pub fn join(&mut self, what: T, bounds: Bounds) -> Seat {
        let number = self.joined;
        self.joined += 1;
        Seat(self.tree.insert(bounds, Member { number, bounds, what }))
    }

    pub fn leave(&mut self, seat: Seat) -> T {
        self.tree.remove(seat.0).what
    }

    /// The box around something that is there is another one now.
    pub fn moved(&mut self, seat: Seat, bounds: Bounds) {
        self.tree.held_mut(seat.0).bounds = bounds;
        let kept = self.tree.bounds(seat.0);
        if kept.with(&bounds) != kept {
            let room = Bounds { min: bounds.min.map(|a| a - ROOM_M), max: bounds.max.map(|a| a + ROOM_M) };
            self.tree.update(seat.0, room);
        }
    }

    pub fn bounds(&self, seat: Seat) -> Bounds {
        self.tree.held(seat.0).bounds
    }

    /// Everything whose box `meets` answers yes to, in the order it joined. A box around several is asked too: `meets`
    /// says yes to a box when it does to any box inside it.
    pub fn meeting(&self, meets: impl Fn(&Bounds) -> bool) -> Vec<T> {
        let mut found = Vec::new();
        self.found(meets).each(|what| found.push(what));
        found
    }

    /// What [`Space::meeting`] lists, in its order, without asking for memory while no more than [`FEW`] are found: a
    /// walking body's sweep meets a handful.
    #[inline]
    #[optimize(speed)]
    pub fn found(&self, meets: impl Fn(&Bounds) -> bool) -> Found<T> {
        let mut found = Found { few: [None; FEW], count: 0, more: Vec::new() };
        self.tree.walk(&meets, |member| {
            if meets(&member.bounds) {
                found.add((member.number, member.what));
            }
        });
        found.sort();
        found
    }
}

/// What a question of a space found.
#[derive(Debug)]
pub struct Found<T> {
    /// The first [`FEW`], each with how many joined before it.
    few: [Option<(u32, T)>; FEW],
    count: usize,
    /// All of them, when they are more.
    more: Vec<(u32, T)>,
}

impl<T: Copy> Found<T> {
    fn add(&mut self, found: (u32, T)) {
        match self.few.get_mut(self.count) {
            Some(place) => *place = Some(found),
            None => {
                if self.more.is_empty() {
                    self.more.extend(self.few.iter().flatten());
                }
                self.more.push(found);
            }
        }
        self.count += 1;
    }

    fn sort(&mut self) {
        let joined = |found: &Option<(u32, T)>| found.map(|(number, _)| number);
        if self.more.is_empty() {
            // each is put before those that joined after it: there are few
            for at in 1..self.count {
                let mut to = at;
                while to > 0 && joined(&self.few[to - 1]) > joined(&self.few[to]) {
                    self.few.swap(to - 1, to);
                    to -= 1;
                }
            }
        } else {
            self.more.sort_unstable_by_key(|&(number, _)| number);
        }
    }

    /// Each of them, in the order it joined.
    #[inline]
    pub fn each(self, mut visit: impl FnMut(T)) {
        if self.more.is_empty() {
            self.few.iter().flatten().for_each(|&(_, what)| visit(what));
        } else {
            self.more.iter().for_each(|&(_, what)| visit(what));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit(x: f32) -> Bounds {
        Bounds { min: [x, 0.0, 0.0], max: [x + 1.0, 1.0, 1.0] }
    }

    /// More than a question keeps without memory come in the same order.
    #[test]
    fn many_are_found_as_few_are() {
        let mut space = Space::default();
        let seats: Vec<_> = (0..3 * FEW as u32).map(|n| space.join(n, unit((n * 7919 % 100) as f32))).collect();
        for at_most in [1, FEW - 1, FEW, FEW + 1, 3 * FEW] {
            let near = Bounds { min: [0.0; 3], max: [at_most as f32 * 100.0 / (3 * FEW) as f32, 1.0, 1.0] };
            let expected: Vec<u32> = (0..3 * FEW as u32).filter(|&n| space.bounds(seats[n as usize]).meets(&near)).collect();
            assert_eq!(space.meeting(|b| b.meets(&near)), expected, "{at_most}");
        }
    }

    #[test]
    fn what_is_found_comes_in_the_order_it_joined() {
        let mut space = Space::default();
        let seats = [3.0, 1.0, 2.0, 0.0, 9.0].map(|x| space.join(x as u32, unit(x)));
        let near = |space: &Space<u32>| space.meeting(|b| b.meets(&unit(1.5)));
        assert_eq!(near(&space), [1, 2]);
        // whatever moved meanwhile
        space.moved(seats[1], unit(20.0));
        space.moved(seats[4], unit(1.25));
        space.moved(seats[1], unit(1.75));
        assert_eq!(near(&space), [1, 2, 9]);
        assert_eq!(space.leave(seats[2]), 2);
        assert_eq!(near(&space), [1, 9]);
        assert_eq!(space.bounds(seats[1]), unit(1.75));
    }

    /// A box with room around it is no thing's box: what a question finds hangs on where things are, not on their way.
    #[test]
    fn the_room_around_a_box_is_not_found() {
        let mut space = Space::default();
        let seat = space.join(0, unit(0.0));
        space.moved(seat, unit(4.0));
        assert!(space.meeting(|b| b.meets(&unit(5.01))).is_empty());
        assert_eq!(space.meeting(|b| b.meets(&unit(4.9))), [0]);
    }
}
