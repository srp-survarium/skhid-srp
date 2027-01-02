//! What a player carries, in the game's memory, for patch 517 (supplies): the items in the 23 slots of a kit, what comes into
//! them of what the player owns when they come into the world, what goes back when they leave it, what an ammo crate adds, and
//! what a world saves of them. What each does by itself is its class's (patch 518, `item`).

use core::sync::atomic::{AtomicU32, Ordering};

use game_core::ammo_crate::Offer;
use game_core::modifiers::{Modifier, Modifiers};
use game_core::supplies::{
    ArtefactSlots, BACK, GUNS, Loaded, Need, POCKETS, Place, ROUNDS, SLOTS, Use, artefact_slots, condition, millionths, more,
    offer, usable, weight, with_the_gun, worn,
};

use super::artefact_hunt::RuleReader;
use super::context::{Context, Reg};
use super::gun;
use super::hook::Thread;
use super::item::{self, set_count};
use super::modifiers::KitModifiers;
use super::saving::Saving;
use super::types::GameTime;
use super::world::read;
use crate::raw::{self, site};

/// An item of a kit that its profile has none of.
const NOTHING: u16 = u16::MAX;

/// What a world saves instead of the number of a battery or an artefact when there is none.
const NONE: u8 = u8::MAX;

/// A slot by its number: none, for one past the last, which is the game's word for no slot.
fn of_slot(number: u32) -> Option<u8> {
    number.try_into().ok().filter(|&slot| slot < SLOTS)
}

/// What one player carries.
#[derive(Clone, Copy)]
pub(super) struct Supplies<'t> {
    raw: raw::Inventory,
    thread: &'t Thread,
}

/// A reference to an item, as each slot has one: the last that goes frees it.
pub(super) struct Reference(raw::Item);

impl Reference {
    /// # Safety
    /// `item` is live.
    pub(super) unsafe fn new(item: raw::Item) -> Self {
        // SAFETY: the caller's; a count is only changed so, by any thread.
        unsafe { AtomicU32::from_ptr(item.references()).fetch_add(1, Ordering::AcqRel) };
        Reference(item)
    }

    /// One that somebody had who has it no more.
    ///
    /// # Safety
    /// `item` is live by that reference.
    pub(super) unsafe fn adopt(item: raw::Item) -> Self {
        Reference(item)
    }
}

impl Drop for Reference {
    fn drop(&mut self) {
        // SAFETY: the item lives as long as this reference to it; the last one frees it.
        unsafe {
            let count = self.0.references();
            if AtomicU32::from_ptr(count).fetch_sub(1, Ordering::AcqRel) == 1 {
                raw::engine_release_inventory_item(Some(self.0), count);
            }
        }
    }
}

/// What a profile has in a slot of a kit.
struct Owned {
    slot: u8,
    kit: raw::KitSlot,
    record: raw::ItemRecord,
}

impl Owned {
    /// How many of it they want with them.
    fn wanted(&self) -> u16 {
        // SAFETY: a live profile's.
        unsafe { read(self.kit.allowance()) }
    }

    /// How many they own, or how good it is.
    fn stock(&self) -> u32 {
        // SAFETY: as above.
        unsafe { read(self.record.condition_or_stack()) }
    }

    fn set_stock(&self, stock: u32) {
        // SAFETY: as above.
        unsafe { self.record.condition_or_stack().write(stock) };
    }
}

/// One of the kits of a profile.
#[derive(Clone, Copy)]
struct Kit {
    profile: raw::PlayerProfile,
    index: u8,
}

impl Kit {
    fn slot(self, slot: u8) -> Option<Owned> {
        // SAFETY: a live profile's kit, one of its 23 slots, which names one of the profile's items or nothing.
        unsafe {
            let kit = self.profile.kit_slots().at(self.index.into()).slots().at(slot.into());
            let item = read(kit.item());
            (item != NOTHING).then(|| Owned { slot, kit, record: self.profile.items().at(item.into()) })
        }
    }

    fn slots(self, slots: impl IntoIterator<Item = u8>) -> impl Iterator<Item = Owned> {
        slots.into_iter().filter_map(move |slot| self.slot(slot))
    }

    /// The rounds that they want any of.
    fn rounds(self) -> impl Iterator<Item = Owned> {
        self.slots(ROUNDS).filter(|owned| owned.wanted() > 0)
    }

    fn modifiers(self, thread: &Thread) -> KitModifiers<'_> {
        // SAFETY: a live profile's kit, on the thread that ticks its player's world.
        unsafe { KitModifiers::of(self.profile.kits().at(self.index.into()).modifiers(), thread) }
    }
}

impl<'t> Supplies<'t> {
    /// # Safety
    /// `raw` is a live inventory, on the thread that ticks its player's world.
    pub(super) unsafe fn of(raw: Option<raw::Inventory>, thread: &'t Thread) -> Self {
        Supplies { raw: raw.expect("supplies: whose"), thread }
    }

    fn slot(self, slot: u8) -> raw::InventorySlot {
        assert!(slot < SLOTS, "supplies: a slot past the last");
        // SAFETY: `of`'s contract; one of the 23.
        unsafe { self.raw.slots().at(slot.into()) }
    }

    pub(super) fn item(self, slot: u8) -> Option<raw::Item> {
        // SAFETY: as `slot`.
        unsafe { self.slot(slot).item() }
    }

    /// What is in a slot that has something in it.
    fn there(self, slot: u8) -> raw::Item {
        self.item(slot).expect("supplies: an item in a slot that a kit has one in")
    }

    /// All that there is, in the order of the slots.
    fn items(self) -> impl Iterator<Item = raw::Item> {
        (0..SLOTS).filter_map(move |slot| self.item(slot))
    }

    /// The gun in one of its two slots.
    fn gun(self, slot: u8) -> Option<raw::Weapon> {
        // SAFETY: an item in a gun's slot is a gun's.
        self.item(slot).map(|item| unsafe { item.active_object().weapon() })
    }

    /// What is in the hands next, if anything.
    fn take_in_hand(self, item: Option<raw::Item>) {
        // SAFETY: `of`'s contract; an inventory with a player is told what they have next, which is one of its items.
        unsafe {
            let player = self.raw.holder().expect("supplies: whose they are").player();
            player.set_pending_item(item.map(|item| item.active_object()));
        }
    }

    fn weighs_otherwise(self) {
        // SAFETY: `of`'s contract.
        unsafe { self.raw.weight_dirty().write(1) };
    }

    /// The slot has this from now on, and no more what it had; None empties it.
    fn put(self, slot: u8, item: Option<raw::Item>) {
        let place = self.slot(slot);
        // SAFETY: both are live, this one by its caller's reference; the slot's own reference goes with what it had.
        unsafe {
            let had = place.item();
            if let Some(item) = item {
                core::mem::forget(Reference::new(item));
            }
            place.set_item(item);
            drop(had.map(|had| Reference::adopt(had)));
        }
    }

    /// An item comes into a slot.
    pub(super) fn set(self, slot: u8, item: raw::Item) {
        self.put(slot, Some(item));
        // SAFETY: a live item: the slot has a reference to it.
        unsafe { item::belongs(item, Some((self.raw, slot))) };
        self.weighs_otherwise();
    }

    /// The item of a slot goes out of it.
    pub(super) fn remove(self, slot: u8) {
        let item = self.there(slot);
        // SAFETY: a live item, until the slot's reference to it is gone.
        unsafe {
            raw::engine_item_removed(Some(item));
            item::belongs(item, None);
        }
        self.put(slot, None);
        self.weighs_otherwise();
    }

    /// Whose it is from now on, which armour asks for.
    fn give_to(self, player: Option<raw::Player>) {
        // SAFETY: `of`'s contract; the player lives as long as what they carry.
        unsafe {
            self.raw.set_holder(player.map(|player| player.inventory_holder()));
            self.items().for_each(|item| raw::engine_item_has_holder(Some(item)));
        }
    }

    /// The world that all of it is in from now on.
    fn join(self, world: Option<raw::CoreWorld>) {
        // SAFETY: `of`'s contract; a world lives as long as what is in it.
        unsafe {
            self.raw.set_world(world);
            self.items().for_each(|item| raw::engine_item_joins(Some(item), world));
        }
    }

    /// What it weighs, if that has changed.
    pub(super) fn weigh(self) -> Option<f32> {
        // SAFETY: `of`'s contract; each item is live, and a gun's slots are its player's.
        unsafe {
            if read(self.raw.weight_dirty()) == 0 {
                return None;
            }
            let things = self.items().flat_map(|item| {
                // The rounds in a gun weigh as those that it is loaded from, if its player has a slot of them.
                let gun = item::gun(item).filter(|&gun| read(gun.ammo_count()) != 0).and_then(|gun| {
                    let from = gun::loaded_from(gun).and_then(of_slot).and_then(|slot| self.item(slot))?;
                    Some((gun::rounds(gun).all().into(), read(from.weight())))
                });
                [Some((gun::stack(item).left(), read(item.weight()))), gun].into_iter().flatten()
            });
            let all = weight(things);
            self.raw.carried_weight().write(all);
            self.raw.weight_dirty().write(0);
            Some(all)
        }
    }

    /// A player lets go of the battery that they carry: they take what they had before.
    pub(super) fn put_down(self) {
        // SAFETY: `of`'s contract; the slot selected last, or none.
        let slot = of_slot(unsafe { read(self.raw.selected_slot()) });
        self.take_in_hand(slot.and_then(|slot| self.item(slot)));
    }

    /// Where the artefacts are, for a kit that has a slot for any.
    fn artefact_slots(self) -> Option<ArtefactSlots> {
        // SAFETY: `of`'s contract; the first is one of the inventory's own slots.
        unsafe {
            let count = read(self.raw.artefact_slot_count());
            let first = self.raw.artefact_slots_begin().filter(|_| count > 0)?;
            let first = first.address().wrapping_sub(self.raw.slots().address()) / raw::InventorySlot::SIZE as u32;
            let slots = ArtefactSlots { first: first.try_into().expect("supplies: an artefact's slot"), count };
            assert!(slots.first + count <= SLOTS, "supplies: artefacts past the last slot");
            Some(slots)
        }
    }

    fn set_artefact_slots(self, slots: Option<ArtefactSlots>) {
        // SAFETY: `of`'s contract.
        unsafe {
            self.raw.set_artefact_slots_begin(slots.map(|slots| self.slot(slots.first)));
            self.raw.artefact_slot_count().write(slots.map_or(0, |slots| slots.count));
        }
    }

    /// A player puts on an artefact, instead of the one that they have had the longest if there is no room.
    pub(super) fn take_artefact(self, artefact: raw::Artefact) {
        let slots = self.artefact_slots().expect("supplies: a kit that takes artefacts");
        let slot = match slots.place(|slot| self.item(slot).is_none()) {
            Place::Empty(slot) => slot,
            Place::AfterAll => {
                self.remove(slots.first);
                for (to, from) in slots.slots().zip(slots.slots().skip(1)) {
                    self.set(to, self.there(from));
                    self.put(from, None);
                }
                slots.first + slots.count - 1
            }
        };
        // SAFETY: a live artefact, by its caller's reference.
        unsafe {
            self.set(slot, artefact.item());
            raw::engine_item_taken(Some(artefact.item()));
        }
    }

    /// Whose it is dies: nothing is in their hands, and each thing wears.
    pub(super) fn holder_dies(self) {
        // SAFETY: `of`'s contract; the items are live.
        unsafe {
            if self.raw.carried().is_some() {
                self.take_in_hand(None);
            }
            self.items().for_each(|item| raw::engine_item_holder_dies(Some(item)));
        }
    }

    /// The key of a slot goes down or up: whether there is anything in it.
    pub(super) fn press(self, slot: u8, pressed: bool, now: GameTime) -> bool {
        let Some(item) = self.item(slot) else { return false };
        // SAFETY: `of`'s contract; the item lives until it has done what it does, even if it is the last of its stack.
        unsafe {
            let item = Reference::new(item);
            match Use::parse(read(item.0.kind())).expect("supplies: how an item is used") {
                Use::Never => {}
                Use::AtOnce => raw::engine_item_pressed(Some(item.0), pressed.into(), now.0),
                Use::InHand => {
                    if read(self.raw.selected_slot()) != u32::from(slot) || self.raw.carried().is_some() {
                        self.take_in_hand(Some(item.0));
                        self.raw.selected_slot().write(slot.into());
                    }
                }
            }
        }
        true
    }

    /// The slot of one of the keys at hand: the pockets', then those of what is worn, then each artefact's, with one or
    /// without. A tank on the back has a key of its own (patch 254).
    pub(super) fn at_hand(self, key: u32) -> Option<u8> {
        // SAFETY: `of`'s contract; the items are live.
        let has_key = |item: raw::Item| unsafe { Use::parse(read(item.kind())) != Some(Use::Never) };
        let things = usable().filter(|&slot| {
            // SAFETY: as above.
            slot != BACK && self.item(slot).is_some_and(|item| has_key(item) && !unsafe { item::is_artefact(item) })
        });
        let artefacts = self.artefact_slots().into_iter().flat_map(ArtefactSlots::slots);
        things.chain(artefacts.filter(|&slot| self.item(slot).is_none_or(has_key))).nth(key as usize)
    }

    /// The slot of what a player throws: the first pocket with something to throw in it, or the one that they threw from last.
    pub(super) fn to_throw(self) -> Option<u8> {
        POCKETS
            .into_iter()
            // SAFETY: `of`'s contract; the items are live.
            .find(|&slot| self.item(slot).is_some_and(|item| unsafe { gun::stack(item).left() > 0 && item::is_thrown(item) }))
            // SAFETY: as above.
            .or_else(|| of_slot(unsafe { read(self.raw.grenade_slot()) }))
    }

    /// A player comes into the world with one of their kits: what it has is there, as much of it as they own.
    fn fill_kit(self, kit: Kit) {
        for owned in kit.slots(GUNS) {
            let gun = self.gun(owned.slot).expect("supplies: a kit's gun");
            // SAFETY: `of`'s contract.
            unsafe {
                gun.load_on_initialize().write(1);
                gun.item().condition().write(condition(owned.stock()));
            }
            owned.set_stock(0);
        }
        for owned in kit.rounds().chain(kit.slots(POCKETS)) {
            let taken = more(owned.wanted(), 0, owned.stock());
            // SAFETY: as above.
            unsafe { set_count(self.there(owned.slot), taken as u16) };
            owned.set_stock(owned.stock() - taken);
        }
        for owned in kit.slots(worn()) {
            // SAFETY: as above.
            unsafe { self.there(owned.slot).condition().write(condition(owned.stock())) };
            owned.set_stock(0);
        }
        // SAFETY: as above.
        self.items().for_each(|item| unsafe { raw::engine_item_begins(Some(item)) });
        // SAFETY: as above.
        let for_artefacts = |slot: &u8| self.item(*slot).is_none_or(|item| unsafe { item::is_artefact(item) });
        if let Some(first) = POCKETS.into_iter().find(for_artefacts) {
            let room = kit.modifiers(self.thread).applied(Modifier::ArtefactSlots, 0.0);
            self.set_artefact_slots(Some(ArtefactSlots { first, count: artefact_slots(first, room) }));
        }
        // SAFETY: as above.
        unsafe { self.raw.carried_weight().write(0.0) };
        self.weighs_otherwise();
    }

    /// They leave it: what is left goes back to what they own.
    fn empty_kit(self, kit: Kit) {
        let worn_out = |owned: &Owned, item: raw::Item| {
            // SAFETY: `of`'s contract.
            unsafe {
                owned.set_stock(owned.stock().wrapping_add(millionths(read(item.condition()))));
                item.condition().write(0.0);
            }
        };
        for owned in kit.slots(GUNS) {
            let gun = self.gun(owned.slot).expect("supplies: a kit's gun");
            // SAFETY: as above.
            unsafe {
                gun::empty_gun(gun);
                worn_out(&owned, gun.item());
            }
        }
        for owned in kit.rounds().chain(kit.slots(POCKETS)) {
            let item = self.there(owned.slot);
            // SAFETY: as above.
            unsafe {
                owned.set_stock(owned.stock().wrapping_add(gun::stack(item).left().into()));
                set_count(item, 0);
            }
        }
        for owned in kit.slots(worn()) {
            worn_out(&owned, self.there(owned.slot));
        }
        // SAFETY: as above.
        unsafe { self.raw.selected_slot().write(SLOTS.into()) };
        self.set_artefact_slots(None);
        self.weighs_otherwise();
    }

    /// The rounds that a kit wants, and how many of each its player has with what is in their guns.
    fn rounds(self, kit: Kit) -> impl Iterator<Item = (Owned, u32)> {
        // SAFETY: `of`'s contract: what is in a gun's slot is one.
        let guns = GUNS.map(|slot| unsafe {
            let gun = self.gun(slot)?;
            Some(Loaded { from: gun::loaded_from(gun)?, rounds: gun::rounds(gun).all() })
        });
        kit.rounds().map(move |owned| {
            // SAFETY: as above.
            let left = unsafe { gun::stack(self.there(owned.slot)).left() };
            let have = with_the_gun(owned.slot, left, guns);
            (owned, have)
        })
    }

    /// An ammo crate fills up what a player has.
    fn resupply(self, kit: Kit) {
        for (owned, have) in self.rounds(kit) {
            let item = self.there(owned.slot);
            let taken = more(owned.wanted(), have, owned.stock());
            // SAFETY: `of`'s contract.
            unsafe { set_count(item, u32::from(gun::stack(item).left()).wrapping_add(taken) as u16) };
            owned.set_stock(owned.stock() - taken);
        }
        for owned in kit.slots(usable()) {
            // SAFETY: as above.
            unsafe { raw::engine_item_fills(Some(self.there(owned.slot)), Some(owned.kit), Some(owned.record)) };
        }
        self.weighs_otherwise();
    }

    /// What one has for them.
    fn offer(self, kit: Kit) -> Offer {
        let rounds =
            self.rounds(kit).map(|(owned, have)| Need { lacks: have < owned.wanted().into(), owned: owned.stock() > 0 });
        let others = kit.slots(usable()).map(|owned| {
            let (mut lacks, mut has) = (0, 0);
            // SAFETY: as `resupply`; both answers are written.
            unsafe {
                raw::engine_item_lacks(Some(self.there(owned.slot)), Some(owned.kit), Some(owned.record), &mut lacks, &mut has);
            }
            Need { lacks: lacks != 0, owned: has != 0 }
        });
        offer(rounds.chain(others))
    }

    /// Whether a world saves what an item is now.
    fn saved(self) -> impl Iterator<Item = raw::Item> {
        // SAFETY: `of`'s contract.
        self.items().filter(|item| unsafe { read(item.saved()) != 0 })
    }

    pub(super) fn save(self, writer: Option<raw::BufferWriter>, effects: Option<raw::BufferWriter>) {
        self.save_header(writer, effects);
        self.save_items(writer, effects);
    }

    /// The record of the battery that is carried, by the battery's own writer, which also writes what this game keeps of
    /// it for itself: where the record begins in the writer's bytes. None for who carries none, and nothing written.
    pub(super) fn save_carried(self, writer: Option<raw::BufferWriter>, effects: Option<raw::BufferWriter>) -> Option<usize> {
        // SAFETY: `of`'s contract; the writer is the live one of the world that the thread saves, and a carried battery is live.
        unsafe {
            let battery = self.raw.carried()?;
            let packet = writer.expect("supplies: a world").packet_buffer().expect("supplies: a writer's packet");
            let begins = read(packet.count()) as usize;
            raw::engine_battery_serialize(Some(battery), writer, effects);
            Some(begins)
        }
    }

    /// What a world has of them before their items, the end of a player's head: where the record of a carried battery
    /// begins in the writer's bytes, as [`Supplies::save_carried`] says it.
    pub(super) fn save_header(self, writer: Option<raw::BufferWriter>, effects: Option<raw::BufferWriter>) -> Option<usize> {
        // SAFETY: `of`'s contract; the writer is the live one of the world that the thread saves.
        unsafe {
            let to = Saving::of(writer, c"inventory", self.thread);
            to.f32(c"m_carried_weight", read(self.raw.carried_weight()));
            to.bool(c"m_need_to_recalculate_weight", read(self.raw.weight_dirty()) != 0);
            to.u8(c"m_carried_item", self.raw.carried().map_or(NONE, |battery| read(battery.id())));
            let carried = self.save_carried(writer, effects);
            let slots = self.artefact_slots();
            to.u8(c"m_artefact_slots_count", slots.map_or(0, |slots| slots.count));
            if let Some(slots) = slots {
                to.u8(c"m_artefact_slots_begin", slots.first);
                for slot in slots.slots() {
                    to.u8(c"artefact", self.item(slot).map_or(NONE, |item| read(item.artefact().id())));
                }
            }
            to.u8(c"m_active_slot", read(self.raw.selected_slot()) as u8);
            to.u8(c"m_grenade_slot", read(self.raw.grenade_slot()) as u8);
            carried
        }
    }

    /// What a world has of each item.
    pub(super) fn save_items(self, writer: Option<raw::BufferWriter>, effects: Option<raw::BufferWriter>) {
        // SAFETY: `of`'s contract; the writers are the live ones of the world that the thread saves.
        unsafe { self.saved().for_each(|item| raw::engine_item_saves(Some(item), writer, effects)) };
    }

    /// The battery that a player carries, by its place in their world.
    fn battery(self, id: u8) -> raw::VictoryItemCore {
        // SAFETY: `of`'s contract: whose it is lives in a world; what they carry there is a battery.
        unsafe {
            let player = self.raw.holder().expect("supplies: whose they are").player();
            object_of(player, id).expect("supplies: a battery of the world").battery()
        }
    }

    /// The artefact of a place in the list of the world: none past its end, which a world may name.
    fn artefact(self, id: u8) -> Option<raw::Item> {
        // SAFETY: `of`'s contract: they are in a world, whose list of artefacts does not change while it is loaded.
        unsafe {
            let world = self.raw.world().expect("supplies: their world");
            let (begin, end) = (world.artefacts_begin()?, world.artefacts_end()?);
            let count = end.address().saturating_sub(begin.address()) / raw::InventorySlot::SIZE as u32;
            (u32::from(id) < count).then(|| begin.at(id.into()).item()).flatten()
        }
    }

    pub(super) fn load(self, reader: Option<raw::BufferReader>, effects: Option<raw::BufferReader>, context: u32) {
        // SAFETY: `of`'s contract; the reader is the live one of the world that the thread loads.
        let mut from = unsafe { Bytes { from: RuleReader::from_raw(self.thread, reader), reader } };
        self.load_header(&mut from, effects, context);
        self.load_items(reader, effects, context);
    }

    /// They are as the header of a saved inventory has them, value by value in a world's order, wherever the header is.
    pub(super) fn load_header(self, from: &mut impl Header, effects: Option<raw::BufferReader>, context: u32) {
        // SAFETY: `of`'s contract; a carried battery is one of their world, and is loaded while it is live.
        unsafe {
            let (weighs, dirty, carried) = from.weight();
            self.raw.carried_weight().write(weighs);
            self.raw.weight_dirty().write(dirty.into());
            let carried = carried.map(|id| self.battery(id));
            self.raw.set_carried(carried);
            if let Some(battery) = carried {
                from.carried(battery, effects, context);
            }
            match from.artefact_slots() {
                // Where they begin stays, as the game has it.
                None => self.raw.artefact_slot_count().write(0),
                Some(slots) => {
                    self.set_artefact_slots(Some(slots));
                    for slot in slots.slots() {
                        let id = from.artefact();
                        self.put(slot, id.and_then(|id| self.artefact(id)));
                    }
                }
            }
            let (selected, throws) = from.chosen();
            self.raw.selected_slot().write(selected.into());
            self.raw.grenade_slot().write(throws.into());
        }
    }

    /// Each item is as a world has it.
    pub(super) fn load_items(self, reader: Option<raw::BufferReader>, effects: Option<raw::BufferReader>, context: u32) {
        // SAFETY: `of`'s contract; the readers are the live ones of the world that the thread loads.
        unsafe { self.saved().for_each(|item| raw::engine_item_loads(Some(item), reader, effects, context)) };
    }
}

/// The header of a saved inventory, asked value by value in a world's order: of a world's bytes ([`Bytes`]), or of the
/// rows of the match's state (`player_rows`).
pub(super) trait Header {
    /// `m_carried_weight`, `m_need_to_recalculate_weight`, and the number of the battery that is carried, if one is.
    fn weight(&mut self) -> (f32, bool, Option<u8>);

    /// The battery that is carried becomes what the header has of it.
    ///
    /// # Safety
    /// `battery` is a live battery of the inventory's world, on the thread that loads it; `effects` the live reader of
    /// what this game kept for itself, or none.
    unsafe fn carried(&mut self, battery: raw::VictoryItemCore, effects: Option<raw::BufferReader>, context: u32);

    /// The slots that hold artefacts, if there are any.
    fn artefact_slots(&mut self) -> Option<ArtefactSlots>;

    /// The number of the artefact in the next of those slots, if one is in it.
    fn artefact(&mut self) -> Option<u8>;

    /// `m_active_slot` and `m_grenade_slot`.
    fn chosen(&mut self) -> (u8, u8);
}

/// The header as a world's bytes have it.
struct Bytes<'t> {
    from: RuleReader<'t>,
    reader: Option<raw::BufferReader>,
}

impl Bytes<'_> {
    const ENDS: &'static str = "supplies: a world that ends in them";
}

impl Header for Bytes<'_> {
    fn weight(&mut self) -> (f32, bool, Option<u8>) {
        let (weighs, dirty, carried) = self.from.parse(|from| Some((from.f32()?, from.u8()?, from.u8()?))).expect(Self::ENDS);
        (weighs, dirty != 0, (carried != NONE).then_some(carried))
    }

    unsafe fn carried(&mut self, battery: raw::VictoryItemCore, effects: Option<raw::BufferReader>, context: u32) {
        // SAFETY: the caller's; the reader is the live one of the world that the thread loads.
        unsafe { raw::engine_battery_deserialize(Some(battery), self.reader, effects, context) };
    }

    fn artefact_slots(&mut self) -> Option<ArtefactSlots> {
        let slots = self.from.parse(|from| match from.u8()? {
            0 => Some(None),
            count => Some(Some(ArtefactSlots { count, first: from.u8()? })),
        });
        slots.expect(Self::ENDS)
    }

    fn artefact(&mut self) -> Option<u8> {
        let id = self.from.parse(|from| from.u8()).expect(Self::ENDS);
        (id != NONE).then_some(id)
    }

    fn chosen(&mut self) -> (u8, u8) {
        self.from.parse(|from| Some((from.u8()?, from.u8()?))).expect(Self::ENDS)
    }
}

/// Whose an inventory is from now on.
pub fn give(ctx: &mut Context<'_>) {
    use site::supplies_give as at;
    // SAFETY: at set_holder's start ECX is an inventory and EAX whose it is.
    unsafe { Supplies::of(at::inventory(ctx), ctx.thread()).give_to(at::player(ctx)) }
}

/// An item comes into a slot.
pub fn set(ctx: &mut Context<'_>) {
    use site::supplies_set as at;
    // SAFETY: at set_item's start ESI is an inventory, EDI one of its slots, and where the item is is on the stack.
    unsafe {
        let item = at::arguments(ctx).and_then(|told| told.item()).and_then(|from| from.item());
        let slot = ctx.reg(Reg::Edi).try_into().expect("supplies: a slot");
        Supplies::of(at::inventory(ctx), ctx.thread()).set(slot, item.expect("supplies: what comes into a slot"));
    }
}

/// One goes out of its slot.
pub fn remove(ctx: &mut Context<'_>) {
    // SAFETY: at remove_item's start ESI is an inventory and EAX one of its slots.
    unsafe {
        let slot = ctx.reg(Reg::Eax).try_into().expect("supplies: a slot");
        Supplies::of(site::supplies_remove::inventory(ctx), ctx.thread()).remove(slot);
    }
}

/// What all of it weighs, if that has changed.
pub fn weigh(ctx: &mut Context<'_>) {
    // SAFETY: at update_weight's start ESI is an inventory.
    let changed = unsafe { Supplies::of(site::supplies_weigh::inventory(ctx), ctx.thread()).weigh() };
    ctx.set_reg(Reg::Eax, changed.is_some().into());
}

/// The world that it is in from now on.
pub fn join(ctx: &mut Context<'_>) {
    use site::supplies_join as at;
    // SAFETY: at register_in_game_world's start EAX is an inventory and the world on the stack.
    unsafe {
        let world = at::arguments(ctx).expect("supplies: a world").world();
        Supplies::of(at::inventory(ctx), ctx.thread()).join(world);
    }
}

/// The battery that its player carries is let go.
pub fn put_down(ctx: &mut Context<'_>) {
    // SAFETY: at drop_carried_item's start ECX is an inventory.
    unsafe { Supplies::of(site::supplies_put_down::inventory(ctx), ctx.thread()).put_down() }
}

/// An artefact is put on.
pub fn take_artefact(ctx: &mut Context<'_>) {
    use site::supplies_take_artefact as at;
    // SAFETY: at take_artefact's start EAX is an inventory, and where the artefact is is on the stack.
    unsafe {
        let item = at::arguments(ctx).and_then(|told| told.item()).and_then(|from| from.item());
        Supplies::of(at::inventory(ctx), ctx.thread()).take_artefact(item.expect("supplies: which artefact").artefact());
    }
}

/// Its player dies.
pub fn holder_dies(ctx: &mut Context<'_>) {
    // SAFETY: at on_holder_death's start EAX is an inventory.
    unsafe { Supplies::of(site::supplies_holder_dies::inventory(ctx), ctx.thread()).holder_dies() }
}

/// The key of a slot: whether there is anything in it.
pub fn press(ctx: &mut Context<'_>) {
    use site::supplies_press as at;
    // SAFETY: at action's start EDI is an inventory and the rest on the stack.
    let anything = unsafe {
        let told = at::arguments(ctx).expect("supplies: action's arguments");
        let slot = read(told.slot()).try_into().expect("supplies: a slot");
        Supplies::of(at::inventory(ctx), ctx.thread()).press(slot, read(told.pressed()) != 0, GameTime(read(told.time())))
    };
    ctx.set_reg(Reg::Eax, anything.into());
}

/// # Safety
/// `profile` is a live profile, or none.
unsafe fn kit(profile: Option<raw::PlayerProfile>, index: u32) -> Kit {
    // The callers put a kit's number in a register's lowest byte.
    Kit { profile: profile.expect("supplies: whose kit"), index: index as u8 }
}

/// A player comes into the world with what their kit has,
///
/// # Safety
/// `player` is live, on the thread that ticks them.
pub(super) unsafe fn come(player: raw::Player, thread: &Thread) {
    // SAFETY: the caller's.
    unsafe { Supplies::of(player.inventory(), thread).fill_kit(kit(player.profile(), read(player.kit()).into())) }
}

/// and leaves it with what is left.
///
/// # Safety
/// As [`come`].
pub(super) unsafe fn go(player: raw::Player, thread: &Thread) {
    // SAFETY: the caller's.
    unsafe { Supplies::of(player.inventory(), thread).empty_kit(kit(player.profile(), read(player.kit()).into())) }
}

/// Its player comes into the world.
pub fn fill_kit(ctx: &mut Context<'_>) {
    use site::supplies_fill_kit as at;
    // SAFETY: at setup_from_profile's start EDI is an inventory, AL the kit, and the profile on the stack.
    unsafe {
        let kit = kit(at::arguments(ctx).and_then(|told| told.profile()), ctx.reg(Reg::Eax));
        Supplies::of(at::inventory(ctx), ctx.thread()).fill_kit(kit);
    }
}

/// They leave it.
pub fn empty_kit(ctx: &mut Context<'_>) {
    use site::supplies_empty_kit as at;
    // SAFETY: at unload_to_profile's start AL is the kit, and the rest on the stack.
    unsafe {
        let told = at::arguments(ctx).expect("supplies: unload_to_profile's arguments");
        Supplies::of(told.inventory(), ctx.thread()).empty_kit(kit(told.profile(), ctx.reg(Reg::Eax)));
    }
}

/// An ammo crate fills up what a player has.
///
/// # Safety
/// Both are live, on the thread that ticks the player's world.
pub(super) unsafe fn resupply(carried: Option<raw::Inventory>, player: raw::Player, thread: &Thread) {
    // SAFETY: the caller's.
    unsafe { Supplies::of(carried, thread).resupply(kit(player.profile(), read(player.kit()).into())) }
}

/// What one has for them.
///
/// # Safety
/// As [`resupply`].
pub(super) unsafe fn offered(carried: Option<raw::Inventory>, player: raw::Player, thread: &Thread) -> Offer {
    // SAFETY: the caller's.
    unsafe { Supplies::of(carried, thread).offer(kit(player.profile(), read(player.kit()).into())) }
}

/// A round begins again: each item is as at its start.
pub fn reset(ctx: &mut Context<'_>) {
    // SAFETY: at reset_items' start EAX is an inventory; an item lives while it does.
    unsafe {
        let supplies = Supplies::of(site::supplies_reset::inventory(ctx), ctx.thread());
        for slot in 0..SLOTS {
            if let Some(item) = supplies.item(slot).map(|item| Reference::new(item)) {
                raw::engine_item_reset(Some(item.0));
            }
        }
    }
}

/// What a player's hands can have: an object of their world, by its number there.
///
/// # Safety
/// `player` is live, in a world.
pub(super) unsafe fn object_of(player: raw::Player, id: u8) -> Option<raw::Item> {
    // SAFETY: the caller's; a place in the world's list is of a live object or none.
    unsafe {
        let objects = player.world_core().expect("supplies: a player's world").objects();
        let begin = objects.begin()?;
        let count = objects.end()?.index_from(begin)?;
        (usize::from(id) < count).then(|| begin.at(id.into()).item()).flatten()
    }
}

/// What a world saves of it.
pub fn save(ctx: &mut Context<'_>) {
    use site::supplies_save as at;
    // SAFETY: at serialize's start EAX is an inventory, EDI the writer, and the effects' on the stack.
    unsafe {
        let effects = at::arguments(ctx).expect("supplies: serialize's argument").effects();
        Supplies::of(at::inventory(ctx), ctx.thread()).save(at::writer(ctx), effects);
    }
}

/// It is as a world has it.
pub fn load(ctx: &mut Context<'_>) {
    use site::supplies_load as at;
    // SAFETY: at deserialize's start EAX is an inventory, ESI the reader, and the rest on the stack.
    unsafe {
        let told = at::arguments(ctx).expect("supplies: deserialize's arguments");
        Supplies::of(at::inventory(ctx), ctx.thread()).load(at::reader(ctx), told.effects(), read(told.context()));
    }
}

/// Which slot has what a player throws.
pub fn to_throw(ctx: &mut Context<'_>) {
    use site::supplies_to_throw as at;
    // SAFETY: at its start the inventory is on the stack.
    let slot = unsafe {
        let told = at::arguments(ctx).expect("supplies: whose grenades");
        Supplies::of(told.inventory(), ctx.thread()).to_throw()
    };
    ctx.set_reg(Reg::Eax, slot.unwrap_or(SLOTS).into());
}

/// Which slot one of the keys at hand is for.
pub fn at_hand(ctx: &mut Context<'_>) {
    use site::supplies_at_hand as at;
    // SAFETY: at quick_slot_to_inventory_slot's start both are on the stack.
    let slot = unsafe {
        let told = at::arguments(ctx).expect("supplies: quick_slot_to_inventory_slot's arguments");
        Supplies::of(told.inventory(), ctx.thread()).at_hand(read(told.key()))
    };
    ctx.set_reg(Reg::Eax, slot.unwrap_or(SLOTS).into());
}
