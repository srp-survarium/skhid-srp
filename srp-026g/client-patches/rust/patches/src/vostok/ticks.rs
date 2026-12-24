//! The world's seven tick lists: at every step it calls what is in the first, then in the second and so on (atomic_tick
//! 0x2D1E20), the things of a list in the order they came into the world.

use super::world::read;
use crate::raw;

/// A list, by its place in the world's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TickList {
    /// The places, who comes back, and the batteries that appear.
    Players = 0,
    /// The rules of a match's time and score.
    Rules = 1,
    /// The players, each up to the end of the step, before the bodies of the world go it.
    BeforeBodies = 2,
    /// The players, each to where their body went, and the grenades that touched something and go off by it.
    AfterBodies = 4,
    /// The medicines and oxygen tanks in use, and the grenades whose pin is out.
    ItemsInUse = 6,
}

/// The number of what comes into a world next: it is called after those of a lower one.
///
/// # Safety
/// `world` is live, on the thread that changes it.
pub(super) unsafe fn next_order(world: raw::CoreWorld) -> u32 {
    // SAFETY: the caller's; a world has its counter from its start on.
    unsafe {
        let next = world.tick_counter().expect("ticks: a world's counter").value();
        let order = read(next);
        next.write(order.wrapping_add(1));
        order
    }
}

/// A thing comes into a world: its place in the order.
///
/// # Safety
/// `node` is a live thing's, `world` the world it is in from now on, on the thread that changes it.
pub(super) unsafe fn come(world: raw::CoreWorld, node: raw::TickDelegate) {
    // SAFETY: the caller's.
    unsafe { node.order().write(next_order(world)) };
}

/// A thing comes into a world and is called from now on.
///
/// # Safety
/// As `come`; it is in no list yet.
pub(super) unsafe fn come_to(world: raw::CoreWorld, node: raw::TickDelegate, to: TickList) {
    // SAFETY: the caller's.
    unsafe {
        come(world, node);
        join(world, node, to);
    }
}

/// A thing that is in no list is called from now on.
///
/// # Safety
/// As `come`, for the world it is in.
pub(super) unsafe fn join(world: raw::CoreWorld, node: raw::TickDelegate, to: TickList) {
    // SAFETY: the caller's; the list's links lead to live nodes: who frees one takes it out first.
    unsafe {
        let list = world.ticks().at(to as usize);
        node.list().write(to as u8);
        list.count().write(read(list.count()).wrapping_add(1));
        node.set_previous(list.tail());
        node.set_next(None);
        match list.head() {
            Some(_) => list.tail().expect("ticks: a list's last").set_next(Some(node)),
            None => list.set_head(Some(node)),
        }
        list.set_tail(Some(node));
    }
}

/// It is called no more.
///
/// # Safety
/// As `join`, for a node of one of the world's lists.
pub(super) unsafe fn leave(world: raw::CoreWorld, node: raw::TickDelegate) {
    // SAFETY: as `join`.
    unsafe {
        let list = world.ticks().at(usize::from(read(node.list())));
        node.list().write(u8::MAX);
        if list.head().is_none() {
            return;
        }
        let (before, after) = (node.previous(), node.next());
        match before {
            Some(before) => before.set_next(after),
            None => list.set_head(after),
        }
        match after {
            Some(after) => after.set_previous(before),
            None => list.set_tail(before),
        }
        node.set_previous(None);
        node.set_next(None);
        list.count().write(read(list.count()).wrapping_sub(1));
    }
}
