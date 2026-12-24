//! One thing that a player has with them, in the game's memory: a stack, or a thing that wears. What every class of items does
//! alike, for patch 518 (item).

use game_core::supplies::{Need, SLOTS, more, worn_by};

use super::artefact_hunt::RuleReader;
use super::context::Context;
use super::gun;
use super::hook::Thread;
use super::saving::Saving;
use super::world::read;
use crate::raw::{self, image, site};

/// What a world saves instead of the place of a player whose an item is, for one that nobody has.
const NOBODY: u8 = u8::MAX;

/// How many of it there are from now on: what its holder carries weighs otherwise.
///
/// # Safety
/// `item` is a live item, on the thread that ticks its world.
pub(super) unsafe fn set_count(item: raw::Item, count: u16) {
    // SAFETY: the function's contract; an inventory lives as long as what it holds.
    unsafe {
        if read(item.count()) == count {
            return;
        }
        item.count().write(count);
        if let Some(inventory) = item.inventory() {
            inventory.weight_dirty().write(1);
        }
    }
}

/// Where it is from now on: in a slot of an inventory, or in none.
///
/// # Safety
/// `item` is live, on the thread that ticks its world.
pub(super) unsafe fn belongs(item: raw::Item, to: Option<(raw::Inventory, u8)>) {
    // SAFETY: the caller's.
    unsafe {
        item.set_inventory(to.map(|(inventory, _)| inventory));
        item.inventory_slot().write(to.map_or(SLOTS, |(_, slot)| slot).into());
    }
}

/// The gun that an item is.
///
/// # Safety
/// `item` is live.
pub(super) unsafe fn gun(item: raw::Item) -> Option<raw::Weapon> {
    // SAFETY: the caller's; it is read as a gun's only once its vtable says that it is one.
    unsafe {
        [image::WEAPON_ITEM_VTABLE, image::WEAPON_CORE_ITEM_VTABLE]
            .contains(&read(item.vtable()))
            .then(|| item.weapon_item().weapon())
    }
}

/// Whether it is an artefact.
///
/// # Safety
/// `item` is live.
pub(super) unsafe fn is_artefact(item: raw::Item) -> bool {
    // SAFETY: the caller's: its class answers itself, or none.
    unsafe { raw::engine_item_as_artefact(Some(item)).is_some() }
}

/// Whether it is something to throw.
///
/// # Safety
/// `item` is live.
pub(super) unsafe fn is_thrown(item: raw::Item) -> bool {
    // SAFETY: as `is_artefact`.
    unsafe { raw::engine_item_as_grenades(Some(item)).is_some() }
}

/// It wears, if it is no stack.
///
/// # Safety
/// `item` is live, on the thread that ticks its world.
unsafe fn wear(item: raw::Item, by: f32) {
    // SAFETY: the caller's.
    unsafe {
        if !gun::stack(item).stacks {
            item.condition().write(worn_by(read(item.condition()), by));
        }
    }
}

/// It wears as its holder dies.
pub fn wears_of_death(ctx: &mut Context<'_>) {
    // SAFETY: at degrade_per_death's start ECX is a live item.
    unsafe {
        let item = site::item_wears_of_death::item(ctx).expect("item: which");
        wear(item, read(item.wear_of_death()));
    }
}

/// And as it is used.
pub fn wears_of_use(ctx: &mut Context<'_>) {
    // SAFETY: at degrade_per_use's start ECX is a live item.
    unsafe {
        let item = site::item_wears_of_use::item(ctx).expect("item: which");
        wear(item, read(item.wear_of_use()));
    }
}

/// What it is and how many of it there are, for the account of what is left on the ground.
pub fn describe(ctx: &mut Context<'_>) {
    use site::item_describes as at;
    // SAFETY: at get_item_props' start ECX is a live item, and room for the answer is on the stack.
    unsafe {
        let item = at::item(ctx).expect("item: which");
        let out = at::arguments(ctx).and_then(|told| told.props()).expect("item: where its answer goes");
        out.dict().write(read(item.entry().expect("item: its entry of the dictionary").dict_id()));
        out.count().write(read(item.count()));
    }
}

/// An ammo crate fills up a stack.
pub fn fill(ctx: &mut Context<'_>) {
    use site::item_fills as at;
    // SAFETY: at resupply_from_profile_slot's start ECX is a live item, and its slot of the kit and what its player owns of it
    // are on the stack.
    unsafe {
        let item = at::item(ctx).expect("item: which");
        let told = at::arguments(ctx).expect("item: what a crate fills it from");
        let (kit, owned) = (told.kit().expect("item: its slot of a kit"), told.owned().expect("item: what is owned of it"));
        if !gun::stack(item).stacks {
            return;
        }
        let (count, stock) = (read(item.count()), read(owned.condition_or_stack()));
        let taken = more(read(kit.allowance()), count.into(), stock);
        set_count(item, u32::from(count).wrapping_add(taken) as u16);
        owned.condition_or_stack().write(stock - taken);
    }
}

/// What a crate has for it.
pub fn lacks(ctx: &mut Context<'_>) {
    use site::item_lacks as at;
    // SAFETY: as `fill`, and room for both answers.
    unsafe {
        let item = at::item(ctx).expect("item: which");
        let told = at::arguments(ctx).expect("item: what a crate would fill it from");
        let need = if gun::stack(item).stacks {
            let (kit, owned) = (told.kit().expect("item: its slot of a kit"), told.owned().expect("item: what is owned of it"));
            Need { lacks: read(kit.allowance()) > read(item.count()), owned: read(owned.condition_or_stack()) > 0 }
        } else {
            Need { lacks: false, owned: true }
        };
        told.needs().write(need.lacks.into());
        told.has_stock().write(need.owned.into());
    }
}

/// What a world saves of every item: how many of it or how good it is, and whose it is.
///
/// # Safety
/// `item` is live, and `writer` the live writer of the world that the thread saves.
pub(super) unsafe fn save(item: raw::Item, writer: Option<raw::BufferWriter>, thread: &Thread) {
    // SAFETY: the caller's; an inventory in a world has a player.
    unsafe {
        let to = Saving::of(writer, c"inventory_item", thread);
        if gun::stack(item).stacks {
            to.u16(c"m_stack_count", read(item.count()));
        } else {
            to.f32(c"m_condition", read(item.condition()));
        }
        match item.inventory() {
            None => to.u8(c"owner_id", NOBODY),
            Some(inventory) => {
                let player = inventory.holder().expect("item: whose inventory it is in").player();
                to.u8(c"owner_id", read(player.place()));
                to.u8(c"owner_kit", read(player.kit()));
                to.u8(c"m_inventory_slot", read(item.inventory_slot()) as u8);
            }
        }
    }
}

/// How many of an item there are, or how good it is.
enum Amount {
    Count(u16),
    Condition(f32),
}

/// Whose it is as a world has it.
struct Owner {
    place: u8,
    kit: u8,
    slot: u8,
}

/// It is as a world has it.
///
/// # Safety
/// `item` is live and in a world, and `reader` the live reader of that world, which the thread loads.
pub(super) unsafe fn load(item: raw::Item, reader: Option<raw::BufferReader>, thread: &Thread) {
    // SAFETY: the caller's; a world that is loaded names players of its places.
    unsafe {
        let stacks = gun::stack(item).stacks;
        let saved = RuleReader::from_raw(thread, reader).parse(|from| {
            let amount = if stacks { Amount::Count(from.u16()?) } else { Amount::Condition(from.f32()?) };
            let owner = match from.u8()? {
                NOBODY => None,
                place => Some(Owner { place, kit: from.u8()?, slot: from.u8()? }),
            };
            Some((amount, owner))
        });
        let (amount, owner) = saved.expect("item: a world that ends in one");
        match amount {
            Amount::Count(count) => item.count().write(count),
            Amount::Condition(condition) => item.condition().write(condition),
        }
        belongs(item, owner.map(|owner| {
            let places = item.world().and_then(|world| world.places()).expect("item: the places of its world");
            let player = places.at(owner.place.into()).kits().at(owner.kit.into()).player();
            (player.and_then(|player| player.inventory()).expect("item: whose it is"), owner.slot)
        }));
    }
}

/// An item of no class of its own is saved,
pub fn saves(ctx: &mut Context<'_>) {
    use site::item_saves as at;
    // SAFETY: at serialize's start ECX is a live item, and the writer of a world on the stack.
    unsafe {
        let writer = at::arguments(ctx).expect("item: serialize's arguments").writer();
        save(at::item(ctx).expect("item: which"), writer, ctx.thread());
    }
}

/// and loaded.
pub fn loads(ctx: &mut Context<'_>) {
    use site::item_loads as at;
    // SAFETY: at deserialize's start ECX is a live item, and the reader of a world on the stack.
    unsafe {
        let reader = at::arguments(ctx).expect("item: deserialize's arguments").reader();
        load(at::item(ctx).expect("item: which"), reader, ctx.thread());
    }
}

/// The world that one of no class of its own is in from now on.
pub fn joins(ctx: &mut Context<'_>) {
    use site::item_joins as at;
    // SAFETY: at register_in_game_world's start ECX is a live item, and the world on the stack.
    unsafe {
        let world = at::arguments(ctx).expect("item: a world").world();
        at::item(ctx).expect("item: which").set_world(world);
    }
}
