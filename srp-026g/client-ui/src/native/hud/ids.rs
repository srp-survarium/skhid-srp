//! What the game names by number, one type each.
#![forbid(unsafe_code)]
use super::read::uint;
use crate::Value;
use std::num::NonZeroU32;
use ui_model::{Fault, Reply};

/// A player's place in the match's roster, 0 to 19.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) struct Place(u8);

impl Place {
    pub const COUNT: usize = 20;

    pub fn new(id: u32) -> Option<Self> {
        let place = u8::try_from(id).ok().map(Self)?;
        (usize::from(place.0) < Self::COUNT).then_some(place)
    }

    pub fn parse(value: &Value) -> Reply<Self> {
        Self::new(uint(value)?).ok_or(Fault::Argument)
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

/// The match's two teams, as the game numbers them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Team {
    First,
    Second,
}

impl Team {
    /// A player's. `None` for one who is on neither: 2 is a viewer without a
    /// player, 3 a player the game has given no team.
    pub fn parse(value: &Value) -> Reply<Option<Self>> {
        match uint(value)? {
            3 => Ok(None),
            _ => Self::or_nobody(value),
        }
    }

    /// Whose a thing is, 2 for nobody's.
    pub fn or_nobody(value: &Value) -> Reply<Option<Self>> {
        match uint(value)? {
            0 => Ok(Some(Self::First)),
            1 => Ok(Some(Self::Second)),
            2 => Ok(None),
            _ => Err(Fault::Argument),
        }
    }

    /// Where it is always one of the two.
    pub fn one(value: &Value) -> Reply<Self> {
        Self::or_nobody(value)?.ok_or(Fault::Argument)
    }

    /// Both teams' values with this one's first.
    pub fn first_of<T>(self, [first, second]: [T; 2]) -> [T; 2] {
        match self {
            Self::First => [first, second],
            Self::Second => [second, first],
        }
    }
}

/// A side as the player sees it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Side {
    Ally,
    Enemy,
}

/// One of the account's three kits.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Kit {
    First,
    Second,
    Third,
}

impl Kit {
    pub const COUNT: usize = 3;

    pub fn parse(value: &Value) -> Reply<Self> {
        match uint(value)? {
            0 => Ok(Self::First),
            1 => Ok(Self::Second),
            2 => Ok(Self::Third),
            _ => Err(Fault::Argument),
        }
    }
}

/// An item of the game's dictionary. It has no item 0.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(super) struct ItemId(NonZeroU32);

impl ItemId {
    /// `None` for 0, where the game means no item.
    pub fn parse(value: &Value) -> Reply<Option<Self>> {
        uint(value).map(|id| NonZeroU32::new(id).map(Self))
    }
}

/// A cell of the quick slots, by the game's slot: the six quick keys, then
/// the worn oxygen tank.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) struct Cell(u8);

impl Cell {
    pub const TANK: Self = Self(6);
    pub const COUNT: usize = Self::TANK.0 as usize + 1;
    pub const ALL: [Self; Self::COUNT] = {
        let mut all = [Self::TANK; Self::COUNT];
        let mut cell = 0;
        while cell < Self::TANK.0 {
            all[cell as usize] = Self(cell);
            cell += 1;
        }
        all
    };

    pub fn parse(value: &Value) -> Reply<Self> {
        match uint(value)? {
            cell if cell <= u32::from(Self::TANK.0) => Ok(Self(cell as u8)),
            _ => Err(Fault::Argument),
        }
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

/// A cell of an icon sheet, as the sheets count: from 1.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Icon {
    pub row: u32,
    pub column: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_id_out_of_its_range_is_refused() {
        let n = |n: u32| Value::from(n);
        assert_eq!(Place::parse(&n(19)).map(Place::get), Ok(19));
        assert_eq!(Place::parse(&n(20)), Err(Fault::Argument));
        assert_eq!(Team::parse(&n(1)), Ok(Some(Team::Second)));
        assert_eq!(Team::parse(&n(2)), Ok(None));
        assert_eq!(Team::parse(&n(3)), Ok(None));
        assert_eq!(Team::parse(&n(4)), Err(Fault::Argument));
        assert_eq!(Team::or_nobody(&n(2)), Ok(None));
        assert_eq!(Team::or_nobody(&n(3)), Err(Fault::Argument));
        assert_eq!(Team::one(&n(0)), Ok(Team::First));
        assert_eq!(Team::one(&n(2)), Err(Fault::Argument));
        assert_eq!(Kit::parse(&n(2)), Ok(Kit::Third));
        assert_eq!(Kit::parse(&n(3)), Err(Fault::Argument));
        assert_eq!(ItemId::parse(&n(0)), Ok(None));
        assert_eq!(Cell::parse(&n(6)), Ok(Cell::TANK));
        assert_eq!(Cell::parse(&n(7)), Err(Fault::Argument));
    }
}
