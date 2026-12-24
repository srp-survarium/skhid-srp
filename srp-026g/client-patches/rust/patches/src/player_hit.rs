//! Patch 491: a hit on a player is Rust from `base_player::hit` on (docs/PLAN-RUST-ENGINE.md, part 2g): what is taken off it on
//! its way to a part of the body, what it does there, and what follows for its victim.

#![forbid(unsafe_code)]

use crate::vostok::{Context, body::hit};

pub fn on_bone(ctx: &mut Context<'_>) {
    hit::on_bone(ctx);
}

pub fn on_part(ctx: &mut Context<'_>) {
    hit::on_part(ctx);
}

pub fn on_infection(ctx: &mut Context<'_>) {
    hit::on_infection(ctx);
}

pub fn on_pain(ctx: &mut Context<'_>) {
    hit::on_pain(ctx);
}
