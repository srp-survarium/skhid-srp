//! The one thing of a mission that is carried in both hands: where the server has it be, and whether it has left the hands
//! that it was given into.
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
    /// In the hands of whoever lives at this place.
    Hands(Place),
}

/// A command about the thing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moved {
    pub to: ThingTo,
    /// Not as in the command before it. By this, one that comes again late changes nothing, and one that gives the thing anew to
    /// him who has let it fall does.
    pub turn: bool,
}

/// What the rule keeps of the thing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Thing {
    /// The last command about it. None: there was none, and it is nowhere.
    pub(crate) moved: Option<Moved>,
    /// It has left the hands that this command gave it into.
    pub(crate) let_go: bool,
}

impl Thing {
    pub(crate) const NOWHERE: Thing = Thing {
        moved: None,
        let_go: false,
    };

    pub(crate) fn step(&mut self, moved: Moved) {
        if self.moved != Some(moved) {
            *self = Thing {
                moved: Some(moved),
                let_go: false,
            };
        }
    }

    pub(crate) fn has(self, moved: Moved) -> bool {
        self.moved == Some(moved)
    }

    /// Whoever lives at `place` does not carry it any more.
    pub(crate) fn leaves(&mut self, place: Place) {
        if self.carrier() == Some(place) {
            self.let_go = true;
        }
    }

    pub(crate) fn carrier(self) -> Option<Place> {
        match self.moved?.to {
            ThingTo::Hands(place) if !self.let_go => Some(place),
            ThingTo::Hands(_) | ThingTo::Nowhere | ThingTo::Point(_) => None,
        }
    }

    pub(crate) fn point(self) -> Option<PointRow> {
        match self.moved?.to {
            ThingTo::Point(point) => Some(point),
            ThingTo::Nowhere | ThingTo::Hands(_) => None,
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

    pub(crate) fn encode(self) -> [u8; Thing::BYTES] {
        let Some(Moved { to, turn }) = self.moved else {
            return [Thing::NONE; Thing::BYTES];
        };
        let (what, number) = match to {
            ThingTo::Nowhere => (Thing::OUT, 0),
            ThingTo::Point(point) => (Thing::LIES, point.get()),
            ThingTo::Hands(place) => (Thing::HELD, u16::from(place.get())),
        };
        let marks =
            if turn { Thing::TURN } else { 0 } + if self.let_go { Thing::LET_GO } else { 0 };
        let [low, high] = number.to_le_bytes();
        [what + marks, low, high]
    }

    /// None for bytes that no thing writes.
    pub(crate) fn decode([what, low, high]: [u8; Thing::BYTES]) -> Option<Thing> {
        let number = u16::from_le_bytes([low, high]);
        let (turn, let_go) = (what & Thing::TURN != 0, what & Thing::LET_GO != 0);
        let to = match what & !(Thing::TURN | Thing::LET_GO) {
            Thing::NONE => return (what == 0 && number == 0).then_some(Thing::NOWHERE),
            Thing::OUT if number == 0 => ThingTo::Nowhere,
            Thing::LIES => ThingTo::Point(PointRow::new(number)?),
            Thing::HELD => ThingTo::Hands(Place::new(u8::try_from(number).ok()?)?),
            _ => return None,
        };
        let was_held = matches!(to, ThingTo::Hands(_));
        (was_held || !let_go).then_some(Thing {
            moved: Some(Moved { to, turn }),
            let_go,
        })
    }
}
