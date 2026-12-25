//! The things of a mission that the world shows in one of two states: a paper that lies or has been taken, and whatever
//! else is there or gone, whole or broken, on or off: a lamp, a fire and a smoke too. The match's table says where each
//! is and what it looks like, the state which of them the server has turned, and every game shows what the two say. So
//! the picture is the same in every game, right after a rollback and for a game that comes back.
//!
//! Only what is seen is here: a row changes nothing that a game computes with. That a smoke hides from the bots is the
//! server's to know.

use crate::command::{PointRow, SCENERY, SceneryRow};
use crate::state::State;
use crate::tables::Tables;

/// What a row looks like. The number of each is its byte in the match's options and is never given to another. Each
/// kind lies or stands in its first state and is something else in its second, which for a thing to find is nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SceneryKind {
    /// A stack of written sheets.
    #[default]
    Papers,
    /// A pass with its holder's photograph.
    Pass,
    Key,
    /// An oil lamp, lit in its first state.
    Lamp,
    /// A fire that burns in its first state.
    Fire,
    /// Smoke that pours in its first state.
    Smoke,
}

impl SceneryKind {
    /// All of them, in the order of their numbers.
    pub const ALL: [SceneryKind; 6] = [
        SceneryKind::Papers,
        SceneryKind::Pass,
        SceneryKind::Key,
        SceneryKind::Lamp,
        SceneryKind::Fire,
        SceneryKind::Smoke,
    ];

    pub(crate) const fn number(self) -> u8 {
        match self {
            SceneryKind::Papers => 1,
            SceneryKind::Pass => 2,
            SceneryKind::Key => 3,
            SceneryKind::Lamp => 8,
            SceneryKind::Fire => 9,
            SceneryKind::Smoke => 10,
        }
    }

    pub(crate) fn of(number: u8) -> Option<SceneryKind> {
        SceneryKind::ALL.into_iter().find(|kind| kind.number() == number)
    }
}

/// One row of the match's table.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Scenery {
    pub point: PointRow,
    pub kind: SceneryKind,
    /// It is in its second state until the server turns it.
    pub starts_second: bool,
}

impl State {
    /// Whether the server has turned `row` from the state it starts in. A restart turns every row back.
    pub fn turned(&self, row: SceneryRow) -> bool {
        self.turned >> row.get() & 1 == 1
    }

    pub(crate) fn turn(&mut self, row: SceneryRow, turned: bool) {
        let bit = 1 << row.get();
        self.turned = if turned { self.turned | bit } else { self.turned & !bit };
    }

    /// Whether `row` is in its second state now; none if the match has no such row.
    pub fn is_second(&self, tables: &Tables, row: SceneryRow) -> Option<bool> {
        Some(tables.scenery(row)?.1.starts_second ^ self.turned(row))
    }
}

/// Each row that a mission can have.
pub fn scenery_rows() -> impl Iterator<Item = SceneryRow> {
    (0..SCENERY).filter_map(SceneryRow::new)
}

#[cfg(test)]
mod tests;
