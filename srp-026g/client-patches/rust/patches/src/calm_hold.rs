//! Patch 608: how a calm man of a mission holds his weapon (docs/notes/calm_walk.md).
//!
//! The game puts a man's left hand on the place that his weapon has for it, whatever his clip does
//! with his arms. The weapons' places are made for aiming: from the arms of a man who carries his
//! weapon low, that hand would hang on a wrist folded to the side. So a calm man has places of his
//! own ([`calm_hold`]), one a kind of gun. A gun that has none, and one with a grip fitted for that hand,
//! is held as ever.
//!
//! The game leaves the left elbow in the plane where his clip has it. The clips are made with one gun; on
//! another the forearm would go through his clothes. So a row turns the elbow too, after the game has put
//! the hand there: about the line from shoulder to hand, which moves neither.
//!
//! Under a motion that has his left hand off the weapon it goes where the clip has it, whatever gun he holds, and
//! from there back to its place on the gun.
//!
//! His right forefinger lies on the side of the gun, out of the trigger guard: a row has it too.
//!
//! The calm place stands in the weapon where the lobby's does, which no clip of a match asks for. The
//! hand is told to go there while he plays the calm clips and his weapon rests, and back when that is
//! over; the way takes the game's own 0.3 s. Nothing is kept here: a game keeps where a hand goes with
//! the states that it goes back to, and one that loads a sent world, which does not say it, has the
//! hand told in the man's next tick. The game fills the place itself from the weapon's model anew at
//! every load: it is written in every tick.
#![forbid(unsafe_code)]

pub(crate) mod arm;

use calm_hold::Hold;
use calm_walk::Plays;
use ::mission_rule::LeftHand;
use weapon_modules::DictId;

use crate::vostok::calm_hold::{Goes, Hands, LeftArm, PlacedHand, Word, fingers_stay, hand_stays};
use crate::vostok::calm_walk::{Ticked, has_a_motion};
use crate::vostok::{Context, Flow, NoExit, Thread};
use crate::calm_walk::{act_in_time, motion_in_time};
use crate::{attachments, calm_clips, mission_hands, mission_rule};

/// The calm hold of a gun, in a mission.
fn hold(thread: &Thread, gun: Option<DictId>) -> Option<&'static Hold> {
    let gun = gun.filter(|_| mission_rule::running(thread))?;
    Hold::of(gun)
}

/// A player's tick before his animations.
pub fn on_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some(mut hands) = Hands::at(ctx) else { return Flow::Continue };
    if !mission_rule::running(thread) {
        return Flow::Continue;
    }
    let hold = hold(thread, hands.gun());
    if hands.at_a_whole_tick() {
        // a man whose gun is put away, or one at what has it out of the picture and plays it
        let free = hands.holder().is_some_and(|(place, now)| {
            mission_rule::stowed(thread, place) || mission_hands::hands_are_free(thread, place, now) && leaves_a_motion(ctx)
        });
        let rests = if free { None } else { rests_calmly(ctx) };
        // Only we let a right hand go.
        let were_free = hands.right_is_free();
        if free {
            hands.left_goes(Goes::Free);
            hands.right_goes(Goes::Free);
        } else {
            hands.right_goes(Goes::Aiming);
        }
        match rests {
            Some(LeftHand::Free) => hands.left_goes(Goes::Free),
            Some(LeftHand::OnTheWeapon) if hold.is_some() && !attachments::has_a_grip(thread, hands.weapon()) => {
                hands.left_goes(Goes::Calm);
            }
            Some(LeftHand::OnTheWeapon) | None => {
                if !free {
                    hands.left_goes_back(|| were_free || leaves_a_motion(ctx));
                }
            }
        }
        if hold.is_some() && !free {
            hands.right_fingers_go(if rests.is_some() { Goes::Calm } else { Goes::Aiming });
        }
    }
    let Some(hold) = hold else { return Flow::Continue };
    if hands.right_fingers_are_calm() {
        hands.put_forefinger(&hold.forefinger());
    }
    if hands.left_is_calm() {
        hands.put_left(&hold.hand(), &hold.fingers());
    }
    Flow::Continue
}

/// Both his hands are on his weapon, in the pose that is drawn.
pub fn on_hands_placed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some(hand) = PlacedHand::at(ctx) else { return Flow::Continue };
    let Some(hold) = hold(thread, hand.gun()).filter(|hold| hold.elbow != 0.0) else { return Flow::Continue };
    let share = hand.calm_share();
    if share > 0.0
        && let Some(mut arm) = LeftArm::at(ctx)
        && let Some(turned) = arm.pose().elbow_turned(share * hold.elbow.to_radians())
    {
        arm.put(&turned);
    }
    Flow::Continue
}

/// Whether he plays a motion's clip, or his body is still on its way out of one.
fn leaves_a_motion(ctx: &Context<'_>) -> bool {
    calm_clips::lists(ctx.thread()).is_some_and(|lists| has_a_motion(ctx, lists.motions))
}

/// Where the left hand is of a calm man who plays the calm clips or a motion, his weapon at rest; none for any other.
fn rests_calmly(ctx: &Context<'_>) -> Option<LeftHand> {
    let thread = ctx.thread();
    let (lists, ticked) = (calm_clips::lists(thread)?, Ticked::at(ctx)?);
    let pace = mission_rule::calm(thread, ticked.place()).filter(|_| ticked.is_at_rest())?;
    let doing = ticked.doing().at(Some(pace));
    let motion = motion_in_time(thread, ticked.place(), ticked.time()).filter(|motion| motion.during == doing.during());
    match (ticked.plays(doing, lists, motion.map(|motion| motion.clip)), motion) {
        (Plays::Motion(_), Some(motion)) => Some(motion.left),
        (Plays::Motion(_) | Plays::Calm(_), _) => Some(LeftHand::OnTheWeapon),
        (Plays::Plain | Plays::Walking | Plays::Other, _) => None,
    }
}

/// A clip says where a hand goes. The clip by which a man holds a weapon of the AK's kind says "the
/// aiming place" each time it begins again: a hand at its calm place, or free under a motion, does not hear that.
pub fn on_hand_word(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(at) = Word::of_the_hand(ctx).and_then(|word| hand_stays_at(ctx.thread(), &word)) {
        hand_stays(ctx, at);
    }
    Flow::Continue
}

/// The same of a hand's fingers, the right one's too.
pub fn on_fingers_word(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let stays = |word: Word<'_>| {
        if word.is_to_the_left() || word.at() == Some(Goes::Free) {
            hand_stays_at(thread, &word)
        } else {
            word.at().filter(|&at| at == Goes::Calm && hold(thread, word.gun()).is_some())
        }
    };
    if let Some(at) = Word::of_the_fingers(ctx).and_then(stays) {
        fingers_stay(ctx, at);
    }
    Flow::Continue
}

/// Where a hand, or its fingers, stay whatever their clip says; none for one that hears its clips.
fn hand_stays_at(thread: &Thread, word: &Word<'_>) -> Option<Goes> {
    let lets_go = || word.holder().is_some_and(|(place, now)| mission_hands::hands_are_free(thread, place, now));
    if word.at() == Some(Goes::Free) && lets_go() {
        return Some(Goes::Free);
    }
    if word.is_to_the_left() { left_stays(thread, word) } else { None }
}

/// Where the left hand stays whatever its clip says; none for one that hears its clips.
fn left_stays(thread: &Thread, word: &Word<'_>) -> Option<Goes> {
    word.at().filter(|at| match at {
        Goes::Aiming => false,
        Goes::Calm => hold(thread, word.gun()).is_some_and(|hold| word.is_to_the_calm(&hold.hand())),
        Goes::Free => word.holder().and_then(|(place, now)| act_in_time(thread, place, now)).is_some_and(|act| act.left == LeftHand::Free),
    })
}
