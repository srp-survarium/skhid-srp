//! The mission's own traps: bear traps of the game's that nobody brought, so they belong to nobody.

use crate::command::PointRow;

/// The traps a mission has, laid or not. Each is one thing in every world of the match.
pub const TRAPS: u8 = 24;

/// One of the mission's traps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Trap(u8);

impl Trap {
    /// The bits of its number in a command.
    pub(crate) const BITS: u32 = 5;

    pub const fn new(number: u8) -> Option<Trap> {
        if number < TRAPS {
            Some(Trap(number))
        } else {
            None
        }
    }

    pub const fn get(self) -> u8 {
        self.0
    }
}

/// A side of the match.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    Zero,
    One,
}

/// Where a trap lies and whom it catches. It has no owner whose side could say that.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Laid {
    /// It lies on the ground there.
    pub point: PointRow,
    /// The side it lets pass; with none it catches everybody.
    pub spares: Option<Side>,
}

impl Laid {
    pub(crate) const BITS: u32 = PointRow::BITS + 2;

    /// The point in the lowest bits and above it whom the trap spares: a command's and the world's.
    /// Never 0, which is the world's for a trap that is not laid.
    pub(crate) fn bits(self) -> u16 {
        let spares = match self.spares {
            None => 1,
            Some(Side::Zero) => 2,
            Some(Side::One) => 3,
        };
        self.point.get() | spares << PointRow::BITS
    }

    pub(crate) fn of(bits: u16) -> Option<Laid> {
        let spares = match bits >> PointRow::BITS {
            1 => None,
            2 => Some(Side::Zero),
            3 => Some(Side::One),
            _ => return None,
        };
        let point = PointRow::new(bits & ((1 << PointRow::BITS) - 1))?;
        Some(Laid { point, spares })
    }
}
