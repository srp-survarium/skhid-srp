//! Patch 394's view of a culled player's held weapon (`weapon.culled_draw`, weapon::
//! on_culled_player_draw 0x245250's entry): its delayed callbacks (`docs/notes/weapon-death.md`).

use super::context::Context;
use super::world::read;
use crate::raw;

/// The held weapon of a player mt_draw culled this frame.
pub struct CulledWeapon {
    weapon: raw::Weapon,
}

impl CulledWeapon {
    pub fn at(ctx: &Context<'_>) -> Self {
        // SAFETY: the site's ECX: the live client weapon whose on_culled_player_draw mt_draw called
        // (its held item's vtable+4Ch, 0x24781C), on that draw task's thread.
        let weapon = unsafe { raw::site::weapon_culled_draw::weapon(ctx) }.expect("on_culled_player_draw's weapon (ECX)");
        Self { weapon }
    }

    /// Plays what the queue has due at the weapon's last tick, as weapon::draw does (0x244E20..
    /// 0x244E2F: process(weapon+9FCh, weapon+5A4h)).
    pub fn drain(self) {
        // SAFETY: the live weapon's queue and its last tick, which weapon::draw reads on the same
        // draw tasks; process walks the queue's items and invokes the due ones (play_sound_callback,
        // the particle callbacks), as the draw it stands for.
        unsafe {
            let now = read(self.weapon.last_tick());
            raw::engine_process_delayed_callbacks(Some(self.weapon.delayed()), now);
        }
    }
}
