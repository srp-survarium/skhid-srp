//! Patch 479: what skills, worn items, artefacts and drugs change of a player is Rust (docs/PLAN-RUST-ENGINE.md, part 2a):
//! the numbers of each kind are kept, ordered and summed here, and `crates/game-core` says what they do to a base value.
//! The artefact skills (patch 109) and a hunt's artefact (patch 171) add theirs in the same sum.

#![forbid(unsafe_code)]

use crate::vostok::{Context, modifiers};

pub fn on_apply(ctx: &mut Context<'_>) {
    modifiers::apply(ctx);
}

pub fn on_apply_together(ctx: &mut Context<'_>) {
    modifiers::apply_together(ctx);
}

pub fn on_has(ctx: &mut Context<'_>) {
    modifiers::has(ctx);
}

pub fn on_link(ctx: &mut Context<'_>) {
    modifiers::link(ctx);
}

pub fn on_unlink(ctx: &mut Context<'_>) {
    modifiers::unlink(ctx);
}
