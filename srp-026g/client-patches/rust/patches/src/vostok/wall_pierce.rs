//! What patch 317 (`wall_pierce`) reads of the game: a weapon's
//! `parameters/srp_wall_pierce` as it is made (docs/notes/weapon-rolls.md,
//! "Wall penetration"), read here once, typed; the patch decides.

use super::config::ConfigValue;
use super::context::Context;
use super::second_sight::WeaponId;
use crate::raw;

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
