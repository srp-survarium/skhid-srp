//! Patch 510: sensors are Rust (docs/PLAN-RUST-ENGINE.md, part 2m): who is in an anomaly's zone or a base's, over a trap,
//! or where somebody would come back, who came and who left. What each does about it is its own (zones, traps, respawn).

#![forbid(unsafe_code)]

use crate::vostok::{Context, sensors};

/// One comes into the physics world with its level,
pub fn on_insert(ctx: &mut Context<'_>) {
    sensors::insert(ctx);
}

/// and leaves with it.
pub fn on_remove(ctx: &mut Context<'_>) {
    sensors::remove(ctx);
}
