//! Patch 293: the one count of world loads that the homes of side state read
//! (`vostok::side`, docs/notes/side-state.md). Its hook is the first of
//! game_world_core::deserialize's entry chain, so every handler after it, and every load hook
//! the load reaches, sees the new load's generation.
#![forbid(unsafe_code)]

use crate::vostok::{side, Context, Flow, NoExit};

/// `sync.world_load` (0x2D2770's entry), before every other handler of the site.
pub fn on_world_load(ctx: &mut Context<'_>) -> Flow<NoExit> {
    side::world_load_began(ctx);
    Flow::Continue
}
