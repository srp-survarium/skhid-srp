//! Every motion that a mission can show. A clip is a name of the game's data; without one the motion is the
//! game's own.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::names::{Asks, NameKind, all};
use crate::words::{Base, BodyPart, Gun, Rest, Way};
use crate::{Metres, Name, Seconds, Span};

impl Act {
    /// How long a step that waits for the act waits: to the moment at which it has happened, without one to its end. An act of the
    /// game's own has no length in the table.
    pub fn waited(&self) -> std::time::Duration {
        self.mark.or(self.length).map_or_else(Default::default, Seconds::duration)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Motions {
    pub poses: BTreeMap<Name, Pose>,
    pub gestures: BTreeMap<Name, Gesture>,
    pub acts: BTreeMap<Name, Act>,
    pub works: BTreeMap<Name, Work>,
    pub pairs: BTreeMap<Name, Pair>,
    pub openings: BTreeMap<Name, Opening>,
}

/// A body holds it until it is ended.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pose {
    pub clip: Option<String>,
    pub base: Base,
    /// This is how that other pose looks at such a place, with the gun so.
    pub stands_for: Option<Name>,
    pub on: Option<Rest>,
    pub gun: Option<Gun>,
    /// The heights of a seat it fits, in metres.
    pub height: Option<Span>,
    /// The free room it needs behind the man.
    pub room: Option<Metres>,
    /// The acts into it, out of it, and out of it in alarm.
    pub into: Option<Name>,
    pub out: Option<Name>,
    pub alarm: Option<Name>,
}

/// Made once, by the arms or by the whole body of a man who does not walk.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Gesture {
    pub clip: Option<String>,
    pub length: Seconds,
    pub body: BodyPart,
}

/// Made once, by the whole body.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Act {
    pub clip: Option<String>,
    pub length: Option<Seconds>,
    /// When it has happened.
    pub mark: Option<Seconds>,
    /// The poses before and after; None: standing.
    pub from: Option<Name>,
    pub to: Option<Name>,
    pub gun: Option<Gun>,
}

/// It goes round while a hold or a job lasts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Work {
    pub clip: String,
    pub round: Seconds,
    pub base: Base,
    /// How far the man is from the thing.
    pub apart: Metres,
    /// Taken where nothing names one.
    pub usual: bool,
}

/// The work that the panel has a word of its own for, at a man whom a use frees by it: "Untie".
pub const UNTIE_WORK: &str = "untie";

/// The acts by which a man takes what is carried, and puts it down: at a low place, and at a desk or a shelf. Each one's
/// `mark` is the moment at which the thing changes hands.
pub const TAKE_LOW_ACT: &str = "take_box";
pub const PUT_LOW_ACT: &str = "put_box";
pub const TAKE_HIGH_ACT: &str = "take_desk";
pub const PUT_HIGH_ACT: &str = "put_desk";

/// Two bodies in one motion.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pair {
    /// The first man's clip, and the second's.
    pub clips: [String; 2],
    pub length: Seconds,
    /// When the thing changes hands.
    pub mark: Seconds,
    pub apart: Metres,
    /// How far the second stands to the side of the first one's line.
    pub aside: Metres,
    /// Taken where nothing names one.
    pub usual: bool,
    /// Whether a man waits for a player with his part held out: by the clips that have `_in`, `_hold`, `_out` and
    /// `_away` behind each of `clips`. It is when, in his `_out` clip, the thing changes hands.
    pub wait_mark: Option<Seconds>,
}

/// A man opens or shuts a door.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Opening {
    /// None: the game has no clip for it, and he is shown standing.
    pub clip: Option<String>,
    pub length: Seconds,
    /// When the leaf begins to move.
    pub mark: Seconds,
    pub way: Way,
    /// None: no man takes a door by this motion, as nobody has said where he would stand for it.
    pub stand: Option<HandPlace>,
    pub gun: Option<Gun>,
    /// Taken where nothing names one.
    pub usual: bool,
}

/// Where a man stands so that the motion's hand meets the leaf: square to it, on the side that he takes it from.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct HandPlace {
    /// How far ahead of him the near face of the leaf is.
    pub face: Metres,
    /// How far to his left the hand meets the leaf; to his right below zero.
    pub aside: Metres,
    /// How far that point of the leaf is from its free edge, toward the hinge.
    pub handle: Metres,
}

impl Asks for Motions {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Motions {
            poses,
            gestures: _,
            acts,
            works: _,
            pairs: _,
            openings: _,
        } = self;
        poses.asks(each);
        acts.asks(each);
    }
}

impl Asks for Pose {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Pose {
            clip: _,
            base: _,
            stands_for,
            on: _,
            gun: _,
            height: _,
            room: _,
            into,
            out,
            alarm,
        } = self;
        all(NameKind::Pose, stands_for, each);
        all(NameKind::Act, into, each);
        all(NameKind::Act, out, each);
        all(NameKind::Act, alarm, each);
    }
}

impl Asks for Act {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Act {
            clip: _,
            length: _,
            mark: _,
            from,
            to,
            gun: _,
        } = self;
        all(NameKind::Pose, from, each);
        all(NameKind::Pose, to, each);
    }
}
