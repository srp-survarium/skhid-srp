//! Patch 562: a clip from its file to what the pose reads, by the rules of `crates/animation`.

#![forbid(unsafe_code)]

use crate::vostok::{Context, animation_resources};

pub fn on_loaded(ctx: &mut Context<'_>) {
    animation_resources::clip_file_loaded(ctx);
}

pub fn on_named(ctx: &mut Context<'_>) {
    animation_resources::clip_file_named(ctx);
}

pub fn on_measure(ctx: &mut Context<'_>) {
    animation_resources::measure_clip(ctx);
}

pub fn on_make(ctx: &mut Context<'_>) {
    animation_resources::cook_clip(ctx);
}
