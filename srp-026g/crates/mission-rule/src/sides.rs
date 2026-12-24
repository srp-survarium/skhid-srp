//! The sides of a mission. They are its own, as many as its people have, and not the match's two
//! teams: the bandits and the army stand in one team against the players and still catch each other.

/// A side of the mission.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Side(u8);

impl Side {
    /// The players' own, which people of the mission can be of too.
    pub const PLAYERS: Side = Side(0);
    /// The sides a mission can have.
    pub const COUNT: u8 = 8;

    pub const fn new(number: u8) -> Option<Side> {
        if number < Self::COUNT {
            Some(Side(number))
        } else {
            None
        }
    }

    pub const fn get(self) -> u8 {
        self.0
    }
}

/// Some of the sides, or none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Sides(u8);

impl Sides {
    pub const fn contains(self, side: Side) -> bool {
        self.0 >> side.0 & 1 == 1
    }

    /// One bit a side, side 0's the lowest: every byte is some of them.
    pub(crate) const fn bits(self) -> u8 {
        self.0
    }

    pub(crate) const fn of(bits: u8) -> Sides {
        Sides(bits)
    }
}

const _: () = assert!(Side::COUNT as u32 == u8::BITS);

impl FromIterator<Side> for Sides {
    fn from_iter<T: IntoIterator<Item = Side>>(sides: T) -> Sides {
        Sides(sides.into_iter().fold(0, |bits, side| bits | 1 << side.0))
    }
}
