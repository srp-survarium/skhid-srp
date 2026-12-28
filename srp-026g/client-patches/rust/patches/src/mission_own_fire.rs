//! Patch 621: a mission counts what each player's fire takes off the men of his own side (docs/notes/client_patch.md).
//! The game's own record of damage holds what enemies did and nothing of this. The sums are part of the mission's rule,
//! whose state is patch 600's part of the world (`mission_rule::State::hurt_own`). In any other match this patch does
//! nothing.
#![forbid(unsafe_code)]

use mission_rule::Place;

use crate::mission_rule::with_rule;
use crate::vostok::weapon_stats::OwnHit;
use crate::vostok::{Context, Flow, NoExit};

/// A hit that took health.
pub fn on_hit(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(hit) = OwnHit::at(ctx) else { return Flow::Continue };
    if let (Some(victim), Some(by)) = (Place::new(hit.victim), Place::new(hit.by)) {
        with_rule(ctx.thread(), |rule, tables| rule.hurt_own(tables, victim, by, hit.pain, hit.burst));
    }
    Flow::Continue
}
