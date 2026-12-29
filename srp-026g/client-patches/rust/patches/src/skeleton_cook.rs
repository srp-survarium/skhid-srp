//! Patch 573: a skeleton is made of its config by the rules of `crates/animation`.

#![forbid(unsafe_code)]

use crate::vostok::{Context, animation_resources};

pub fn on_make(ctx: &mut Context<'_>) {
    animation_resources::make_skeleton(ctx);
}
