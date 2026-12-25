//! The body of a fallen player of a mission and of his helper (patch 609's hooks; docs/notes/client_patch.md).
//!
//! The rule says which clip he plays and since when (`Stance::clip`). The game's own pick of a standing man's
//! clips takes it from the fallen player's list, as it takes a calm man's from his (calm_walk.rs): what he
//! plays is then in his tree, which is part of the world, so nothing is kept here. The clip moves his body.
//! Both his hands go where the clip has them until he has his gun again, and one who gets up takes the game's
//! own stand at once: that stand faces the way the clip left him, which no fade between the two would show.
#![forbid(unsafe_code)]

use ::mission_rule::{SquadClip, Place};
use calm_walk::GIVES_WAY_MS;

use crate::vostok::calm_hold::{Hands, Word, fingers_stay_free, hand_stays_free};
use crate::vostok::downed::{Body, StandPick, StandRequest};
use crate::vostok::types::GameTime;
use crate::vostok::{Context, Flow, NoExit, Thread};
use crate::{calm_clips, mission_rule};

/// The clip that the rule has the player at `place` play at `time`, and since when.
fn clip(thread: &Thread, place: Place, time: GameTime) -> Option<(SquadClip, u32)> {
    mission_rule::with_rule(thread, |rule, _| rule.clip(place, time.0))?
}

/// The same as it is picked: a clip gives way to the next before it is over.
fn next_clip(thread: &Thread, place: Place, time: GameTime) -> Option<SquadClip> {
    clip(thread, place, GameTime(time.0.wrapping_add(GIVES_WAY_MS))).map(|(clip, _)| clip)
}

/// Whether his hands are where his clip has them at `time`. The clips that end on his feet have the gun in his hands
/// by then, held still while the next one comes in: in that time the hands go back onto it.
fn frees_hands(thread: &Thread, place: Place, time: GameTime) -> bool {
    match clip(thread, place, time) {
        Some((SquadClip::Fall | SquadClip::Lie | SquadClip::Helped | SquadClip::Kneel, _)) => true,
        Some((rise @ (SquadClip::Pulled | SquadClip::Alone | SquadClip::Pull), since)) => {
            time.0.saturating_sub(since) + GIVES_WAY_MS < rise.ms()
        }
        None => false,
    }
}

/// The picked clips of a man who stands.
pub fn on_stand_clips(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if let Some(pick) = StandPick::at(ctx)
        && let Some(lists) = calm_clips::lists(thread, pick.gun())
        && let Some(clip) = next_clip(thread, pick.place(), pick.time())
    {
        pick.take(lists.downed, clip);
    }
    Flow::Continue
}

/// How far into `clip` it is to begin, in seconds: a getting up alone that takes over from a pull is part gone, every
/// other clip begins at its start.
fn begun(thread: &Thread, (place, time): (Place, GameTime), clip: SquadClip) -> f32 {
    match self::clip(thread, place, time) {
        Some((SquadClip::Alone, since)) if clip == SquadClip::Alone => time.0.saturating_sub(since) as f32 / 1000.0,
        _ => 0.0,
    }
}

/// A standing man's request: a fallen player's clip moves him; the stand that follows the clip that got him up is
/// taken at once.
pub fn on_stand_request(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if let Some(request) = StandRequest::at(ctx)
        && let Some(lists) = calm_clips::lists(thread, request.gun())
    {
        if let Some(clip) = request.of(lists.downed) {
            request.play_from_and_move(begun(thread, request.picker(), clip));
        } else if request.follows_a_rise(lists.downed) {
            request.cut();
        }
    }
    Flow::Continue
}

/// A player's tick before his animations: his clips are picked again when the rule's word is another than his
/// tree's, and his hands leave the gun or go back to it.
pub fn on_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some(body) = Body::at(ctx) else { return Flow::Continue };
    let Some(lists) = calm_clips::lists(thread, body.gun()) else { return Flow::Continue };
    if next_clip(thread, body.place(), body.time()) != body.plays(lists.downed) {
        body.pick_again();
    }
    // Also in the tick in which the rule takes his clip away, or his hands would stay where it had them.
    let by_clip = clip(thread, body.place(), body.time()).is_some() || body.plays(lists.downed).is_some();
    if by_clip && let Some(hands) = Hands::at(ctx) {
        if frees_hands(thread, body.place(), body.time()) {
            hands.both_go_free();
        } else {
            hands.both_go_back();
        }
    }
    Flow::Continue
}

/// Whether the word is said to a hand that is free by a fallen player's clip.
fn stays_free(thread: &Thread, word: Option<Word<'_>>) -> bool {
    word.and_then(|word| word.holder()).is_some_and(|(place, time)| frees_hands(thread, place, time))
}

/// A clip says where a hand goes: not one of a man whose clip has both.
pub fn on_hand_word(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if stays_free(ctx.thread(), Word::of_the_hand(ctx)) {
        hand_stays_free(ctx);
    }
    Flow::Continue
}

/// The same of a hand's fingers.
pub fn on_fingers_word(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if stays_free(ctx.thread(), Word::of_the_fingers(ctx)) {
        fingers_stay_free(ctx);
    }
    Flow::Continue
}
