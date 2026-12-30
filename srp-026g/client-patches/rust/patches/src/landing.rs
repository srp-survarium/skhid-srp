//! Patch 487: what a fall does to who lands is Rust (docs/PLAN-RUST-ENGINE.md, part 2k).

#![forbid(unsafe_code)]

use crate::vostok::{Context, landing};

pub fn on_landing(ctx: &mut Context<'_>) {
    landing::lands(ctx);
}
