//! The engine's own task paths (vostok::tasks): work the stock game hands to
//! its task threads when a console bool of its own is set.

use super::hook::Thread;
use crate::raw;

/// game_world::tick's draw of the places as tasks, a place each, joined
/// before the tick goes on: `mt_player_draw on`, as the console sets it
/// (0x1F7C6C).
pub fn draw_places_as_tasks(_: &Thread) {
    // SAFETY: a byte of the image's .data the game's thread reads once a
    // frame (game_world::tick), written whole on that thread at
    // on_configs_loaded, before any world.
    unsafe { *raw::image::task_switches().mt_player_draw() = 1 };
}
