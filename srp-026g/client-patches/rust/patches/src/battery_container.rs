//! Patch 516: a team's container of batteries is Rust (docs/PLAN-RUST-ENGINE.md, part 2n): whom it takes one from and whom it
//! gives one.

#![forbid(unsafe_code)]

use crate::vostok::{Context, battery_container};

/// Whether a player who looks at it can use it,
pub fn on_can_use(ctx: &mut Context<'_>) {
    battery_container::can_use(ctx);
}

/// what they read,
pub fn on_use_info(ctx: &mut Context<'_>) {
    battery_container::use_info(ctx);
}

/// how they begin
pub fn on_use_begins(ctx: &mut Context<'_>) {
    battery_container::use_begins(ctx);
}

/// and go on.
pub fn on_use_goes_on(ctx: &mut Context<'_>) {
    battery_container::use_goes_on(ctx);
}

/// One of theirs is the last of its list.
pub fn on_put(ctx: &mut Context<'_>) {
    battery_container::put(ctx);
}
