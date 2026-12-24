//! Patch 482: how a gun at the eye sways with its shooter's breath, and holding it, are Rust (docs/PLAN-RUST-ENGINE.md, part
//! 2b).

#![forbid(unsafe_code)]

use crate::vostok::{Context, breath};

pub fn on_start(ctx: &mut Context<'_>) {
    breath::start(ctx);
}

pub fn on_tick(ctx: &mut Context<'_>) {
    breath::tick(ctx);
}

pub fn on_save(ctx: &mut Context<'_>) {
    breath::save(ctx);
}

pub fn on_load(ctx: &mut Context<'_>) {
    breath::load(ctx);
}
