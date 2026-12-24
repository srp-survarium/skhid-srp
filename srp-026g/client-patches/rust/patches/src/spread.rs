//! Patch 481: a gun's spread is Rust (docs/PLAN-RUST-ENGINE.md, part 2b): what its shooter's stance, steps, wounds and shots
//! do to it, and where in it each shot and each pellet goes.

#![forbid(unsafe_code)]

use crate::vostok::{Context, spread};

pub fn on_start(ctx: &mut Context<'_>) {
    spread::start(ctx);
}

pub fn on_tick(ctx: &mut Context<'_>) {
    spread::tick(ctx);
}

pub fn on_fire(ctx: &mut Context<'_>) {
    spread::fire(ctx);
}

pub fn on_base(ctx: &mut Context<'_>) {
    spread::base(ctx);
}

pub fn on_save(ctx: &mut Context<'_>) {
    spread::save(ctx);
}

pub fn on_shot(ctx: &mut Context<'_>) {
    spread::shot(ctx);
}

pub fn on_pellet(ctx: &mut Context<'_>) {
    spread::pellet(ctx);
}

pub fn on_eased_tick(ctx: &mut Context<'_>) {
    spread::eased_tick(ctx);
}

pub fn on_eased_save(ctx: &mut Context<'_>) {
    spread::eased_save(ctx);
}

pub fn on_eased_load(ctx: &mut Context<'_>) {
    spread::eased_load(ctx);
}
