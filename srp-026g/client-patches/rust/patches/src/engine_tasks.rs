//! Patch 241: the stock game's own parallel player draw on (client_patch.md
//! section 3.119).
//!
//! The exe can draw the places of a match on its task threads, a task a place
//! (game_world::tick, the console bool `mt_player_draw`, off in the image):
//! player::mt_draw, the animation's bones of each place and its render
//! commands, which the game's thread does in turn otherwise. Each task writes
//! only its own place's data and the tick joins them before it goes on, so the
//! frame is the same; only the threads that compute it change. Turned on in
//! on_configs_loaded after startup.cfg, which names it off, and before
//! user.cfg, so `mt_player_draw off` in the console still turns it off.

#![forbid(unsafe_code)]

use crate::vostok::tasks;
use crate::vostok::{Context, Flow, NoExit};

/// on_configs_loaded after startup.cfg: the player draw's tasks on.
pub fn on_configs(ctx: &mut Context<'_>) -> Flow<NoExit> {
    tasks::draw_places_as_tasks(ctx.thread());
    Flow::Continue
}
