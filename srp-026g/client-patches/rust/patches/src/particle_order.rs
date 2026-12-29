//! Patch 429. Draw unlit particle emitters in visibility order (#4326).
//! The two unlit lists are temporary. Keep the visibility list and
//! the later distortion pass intact.

#![forbid(unsafe_code)]

use crate::vostok::{Context, Flow, NoExit, particle_draw};

pub fn on_partition(ctx: &mut Context<'_>) -> Flow<NoExit> {
    particle_draw::back_to_front(ctx);
    Flow::Continue
}
