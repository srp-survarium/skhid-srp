//! What a fall does to who lands, in the game's memory, for patch 487 (landing). A player's body in the physics world tells of
//! each landing, on the match's own thread.

use game_core::landing::Falls;

use super::context::Context;
use super::modifiers::KitModifiers;
use super::world::read;
use super::{artefact_skills, body};
use crate::raw::site::landing_lands as at;

pub fn lands(ctx: &mut Context<'_>) {
    let thread = ctx.thread();
    // SAFETY: at on_physical_controller_landing's start ECX is a live player, with its config and a kit, and the speed is on
    // the stack.
    unsafe {
        let player = at::player(ctx).expect("landing: whose");
        let speed = read(at::arguments(ctx).expect("landing: how fast").speed());
        let falls = Falls {
            harmless: read(player.harmless_fall()),
            fatal: read(player.fatal_fall()),
            damage: read(player.fall_damage()),
        };
        let kept = artefact_skills::kept_of_a_fall(thread, player);
        if let Some(damage) = falls.hurts(speed, &KitModifiers::of_player(player, thread), kept) {
            for leg in [c"right_foot", c"left_foot"] {
                body::hit::fall(player, thread, leg, damage);
            }
        }
    }
}
