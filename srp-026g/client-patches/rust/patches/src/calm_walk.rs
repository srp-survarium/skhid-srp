//! Patch 606: how a calm man of a mission stands and walks (docs/notes/calm_walk.md).
//!
//! The mission's rule says who is calm. While he stands or walks forward with his sights down, the
//! game's own pick of his clips takes them from the calm list instead of his weapon's: he stands,
//! sets off, walks, stops (the crate calm-walk says which). With his sights up, firing, crouched,
//! sprinting or going another way he moves as any man.
//!
//! What he plays now is read from his own tree of clips, which is part of the world, so nothing is
//! kept here. The game picks again only when something of the man changes; a clip of a moment that
//! comes to its end, and the rule's word, are such a change too.
#![forbid(unsafe_code)]

use calm_walk::{Clip, next, outdated};

use crate::vostok::calm_walk::{Picked, Request, Ticked};
use crate::vostok::{Context, Flow, NoExit};
use crate::{calm_clips, mission_rule};

/// The picked clips of a man who stands.
pub fn on_stand_clips(ctx: &mut Context<'_>) -> Flow<NoExit> {
    picked(Picked::standing(ctx));
    Flow::Continue
}

/// The picked clips of a man who walks.
pub fn on_run_clips(ctx: &mut Context<'_>) -> Flow<NoExit> {
    picked(Picked::walking(ctx));
    Flow::Continue
}

fn picked(picked: Option<Picked<'_>>) {
    let Some(picked) = picked else { return };
    let thread = picked.thread();
    if !mission_rule::calm(thread, picked.place()) {
        return;
    }
    if let Some(list) = calm_clips::list(thread) {
        let clip = next(picked.doing(), picked.plays(list));
        picked.take(list, clip);
    }
}

/// A standing man's request: the stop, and the walk that goes on to it, play as walking clips though
/// his keys are up.
pub fn on_stand_request(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(request) = calm_clips::list(ctx.thread()).and_then(|list| Request::standing(ctx, list))
        && matches!(request.clip(), Clip::Stop | Clip::Walk)
    {
        request.play_as_a_walk();
    }
    Flow::Continue
}

/// A walking man's request: the start begins with its first step. (The game begins its forward clips
/// with their second.)
pub fn on_run_request(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(request) = calm_clips::list(ctx.thread()).and_then(|list| Request::walking(ctx, list))
        && request.clip() == Clip::Start
    {
        request.begin_with_the_first_step();
    }
    Flow::Continue
}

/// A player's tick before his animations.
pub fn on_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some(list) = calm_clips::list(thread) else { return Flow::Continue };
    if let Some(ticked) = Ticked::at(ctx, list)
        && outdated(mission_rule::calm(thread, ticked.place()), ticked.doing(), ticked.plays())
    {
        ticked.pick_again();
    }
    Flow::Continue
}
