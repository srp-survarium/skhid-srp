//! Patch 579: nobody is in a match that starts.
//!
//! `m_active_in_match_players_mask` (the shared statistics' +31C4h, the last
//! word of their tail in a world: snapshot_rules.md section 3.3) has a bit for
//! each place in the match. Only the Team Deathmatch rule writes it, the whole
//! word from its own mask at each entry and leave (0x3165BB, 0x31660E), and a
//! world's load (0x2F5C84). Neither the statistics' constructor (0x2F4B40) nor
//! their reset between matches (0x2F4C20) sets it, and the statistics live as
//! long as the game's network client. So a match began with what the memory
//! held, or with the last Team Deathmatch's players, and in the modes without
//! that rule kept it to its end: bytes of no meaning in every world, which the
//! end of the match read as players who were there (finish_match 0x2F4D3A).
//!
//! The handler's start_match now clears it. It runs once a match in each
//! game, before the game writes or loads a world: the world reaches the
//! statistics through the core's pointer to the handler, which start_match
//! itself sets (0x26D8E7). A world loaded later brings its own word, as
//! before: a late joiner, a resync and a rollback keep the match's.

#![forbid(unsafe_code)]

use crate::vostok::statistics::Starting;
use crate::vostok::{Context, Flow, NoExit};

/// base_game_statistics_handler::start_match, where the winner gets its 3.
pub fn on_match_start(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(starting) = Starting::at(ctx) {
        starting.nobody_in_match();
    }
    Flow::Continue
}
