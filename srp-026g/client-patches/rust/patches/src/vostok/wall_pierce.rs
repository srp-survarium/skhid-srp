//! What patch 317 (`wall_pierce`) reads and writes of the game: a weapon's
//! `parameters/srp_wall_pierce` as it is made, and the armour of the wall a
//! bullet strikes as try_pierce is about to weigh it (docs/notes/weapon-rolls.md,
//! "Wall penetration"). Every value is read here once, typed; the patch decides.

use super::config::ConfigValue;
use super::context::Context;
use super::rounds::AmmoId;
use super::second_sight::WeaponId;
use crate::raw;

/// A bullet's +0Ch is its weapon's inventory item, which lies at +10h of the
/// weapon (bullet::bullet 0x32BB12: `lea eax,[edi+10h]`; try_pierce casts it
/// back, 0x32D9ED).
const ITEM_IN_WEAPON: u32 = 0x10;
/// The XMM register that holds the wall's armour at `bullet.wall_armour`.
const ARMOUR: usize = 2;

/// What a weapon config's `parameters/srp_wall_pierce` says.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WallKey {
    /// The config has no such key (a weapon of no roll, or not a gun).
    Absent,
    /// The cooked value: the key's own plus its weapon's rolls.
    Value(f32),
    /// A key that is no number.
    NotNumber,
}

/// The weapon `sights.made` makes, and its config's wall key.
pub fn made(ctx: &Context<'_>) -> Option<(WeaponId, WallKey)> {
    // SAFETY: the site's ESP is weapon_core::weapon_core's entry frame: the
    // weapon's address (identity) and its config's root, the cook's, alive
    // for the constructor.
    unsafe {
        let frame = raw::site::sights_made::frame(ctx)?;
        let weapon = WeaponId(super::world::read(frame.weapon()));
        Some((weapon, frame.config().map_or(WallKey::Absent, |root| wall_key(root))))
    }
}

/// # Safety
/// `root` is a live weapon config's root.
unsafe fn wall_key(root: raw::EngineCfg) -> WallKey {
    // SAFETY: the caller's.
    let Some(parameters) = unsafe { ConfigValue::read(root) }.ok().and_then(|root| root.table().ok())
        .and_then(|root| root.get(c"parameters").ok().flatten()).and_then(|value| value.table().ok()) else {
        return WallKey::Absent;
    };
    match parameters.get(c"srp_wall_pierce") {
        Ok(None) => WallKey::Absent,
        Ok(Some(value)) => value.number().map_or(WallKey::NotNumber, WallKey::Value),
        Err(_) => WallKey::NotNumber,
    }
}

/// try_pierce at `bullet.wall_armour`: the armour of what the bullet struck,
/// before the wall's k is made of it, the weapon that fired the bullet and its
/// round.
pub struct WallArmour {
    weapon: Option<WeaponId>,
    round: Option<AmmoId>,
    armour: f32,
}

impl WallArmour {
    pub fn at(ctx: &Context<'_>) -> Option<WallArmour> {
        // SAFETY: the site's EBX is the bullet try_pierce weighs, alive for
        // the call; its weapon item is compared, never read through.
        let bullet = unsafe { raw::site::bullet_wall_armour::bullet(ctx)? };
        // SAFETY: the same bullet.
        let item = unsafe { bullet.weapon_item() };
        // SAFETY: the same bullet; its data's address is compared.
        let round = unsafe { AmmoId::of_bullet(bullet) };
        Some(WallArmour {
            weapon: item.map(|item| WeaponId(item.address().wrapping_sub(ITEM_IN_WEAPON))),
            round,
            armour: ctx.xmm_f32(ARMOUR),
        })
    }

    /// The weapon that fired the bullet (None: no weapon item; a weapon
    /// destroyed since is an address no live weapon has).
    pub fn weapon(&self) -> Option<WeaponId> {
        self.weapon
    }

    /// The data of the bullet's round (+40h; None: none).
    pub fn round(&self) -> Option<AmmoId> {
        self.round
    }

    /// The material's armour, A.
    pub fn armour(&self) -> f32 {
        self.armour
    }

    /// The wall's k is made of `armour` in place of the material's: the
    /// bullet's piercing and what it keeps after the wall stay its own.
    pub fn weigh(self, ctx: &mut Context<'_>, armour: f32) {
        ctx.set_xmm_f32(ARMOUR, armour);
    }
}
