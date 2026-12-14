//! Patch 391's view of a client weapon whose holder dies (`weapon.holder_death`, in
//! weapon::on_player_death 0x2453E0 after weapon_core::on_player_death): its delayed
//! callbacks (`docs/notes/weapon-death.md`).
//!
//! A weapon's sounds and particle effects of its states' animation events go through its
//! delayed_callbacks_queue<64> (weapon+9FCh). An event of a key already waiting, or played
//! less than its clip's length ago, is chained behind it, due a clip's length after it; the
//! queue is drained by weapon::draw (0x244E20) and by the next add (0x2454BC), one link of
//! a chain a call. Only ~weapon empties it (0x2438BC), and a weapon lives as long as its
//! kit's player: what waits at a death plays from the corpse, or in the next life where
//! the weapon is drawn again.

use super::context::Context;
use crate::raw;

/// A weapon of a player who is dying, at `weapon.holder_death`.
pub struct DyingHoldersWeapon {
    weapon: raw::Weapon,
}

impl DyingHoldersWeapon {
    pub fn at(ctx: &Context<'_>) -> Self {
        // SAFETY: the site's ESI: the item weapon::on_player_death was called with (weapon+10h),
        // the live client weapon's, on the game's thread.
        let item = unsafe { raw::site::weapon_holder_death::item(ctx) }.expect("weapon::on_player_death's item (ESI)");
        // SAFETY: as above: the weapon the item is inside of.
        Self { weapon: unsafe { item.weapon() } }
    }

    /// Ends what the weapon has waiting: every queued callback destroyed, none invoked, the
    /// queue empty, as ~weapon leaves it (0x2438BC..0x2438D4).
    pub fn end_delayed(self) {
        // SAFETY: the live weapon's queue, an object inside it.
        let queue = unsafe { self.weapon.delayed() };
        // SAFETY: the queue's bounds, written only on this, the game's thread (add, process, ~weapon).
        let (begin, mut end) = unsafe { (queue.begin(), queue.end()) };
        // SAFETY: destroy_range (0x245C50) destroys the functor of each item from begin up to the
        // end it reads through the pointer, invoking none; the items stay allocated.
        unsafe { raw::engine_destroy_delayed_callbacks(begin, &mut end) };
        // SAFETY: as above: the queue made empty, its storage kept (its items' functors are gone).
        unsafe { queue.set_end(begin) };
    }
}
