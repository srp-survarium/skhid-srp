//! Patch 607: a mission's match has the clips of a calm man (docs/notes/client_patch.md).
//!
//! They are lists of their own, as every weapon and the battery have one, and no item names them: how he stands and
//! walks, the motions that he can be told to play, and what a fallen player plays. A
//! mission's world asks for all three in the one query for its rules and players, so the match waits for them.
//! Their clips get their numbers with those of the rules, before any player's. A world names the clips
//! that its players play by these numbers, so every game of a mission has to have them alike: the one
//! that joins late and the one that plays a recording too, as both make their world in the same way. A
//! game in which a list does not load would take one clip for another. It leaves the match instead,
//! once its level is loaded; one that plays a recording has no match to leave, and stops. Any other
//! match asks for nothing.
#![forbid(unsafe_code)]

use core::ffi::CStr;

use crate::{mission_rule, unplayed_match};
use crate::vostok::calm_clips::{self as native, ClipList, Missing};
use crate::vostok::calm_walk::{Lists, Motions};
use crate::vostok::log::{Piece::Text, line};
use crate::vostok::{Context, Flow, Lock, NoExit, Thread};

/// How he stands and walks, his motions, and a fallen player's clips.
const PATHS: [&CStr; 3] = [
    c"gameplay/srp/calm_walk.user_animations",
    c"gameplay/srp/motions.user_animations",
    c"gameplay/srp/downed.user_animations",
];

/// The lists of the match whose world was made last, by [`PATHS`]; none if that is no mission. They are kept as long
/// as that world's clips can be asked for.
static LISTS: Lock<Option<[ClipList; 3]>> = Lock::new(None);

/// The clips of a calm man in this match; none if it is no mission.
pub fn lists(thread: &Thread) -> Option<Lists<'_>> {
    let slots = mission_rule::motion_clips(thread);
    LISTS.with(thread, |kept| {
        let [calm, motions, downed] = kept.as_ref()?;
        Some(Lists {
            calm: calm.clips(thread),
            motions: Motions { clips: motions.clips(thread), slots },
            downed: downed.clips(thread),
        })
    })
}

/// The world's cook about to make room for what it asks for.
pub fn on_request_room(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if mission_rule::running(ctx.thread()) {
        native::make_room(ctx, PATHS.len());
    }
    Flow::Continue
}

/// The world's cook with everything of its own asked for: the room made is the lists'.
pub fn on_asked(ctx: &mut Context<'_>) -> Flow<NoExit> {
    native::ask(ctx, &PATHS);
    Flow::Continue
}

/// The world's parts have come, and its rules have registered their clips.
pub fn on_rules_registered(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let lists = match native::arrived(ctx) {
        Some(Ok(lists)) => Some(lists),
        Some(Err(Missing(at))) => {
            leave_the_match(ctx.thread(), PATHS[at]);
            None
        }
        None => None,
    };
    for list in lists.iter().flatten() {
        list.register(ctx);
    }
    LISTS.with(ctx.thread(), |kept| *kept = lists);
    Flow::Continue
}

/// A mission's match of which a list did not load is not played.
fn leave_the_match(thread: &Thread, path: &CStr) {
    let path = path.to_str().unwrap_or_default();
    line(&[Text("calm clips: this game's files have not "), Text(path), Text(", or not a clip that it names: the match is given up")]);
    if !unplayed_match::give_up(thread) {
        panic!("a mission's recording without the clips of its calm men");
    }
}
