//! Patch 565: the intervals a clip is cut into (docs/PLAN-RUST-ENGINE.md, part A5), by the rules of `crates/animation`.

#![forbid(unsafe_code)]

use crate::vostok::Context;
use crate::vostok::clip_intervals;

pub fn on_count(ctx: &mut Context<'_>) {
    clip_intervals::count(ctx);
}

pub fn on_make(ctx: &mut Context<'_>) {
    clip_intervals::make(ctx);
}

pub fn on_of_pair(ctx: &mut Context<'_>) {
    clip_intervals::of_pair(ctx);
}

pub fn on_of_world(ctx: &mut Context<'_>) {
    clip_intervals::of_world(ctx);
}
