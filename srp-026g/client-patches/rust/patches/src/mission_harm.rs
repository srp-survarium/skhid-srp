//! Patch 613: nobody in a mission is hurt once its fight is over, or while its players are held for a short scene, and
//! the bodies that a scene protects are not hurt while it plays (docs/notes/client_patch.md). Who that is the rule says
//! (`mission_rule::State::spares`), whose state is patch 600's part of the world.
//!
//! All that takes a player's health passes one function of the game's. The hit ends there as one on a player whom
//! a spawn still protects: no health, no wound, no slowing, no death. In any other match this patch does nothing.
#![forbid(unsafe_code)]

use srp_validate::Place;

use crate::mission_rule::with_rule;
use crate::vostok::mission_harm::victim;
use crate::vostok::{Context, Flow, MissionHarmOnHitExit};

/// A hit on a living player, before anything of it is done.
pub fn on_hit(ctx: &mut Context<'_>) -> Flow<MissionHarmOnHitExit> {
    let place = victim(ctx).and_then(|player| Place::new(player.place()));
    let spared = place.and_then(|place| with_rule(ctx.thread(), |rule, _| rule.spares(place)));
    if spared == Some(true) { Flow::Exit(MissionHarmOnHitExit::Unhurt) } else { Flow::Continue }
}
