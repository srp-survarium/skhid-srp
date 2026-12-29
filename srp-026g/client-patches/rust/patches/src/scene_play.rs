//! Patch 577: what a target of a scene plays, as an expression for the player, by the rules of `crates/animation`.

#![forbid(unsafe_code)]

use crate::vostok::{Context, animation_scene};

pub fn on_say(ctx: &mut Context<'_>) {
    animation_scene::say(ctx);
}
