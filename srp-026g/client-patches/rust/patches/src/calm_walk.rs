//! Patch 606: how a calm man of a mission stands and walks (docs/notes/calm_walk.md).
//!
//! The mission's rule says who is calm. While he stands or walks forward with his sights down, the
//! game's own pick of his clips takes them from the calm list instead of his weapon's: he stands,
//! sets off, walks, stops, or jogs if the rule says so (the crate calm-walk says which). Where he would stand
//! he plays the motion that the rule has him play, from the list of motions. Crouched in place he plays a
//! motion for a crouched man the same way. With his sights up, firing, sprinting or going another way he
//! moves as any man.
//!
//! What he plays now is read from his own tree of clips, which is part of the world, so nothing is
//! kept here. The game picks again only when something of the man changes; a clip of a moment that
//! comes to its end, and the rule's word, are such a change too.
#![forbid(unsafe_code)]

use calm_walk::{Clip, Doing, GIVES_WAY_MS, next, outdated};
use ::mission_rule::{ClipSlot, Place, Playing};

use crate::vostok::calm_walk::{Picked, Request, Ticked};
use crate::vostok::types::GameTime;
use crate::vostok::{Context, Flow, NoExit, Thread};
use crate::{calm_clips, mission_rule};

/// The picked clips of a man who stands.
pub fn on_stand_clips(ctx: &mut Context<'_>) -> Flow<NoExit> {
    picked(Picked::standing(ctx));
    Flow::Continue
}

/// The picked clips of a man who crouches in place.
pub fn on_crouch_clips(ctx: &mut Context<'_>) -> Flow<NoExit> {
    picked(Picked::crouching(ctx));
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
    let pace = mission_rule::calm(thread, picked.place());
    if pace.is_none() {
        return;
    }
    if let Some(lists) = calm_clips::lists(thread) {
        let motion = motion(thread, picked.place(), picked.time(), picked.doing());
        let doing = picked.doing().at(pace);
        if let Some(pick) = next(doing, picked.plays(doing, lists, motion), motion) {
            picked.take(lists, pick);
        }
    }
}

/// What a man at `place` is to play of his motion at the tick `now`, whatever he does meanwhile: a clip that ends
/// gives way before it is over. The left hand's place is that of `now`.
pub(crate) fn motion_in_time(thread: &Thread, place: Place, now: GameTime) -> Option<Playing> {
    mission_rule::motion(thread, place, now, GIVES_WAY_MS)
}

/// The clip of the motion that a man who does `doing` is to play.
fn motion(thread: &Thread, place: Place, now: GameTime, doing: Doing) -> Option<ClipSlot> {
    motion_in_time(thread, place, now).filter(|motion| motion.during == doing.during()).map(|motion| motion.clip)
}

/// A standing man's request: the stop, and the walk that goes on to it, play as walking clips though
/// his keys are up.
pub fn on_stand_request(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(request) = calm_clips::lists(ctx.thread()).and_then(|lists| Request::standing(ctx, lists.calm))
        && matches!(request.clip(), Clip::Stop | Clip::Walk)
    {
        request.play_as_a_walk();
    }
    Flow::Continue
}

/// A walking man's request: the start begins with its first step. (The game begins its forward clips
/// with their second.)
pub fn on_run_request(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(request) = calm_clips::lists(ctx.thread()).and_then(|lists| Request::walking(ctx, lists.calm))
        && request.clip() == Clip::Start
    {
        request.begin_with_the_first_step();
    }
    Flow::Continue
}

/// A player's tick before his animations.
pub fn on_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some(lists) = calm_clips::lists(thread) else { return Flow::Continue };
    if let Some(ticked) = Ticked::at(ctx) {
        let (pace, motion) = (mission_rule::calm(thread, ticked.place()), motion(thread, ticked.place(), ticked.time(), ticked.doing()));
        let doing = ticked.doing().at(pace);
        if outdated(pace.is_some(), doing, ticked.plays(doing, lists, motion), motion) {
            ticked.pick_again();
        }
    }
    Flow::Continue
}
