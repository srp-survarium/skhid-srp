//! Patch 478: the controller of a player or a bot between its steps is Rust (docs/PLAN-RUST-ENGINE.md, part 1h): made,
//! started anew, put in the world and out of it, put in its place, asked where it is and whether it stands on ground,
//! saved and loaded. With patch 473 a body walks by `crates/physics` alone.

#![forbid(unsafe_code)]

use crate::vostok::{Context, walker};

pub fn on_make(ctx: &mut Context<'_>) {
    walker::make(ctx);
}

/// It ends: its sensor and its sweeps have nothing of their own.
pub fn on_end(_: &mut Context<'_>) {}

pub fn on_start(ctx: &mut Context<'_>) {
    walker::start(ctx);
}

pub fn on_join(ctx: &mut Context<'_>) {
    walker::join(ctx);
}

pub fn on_leave(ctx: &mut Context<'_>) {
    walker::leave(ctx);
}

pub fn on_place(ctx: &mut Context<'_>) {
    walker::place(ctx);
}

pub fn on_put(ctx: &mut Context<'_>) {
    walker::put(ctx);
}

pub fn on_ground(ctx: &mut Context<'_>) {
    walker::on_ground(ctx);
}

pub fn on_end_jump(ctx: &mut Context<'_>) {
    walker::end_jump(ctx);
}

pub fn on_save(ctx: &mut Context<'_>) {
    walker::save(ctx);
}

pub fn on_load(ctx: &mut Context<'_>) {
    walker::load(ctx);
}
