//! The sides of a mission: as many as its people have, the players' own among them. Each is a side of
//! its own for the game too, so two sides of a mission are never mates of each other. This is the one
//! home of a side's number and of the team that the game knows it by.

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

    /// The game's team of whoever is of this side. The game keeps two numbers for itself: team 2 is
    /// neutral and team 3 is none.
    pub const fn team(self) -> u8 {
        if self.0 < FIRST_KEPT {
            self.0
        } else {
            self.0 + KEPT
        }
    }

    /// The side whose [`team`](Self::team) this is; none for a team that no side has.
    pub const fn of_team(team: u8) -> Option<Side> {
        if team < FIRST_KEPT {
            Some(Side(team))
        } else if team < FIRST_KEPT + KEPT {
            None
        } else {
            Side::new(team - KEPT)
        }
    }
}

/// The teams that the game keeps for itself: the first of them, and how many.
const FIRST_KEPT: u8 = 2;
const KEPT: u8 = 2;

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
