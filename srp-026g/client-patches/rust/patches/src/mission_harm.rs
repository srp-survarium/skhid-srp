//! Patch 613: nobody in a mission is hurt once its fight is over (docs/notes/client_patch.md). When that is the
//! rule says (`mission_rule::State::fight_over`), whose state is patch 600's part of the world.
//!
//! All that takes a player's health passes one function of the game's. The hit ends there as one on a player whom
//! a spawn still protects: no health, no wound, no slowing, no death. In any other match this patch does nothing.
#![forbid(unsafe_code)]

use crate::mission_rule::with_rule;
use crate::vostok::{Context, Flow, MissionHarmOnHitExit};

/// A hit on a living player, before anything of it is done.
pub fn on_hit(ctx: &mut Context<'_>) -> Flow<MissionHarmOnHitExit> {
    let over = with_rule(ctx.thread(), |rule, _| rule.fight_over());
    if over == Some(true) { Flow::Exit(MissionHarmOnHitExit::Unhurt) } else { Flow::Continue }
}
