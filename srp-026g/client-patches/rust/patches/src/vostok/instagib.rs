//! Identify the dedicated match item at the aiming and fatal-hit hooks.

use super::{Context, drug::HitType, world::read};
use crate::raw;

// scripts/ffa-instagib/weapon.json, the dedicated rifle's items_dict row.
const BARRETT: u16 = 4800;

pub fn aiming_with_barrett(ctx: &Context<'_>) -> bool {
    // SAFETY: can_aim's ECX is the live weapon, with its embedded inventory item.
    unsafe {
        raw::site::gun_can_aim::gun(ctx)
            .and_then(|gun| gun.item().entry())
            .is_some_and(|entry| read(entry.dict_id()) == BARRETT)
    }
}

/// The victim's life and the killing ray at the actual hit, before the death
/// event drops its position. Every other fatal source clears that life's pin.
pub fn fatal_hit(
    ctx: &Context<'_>,
) -> Option<(u8, ragdoll::corpse::DeathKey, Option<ragdoll::shot::Shot>)> {
    use super::world::{Player, floats};
    use ragdoll::{corpse::DeathKey, math::Vec3, shot::Shot};
    use raw::site::player_fatal_hit as site;
    // SAFETY: hit_impl's EBX and EDI are the live victim and hit; EBP is its frame.
    let (player, hit, frame) = unsafe { (site::victim(ctx), site::hit(ctx)?, site::frame(ctx)?) };
    let victim = Player::of(ctx, player)?;
    // SAFETY: the nullable bullet local belongs to this hit until hit_impl returns.
    let shot = unsafe { frame.bullet() }
        .filter(|&bullet| laser_round(bullet))
        .and_then(|bullet| {
            // SAFETY: each field is the first component of a float3 on the live hit or bullet.
            let (point, velocity) = unsafe { (floats(hit.point()), floats(bullet.velocity())) };
            let vec = |[x, y, z]: [f32; 3]| Vec3::new(x, y, z);
            Shot::new(vec(point), vec(velocity), 4.0)
        });
    Some((victim.place(), DeathKey(victim.spawned()), shot))
}

pub(super) fn laser_round(bullet: raw::Bullet) -> bool {
    // SAFETY: the bullet's live weapon entry and ammo data, when present.
    unsafe {
        bullet
            .weapon_item()
            .and_then(|weapon| weapon.entry())
            .is_some_and(|entry| read(entry.dict_id()) == BARRETT)
            && bullet
                .ammo()
                .and_then(|ammo| HitType::parse(read(ammo.damage_type())))
                == Some(HitType::Ranged)
    }
}
