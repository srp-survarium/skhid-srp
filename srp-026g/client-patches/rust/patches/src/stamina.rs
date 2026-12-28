//! Patch 480: a player's stamina is Rust (docs/PLAN-RUST-ENGINE.md, part 2a): what sprinting, jumping and hits take, what
//! rest gives back, when they are tired, and what the weight they carry costs them.

#![forbid(unsafe_code)]

use crate::vostok::{Context, stamina};

pub fn on_make(ctx: &mut Context<'_>) {
    stamina::make(ctx);
}

pub fn on_save(ctx: &mut Context<'_>) {
    stamina::save(ctx);
}

pub fn on_load(ctx: &mut Context<'_>) {
    stamina::load(ctx);
}

pub fn on_start(ctx: &mut Context<'_>) {
    stamina::start(ctx);
}

pub fn on_take(ctx: &mut Context<'_>) {
    stamina::take(ctx);
}

pub fn on_jump(ctx: &mut Context<'_>) {
    stamina::jump(ctx);
}

pub fn on_can_jump(ctx: &mut Context<'_>) {
    stamina::can_jump(ctx);
}

pub fn on_tick(ctx: &mut Context<'_>) {
    stamina::tick(ctx);
}

pub fn on_spend(ctx: &mut Context<'_>) {
    stamina::spend(ctx);
}

pub fn on_burden(ctx: &mut Context<'_>) {
    stamina::burden(ctx);
}

pub fn on_overburdened(ctx: &mut Context<'_>) {
    stamina::overburdened(ctx);
}
