//! Patch 513: what a player can use is Rust (docs/PLAN-RUST-ENGINE.md, part 2m): the shapes they look at and who uses it
//! now, alike for batteries, containers, ammo crates and traps.

#![forbid(unsafe_code)]

use crate::vostok::{Context, usables};

/// One comes into the physics world,
pub fn on_enter(ctx: &mut Context<'_>) {
    usables::enter(ctx);
}

/// and leaves it.
pub fn on_leave(ctx: &mut Context<'_>) {
    usables::leave(ctx);
}

pub fn on_place(ctx: &mut Context<'_>) {
    usables::place(ctx);
}

/// A player begins to use one,
pub fn on_begin(ctx: &mut Context<'_>) {
    usables::begin(ctx);
}

/// and does no more.
pub fn on_end(ctx: &mut Context<'_>) {
    usables::end(ctx);
}

pub fn on_save(ctx: &mut Context<'_>) {
    usables::save(ctx);
}

pub fn on_load(ctx: &mut Context<'_>) {
    usables::load(ctx);
}

/// All of a loaded world is there.
pub fn on_resolve(ctx: &mut Context<'_>) {
    usables::resolve(ctx);
}
