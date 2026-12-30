//! Patch 576: a scene of clips is made of its config, and ended, by the rules of `crates/animation`.

#![forbid(unsafe_code)]

use crate::vostok::{Context, animation_scene};

pub fn on_make(ctx: &mut Context<'_>) {
    animation_scene::make(ctx);
}

pub fn on_end(ctx: &mut Context<'_>) {
    animation_scene::end(ctx);
}
