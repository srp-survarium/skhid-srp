//! Patch 514: ammo crates are Rust (docs/PLAN-RUST-ENGINE.md, part 2m): whom one serves and how long it takes, by the user's
//! skills and pack. A player with a gun that they picked up is served as with their own (weapon_pickup).

#![forbid(unsafe_code)]

use crate::vostok::{AmmoCrateOnClientFillsExit, Context, Flow, ammo_crate};

/// Whether a player can use one,
pub fn on_can_use(ctx: &mut Context<'_>) {
    ammo_crate::can_use(ctx);
}

/// and what the game tells them.
pub fn on_use_info(ctx: &mut Context<'_>) {
    ammo_crate::use_info(ctx);
}

/// A tick at one.
pub fn on_use(ctx: &mut Context<'_>) {
    ammo_crate::update_use(ctx);
}

/// What they carry is filled up,
pub fn on_fills(ctx: &mut Context<'_>) {
    ammo_crate::fills(ctx);
}

/// which the game's own class tells them.
pub fn on_client_fills(ctx: &mut Context<'_>) -> Flow<AmmoCrateOnClientFillsExit> {
    ammo_crate::client_fills(ctx);
    Flow::Exit(AmmoCrateOnClientFillsExit::Filled)
}
