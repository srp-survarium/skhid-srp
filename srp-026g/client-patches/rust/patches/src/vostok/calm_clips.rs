//! A stand-in for the calm clips' loading with the mission's rule, for a first try in the game. Not to
//! be merged: the list is found at the gun in a kit that names it, and the rule's word at the clock.

use super::calm_walk::List;
use super::cell::GameCell;
use super::context::Context;
use super::hook::Thread;
use super::world::read;
use crate::raw;

/// The gun whose config names the calm list in the try, and the slots of a kit's guns.
const GUN: u16 = 3;
const GUN_SLOTS: [usize; 2] = [7, 10];

static LIST: GameCell<Option<raw::LocomotionClips>> = GameCell::new(None);
static TIME: GameCell<u32> = GameCell::new(0);

pub fn list(thread: &Thread) -> Option<List<'_>> {
    // SAFETY: a set of a gun of this match's kits, seen in this world's tick.
    LIST.get(thread).map(|clips| unsafe { List::new(thread, clips) })
}

/// The time of the player ticked last, ms.
pub fn time(thread: &Thread) -> u32 {
    TIME.get(thread)
}

/// At `battery.carrier_tick`: the list, if this player's kit has the gun; its place then.
pub fn look(ctx: &Context<'_>) -> Option<u8> {
    let thread = ctx.thread();
    // SAFETY: the ticked player, his inventory with 23 slots and the guns in two of them.
    unsafe {
        let player = raw::site::battery_carrier_tick::player(ctx)?;
        TIME.set(thread, read(player.time()));
        let slots = player.inventory()?.slots();
        let guns = GUN_SLOTS.into_iter().filter_map(|slot| slots.at(slot).item()).map(|item| item.active_object());
        let gun = guns.into_iter().find(|gun| {
            [raw::image::WEAPON_VTABLE, raw::image::WEAPON_CORE_VTABLE].contains(&read(gun.vtable()))
                && gun.entry().is_some_and(|entry| read(entry.dict_id()) == GUN)
        })?;
        LIST.set(thread, gun.weapon().user_animations()?.clips());
        Some(read(player.place()))
    }
}
