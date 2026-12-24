//! Patch 506: the respawn rule is Rust (docs/PLAN-RUST-ENGINE.md, part 2a). `crates/game-core` says when a player comes back
//! and which points they get; the times, the points and their random numbers stay where the game has them. The modes that
//! hold or make a respawn (patches 31, 109, 142, 160, 171, 414 and the shooting range) are asked where the rule comes to it.

#![forbid(unsafe_code)]

use crate::vostok::{Context, respawn};

pub fn on_set_core(ctx: &mut Context<'_>) {
    respawn::set_core(ctx);
}

pub fn on_tick(ctx: &mut Context<'_>) {
    respawn::tick(ctx);
}

pub fn on_event(ctx: &mut Context<'_>) {
    respawn::event(ctx);
}

pub fn on_entered(ctx: &mut Context<'_>) {
    respawn::entered(ctx);
}

pub fn on_left(ctx: &mut Context<'_>) {
    respawn::left(ctx);
}

pub fn on_hud(ctx: &mut Context<'_>) {
    respawn::hud(ctx);
}

pub fn on_save_base(ctx: &mut Context<'_>) {
    respawn::save_base(ctx);
}

pub fn on_load_base(ctx: &mut Context<'_>) {
    respawn::load_base(ctx);
}

pub fn on_spawn(ctx: &mut Context<'_>) {
    respawn::spawn(ctx);
}

pub fn on_save(ctx: &mut Context<'_>) {
    respawn::save(ctx);
}

pub fn on_load(ctx: &mut Context<'_>) {
    respawn::load(ctx);
}

pub fn on_insert_zones(ctx: &mut Context<'_>) {
    respawn::insert_zones(ctx);
}

pub fn on_remove_zones(ctx: &mut Context<'_>) {
    respawn::remove_zones(ctx);
}

pub fn on_select(ctx: &mut Context<'_>) {
    respawn::select(ctx);
}
