//! Patch 605: a bear trap that belongs to nobody (docs/notes/bear_traps.md, "Nobody's traps"). The
//! game has none like that: a trap is a pocket's, and the game asks its owner for many things without
//! a look whether there is one. Here is what it hears for a trap that has none: the hit has no cause
//! and its plain damage, it lets those pass whom the mission says, the catch counts for no one, a trap
//! that is disarmed is gone, and it has no mark. A trap with an owner is never touched.
#![forbid(unsafe_code)]

use crate::mission_traps;
use crate::vostok::nobodys_trap as native;
use crate::vostok::{
    Context, Flow, NoExit, NobodysTrapOnDefuseEndExit, NobodysTrapOnHitAmountExit, NobodysTrapOnHitCountedExit,
    NobodysTrapOnMarkExit, NobodysTrapOnSteppedOnExit, NobodysTrapOnVictimSideExit,
};

/// Somebody has stepped on a trap: the cause of the hit.
pub fn on_stepped_on(ctx: &mut Context<'_>) -> Flow<NobodysTrapOnSteppedOnExit> {
    match native::stepped_on(ctx) {
        true => Flow::Exit(NobodysTrapOnSteppedOnExit::Caused),
        false => Flow::Continue,
    }
}

/// It was a player: whether the trap lets their side pass.
pub fn on_victim_side(ctx: &mut Context<'_>) -> Flow<NobodysTrapOnVictimSideExit> {
    let Some(step) = native::Step::at(ctx) else { return Flow::Continue };
    Flow::Exit(match mission_traps::lets_pass(ctx.thread(), &step) {
        true => NobodysTrapOnVictimSideExit::Spared,
        false => NobodysTrapOnVictimSideExit::Caught,
    })
}

/// The damage of its hit.
pub fn on_hit_amount(ctx: &mut Context<'_>) -> Flow<NobodysTrapOnHitAmountExit> {
    let Some(amount) = native::plain_amount(ctx) else { return Flow::Continue };
    ctx.set_xmm_f32(0, amount);
    Flow::Exit(NobodysTrapOnHitAmountExit::Plain)
}

/// Whose catch it was.
pub fn on_hit_counted(ctx: &mut Context<'_>) -> Flow<NobodysTrapOnHitCountedExit> {
    match native::uncounted(ctx) {
        true => Flow::Exit(NobodysTrapOnHitCountedExit::Uncounted),
        false => Flow::Continue,
    }
}

/// Somebody has disarmed it: whether it goes off at that.
pub fn on_defuse_end(ctx: &mut Context<'_>) -> Flow<NobodysTrapOnDefuseEndExit> {
    match native::defused(ctx) {
        true => Flow::Exit(NobodysTrapOnDefuseEndExit::Defused),
        false => Flow::Continue,
    }
}

/// The player is near it: the mark over their own side's traps.
pub fn on_mark(ctx: &mut Context<'_>) -> Flow<NobodysTrapOnMarkExit> {
    match native::unmarked(ctx) {
        true => Flow::Exit(NobodysTrapOnMarkExit::Unmarked),
        false => Flow::Continue,
    }
}

/// Somebody was killed.
pub fn on_kill_event(ctx: &mut Context<'_>) -> Flow<NoExit> {
    native::mark_kill(ctx);
    Flow::Continue
}
