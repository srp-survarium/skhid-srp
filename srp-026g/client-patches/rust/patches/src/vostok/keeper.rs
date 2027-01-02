//! Keeper of the Artifacts' native sites (patch 109, artefact-skills.md "Keeper of the
//! Artifacts"): the map's hidden Keeper pool, as the core world registers it, and at each
//! player's tick its kit, its place's deaths in the match's statistics and its first empty
//! container.
//!
//! - The pool: the artefacts of the map's anomaly with no container (content edit
//!   artefact-keeper-1.json; no anomaly of the stock maps has none), registered by
//!   generic_anomaly_core::register_artefacts (0x31B8E0) at the core world's artefact vector's
//!   length on, in pool order. Every resolve links rebuilds the vector from empty, so the first
//!   registration of a load sees it empty and forgets the last map's pool. Every game, a late
//!   joiner's too, registers the same map the same way: the same ids.
//! - What the pool's artefacts are is native: the anomaly ticks them, its save writes them in
//!   every world (their activation time too, the gift's mark), the inventory's save names the one
//!   a container holds.
use core::mem::MaybeUninit;

use super::world::{Player, read};
use super::{Context, GameCell, Reg, Thread, artefact_skills, match_statistics};
use crate::artefact_keeper::{Containers, History, Mend, Mended, Registered, Standing};
use crate::artefact_skills::Skills;
use crate::raw;
use super::world_step::MatchWorld;
use artefact_carry::ArtefactId;

/// The map's Keeper pool: its world's ids `first .. first + count`.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Pool {
    world: u32,
    first: u8,
    count: u8,
}

static POOL: GameCell<Option<Pool>> = GameCell::new(None);

/// The entries a core world's artefact registry has room for: an artefact's id is a byte, 0xFF
/// none (register_artefacts writes the count it is pushed at, 0x31B942). The game's inline buffer
/// holds 128 (the constructor's 0x2CFFE3); the hidden pool's six kinds (120 artefacts) beside a
/// map's own (Radar's 28) need more, and srp refuses a map past this (maps.rs).
pub const REGISTRY_ROOM: usize = 255;

const REGISTRY_LABEL: &core::ffi::CStr = c"srp keeper registry";

/// game_world_core's constructor at its registry's capacity store (0x2CFFE8, EBX the core world,
/// EAX the inline buffer's end): the registry on a block of the game's allocator of
/// [`REGISTRY_ROOM`] entries, empty, EAX its end (the replayed store writes it as the capacity).
/// Without the allocator or a block it stays inline (128).
pub fn registry_room(ctx: &mut Context<'_>) {
    use raw::site::keeper_registry_room as site;
    // SAFETY: the constructor's own core world, its registry not yet used.
    let Some(core) = (unsafe { site::core(ctx) }) else { return };
    let Some(allocator) = super::gun_cook::allocator() else { return };
    let bytes = (REGISTRY_ROOM * 4) as u32;
    // SAFETY: the game's allocator, set before any match; the block is the registry's alone until
    // registry_release frees it.
    let block = unsafe { raw::engine_malloc(allocator, bytes, REGISTRY_LABEL.as_ptr().cast()) } as usize as u32;
    if block == 0 {
        return;
    }
    // SAFETY: the constructor's core world: its registry's begin and end, written as the
    // constructor wrote them (0x2CFFD7, 0x2CFFDD), now the block's.
    unsafe {
        *core.registry_begin() = block;
        *core.registry_end() = block;
    }
    ctx.set_reg(Reg::Eax, block + bytes);
}

/// game_world_core's destructor after its registry's clear (0x2D0355, EBP the core world, every
/// reference released, end = begin): the block registry_room gave back to the allocator, the
/// registry on its inline buffer again (empty, 128) for the members' destructors after.
pub fn registry_release(ctx: &mut Context<'_>) {
    use raw::site::keeper_registry_release as site;
    // SAFETY: the destructor's own core world.
    let Some(core) = (unsafe { site::core(ctx) }) else { return };
    // SAFETY: its registry's begin and its inline buffer's address.
    let (begin, inline) = unsafe { (*core.registry_begin(), core.registry_inline().address()) };
    if begin == inline {
        return;
    }
    let Some(allocator) = super::gun_cook::allocator() else { return };
    // SAFETY: the core world's registry, empty; its block the allocator's (registry_room), freed
    // once, no reference left in it.
    unsafe {
        *core.registry_begin() = inline;
        *core.registry_end() = inline;
        *core.registry_capacity() = inline + 0x200;
        let mut pointer = begin as usize as *mut core::ffi::c_void;
        raw::engine_free(allocator, pointer, &mut pointer);
    }
}

/// The first `count` of a room.
///
/// # Safety
/// They were written.
unsafe fn written<T>(room: &mut [MaybeUninit<T>], count: usize) -> &mut [T] {
    let slice: *mut [MaybeUninit<T>] = &mut room[..count];
    // SAFETY: the caller's: each of them is a T.
    unsafe { &mut *(slice as *mut [T]) }
}

/// The core world's registered artefacts (+18940h), each with its id.
pub(super) fn registered(world: raw::CoreWorld) -> impl Iterator<Item = (ArtefactId, raw::Artefact)> + Clone {
    // SAFETY: the live core world's vector of registered artefacts (inventory::deserialize
    // 0x2FE655 indexes it by id); its bounded length is checked before indexing.
    let (first, count) = unsafe {
        match (world.artefacts_begin(), world.artefacts_end()) {
            (Some(first), Some(end)) if first.address().is_multiple_of(4) => (Some(first), end.index_from(first).unwrap_or(0)),
            _ => (None, 0),
        }
    };
    (0..count.min(255)).filter_map(move |n| {
        // SAFETY: below the vector's length; an entry is an artefact or null.
        let item = unsafe { first?.at(n).item()?.artefact() };
        Some((ArtefactId::parse(n as u8)?, item))
    })
}

/// The mark a gift leaves (artefact +2A0h, its activation time): the constructor's u32::MAX
/// (0x313059) until a give writes [`GIVEN`]; an activation (only ever after a give) writes its
/// time. No other code writes it, it is read only in state 4 (which an activation enters having
/// written it), and every world saves and loads it in every state (0x313735, 0x3137F7).
const NEVER: u32 = u32::MAX;
const GIVEN: u32 = 0;

/// A registered artefact's history, by its mark.
pub(super) fn history(item: raw::Artefact) -> History {
    // SAFETY: a registered artefact's activation time, a u32 of artefact_base.
    match unsafe { read(item.active_since()) } {
        NEVER => History::Unused,
        _ => History::Given,
    }
}

/// Marks a pool artefact given (inventory::take_dormant, once its take put it in the inventory).
pub(super) fn mark_given(item: raw::Artefact) {
    // SAFETY: as in `history`; read only in state 4, which the take does not enter.
    unsafe { item.active_since().write_volatile(GIVEN) };
}

/// An anomaly registers its artefacts in its world: a load's first registration forgets the last pool; an anomaly with no
/// container and a pool is the Keeper pool.
pub(super) fn register(anomaly: raw::GenericAnomalyCore, world: raw::CoreWorld, thread: &Thread) {
    // SAFETY: the core world's artefact vector bounds; the anomaly's container vector bounds
    // and pool count, set by its load.
    let (start, hidden, count) = unsafe {
        let start = world.artefacts_begin().zip(world.artefacts_end()).and_then(|(b, e)| e.index_from(b));
        (start, anomaly.containers_begin() == anomaly.containers_end(), read(anomaly.pool_count()))
    };
    let Some(start) = start else { return };
    POOL.update(thread, |pool| {
        // A load's first registration: the last map's pool is gone.
        let pool = pool.filter(|_| start != 0);
        match (pool, u8::try_from(start), u8::try_from(count)) {
            (None, Ok(first), Ok(count)) if hidden && count > 0 => Some(Pool { world: world.address(), first, count }),
            _ => pool,
        }
    });
}

/// A player at its tick, before its animations go on, its world core's.
pub struct Recipient<'t> {
    player: raw::Player,
    world: raw::CoreWorld,
    thread: &'t Thread,
}

impl<'t> Recipient<'t> {
    pub fn of(player: &Player<'t>) -> Option<Recipient<'t>> {
        // SAFETY: a live player's world core.
        let world = unsafe { player.this.world_core()? };
        Some(Recipient { player: player.this, world, thread: player.thread() })
    }

    pub fn place(&self) -> u8 {
        // SAFETY: the live player's place byte.
        unsafe { read(self.player.place()) }
    }

    /// Its kit's packed artefact skills (modifier 40: the Keeper bit, the match's draw, srp's
    /// late joiner's mark).
    pub fn skills(&self) -> Skills {
        artefact_skills::skills(self.player)
    }

    /// The match's standing for its place: not started before the time rule is in process (core
    /// +18FE4h 3; 1 waiting, 2 the countdown), else the deaths and suicides the statistics count for
    /// the place.
    pub fn standing(&self) -> Standing {
        // SAFETY: the world core's time state, a u32 the time rule writes.
        if unsafe { read(self.world.time_state()) } != 3 {
            return Standing::NotStarted;
        }
        // SAFETY: the world core's live statistics handler, when set.
        let shared = unsafe { self.world.statistics().map(|s| s.shared()) };
        Standing::Started { deaths: shared.map_or(0, |shared| match_statistics::deaths(shared, self.place())) }
    }

    /// Its artefact containers, as a gift can go into them: none while it is dead.
    pub fn containers(&self) -> Containers {
        // SAFETY: the live player's alive byte.
        if unsafe { read(self.player.alive()) } == 0 {
            return Containers::None;
        }
        match super::inventory::Inventory::of_player(self.player, self.thread).map(|i| i.container_space()) {
            Some(super::inventory::ContainerSpace::Available) => Containers::Free,
            Some(super::inventory::ContainerSpace::Full) => Containers::Full,
            Some(super::inventory::ContainerSpace::Missing) | None => Containers::None,
        }
    }

    /// The map's Keeper pool (none on a map without it), each artefact with its kind and
    /// whereabouts, in id order.
    pub fn pool(&self) -> impl Iterator<Item = Registered> + Clone + use<'t> {
        let pool = POOL.get(self.thread).filter(|pool| pool.world == self.world.address());
        registered(self.world).filter_map(move |(id, item)| {
            let pool = pool?;
            (pool.first..pool.first.saturating_add(pool.count)).contains(&id.get()).then_some(())?;
            // SAFETY: a registered artefact's inventory_item, at its start.
            let kind = super::artefact::kind(unsafe { item.item() })?;
            Some(Registered { id, kind, history: history(item) })
        })
    }

    /// Gives the player the pool's artefact `id` into its first empty container; false when it
    /// is no longer unused or no container is empty.
    pub fn give(&self, id: ArtefactId) -> bool {
        let Some((_, item)) = registered(self.world).find(|(at, _)| *at == id) else { return false };
        super::inventory::Inventory::of_player(self.player, self.thread)
            .is_some_and(|mut inventory| inventory.take_dormant(item))
    }
}

/// The end of a world's load (world_state.rs):
/// every kit of every place made to hold the registered artefacts the world says it holds.
///
/// A world carries every registered artefact with its inventory and slot (inventory_item's load
/// 0x2FFF8D: the place and kit of its holder, 0xFF none; +254h the slot), but a place's inventory
/// only for its current kit, and only that kit's saved container range (inventory::deserialize
/// 0x2FE5E7: a count of 0, a kit never set up when the world was saved, writes no slot at all).
/// Every other slot keeps what the game's own run put there after the world was saved: a gift (or
/// any take) the world has dormant again, or nothing where the world has an artefact. So, for
/// each kit's 23 slots: a registered artefact the world has elsewhere (another inventory, another
/// slot, none) leaves it (`Mend::Emptied`), and an artefact the world has in it at an empty slot
/// comes in (`Mend::Restored`). The world alone decides, so every game that loads it holds the
/// same, the same as the game that did not load it (its slots and its artefacts' words agree:
/// set_item, remove_item and the eviction write both). `mended` is told each change.
pub fn reconcile(world: &MatchWorld<'_>, mut mended: impl FnMut(Mended)) {
    use super::inventory::{KitSlots, SLOTS};
    let MatchWorld { core: world, thread } = *world;
    // The registered artefacts by address, for the slots' items (no item is read as an artefact
    // before it is found here).
    // Take one snapshot of the registered items. The world owns them for this
    // load. KitSlots changes slot pointers and references only, so neither the
    // assigned inventories nor their slot numbers change while we mend them.
    // Room for the 255 ids there can be, of which only what is registered is written: every load of a world comes here,
    // and laid out as nothing the two were 12 KB written at each (3,065 words of a load's 6,300 instructions).
    let mut assigned = [const { MaybeUninit::uninit() }; 255];
    let mut known = [const { MaybeUninit::<(u32, u8)>::uninit() }; 255];
    let (mut count, mut held) = (0, 0);
    for (id, item) in registered(world) {
        known[count].write((item.address(), id.get()));
        count += 1;
        // SAFETY: this live registered artefact's inventory_item fields.
        let (owner, index) = unsafe { (item.item().inventory(), read(item.item().inventory_slot())) };
        if let (Some(owner), Ok(slot)) = (owner, u8::try_from(index)) && slot < SLOTS {
            assigned[held].write((owner, slot, id, item));
            held += 1;
        }
    }
    if count == 0 {
        return;
    }
    // SAFETY: the first `count` of the one and `held` of the other were written just above.
    let (known, assigned) = unsafe { (written(&mut known, count), written(&mut assigned, held)) };
    known.sort_unstable();
    let registered_id = |address: u32| known.binary_search_by_key(&address, |k| k.0).ok().map(|at| known[at].1);
    // SAFETY: the live core world's places vector; each place's three kit players, kept when its
    // player leaves.
    let Some((first, end)) = (unsafe { world.places().zip(world.places_end()) }) else { return };
    let places = end.index_from(first).unwrap_or(0).min(usize::from(u8::MAX));
    for place in 0..places {
        // SAFETY: below the vector's end.
        let entry = unsafe { first.at(place) };
        for kit in 0..3u8 {
            // SAFETY: as above.
            let player = unsafe {
                match kit {
                    0 => entry.kit0(),
                    1 => entry.kit1(),
                    _ => entry.kit2(),
                }
            };
            let Some(mut slots) = player.and_then(|player| KitSlots::of_player(player, thread)) else { continue };
            let at = |slot, id, how| Mended { place: place as u8, kit, slot, id, how };
            for slot in 0..SLOTS {
                let Some(item) = slots.item(slot) else { continue };
                let Some(id) = registered_id(item.address()) else { continue };
                // SAFETY: a registered artefact's inventory_item fields.
                let (owner, index) = unsafe { (item.inventory(), read(item.inventory_slot())) };
                if owner != Some(slots.inventory()) || index != u32::from(slot) {
                    slots.empty(slot);
                    mended(at(slot, id, Mend::Emptied));
                }
            }
            // Restore in the original registration order, including ties on a slot.
            for &(owner, slot, id, item) in assigned.iter() {
                if owner == slots.inventory() && slots.item(slot).is_none() {
                    slots.fill(slot, item);
                    mended(at(slot, id.get(), Mend::Restored));
                }
            }
        }
    }
}
