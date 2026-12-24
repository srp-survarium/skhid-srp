//! Read the live loader's bounds once, before the native indexed access.
use super::{Context, Reg, Thread};
use super::world::read;
use crate::raw;

pub fn fsm_has_state(ctx: &Context<'_>) -> bool {
    // SAFETY: ESI is the live FSM at this site; the search already stored
    // its selected state. No state pointer is followed here.
    unsafe { raw::site::deserialize_fsm_selected::fsm(ctx)
        .is_some_and(|fsm| read(fsm.selected()) != 0) }
}

pub fn anomaly_has_index(ctx: &Context<'_>) -> bool {
    // SAFETY: EDI owns this live vector for the synchronous load. We read
    // only the vector bounds, never an element chosen by the packet.
    unsafe { raw::site::deserialize_anomaly_state::anomaly(ctx).is_some_and(|anomaly|
        contains(anomaly.states_begin() as usize, anomaly.states_end() as usize,
                 ctx.reg(Reg::Ecx) & 0xff)) }
}

pub fn artefact_has_index(ctx: &Context<'_>) -> bool {
    // SAFETY: ECX is the inventory's live core at this site. Its registry
    // cannot change during the synchronous load; EAX is the zero-extended id.
    unsafe { raw::site::deserialize_artefact::core(ctx).is_some_and(|core|
        contains(core.artefacts_begin().map_or(0, |v| v.address() as usize),
                 core.artefacts_end().map_or(0, |v| v.address() as usize), ctx.reg(Reg::Eax))) }
}

/// At `deserialize.death_animation`: a dead state's `m_animation_index` past
/// its set's death lists becomes 0, their first entry, before
/// get_death_animations indexes both lists with it.
pub fn keep_death_animation_in_set(ctx: &Context<'_>) {
    // SAFETY: the context is this site's: get_death_animations' entry frame,
    // on the game's thread, its first argument the selector's live set (the
    // native reads both lists through it next). Only the set's two counts and
    // the index argument are touched, never an entry the world chose.
    unsafe {
        let Some(frame) = raw::site::deserialize_death_animation::frame(ctx) else { return };
        let Some(set) = frame.set() else { return };
        let index = frame.index();
        if let Some(kept) = kept_death_animation(read(index), deaths(set)) {
            index.write_volatile(kept);
        }
    }
}

/// How many deaths both of `set`'s lists have.
///
/// # Safety
/// `set` is a live set on the game's thread.
unsafe fn deaths(set: raw::UserAnimations) -> u32 {
    // SAFETY: the caller's.
    unsafe { read(set.death_count()).min(read(set.death_hud_count())) }
}

/// Which of `set`'s deaths `index` is, as a world names it.
///
/// # Safety
/// As `deaths`.
pub(super) unsafe fn death_animation(set: raw::UserAnimations, index: u32) -> u32 {
    // SAFETY: the caller's.
    kept_death_animation(index, unsafe { deaths(set) }).unwrap_or(index)
}

/// The index to read the death lists with instead of `index`: `None` keeps
/// it. Past the lists it is 0, the index the game's own pick gives a set of
/// one, so a world never reads further than the game does (a list of none,
/// which no config has, is read at 0 as the game would).
fn kept_death_animation(index: u32, count: u32) -> Option<u32> {
    (index != 0 && index >= count).then_some(0)
}

/// What `inventory` has in one of its slots, if it can be thrown: a sponge or a grenade set. A world names any.
///
/// # Safety
/// `inventory` is a live inventory on the game's thread.
pub(super) unsafe fn throwable(inventory: raw::Inventory, slot: u32) -> Option<raw::InventorySlot> {
    // SAFETY: the caller's; one of its 23 slots, and only the vtable word of the item there.
    unsafe {
        let slot = (slot < u32::from(super::inventory::SLOTS)).then(|| inventory.slots().at(slot as usize))?;
        slot.item().is_some_and(|item| is_grenade_set(read(item.vtable())) || super::sponge::is_sponge(item)).then_some(slot)
    }
}

/// Whether `inventory` has something to throw in its grenade slot: a sponge, or a grenade set with a grenade left that is
/// not thrown yet.
///
/// # Safety
/// `inventory` is a live inventory on the game's thread.
pub(super) unsafe fn can_throw(thread: &Thread, inventory: raw::Inventory) -> bool {
    // SAFETY: the caller's; one of its 23 slots, and an item is taken for a grenade set by its vtable.
    unsafe {
        let slot = throwable(inventory, read(inventory.grenade_slot()));
        let Some(item) = slot.and_then(|slot| slot.item()) else { return false };
        match super::sponge::sponge_item(thread, Some(item)) {
            Some(sponge) => sponge.can_throw(),
            None => {
                let (set, of) = (item.grenade_set(), super::gun::stack(item));
                let last = of.left().checked_sub(1).and_then(|last| u8::try_from(last).ok());
                last.and_then(|last| super::gun_states::grenade(set, last)).is_some_and(|grenade| read(grenade.explode_time()) == NOT_THROWN)
            }
        }
    }
}

/// When a grenade explodes that is not thrown.
const NOT_THROWN: u32 = u32::MAX;

/// Whether an item's vtable is a grenade set's (the client's grenade_set,
/// or grenade_set_core): the only items with a grenade vector at +268h.
fn is_grenade_set(vtable: u32) -> bool {
    [raw::image::GRENADE_SET_VTABLE, raw::image::GRENADE_SET_CORE_VTABLE].contains(&vtable)
}

fn contains(begin: usize, end: usize, index: u32) -> bool {
    begin != 0 && end.checked_sub(begin)
        .is_some_and(|bytes| bytes.is_multiple_of(4) && (index as usize) < bytes / 4)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_complete_in_range_slots_can_be_read() {
        assert!(contains(100, 112, 0));
        assert!(contains(100, 112, 2));
        for (begin, end, index) in [(100,112,3), (0,12,0), (100,100,0),
            (100,99,0), (100,111,0), (100,112,u32::MAX)] {
            assert!(!contains(begin, end, index));
        }
    }

    #[test]
    fn an_ammo_id_past_the_list_is_the_first() {
        for (index, count) in [(0, 0), (0, 1), (0, 3), (2, 3), (7, 8)] {
            assert_eq!(kept_ammo(index, count), None);
        }
        for (index, count) in [(1, 0), (255, 0), (1, 1), (7, 1), (3, 3), (8, 8), (255, 8)] {
            assert_eq!(kept_ammo(index, count), Some(0));
        }
    }

    #[test]
    fn only_a_grenade_set_has_grenades() {
        assert!(is_grenade_set(0xA0B56C));
        assert!(is_grenade_set(0xA14824));
        assert!(!is_grenade_set(0xA04174)); // a weapon
        assert!(!is_grenade_set(0));
    }

    #[test]
    fn a_death_animation_past_the_set_reads_its_first() {
        assert_eq!(kept_death_animation(0, 1), None);
        assert_eq!(kept_death_animation(1, 2), None);
        for (index, count) in [(1, 1), (2, 2), (255, 2), (u32::MAX, 4)] {
            assert_eq!(kept_death_animation(index, count), Some(0));
        }
        // A list of none: no index is in it; the world reads no further than
        // the game's own 0.
        assert_eq!(kept_death_animation(3, 0), Some(0));
        assert_eq!(kept_death_animation(0, 0), None);
    }
}
