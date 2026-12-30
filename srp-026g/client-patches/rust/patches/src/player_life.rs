//! Patch 519: a player's life is Rust (docs/PLAN-RUST-ENGINE.md, part 2p): they come into the world and go out of it, and
//! die. Here is its order: what each patch adds to a birth, a removal or a death has its place in it.

#![forbid(unsafe_code)]

use crate::vostok::player_life::{self as life, Born, Leaves, Leaving};
use crate::vostok::Context;
use crate::{arms_race, artefact_carry, range_desk, srp_modifiers, technical_skills, weapon_pickup};

/// They come into the world, before their class shows them.
pub fn on_birth(ctx: &mut Context<'_>) {
    let born = Born::of(ctx);
    let player = &born.player;
    born.stand();
    srp_modifiers::on_kit_emptied(player);
    artefact_carry::on_spawn(player);
    born.equip();
    arms_race::on_spawn_gun(player);
    range_desk::on_spawn_gun(player);
    born.take_a_gun();
}

/// Who came with no gun, after their class took the birth.
pub fn on_own_hands(ctx: &mut Context<'_>) {
    life::hold_own(ctx);
}

/// Their body comes into the physics world, and the world's steps move it.
pub fn on_insert(ctx: &mut Context<'_>) {
    life::come(ctx);
}

/// They are taken out of the world, for good or until a world is loaded.
pub fn on_remove(ctx: &mut Context<'_>) {
    let leaving = Leaving::of(ctx);
    if leaving.leaves == Leaves::ForGood {
        technical_skills::on_kit_remove(&leaving.player);
        weapon_pickup::on_remove(&leaving.player);
    }
    leaving.go();
}

pub fn on_death(ctx: &mut Context<'_>) {
    let (player, now) = life::dying(ctx);
    weapon_pickup::died(&player, ctx.thread());
    artefact_carry::on_death(&player);
    player.die(now);
}

/// A round begins again.
pub fn on_reset(ctx: &mut Context<'_>) {
    let player = life::begins_again(ctx);
    player.stop_using();
    srp_modifiers::on_kit_emptied(&player);
    player.begin_again();
    life::items_next(ctx);
}

/// They are put somewhere.
pub fn on_place(ctx: &mut Context<'_>) {
    life::place(ctx);
}

/// What becomes of an affect of theirs,
pub fn on_affect(ctx: &mut Context<'_>) {
    life::affect(ctx);
}

/// of a limb,
pub fn on_limb(ctx: &mut Context<'_>) {
    life::limb(ctx);
}

/// and of their pain.
pub fn on_relief(ctx: &mut Context<'_>) {
    life::relief(ctx);
}

/// Somebody has spotted them,
pub fn on_spotted(ctx: &mut Context<'_>) {
    life::spotted(ctx);
}

/// or asks whether they can.
pub fn on_spottable(ctx: &mut Context<'_>) {
    life::spottable(ctx);
}
