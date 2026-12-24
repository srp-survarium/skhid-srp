//! Patch 481: a gun's spread is Rust (docs/PLAN-RUST-ENGINE.md, part 2b): what its shooter's stance, steps, wounds and shots
//! do to it, and where in it each shot and each pellet goes.

#![forbid(unsafe_code)]

use crate::vostok::{Context, spread};

pub fn on_base(ctx: &mut Context<'_>) {
    spread::base(ctx);
}
