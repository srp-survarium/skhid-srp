//! Patch 426. Where the G-buffer leaves the sky untouched, OLTA
//! should see opaque alpha. Clear whatever the last frame left behind.

#![forbid(unsafe_code)]

use crate::vostok::{render_stage, Context, Flow, NoExit};

pub fn on_clear(ctx: &mut Context<'_>) -> Flow<NoExit> {
    render_stage::clear_albedo(ctx);
    Flow::Continue
}
