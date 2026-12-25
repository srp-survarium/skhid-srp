//! Patch 613: nobody in a mission is hurt once its fight is over, or while its players are held for a short scene
//! (docs/notes/client_patch.md). When that is the rule says (`mission_rule::State::harmless`), whose state is patch
//! 600's part of the world.
//!
//! All that takes a player's health passes one function of the game's. The hit ends there as one on a player whom
//! a spawn still protects: no health, no wound, no slowing, no death. In any other match this patch does nothing.
#![forbid(unsafe_code)]

use crate::mission_rule::with_rule;
use crate::vostok::{Context, Flow, MissionHarmOnHitExit};

/// A hit on a living player, before anything of it is done.
pub fn on_hit(ctx: &mut Context<'_>) -> Flow<MissionHarmOnHitExit> {
    let harmless = with_rule(ctx.thread(), |rule, _| rule.harmless());
    if harmless == Some(true) { Flow::Exit(MissionHarmOnHitExit::Unhurt) } else { Flow::Continue }
}
