//! What a match asks at every step: the core has seven lists of it, one after the other, each in the order its things joined
//! the match (atomic_tick 0x2D1E20).

use super::world::read;
use crate::raw;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(super) enum StepList {
    /// The places, who comes back, and the batteries that appear.
    Players,
    /// The rules of a match's time and score.
    Rules,
}

/// The number of who joins the match next: it is asked after those of a lower one.
///
/// # Safety
/// `core` is live, on the match's thread.
pub(super) unsafe fn next_order(core: raw::CoreWorld) -> u32 {
    // SAFETY: the caller's; the count is the core's.
    unsafe {
        let joined = core.tick_counter().expect("step list: the core's count").value();
        let order = read(joined);
        joined.write(order.wrapping_add(1));
        order
    }
}

/// `asked` joins the list, the last of it.
///
/// # Safety
/// `core` is live, on the match's thread; `asked` is in no list, and lives while the core asks it.
pub(super) unsafe fn join(core: raw::CoreWorld, which: StepList, asked: raw::TickDelegate) {
    // SAFETY: the caller's; the list and the count of who joined are the core's.
    unsafe {
        let list = match which {
            StepList::Players => core.place_ticks(),
            StepList::Rules => core.logic_ticks(),
        };
        asked.order().write(next_order(core));
        asked.list().write(which as u8);
        list.count().write(read(list.count()).wrapping_add(1));
        asked.set_previous(list.tail());
        asked.set_next(None);
        match list.head() {
            None => list.set_head(Some(asked)),
            Some(_) => list.tail().expect("step list: the last of a list").set_next(Some(asked)),
        }
        list.set_tail(Some(asked));
    }
}
