//! Patch 500: medicines are Rust (docs/PLAN-RUST-ENGINE.md, part 2i): using a medkit, a bandage, a painkiller or an
//! antitoxin, what it heals and keeps off, and its place in a saved world.

#![forbid(unsafe_code)]

use crate::vostok::{Context, medkit};

pub fn on_world(ctx: &mut Context<'_>) {
    medkit::come(ctx);
}

pub fn on_press(ctx: &mut Context<'_>) {
    medkit::press(ctx);
}

pub fn on_tick(ctx: &mut Context<'_>) {
    medkit::tick(ctx);
}

pub fn on_protect(ctx: &mut Context<'_>) {
    medkit::protect(ctx);
}

pub fn on_save(ctx: &mut Context<'_>) {
    medkit::save(ctx);
}

pub fn on_load(ctx: &mut Context<'_>) {
    medkit::load(ctx);
}
