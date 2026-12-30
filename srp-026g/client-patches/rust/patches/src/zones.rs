//! Patch 511: zones are Rust (docs/PLAN-RUST-ENGINE.md, part 2m): an anomaly's hurts who is in it, by how deep they are in
//! it and how fast they go, shows itself to them and hears what they do; a base's protects its team. The Sponge's gas is
//! one too.

#![forbid(unsafe_code)]

use crate::vostok::{Context, zones};

/// A step of one that no anomaly has.
pub fn on_tick(ctx: &mut Context<'_>) {
    zones::tick(ctx);
}

/// One leaves the world with its level.
pub fn on_turn_off(ctx: &mut Context<'_>) {
    zones::turn_off(ctx);
}

pub fn on_save(ctx: &mut Context<'_>) {
    zones::save(ctx);
}

pub fn on_load(ctx: &mut Context<'_>) {
    zones::load(ctx);
}

/// All of a loaded world is there.
pub fn on_resolve(ctx: &mut Context<'_>) {
    zones::resolve(ctx);
}

/// How far into its effect a player sees it.
pub fn on_effect_time(ctx: &mut Context<'_>) {
    zones::effect_time(ctx);
}

/// A step of a base's.
pub fn on_protect(ctx: &mut Context<'_>) {
    zones::protect(ctx);
}

pub fn on_resolve_protection(ctx: &mut Context<'_>) {
    zones::resolve_protection(ctx);
}
