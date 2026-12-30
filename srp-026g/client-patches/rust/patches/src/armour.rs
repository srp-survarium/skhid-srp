//! Patch 492: what a worn piece of armour does to its wearer's body is Rust (docs/PLAN-RUST-ENGINE.md, part 2g). The item itself
//! is still made, saved and loaded by the game.

#![forbid(unsafe_code)]

use crate::vostok::{Context, body::armour};

pub fn on_assigned(ctx: &mut Context<'_>) {
    armour::assigned(ctx);
}

pub fn on_linked(ctx: &mut Context<'_>) {
    armour::linked(ctx);
}

pub fn on_hit(ctx: &mut Context<'_>) {
    armour::hit(ctx);
}
