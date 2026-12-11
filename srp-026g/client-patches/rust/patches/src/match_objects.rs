//! Patch 311: what a match's rules put in its project leaves it with the
//! match (client_patch.md section 3.135).
//!
//! When a match is ready, pvp_match_core's project step (0x2D5860) has each
//! of its project rules add objects to the project's server objects
//! (add_server_object 0x22B610): the respawn rule (0x317040) each of its
//! respawn points, the gather and vi_spawn rules of the battery modes
//! (0x313EA0) each victory-items container. simple_game_project::on_inserted
//! (0x2F8720) then inserts every server object. Nothing of the game takes
//! those entries out again, and the objects die with the rules at the
//! match's end.
//!
//! A project outlives its match while anything still holds a reference to
//! it, and the next match on its map then gets the same project: a game that
//! the match server lets go and that comes back a few seconds later does.
//! That project holds the old match's dead objects before the new match's,
//! and on_inserted goes through them: the crash of 2026-12-06 (revision 87,
//! Freeze Tag, a destroyed respawn point's null zones read at 0x2F4768); a
//! battery mode calls a freed container's vtable.
//!
//! Here, at the project step's entry, the count of server objects the
//! project has is kept with the match; at pvp_match_core::unload's entry
//! (0x2D57F0, while the match holds its project) of that match, the project
//! is cut back to it: whatever the match's rules added goes, the project's
//! own objects stay. Nothing a match computes changes.

#![forbid(unsafe_code)]

use crate::vostok::match_objects::{self, Added};
use crate::vostok::{Context, Flow, GameCell, NoExit};

/// The last match made ready that has not unloaded since.
static ADDED: GameCell<Option<Added>> = GameCell::new(None);

/// pvp_match_core's project step's entry (0x2D5860).
pub fn on_insert(ctx: &mut Context<'_>) -> Flow<NoExit> {
    ADDED.set(ctx.thread(), match_objects::before_rules(ctx));
    Flow::Continue
}

/// pvp_match_core::unload's entry (0x2D57F0).
pub fn on_unload(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(added) = ADDED.get(ctx.thread())
        && match_objects::withdraw(ctx, added)
    {
        ADDED.set(ctx.thread(), None);
    }
    Flow::Continue
}
