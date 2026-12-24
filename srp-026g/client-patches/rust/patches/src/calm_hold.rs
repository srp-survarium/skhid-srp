//! Patch 608: where a calm man of a mission has his left hand (docs/notes/calm_walk.md).
//!
//! The game puts a man's left hand on the place that his weapon has for it, whatever his clip does
//! with his arms. The weapons' places are made for aiming: from the arms of a man who carries his
//! weapon low, that hand would hang on a wrist folded to the side. So a calm man has places of his
//! own ([`holds`]), one a kind of gun. A gun that has none, and one with a grip fitted for that hand,
//! is held as ever.
//!
//! The calm place stands in the weapon where the lobby's does, which no clip of a match asks for. The
//! hand is told to go there while he plays the calm clips and his weapon rests, and back when that is
//! over; the way takes the game's own 0.3 s. Nothing is kept here: a game keeps where a hand goes with
//! the states that it goes back to, and one that loads a sent world, which does not say it, has the
//! hand told in the man's next tick. The game fills the place itself from the weapon's model anew at
//! every load: it is written in every tick.
#![forbid(unsafe_code)]

mod holds;

use calm_walk::Plays;
use weapon_modules::DictId;

use crate::vostok::calm_hold::{Goes, LeftHand, Word, unheard};
use crate::vostok::calm_walk::Ticked;
use crate::vostok::{Context, Flow, NoExit, Thread};
use crate::{attachments, calm_clips, mission_rule};
use holds::Hold;

/// The calm hold of a gun, in a mission.
fn hold(thread: &Thread, gun: Option<DictId>) -> Option<&'static Hold> {
    let gun = gun.filter(|_| mission_rule::running(thread))?;
    Hold::of(gun)
}

/// A player's tick before his animations.
pub fn on_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some(mut hand) = LeftHand::at(ctx) else { return Flow::Continue };
    let Some(hold) = hold(thread, hand.gun()) else { return Flow::Continue };
    if hand.at_a_whole_tick() {
        hand.go(if rests_calmly(ctx) && !attachments::has_a_grip(thread, hand.weapon()) { Goes::Calm } else { Goes::Aiming });
    }
    if hand.is_calm() {
        hand.put(&hold.hand, &hold.fingers);
    }
    Flow::Continue
}

/// Whether he is a calm man who plays the calm clips, his weapon at rest.
fn rests_calmly(ctx: &Context<'_>) -> bool {
    let thread = ctx.thread();
    calm_clips::list(thread).and_then(|list| Ticked::at(ctx, list)).is_some_and(|ticked| {
        ticked.is_at_rest() && matches!(ticked.plays(), Plays::Calm(_)) && mission_rule::calm(thread, ticked.place())
    })
}

/// A clip says where a hand goes. The clip by which a man holds a weapon of the AK's kind says "the
/// aiming place" each time it begins again: a hand at its calm place does not hear that.
pub fn on_hand_word(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if Word::of_the_hand(ctx).is_some_and(|word| is_to_a_calm_hand(ctx.thread(), &word)) {
        unheard(ctx);
    }
    Flow::Continue
}

/// The same of its fingers.
pub fn on_fingers_word(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if Word::of_the_fingers(ctx).is_some_and(|word| is_to_a_calm_hand(ctx.thread(), &word)) {
        unheard(ctx);
    }
    Flow::Continue
}

fn is_to_a_calm_hand(thread: &Thread, word: &Word<'_>) -> bool {
    hold(thread, word.gun()).is_some_and(|hold| word.is_to_a_calm(&hold.hand))
}
