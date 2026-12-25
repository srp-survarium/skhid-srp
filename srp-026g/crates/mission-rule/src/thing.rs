//! The one thing of a mission that is carried in both hands: where the server has it be, and what has become of a gift into
//! somebody's hands.
//!
//! The server lays it out and gives it; how it is held, how it falls and where it comes to lie is the game's own and is in the
//! world beside this.

#[cfg(test)]
mod tests;

use match_place::Place;

use crate::command::PointRow;

/// Where the server has the thing be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThingTo {
    /// Out of the match.
    Nowhere,
    /// It lies at this point, and nobody takes it up by himself.
    Point(PointRow),
    /// In the hands of whoever lives at `place`, who may strike with it if it `strikes`.
    Hands { place: Place, strikes: bool },
}

/// A command about the thing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moved {
    pub to: ThingTo,
    /// Not as in the command before it. By this, one that comes again late changes nothing, and one that gives the thing anew to
    /// him who has let it fall does.
    pub turn: bool,
}

/// What has become of the last command that gave it into hands. Any other command leaves it at the first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Hold {
    /// He has not taken it yet.
    Given,
    /// It has been in his hands.
    Taken,
    /// It has left those hands, or never got into them: it is not to be given again.
    LetGo,
}

/// What the rule keeps of the thing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Thing {
    /// The last command about it. None: there was none, and it is nowhere.
    pub(crate) moved: Option<Moved>,
    pub(crate) hold: Hold,
}

impl Thing {
    pub(crate) const NOWHERE: Thing = Thing {
        moved: None,
        hold: Hold::Given,
    };

    pub(crate) fn step(&mut self, moved: Moved) {
        if self.moved != Some(moved) {
            *self = Thing {
                moved: Some(moved),
                hold: Hold::Given,
            };
        }
    }

    pub(crate) fn has(self, moved: Moved) -> bool {
        self.moved == Some(moved)
    }

    /// Whoever lives at `place` does not carry it any more.
    pub(crate) fn leaves(&mut self, place: Place) {
        if self.carrier() == Some(place) {
            self.hold = Hold::LetGo;
        }
    }

    /// Whoever lives at `place` has it in his hands.
    pub(crate) fn taken(&mut self, place: Place) {
        if self.carrier() == Some(place) {
            self.hold = Hold::Taken;
        }
    }

    pub(crate) fn carrier(self) -> Option<Place> {
        match self.moved?.to {
            ThingTo::Hands { place, .. } if self.hold != Hold::LetGo => Some(place),
            ThingTo::Hands { .. } | ThingTo::Nowhere | ThingTo::Point(_) => None,
        }
    }

    /// Whether whoever carries it may strike with it.
    pub(crate) fn strikes(self) -> bool {
        let given_to_strike = matches!(self.moved, Some(Moved { to: ThingTo::Hands { strikes: true, .. }, .. }));
        given_to_strike && self.carrier().is_some()
    }

    pub(crate) fn point(self) -> Option<PointRow> {
        match self.moved?.to {
            ThingTo::Point(point) => Some(point),
            ThingTo::Nowhere | ThingTo::Hands { .. } => None,
        }
    }

    /// Its bytes in the world ([`crate::State::encode`]).
    pub(crate) const BYTES: usize = 3;
    const NONE: u8 = 0;
    const OUT: u8 = 1;
    const LIES: u8 = 2;
    const HELD: u8 = 3;
    const TURN: u8 = 4;
    const LET_GO: u8 = 8;
    const TAKEN: u8 = 16;
    const STRIKES: u8 = 32;

    pub(crate) fn encode(self) -> [u8; Thing::BYTES] {
        let Some(Moved { to, turn }) = self.moved else {
            return [Thing::NONE; Thing::BYTES];
        };
        let (what, number) = match to {
            ThingTo::Nowhere => (Thing::OUT, 0),
            ThingTo::Point(point) => (Thing::LIES, point.get()),
            ThingTo::Hands { place, strikes } => {
                let what = if strikes { Thing::HELD + Thing::STRIKES } else { Thing::HELD };
                (what, u16::from(place.get()))
            }
        };
        let hold = match self.hold {
            Hold::Given => 0,
            Hold::Taken => Thing::TAKEN,
            Hold::LetGo => Thing::LET_GO,
        };
        let marks = if turn { Thing::TURN } else { 0 } + hold;
        let [low, high] = number.to_le_bytes();
        [what + marks, low, high]
    }

    /// None for bytes that no thing writes.
    pub(crate) fn decode([what, low, high]: [u8; Thing::BYTES]) -> Option<Thing> {
        let number = u16::from_le_bytes([low, high]);
        let turn = what & Thing::TURN != 0;
        let hold = match what & (Thing::TAKEN | Thing::LET_GO) {
            0 => Hold::Given,
            Thing::TAKEN => Hold::Taken,
            Thing::LET_GO => Hold::LetGo,
            _ => return None,
        };
        let strikes = what & Thing::STRIKES != 0;
        let to = match what & !(Thing::TURN | Thing::TAKEN | Thing::LET_GO | Thing::STRIKES) {
            Thing::NONE => return (what == 0 && number == 0).then_some(Thing::NOWHERE),
            // Only a thing in somebody's hands strikes.
            code if strikes && code != Thing::HELD => return None,
            Thing::OUT if number == 0 => ThingTo::Nowhere,
            Thing::LIES => ThingTo::Point(PointRow::new(number)?),
            Thing::HELD => ThingTo::Hands { place: Place::new(u8::try_from(number).ok()?)?, strikes },
            _ => return None,
        };
        let was_held = matches!(to, ThingTo::Hands { .. });
        (was_held || hold == Hold::Given).then_some(Thing {
            moved: Some(Moved { to, turn }),
            hold,
        })
    }
}
