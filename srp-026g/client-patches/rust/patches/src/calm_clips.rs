//! Patch 607: a mission's match has the clips of a calm man (docs/notes/client_patch.md).
//!
//! They are lists of their own, as every weapon and the battery have one, and no item names them: how he stands and
//! walks, the motions that he can be told to play, and what a fallen player plays, each of the three for a long gun and
//! for each family of pistols (`calm_hold::Clips`). A mission's world asks for them all in the one query for its rules
//! and players, so the match waits for them.
//! Their clips get their numbers with those of the rules, before any player's. A world names the clips
//! that its players play by these numbers, so every game of a mission has to have them alike: the one
//! that joins late and the one that plays a recording too, as both make their world in the same way. A
//! game in which a list does not load would take one clip for another. It leaves the match instead,
//! once its level is loaded; one that plays a recording has no match to leave, and stops. Any other
//! match asks for nothing.
#![forbid(unsafe_code)]

use core::ffi::CStr;

use calm_hold::{CLIP_LISTS, Clips};
use weapon_modules::DictId;

use crate::{calm_walk, mission_rule, unplayed_match};
use crate::vostok::calm_clips::{self as native, ClipList, Missing};
use crate::vostok::calm_walk::{Lists, Motions};
use crate::vostok::log::{Piece::Text, line};
use crate::vostok::{Context, Flow, Lock, NoExit, Thread};

const COUNT: usize = CLIP_LISTS.len() * CLIP_LISTS[0].len();

/// The lists of the match whose world was made last, by [`PATHS`]; none if that is no mission. They are kept as long
/// as that world's clips can be asked for.
static LISTS: Lock<Option<[ClipList; COUNT]>> = Lock::new(None);

/// The clips of a man of this match with `gun` in his hands; none if it is no mission.
pub fn lists(thread: &Thread, gun: Option<DictId>) -> Option<Lists<'_>> {
    every_kind(thread).map(|kinds| kinds[Clips::of(gun).index()])
}

/// The lists of each of [`Clips::ALL`], to know one of their clips by; none if it is no mission.
pub fn every_kind(thread: &Thread) -> Option<[Lists<'_>; Clips::ALL.len()]> {
    let slots = mission_rule::motion_clips(thread);
    LISTS.with(thread, |kept| {
        let kept = kept.as_ref()?;
        Some(core::array::from_fn(|kind| {
            let [calm, motions, downed] = core::array::from_fn(|at| kept[3 * kind + at].clips(thread));
            Lists { calm, motions: Motions { clips: motions, slots }, downed }
        }))
    })
}

/// The world's cook about to make room for what it asks for.
pub fn on_request_room(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if mission_rule::running(ctx.thread()) {
        native::make_room(ctx, COUNT);
    }
    Flow::Continue
}

/// The world's cook with everything of its own asked for: the room made is the lists'.
pub fn on_asked(ctx: &mut Context<'_>) -> Flow<NoExit> {
    native::ask(ctx, CLIP_LISTS.as_flattened());
    Flow::Continue
}

/// The world's parts have come, and its rules have registered their clips.
pub fn on_rules_registered(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let lists = match native::arrived(ctx) {
        Some(Ok(lists)) => Some(lists),
        Some(Err(Missing(at))) => {
            leave_the_match(ctx.thread(), CLIP_LISTS.as_flattened()[at]);
            None
        }
        None => None,
    };
    for list in lists.iter().flatten() {
        list.register(ctx);
    }
    LISTS.with(ctx.thread(), |kept| *kept = lists);
    calm_walk::forget_worn(ctx.thread());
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
