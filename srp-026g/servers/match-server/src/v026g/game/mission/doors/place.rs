//! Where a man stands to take a door's leaf, what he plays there and which leaves move for it.
//!
//! He stands square to the leaf as it is, where his motion's hand meets it. Whether he pushes it or pulls it is told by
//! the side that he stands on; he pulls one leaf of a double door, from past its free edge before the other one.

use ::mission::map::Position;
use ::mission::words::Way;
use ::mission::Motions;
use mission_rule::{Door, DoorWord, Swing};

use crate::v026g::missions::{ByHand, by_hand};

/// A man's place at a leaf.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::v026g::game) struct Stand {
    pub at: Position,
    /// The way that he looks, over the ground: its x and its z, together 1 long.
    pub ahead: [f64; 2],
}

impl Stand {
    /// How far a place is from his, over the ground, metres.
    pub(super) fn off(&self, place: Position) -> f64 {
        (place.x - self.at.x).hypot(place.z - self.at.z)
    }
}

/// How one man takes one door.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Plan {
    pub stand: Stand,
    pub by_hand: ByHand,
    /// What the match's rule is told when the leaf is to move.
    pub word: DoorWord,
}

/// What a plan is made from.
pub(super) struct Taking<'a> {
    /// The door's row of the match's tables.
    pub door: &'a Door,
    /// Where its leaves are: whether each is open.
    pub open: &'a [bool],
    pub word: DoorWord,
    /// Where the man is.
    pub from: Position,
    /// Whether he is in a fight, and keeps his gun in his hands.
    pub fights: bool,
    pub motions: &'a Motions,
}

impl Taking<'_> {
    /// The nearest place from which he can do it, of those that `walks` lets him go straight to. None: the word changes
    /// nothing of the door, or the mission's motions have no opening for it, or there is no such place.
    pub(super) fn plan(&self, walks: impl Fn(Position, Position) -> bool) -> Option<Plan> {
        let opens = self.word.is_opening();
        let leaves = self.door.leaves().zip(self.open).enumerate();
        // An opening is taken by a shut leaf of a shut door, a shutting by an open one.
        let taken = leaves.filter(|&(_, (_, &open))| if opens { !self.open.contains(&true) } else { open });
        let plans = taken.filter_map(|(number, (leaf, _))| self.plan_at(number, &leaf, opens));
        let plans = plans.filter(|plan| walks(self.from, plan.stand.at));
        plans.min_by(|one, other| one.stand.off(self.from).total_cmp(&other.stand.off(self.from)))
    }

    /// The plan of the man who takes the leaf of this number.
    fn plan_at(&self, number: usize, leaf: &Swing, opens: bool) -> Option<Plan> {
        let [stands, comes] = [!opens, opens].map(|open| Line::of(leaf, open));
        let is_near_side = |point: [f64; 2]| stands.side(point) == stands.side([self.from.x, self.from.z]);
        let way = match (is_near_side(comes.edge), stands.hinge_is_left_of(self.from)) {
            (false, _) => Way::Push,
            (true, true) => Way::PullLeft,
            (true, false) => Way::PullRight,
        };
        let by_hand = by_hand(self.motions, way, self.fights)?;
        let stand = stands.stand(self.from, by_hand.stand);
        // A man draws one leaf of a double door to him, and the other stays as it is; all of them are pushed. A leaf
        // that he draws goes at the pace of his arm.
        let draws = way != Way::Push && opens;
        let draws_one = draws && self.door.second.is_some();
        let word = match (draws, draws_one, number) {
            (false, _, _) => self.word,
            (true, false, _) => DoorWord::Draw,
            (true, true, 0) => DoorWord::DrawFirst,
            (true, true, _) => DoorWord::DrawSecond,
        };
        let feet = [stand.at.x, stand.at.y, stand.at.z].map(|value| value as f32);
        let is_moved = |other: usize| if draws_one { other == number } else { opens || self.open[other] };
        let mut moved = self.door.leaves().enumerate().filter(|&(other, _)| is_moved(other));
        let has_room = moved.all(|(_, leaf)| leaf.leaves_room_for(feet, opens));
        has_room.then_some(Plan { stand, by_hand, word })
    }
}

/// A leaf where it stands, seen from above.
struct Line {
    hinge: [f64; 2],
    edge: [f64; 2],
    floor: f64,
}

impl Line {
    fn of(leaf: &Swing, open: bool) -> Line {
        let line = leaf.line(open);
        let ground = |point: [f32; 3]| [f64::from(point[0]), f64::from(point[2])];
        Line { hinge: ground(line.hinge), edge: ground(line.edge), floor: f64::from(line.hinge[1]) }
    }

    /// From the hinge to the free edge, 1 long.
    fn along(&self) -> [f64; 2] {
        let [x, z] = [self.edge[0] - self.hinge[0], self.edge[1] - self.hinge[1]];
        let long = x.hypot(z);
        [x / long, z / long]
    }

    /// Which face of the leaf a point is before: true for one, false for the other.
    fn side(&self, [x, z]: [f64; 2]) -> bool {
        let [along_x, along_z] = self.along();
        (z - self.hinge[1]) * along_x - (x - self.hinge[0]) * along_z > 0.0
    }

    /// The way that a man looks who stands square to this leaf on the side of `from`, and the way to his left.
    fn facing(&self, from: Position) -> [[f64; 2]; 2] {
        let along = self.along();
        let turn = if self.side([from.x, from.z]) { 1.0 } else { -1.0 };
        let ahead = [turn * along[1], -turn * along[0]];
        [ahead, [-ahead[1], ahead[0]]]
    }

    fn hinge_is_left_of(&self, from: Position) -> bool {
        let [_, left] = self.facing(from);
        let [along_x, along_z] = self.along();
        left[0] * along_x + left[1] * along_z < 0.0
    }

    /// The place of a man at `from` whose hand is to meet this leaf as `hand` says.
    fn stand(&self, from: Position, hand: ::mission::motions::HandPlace) -> Stand {
        let along = self.along();
        let [ahead, left] = self.facing(from);
        // The leaf's line is its middle.
        let deep = hand.face.0 + f64::from(Door::LEAF_THICK_M) / 2.0;
        let at = [0, 1].map(|axis| self.edge[axis] - along[axis] * hand.handle.0 - ahead[axis] * deep - left[axis] * hand.aside.0);
        Stand { at: Position { x: at[0], y: self.floor, z: at[1] }, ahead }
    }
}
