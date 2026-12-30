//! Patch 518: what every item does alike is Rust (docs/PLAN-RUST-ENGINE.md, part 2o): how it wears, how an ammo crate
//! fills it up, and what a world saves of it.

#![forbid(unsafe_code)]

use crate::vostok::{Context, item};

/// The world that one is in from now on.
pub fn on_joins(ctx: &mut Context<'_>) {
    item::joins(ctx);
}

/// It wears as it is used
pub fn on_wears_of_use(ctx: &mut Context<'_>) {
    item::wears_of_use(ctx);
}

/// and as its holder dies.
pub fn on_wears_of_death(ctx: &mut Context<'_>) {
    item::wears_of_death(ctx);
}

/// An ammo crate fills up a stack,
pub fn on_fill(ctx: &mut Context<'_>) {
    item::fill(ctx);
}

/// if it has anything for it.
pub fn on_lacks(ctx: &mut Context<'_>) {
    item::lacks(ctx);
}

/// What it is, for the hud.
pub fn on_describe(ctx: &mut Context<'_>) {
    item::describe(ctx);
}

/// A world saves it
pub fn on_saves(ctx: &mut Context<'_>) {
    item::saves(ctx);
}

/// and has it.
pub fn on_loads(ctx: &mut Context<'_>) {
    item::loads(ctx);
}
