//! Patch 311: a match's respawn points leave its project with it
//! (client_patch.md section 3.135).
//!
//! When a match is ready, its respawn rule adds each of its points to the
//! project's server objects (the rule's project step 0x317040,
//! add_server_object 0x22B610), and simple_game_project::on_inserted
//! (0x2F8720) then inserts every server object: a respawn point's insert
//! (0x2F4760) reads its zones (+28h, +2Ch). Nothing of the game takes the
//! points out again: they live inline in the rule, which the match's end
//! destroys (respawn_point_core's destructor 0x2F4500 frees the zones and
//! clears the two pointers), and the project keeps the entries.
//!
//! A project outlives its match while anything still holds a reference to
//! it, and the next match on its map then gets the same project: a game
//! that the match server lets go and that comes back a few seconds later
//! (a late joiner's place not installed in 15 s) does. That project holds
//! the old match's points and the new one's, and on_inserted reads the
//! first old point's null zones: the crash of 2026-12-06 (revision 87,
//! Freeze Tag, read of 4 at 0x2F4768).
//!
//! Here, at pvp_match_core::unload's entry (0x2D57F0, the world's unload,
//! while the rules are alive), the match's respawn points are taken out of
//! the project's server objects, the others kept in their order: what the
//! rule added at the match's start goes at its end. Nothing a match
//! computes changes.

#![forbid(unsafe_code)]

use crate::vostok::respawn_points;
use crate::vostok::{Context, Flow, NoExit};

/// pvp_match_core::unload's entry (0x2D57F0).
pub fn on_unload(ctx: &mut Context<'_>) -> Flow<NoExit> {
    respawn_points::withdraw(ctx);
    Flow::Continue
}
