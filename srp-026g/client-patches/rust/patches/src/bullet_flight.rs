//! Patch 495: a bullet is Rust (docs/PLAN-RUST-ENGINE.md, part 2): its shot, its path through the air and what it meets on it,
//! and its record in a world.

#![forbid(unsafe_code)]

use crate::vostok::{Context, bullet_flight};

pub fn on_make(ctx: &mut Context<'_>) {
    bullet_flight::make(ctx);
}

pub fn on_save(ctx: &mut Context<'_>) {
    bullet_flight::save(ctx);
}

pub fn on_load(ctx: &mut Context<'_>) {
    bullet_flight::load(ctx);
}
