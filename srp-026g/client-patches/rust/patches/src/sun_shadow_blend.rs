//! Patch 341: the sun's shadow, one cascade into the next
//! (renderer-026g.md 4.6).
//!
//! The game draws the sun's shadow a cascade at a time, each pixel from the
//! one cascade whose volume holds it. Where two cascades meet, the map's
//! texel and the filter change at a line, and the line moves with the eye.
//! The sun_shadow programs of the pack sun-shadow read both cascades at a
//! cascade's rim: they need the next cascade's map, matrix and bias beside
//! its own, set here for each cascade's pass. The game's own programs name
//! none of them and draw as before.

#![forbid(unsafe_code)]

use crate::hud_options;
use crate::vostok::sun_shadow_mask;
use crate::vostok::{Context, Flow, NoExit};

/// `shadow_mask.constructed`: the next cascade's constant hosts.
pub fn on_constructed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    sun_shadow_mask::register_next_cascade(ctx);
    Flow::Continue
}

/// `shadow_mask.cascade_constants`: the optional contact strength for every
/// pass, including the last, and the next cascade where there is one.
pub fn on_cascade_constants(ctx: &mut Context<'_>) -> Flow<NoExit> {
    sun_shadow_mask::set_pass(ctx, hud_options::sun_contact(ctx.thread()));
    Flow::Continue
}
