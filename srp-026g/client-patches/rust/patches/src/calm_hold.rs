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
//! A calm man holds a pistol in one hand: his other one hangs where the clip has it, as under such a motion, and
//! goes back to the pistol when he stops being calm.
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
use crate::vostok::calm_walk::{Lists, Ticked, has_a_calm_clip, has_a_motion};
use crate::vostok::{Context, Flow, NoExit, Thread};
use crate::calm_walk::motion_in_time;
use crate::{attachments, calm_clips, mission_rule};

/// The calm hold of a gun, in a mission.
fn hold(thread: &Thread, gun: Option<DictId>) -> Option<Hold> {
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
    let gun = hands.gun();
    let hold = hold(thread, gun);
    let left = hold.and_then(Hold::left);
    if hands.at_a_whole_tick() {
        let lists = calm_clips::lists(thread, gun);
        let rests = lists.and_then(|lists| rests_calmly(ctx, lists));
        match rests {
            Some(LeftHand::Free) => hands.left_goes(Goes::Free),
            Some(LeftHand::OnTheWeapon) if in_one_hand(hold) => hands.left_goes(Goes::Free),
            Some(LeftHand::OnTheWeapon) if left.is_some() && !attachments::has_a_grip(thread, hands.weapon()) => {
                hands.left_goes(Goes::Calm);
            }
            Some(LeftHand::OnTheWeapon) | None => {
                hands.left_goes_back(|| lists.is_some_and(|lists| leaves_a_free_hand(ctx, lists, hold)));
            }
        }
        if hold.is_some() {
            hands.right_fingers_go(if rests.is_some() { Goes::Calm } else { Goes::Aiming });
        }
    }
    let Some(hold) = hold else { return Flow::Continue };
    if hands.right_fingers_are_calm() {
        hands.put_forefinger(&hold.forefinger());
    }
    if hands.left_is_calm()
        && let Some(left) = left
    {
        hands.put_left(&left.hand, &left.fingers);
    }
    Flow::Continue
}

/// Both his hands are on his weapon, in the pose that is drawn.
pub fn on_hands_placed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some(hand) = PlacedHand::at(ctx) else { return Flow::Continue };
    let left = hold(thread, hand.gun()).and_then(Hold::left);
    let Some(elbow) = left.map(|left| left.elbow).filter(|&elbow| elbow != 0.0) else { return Flow::Continue };
    let share = hand.calm_share();
    if share > 0.0
        && let Some(mut arm) = LeftArm::at(ctx)
        && let Some(turned) = arm.pose().elbow_turned(share * elbow.to_radians())
    {
        arm.put(&turned);
    }
    Flow::Continue
}

fn in_one_hand(hold: Option<Hold>) -> bool {
    matches!(hold, Some(Hold::Pistol(_)))
}

/// Whether he plays a clip under which his left hand may be free, or his body is still on its way out of one: a
/// motion's, and with a pistol any of a calm man's.
fn leaves_a_free_hand(ctx: &Context<'_>, lists: Lists<'_>, hold: Option<Hold>) -> bool {
    has_a_motion(ctx, lists.motions) || in_one_hand(hold) && has_a_calm_clip(ctx, lists.calm)
}

/// Where the left hand is of a calm man who plays the calm clips or a motion, his weapon at rest; none for any other.
fn rests_calmly(ctx: &Context<'_>, lists: Lists<'_>) -> Option<LeftHand> {
    let thread = ctx.thread();
    let ticked = Ticked::at(ctx)?;
    if !ticked.is_at_rest() || !mission_rule::calm(thread, ticked.place()) {
        return None;
    }
    let motion = motion_in_time(thread, ticked.place(), ticked.time());
    match (ticked.plays(lists, motion.map(|motion| motion.clip)), motion) {
        (Plays::Motion(_), Some(motion)) => Some(motion.left),
        (Plays::Motion(_) | Plays::Calm(_), _) => Some(LeftHand::OnTheWeapon),
        (Plays::Plain | Plays::Walking | Plays::Other, _) => None,
    }
}

/// A clip says where a hand goes. The clip by which a man holds a weapon of the AK's kind says "the
/// aiming place" each time it begins again: a hand at its calm place, or free under a motion, does not hear that.
pub fn on_hand_word(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let left = Word::of_the_hand(ctx).filter(Word::is_to_the_left);
    if let Some(at) = left.and_then(|word| left_stays(ctx.thread(), &word)) {
        hand_stays(ctx, at);
    }
    Flow::Continue
}

/// The same of a hand's fingers, the right one's too.
pub fn on_fingers_word(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let stays = |word: Word<'_>| {
        if word.is_to_the_left() {
            left_stays(thread, &word)
        } else {
            word.at().filter(|&at| at == Goes::Calm && hold(thread, word.gun()).is_some())
        }
    };
    if let Some(at) = Word::of_the_fingers(ctx).and_then(stays) {
        fingers_stay(ctx, at);
    }
    Flow::Continue
}

/// Where the left hand stays whatever its clip says; none for one that hears its clips.
fn left_stays(thread: &Thread, word: &Word<'_>) -> Option<Goes> {
    word.at().filter(|at| match at {
        Goes::Aiming => false,
        Goes::Calm => hold(thread, word.gun()).and_then(Hold::left).is_some_and(|left| word.is_to_the_calm(&left.hand)),
        Goes::Free => word.holder().is_some_and(|(place, now)| {
            in_one_hand(hold(thread, word.gun())) && mission_rule::calm(thread, place)
                || motion_in_time(thread, place, now).is_some_and(|motion| motion.left == LeftHand::Free)
        }),
    })
}
