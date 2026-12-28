//! What the players' items have left in the world of a match, ended for a run that begins anew: traps that lie,
//! grenades that fly or are armed in a hand, and their smoke. Every place is cleared, in the match or out of it: its
//! kits' players are kept for the whole match, and what such a player left behind is still there.

use super::artefact_hunt::RespawnTick;
use super::carry_runtime::Scene;
use super::technical::trap_set;
use super::technical_smoke::{end_smoke, grenade_set};
use crate::raw;

/// Takes every player's traps out of the world and ends every grenade and its smoke, as a match's end does; what
/// each still holds is his.
pub fn end_what_lies(tick: &RespawnTick<'_>) {
    let Some(world) = tick.world() else { return };
    let thread = tick.thread();
    for player in world.kit_players() {
        // SAFETY: a kit's live player, kept for the match, with his inventory and world: its slots' items, a grenade
        // stack's objects with them.
        unsafe {
            let Some(inventory) = player.inventory() else { continue };
            let (first, end) = (inventory.slots(), inventory.slots_end());
            for slot in 0..end.index_from(first).unwrap_or(0) {
                let Some(item) = first.at(slot).item() else { continue };
                if let Some(traps) = trap_set(item) {
                    raw::engine_trap_set_clear(Some(traps));
                }
                if let Some(grenades) = grenade_set(item) {
                    let objects = grenades.grenades().zip(grenades.grenades_end());
                    let count = objects.map_or(0, |(first, end)| end.index_from(first).unwrap_or(0));
                    for at in 0..count {
                        let grenade = objects.and_then(|(first, _)| first.at(at).grenade());
                        let scene = || player.game_world().and_then(|world| Scene::of_world(world));
                        if let Some((grenade, scene)) = grenade.and_then(|grenade| Some((grenade, scene()?))) {
                            end_smoke(thread, &scene, grenade);
                        }
                    }
                    // the clear takes a flying one out of the physics and stops the fuse of an armed one
                    raw::engine_grenade_set_clear(Some(grenades));
                }
            }
        }
    }
}
