//! The world's seven tick lists: at every step it calls what is in the first, then in the second and so on (atomic_tick
//! 0x2D1E20), the things of a list in the order they came into the world.

use core::mem::MaybeUninit;

use engine_math::GameTime;
use game_core::order;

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

impl TickList {
    pub(super) const COUNT: usize = 7;
}

/// A step of the world, or a part of one.
#[derive(Clone, Copy)]
pub(super) struct Step {
    pub elapsed: u32,
    pub end: GameTime,
    /// It ends where a whole step does.
    pub is_whole: bool,
}

/// The most a list may have.
const MOST: usize = 1024;

/// Calls all that is in one of the world's lists, by its order. What comes into the list meanwhile waits for the next step.
///
/// # Safety
/// `world` is live, on the thread that changes it, and so is all that its lists have.
pub(super) unsafe fn call(world: raw::CoreWorld, list: usize, step: Step) {
    // SAFETY: the caller's; a node is called with its own object.
    unsafe {
        let Some(first) = world.ticks().at(list).head() else { return };
        // Room for the most a list may have, of which only what the list has is written. (Laid out whole as nothing, it
        // was nine tenths of a step of a world in which little goes on: 21,000 of 23,350 instructions, seven lists.)
        let mut room = [const { MaybeUninit::<(u32, raw::TickDelegate)>::uninit() }; MOST];
        let (mut count, mut in_order, mut last) = (0, true, 0);
        for node in core::iter::successors(Some(first), |node| node.next()) {
            let order = read(node.order());
            // Things come into a list in the order of their numbers, mostly: then there is nothing to sort.
            in_order &= count == 0 || last < order;
            last = order;
            room.get_mut(count).expect("ticks: a list with too many").write((order, node));
            count += 1;
        }
        // SAFETY: the first `count` of the room were written just above, and the room outlives the calls.
        let nodes = core::slice::from_raw_parts_mut(room.as_mut_ptr().cast::<(u32, raw::TickDelegate)>(), count);
        // No two have the same number then, so that a sort would leave them as they are.
        if !in_order {
            order::sort(nodes, |one, other| one.0 < other.0);
        }
        for &(_, node) in nodes.iter() {
            let called = core::ptr::NonNull::new(read(node.function()) as *mut core::ffi::c_void).expect("ticks: a node's function");
            raw::engine_called_each_step(called, read(node.object()), step.elapsed, step.end.0, step.is_whole.into());
        }
    }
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
