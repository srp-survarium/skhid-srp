//! Patch 483: a gun is Rust (docs/PLAN-RUST-ENGINE.md, part 2c): what it does and goes on to, how it is loaded, and what its
//! user may do meanwhile.

#![forbid(unsafe_code)]

use crate::vostok::{Context, gun};

pub fn on_build(ctx: &mut Context<'_>) {
    gun::build(ctx);
}

pub fn on_tick(ctx: &mut Context<'_>) {
    gun::tick(ctx);
}

pub fn on_update(ctx: &mut Context<'_>) {
    gun::update(ctx);
}

pub fn on_can_sprint(ctx: &mut Context<'_>) {
    gun::can_sprint(ctx);
}

pub fn on_can_jump(ctx: &mut Context<'_>) {
    gun::can_jump(ctx);
}

pub fn on_can_aim(ctx: &mut Context<'_>) {
    gun::can_aim(ctx);
}

pub fn on_aim(ctx: &mut Context<'_>) {
    gun::aim(ctx);
}

pub fn on_lower(ctx: &mut Context<'_>) {
    gun::lower(ctx);
}

pub fn on_fill(ctx: &mut Context<'_>) {
    gun::fill(ctx);
}

pub fn on_push(ctx: &mut Context<'_>) {
    gun::push(ctx);
}

pub fn on_empty(ctx: &mut Context<'_>) {
    gun::empty(ctx);
}

pub fn on_ready(ctx: &mut Context<'_>) {
    gun::ready(ctx);
}
