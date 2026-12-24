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
        self.tree.walk(&meets, |member| {
            if meets(&member.bounds) {
                found.push((member.number, member.what));
            }
        });
        found.sort_unstable_by_key(|&(number, _)| number);
        found.into_iter().map(|(_, what)| what).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit(x: f32) -> Bounds {
        Bounds { min: [x, 0.0, 0.0], max: [x + 1.0, 1.0, 1.0] }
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
