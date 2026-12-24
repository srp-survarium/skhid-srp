//! What the server commands, and the values a command is sent as.

use core::iter::once;

use weapon_pickup::Place;

use crate::value::{Bits, Code, Payload, SPAWN_DATA, SPAWN_DATA_BITS, Value};

/// A row of the match's table of entry points: where a life begins, and which way it faces.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PointRow(u16);

impl PointRow {
    const BITS: u32 = 10;
    /// The rows a table of points can have.
    pub(crate) const COUNT: usize = 1 << Self::BITS;

    pub const fn new(row: u16) -> Option<PointRow> {
        if row < 1 << Self::BITS {
            Some(PointRow(row))
        } else {
            None
        }
    }

    pub const fn get(self) -> u16 {
        self.0
    }
}

/// A row of the match's table of characters: with which kit a body lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CharacterRow(u8);

impl CharacterRow {
    const BITS: u32 = 6;
    /// The rows a table of characters can have.
    pub(crate) const COUNT: usize = 1 << Self::BITS;

    pub const fn new(row: u8) -> Option<CharacterRow> {
        if row < 1 << Self::BITS {
            Some(CharacterRow(row))
        } else {
            None
        }
    }

    pub const fn get(self) -> u8 {
        self.0
    }
}

/// Where a body's life begins, and as whom.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Life {
    pub point: PointRow,
    pub character: CharacterRow,
}

impl Life {
    /// The point in the lowest bits, the character above it: a command's and the world's.
    pub(crate) fn bits(self) -> u16 {
        self.point.0 | u16::from(self.character.0) << PointRow::BITS
    }

    /// The life of [`bits`](Self::bits): every number is one.
    pub(crate) fn of(bits: u16) -> Life {
        Life {
            point: PointRow(bits & ((1 << PointRow::BITS) - 1)),
            character: CharacterRow((bits >> PointRow::BITS) as u8),
        }
    }
}

/// How the mission ended for its players.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Verdict {
    Won,
    Lost,
}

impl Verdict {
    /// Its number in a command and in the world, never 0.
    pub(crate) const fn number(self) -> u8 {
        match self {
            Verdict::Won => 1,
            Verdict::Lost => 2,
        }
    }

    pub(crate) const fn of(number: u8) -> Option<Verdict> {
        match number {
            1 => Some(Verdict::Won),
            2 => Some(Verdict::Lost),
            _ => None,
        }
    }
}

/// What the server commands. Each sets a state, so one that comes again before anything else has
/// happened changes nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    /// The next life of the body at `place`, good for one entry into the match.
    Spawn { place: Place, life: Life },
    /// Whether the body at `place` walks calmly: in the life it lives or, while it is dead, in its
    /// next.
    Calm { place: Place, calm: bool },
    /// The mission is over.
    End(Verdict),
}

const PLACE_BITS: u32 = 5;

impl Command {
    /// How many wire ticks a [`Command::Spawn`] takes.
    pub const SPAWN_TICKS: u32 = 1 + SPAWN_DATA as u32;

    /// Its values, in the order the server sends them, one a wire tick.
    pub fn values(self) -> impl Iterator<Item = Value> {
        let (code, payload) = self.pack();
        once(Value::Code(code)).chain(payload.values(code.data()))
    }

    /// The place it is about. None: it is about the whole mission.
    pub fn place(self) -> Option<Place> {
        match self {
            Command::Spawn { place, .. } | Command::Calm { place, .. } => Some(place),
            Command::End(_) => None,
        }
    }

    /// Whether it sets what the `earlier` one set, so that nothing is left of that one.
    pub fn replaces(self, earlier: Command) -> bool {
        match self {
            Command::Spawn { place, .. } => {
                matches!(earlier, Command::Spawn { place: of, .. } if of == place)
            }
            Command::Calm { place, .. } => {
                matches!(earlier, Command::Calm { place: of, .. } if of == place)
            }
            Command::End(_) => matches!(earlier, Command::End(_)),
        }
    }

    fn pack(self) -> (Code, Payload) {
        match self {
            Command::Spawn { place, life } => {
                let bits = u32::from(place.get()) | u32::from(life.bits()) << PLACE_BITS;
                (
                    Code::Spawn(Bits::low(bits >> SPAWN_DATA_BITS)),
                    Payload(bits),
                )
            }
            Command::Calm { place, calm } => {
                let bits = u32::from(place.get()) | u32::from(calm) << PLACE_BITS;
                (Code::Calm, Payload(bits))
            }
            Command::End(verdict) => (Code::End, Payload(u32::from(verdict.number()))),
        }
    }

    /// The command whose code and payload these are; none for a place the match has not or a number
    /// that is no verdict's.
    pub(crate) fn unpack(code: Code, Payload(bits): Payload) -> Option<Command> {
        let place = Place::new((bits & ((1 << PLACE_BITS) - 1)) as u8);
        match code {
            Code::Spawn(high) => {
                let bits = bits | u32::from(high.get()) << SPAWN_DATA_BITS;
                let place = place?;
                let life = Life::of((bits >> PLACE_BITS) as u16);
                Some(Command::Spawn { place, life })
            }
            Code::Calm => Some(Command::Calm {
                place: place?,
                calm: bits >> PLACE_BITS != 0,
            }),
            Code::End => Verdict::of(bits as u8).map(Command::End),
        }
    }
}
