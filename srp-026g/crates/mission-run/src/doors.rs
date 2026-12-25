//! The doors of a mission as its players and its story know them: how one stands, and what the use key does at it.

use mission::Name;
use mission::story::DoorWord;
use mission::things::Door;

/// How a door stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DoorNow {
    pub open: bool,
    /// It was locked, and no step or use has unlocked it since. Counts while it is shut.
    pub locked: bool,
}

/// What a use of the key makes of a door.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    Open,
    Shut,
    /// Nothing: the key only tells the player that he does not get through.
    Locked,
}

impl Turn {
    /// What the door is told; none if nothing comes of the use.
    pub fn word(self) -> Option<DoorWord> {
        match self {
            Turn::Open => Some(DoorWord::Open),
            Turn::Shut => Some(DoorWord::Shut),
            Turn::Locked => None,
        }
    }
}

/// What the use key does for a man of `side` at this door, which stands so. `has_found`: whether the squad has found what is
/// named. None: nothing, as at an open door that is not his to shut.
pub fn turn(door: &Door, now: DoorNow, side: &Name, has_found: impl Fn(&Name) -> bool) -> Option<Turn> {
    if now.open {
        return door.lets(side).then_some(Turn::Shut);
    }
    let is_barred = now.locked && !door.key.as_ref().is_some_and(has_found);
    Some(if is_barred || !door.lets(side) { Turn::Locked } else { Turn::Open })
}
