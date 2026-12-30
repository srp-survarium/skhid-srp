//! Patch 501: oxygen tanks are Rust (docs/PLAN-RUST-ENGINE.md, part 2i): a tank on and off, its air and its condition, what
//! it keeps off, a crate that fills it, its cell of the screen, and its place in a saved world.

#![forbid(unsafe_code)]

use crate::vostok::{Context, oxygen_tank};

pub fn on_world(ctx: &mut Context<'_>) {
    oxygen_tank::come(ctx);
}

pub fn on_press(ctx: &mut Context<'_>) {
    oxygen_tank::press(ctx);
}

pub fn on_tick(ctx: &mut Context<'_>) {
    oxygen_tank::tick(ctx);
}

pub fn on_spawn(ctx: &mut Context<'_>) {
    oxygen_tank::spawn(ctx);
}

pub fn on_restock(ctx: &mut Context<'_>) {
    oxygen_tank::restock(ctx);
}

pub fn on_needs(ctx: &mut Context<'_>) {
    oxygen_tank::needs(ctx);
}

pub fn on_protect(ctx: &mut Context<'_>) {
    oxygen_tank::protect(ctx);
}

pub fn on_shown(ctx: &mut Context<'_>) {
    oxygen_tank::shown(ctx);
}

pub fn on_save(ctx: &mut Context<'_>) {
    oxygen_tank::save(ctx);
}

pub fn on_load(ctx: &mut Context<'_>) {
    oxygen_tank::load(ctx);
}
