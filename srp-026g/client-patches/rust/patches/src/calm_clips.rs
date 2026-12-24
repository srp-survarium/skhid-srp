//! Patch 607: a mission's match has the clips of a calm man (docs/notes/client_patch.md).
//!
//! They are a list of their own, as every weapon and the battery have one, and no item names it. A
//! mission's world asks for it in the one query for its rules and players, so the match waits for it.
//! Its clips get their numbers with those of the rules, before any player's. A world names the clips
//! that its players play by these numbers, so every game of a mission has to have them alike: the one
//! that joins late and the one that plays a recording too, as both make their world in the same way. A
//! game in which the list does not load would take one clip for another. It leaves the match instead,
//! once its level is loaded; one that plays a recording has no match to leave, and stops. Any other
//! match asks for nothing.
#![forbid(unsafe_code)]

use core::ffi::CStr;

use crate::{mission_rule, unplayed_match};
use crate::vostok::calm_clips::{self as native, ClipList, Missing};
use crate::vostok::calm_walk::List;
use crate::vostok::log::{Piece::Text, line};
use crate::vostok::{Context, Flow, Lock, NoExit, Thread};

const PATH: &CStr = c"gameplay/srp/calm_walk.user_animations";

/// The list of the match whose world was made last; none if that is no mission. It is kept as long as
/// that world's clips can be asked for.
static LIST: Lock<Option<ClipList>> = Lock::new(None);

/// The clips of a calm man in this match; none if it is no mission.
pub fn list(thread: &Thread) -> Option<List<'_>> {
    LIST.with(thread, |kept| Some(kept.as_ref()?.clips(thread)))
}

/// The world's cook about to make room for what it asks for.
pub fn on_request_room(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if mission_rule::running(ctx.thread()) {
        native::make_room(ctx);
    }
    Flow::Continue
}

/// The world's cook with everything of its own asked for: the room made is the list's.
pub fn on_asked(ctx: &mut Context<'_>) -> Flow<NoExit> {
    native::ask(ctx, PATH);
    Flow::Continue
}

/// The world's parts have come, and its rules have registered their clips.
pub fn on_rules_registered(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let list = match native::arrived(ctx) {
        Some(Ok(list)) => Some(list),
        Some(Err(Missing)) => {
            leave_the_match(ctx.thread());
            None
        }
        None => None,
    };
    if let Some(list) = &list {
        list.register(ctx);
    }
    LIST.with(ctx.thread(), |kept| *kept = list);
    Flow::Continue
}

/// A mission's match whose list did not load is not played.
fn leave_the_match(thread: &Thread) {
    let path = PATH.to_str().unwrap_or_default();
    line(&[Text("calm clips: this game's files have not "), Text(path), Text(", or not a clip that it names: the match is given up")]);
    if !unplayed_match::give_up(thread) {
        panic!("a mission's recording without the clips of its calm men");
    }
}
