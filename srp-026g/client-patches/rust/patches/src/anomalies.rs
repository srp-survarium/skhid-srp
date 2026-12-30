//! Patch 512: anomalies are Rust (docs/PLAN-RUST-ENGINE.md, part 2m): what brings one into another state, which of its
//! zones are on, and when an artefact grows in it, and where.

#![forbid(unsafe_code)]

use crate::vostok::{Context, anomalies};

/// One comes into the world with its level,
pub fn on_enter(ctx: &mut Context<'_>) {
    anomalies::enter(ctx);
}

/// and leaves with it.
pub fn on_leave(ctx: &mut Context<'_>) {
    anomalies::leave(ctx);
}

pub fn on_tick(ctx: &mut Context<'_>) {
    anomalies::tick(ctx);
}

/// Its artefacts are the world's.
pub fn on_register(ctx: &mut Context<'_>) {
    anomalies::register(ctx);
}

pub fn on_save(ctx: &mut Context<'_>) {
    anomalies::save(ctx);
}

pub fn on_load(ctx: &mut Context<'_>) {
    anomalies::load(ctx);
}

/// All of a loaded world is there.
pub fn on_resolve(ctx: &mut Context<'_>) {
    anomalies::resolve(ctx);
}
