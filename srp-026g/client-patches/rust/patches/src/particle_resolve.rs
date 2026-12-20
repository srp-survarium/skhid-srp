//! Patch 430. Resolve lit effects before intervening unlit emitters (#4327).
//! The two unlit lists are temporary. Keep the visibility list and
//! the later distortion pass intact.

#![forbid(unsafe_code)]

use crate::vostok::{Context, Flow, NoExit, particle_draw};

pub fn on_partition(ctx: &mut Context<'_>) -> Flow<NoExit> {
    particle_draw::resolve_before_mixed(ctx);
    Flow::Continue
}
