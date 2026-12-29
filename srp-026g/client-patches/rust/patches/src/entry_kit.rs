//! Patch 424: a place that enters the match spawns in the kit it chose last
//! (docs/notes/client_patch.md).
//!
//! A place works its next kit out of its kit choices at each of its ticks, and it has none while it
//! is out of the match. A world holds the next kit of the places that are in. So a game that loaded
//! the match while a player was away had that place's lowest kit, the others the one chosen last,
//! and on the return each spawned its own: the game was out of step from that tick on.
//!
//! - The server gives a game that loads the last choice of every place that is out (a 0xF3, as any
//!   kit choice is relayed), so every game has it in the place's list.
//! - At the place's entry its next kit is read from that list, before the tick's spawn. The place's
//!   own tick comes too late for that: the respawn rule runs before it.
//!
//! In a game that was there all along the list gives the kit the place had already.

#![forbid(unsafe_code)]

use crate::vostok::{respawn, Context, Flow, NoExit};

/// A place entered the match (at a tick, in every game alike).
pub fn on_entered(ctx: &mut Context<'_>) -> Flow<NoExit> {
    respawn::take_chosen_kit(ctx);
    Flow::Continue
}
