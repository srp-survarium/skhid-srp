//! A match's input lists in its world: room for their nodes (patch 318).
//!
//! game_world_core keeps, for each place and each kind of input (player,
//! profile), a list of its inputs (480h a place) and a list of the times of
//! those that came from the network (190h a place, the duplicate test's);
//! and, as its first member, one list of input events: an event for each
//! time some place's input changes, which the world steps by.
//! Each list has a pool of its own, built over 27 nodes inside the list
//! (0x5A240 at 0x2D5333; 0x2D5400; 0x2D3E40): {free, held, capacity, nodes}.
//! A node is taken from `free` and put back on it (the allocates 0x1FCB60,
//! 0x1FCB00 and 0x2D3D70, the evictions 0x2D48B0 and 0x2D4BE0, the clears
//! 0x2D53C0 and 0x2D3DF0, and the removals inside discard, move, erase,
//! reset and the resize); a full pool evicts its list's oldest node first.
//! No code of the lists reads the pool's buffer or its size after the
//! constructor, so a [`Built`] list's pool is seated over a room of ours
//! instead, and a [`Destroyed`] one's put back as the game built it and the
//! room freed.
use core::ptr::{self, NonNull};

use super::Context;
use super::world::read;
use crate::raw;

/// The nodes inside a list, the game's own room.
pub const INLINE_NODES: u32 = 27;

/// Which of a place's lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Its inputs (player or profile).
    Inputs,
    /// The times of its inputs that came from the network.
    Times,
    /// The match's input events, every place's.
    Events,
}

impl Kind {
    /// A node's bytes.
    const fn node(self) -> usize {
        match self {
            Kind::Inputs => raw::PlayerInputNode::SIZE,
            Kind::Times => raw::PlayerInputTimeNode::SIZE,
            Kind::Events => raw::InputEvent::SIZE,
        }
    }
}

/// Makes `nodes` nodes of `size` bytes from `first` on a free chain: each
/// node's first word the next node, the last one's 0 (as 0x5A240 and
/// 0x2D5400 leave a pool's).
///
/// # Safety
/// `first` is `nodes` x `size` writable bytes, `size` at least a pointer's.
unsafe fn chain(first: *mut u8, nodes: u32, size: usize) {
    for index in 0..nodes as usize {
        let next = if index + 1 < nodes as usize { first.wrapping_add((index + 1) * size) } else { ptr::null_mut() };
        // SAFETY: node `index` is inside the caller's bytes.
        unsafe { first.add(index * size).cast::<*mut u8>().write_unaligned(next) };
    }
}

/// A pool over `nodes` free nodes from `first`, none held.
///
/// # Safety
/// `pool` is a live pool none of whose nodes is held, and `first` is
/// `nodes` nodes of its list's kind that stay the pool's alone.
unsafe fn seat(pool: raw::InputNodePool, first: *mut u8, nodes: u32, kind: Kind) {
    // SAFETY: the caller's.
    unsafe {
        chain(first, nodes, kind.node());
        pool.set_nodes(first);
        pool.capacity().write_volatile(nodes);
        pool.held().write_volatile(0);
        pool.set_free(first);
    }
}

/// HeapAlloc's HEAP_ZERO_MEMORY.
const HEAP_ZERO_MEMORY: u32 = 0x8;

/// Why a list keeps the game's 27 nodes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoRoom {
    /// Its pool is not as its constructor leaves it (`held` nodes out, or
    /// not over the list's own nodes).
    NotFresh { held: u32, capacity: u32 },
    /// The heap gave none.
    NoMemory,
}

/// A list whose pool its constructor just built over the nodes inside it.
#[derive(Clone, Copy, Debug)]
pub struct Built {
    pool: raw::InputNodePool,
    inline: *mut u8,
    kind: Kind,
}

impl Built {
    /// `input_list.nodes_built`: ESI the list.
    pub fn inputs(ctx: &Context<'_>) -> Option<Built> {
        // SAFETY: at the site ESI is the list 0x2D5300 is constructing, its
        // pool built the call before; both are parts of it.
        unsafe {
            let list = raw::site::input_list_nodes_built::list(ctx)?;
            Some(Built { pool: list.pool(), inline: list.nodes().address() as usize as *mut u8, kind: Kind::Inputs })
        }
    }

    /// `input_list.times_built`: ESI the list + 4.
    pub fn times(ctx: &Context<'_>) -> Option<Built> {
        // SAFETY: at the site ESI is 4 into the list 0x2D4780 is
        // constructing, its pool built the call before.
        unsafe {
            let built = raw::site::input_list_times_built::built(ctx)?;
            Some(Built { pool: built.pool(), inline: built.nodes().address() as usize as *mut u8, kind: Kind::Times })
        }
    }

    /// `input_list.events_built`: ESI the world core's input events.
    pub fn events(ctx: &Context<'_>) -> Option<Built> {
        // SAFETY: at the site ESI is the list 0x2D3BC0 is constructing (the
        // world core's first member), its pool built the call before.
        unsafe {
            let list = raw::site::input_list_events_built::events(ctx)?;
            Some(Built { pool: list.pool(), inline: list.nodes().address() as usize as *mut u8, kind: Kind::Events })
        }
    }

    pub fn kind(self) -> Kind {
        self.kind
    }

    /// Its pool over a room of `nodes` nodes from the process heap, zeroed,
    /// the list's own until [`Destroyed::release`].
    pub fn widen(self, nodes: u32) -> Result<(), NoRoom> {
        // SAFETY: the pool of the list being constructed at this site.
        let (held, capacity, seated) =
            unsafe { (read(self.pool.held()), read(self.pool.capacity()), self.pool.nodes()) };
        if held != 0 || capacity != INLINE_NODES || seated != self.inline {
            return Err(NoRoom::NotFresh { held, capacity });
        }
        let bytes = (nodes as usize).checked_mul(self.kind.node()).filter(|bytes| *bytes != 0 && *bytes <= u32::MAX as usize);
        let Some(bytes) = bytes else { return Err(NoRoom::NoMemory) };
        // SAFETY: kernel32's imports (the exe's IAT slots): a zeroed block
        // of the process heap, ours from here on.
        let room = unsafe { (raw::engine_heap_alloc)((raw::engine_get_process_heap)(), HEAP_ZERO_MEMORY, bytes as u32) };
        let Some(room) = NonNull::new(room.cast::<u8>()) else { return Err(NoRoom::NoMemory) };
        // SAFETY: the pool holds no node (checked), and the room is `nodes`
        // nodes nothing else has.
        unsafe { seat(self.pool, room.as_ptr(), nodes, self.kind) };
        Ok(())
    }
}

/// What became of a destroyed list's room.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Released {
    /// It had the game's own nodes: nothing to do.
    Inline,
    /// Its room is freed, its pool over the nodes inside it again.
    Freed,
    /// `held` of its nodes are still out: the room is left to them.
    Held { held: u32 },
    /// The heap did not take the room back: the pool is left on it.
    NotFreed,
}

/// A list its destructor has just emptied.
#[derive(Clone, Copy, Debug)]
pub struct Destroyed {
    pool: raw::InputNodePool,
    inline: *mut u8,
    kind: Kind,
}

impl Destroyed {
    /// `input_list.nodes_destroyed`: ESI the list.
    pub fn inputs(ctx: &Context<'_>) -> Option<Destroyed> {
        // SAFETY: at the site ESI is the list the loop 0x2D4700 has just
        // cleared, still whole (the loop only steps on).
        unsafe {
            let list = raw::site::input_list_nodes_destroyed::list(ctx)?;
            Some(Destroyed { pool: list.pool(), inline: list.nodes().address() as usize as *mut u8, kind: Kind::Inputs })
        }
    }

    /// `input_list.times_destroyed`: ESI the list.
    pub fn times(ctx: &Context<'_>) -> Option<Destroyed> {
        // SAFETY: as `inputs`, the loop 0x2D4800.
        unsafe {
            let list = raw::site::input_list_times_destroyed::list(ctx)?;
            Some(Destroyed { pool: list.pool(), inline: list.nodes().address() as usize as *mut u8, kind: Kind::Times })
        }
    }

    /// `input_list.core_destroyed`: ESI the match whose world core's
    /// destructor has just returned; its input events were cleared last.
    pub fn events(ctx: &Context<'_>) -> Option<Destroyed> {
        // SAFETY: at the site ESI is the pvp_match_core being destroyed,
        // its world core a part of it: destroyed, its bytes still the
        // match's (the destructor frees nothing of the core itself).
        unsafe {
            let list = raw::site::input_list_core_destroyed::pvp_match(ctx)?.core().input_events();
            Some(Destroyed { pool: list.pool(), inline: list.nodes().address() as usize as *mut u8, kind: Kind::Events })
        }
    }

    pub fn kind(self) -> Kind {
        self.kind
    }

    /// Frees the room [`Built::widen`] gave it, its pool put back as the
    /// game's constructor left it.
    pub fn release(self) -> Released {
        // SAFETY: the pool of the list at this site.
        let (held, room) = unsafe { (read(self.pool.held()), self.pool.nodes()) };
        if room == self.inline {
            return Released::Inline;
        }
        if held != 0 {
            return Released::Held { held };
        }
        // SAFETY: a pool's buffer is the list's own nodes or the room
        // `widen` took from the process heap, nothing else writes it; none
        // of its nodes is held, so nothing points into it.
        let freed = unsafe { (raw::engine_heap_free)((raw::engine_get_process_heap)(), 0, room.cast()) };
        if freed == 0 {
            return Released::NotFreed;
        }
        // SAFETY: no node is held; the 27 nodes inside the list are its own.
        unsafe { seat(self.pool, self.inline, INLINE_NODES, self.kind) };
        Released::Freed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chain_links_each_node_to_the_next_and_ends_at_zero() {
        for kind in [Kind::Inputs, Kind::Times, Kind::Events] {
            let size = kind.node();
            let mut room = [0xAAu8; 5 * 0x1C0];
            let first = room.as_mut_ptr();
            // SAFETY: five nodes of at most 1C0h bytes are inside `room`.
            unsafe { chain(first, 5, size) };
            let next = |index: usize| {
                let mut word = [0u8; core::mem::size_of::<usize>()];
                word.copy_from_slice(&room[index * size..index * size + core::mem::size_of::<usize>()]);
                usize::from_ne_bytes(word)
            };
            for index in 0..4 {
                assert_eq!(next(index), first as usize + (index + 1) * size, "{kind:?} {index}");
            }
            assert_eq!(next(4), 0);
            // Nothing past each node's first word, nothing past the last node.
            assert!(room[core::mem::size_of::<usize>()..size].iter().all(|byte| *byte == 0xAA));
            assert!(room[5 * size..].iter().all(|byte| *byte == 0xAA));
        }
    }
}
