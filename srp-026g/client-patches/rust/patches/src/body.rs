//! Patch 490: the parts of a player's body are Rust between hits (docs/PLAN-RUST-ENGINE.md, part 2g): how their health comes
//! back, what is wrong with a wounded one and for how long, and their save and load.

#![forbid(unsafe_code)]

use crate::vostok::{Context, body};

pub fn on_tick(ctx: &mut Context<'_>) {
    body::tick(ctx);
}

pub fn on_find(ctx: &mut Context<'_>) {
    body::find(ctx);
}

pub fn on_start(ctx: &mut Context<'_>) {
    body::start(ctx);
}

pub fn on_forget_protectors(ctx: &mut Context<'_>) {
    body::forget_protectors(ctx);
}

pub fn on_limb(ctx: &mut Context<'_>) {
    body::limb(ctx);
}

pub fn on_save(ctx: &mut Context<'_>) {
    body::save(ctx);
}

pub fn on_load(ctx: &mut Context<'_>) {
    body::load(ctx);
}

pub fn on_heal(ctx: &mut Context<'_>) {
    body::heal(ctx);
}

pub fn on_cure(ctx: &mut Context<'_>) {
    body::cure(ctx);
}
