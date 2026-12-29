//! Patch 562. Both passes of the clip cook use the same spline rules.

#![forbid(unsafe_code)]

use crate::vostok::{Context, clip_cook};

pub fn on_size(ctx: &mut Context<'_>) {
    clip_cook::measure(ctx);
}

pub fn on_pack(ctx: &mut Context<'_>) {
    clip_cook::pack(ctx);
}
