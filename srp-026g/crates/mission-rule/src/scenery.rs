//! The things of a mission that the world shows in one of two states: a paper that lies or has been taken, and whatever
//! else is there or gone, whole or broken, on or off. The match's table says where each is and what it looks like, the
//! state which of them the server has turned, and every game shows what the two say. So the picture is the same in every
//! game, right after a rollback and for a game that comes back.
//!
//! Only what is seen is here: a row changes nothing that a game computes with.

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
    /// Soft specks of light over a thing whose place the players are told: they are seen from afar.
    SpecksAfar,
    /// The same over a thing that is somewhere in a marked area: seen only from near, so that a search ends.
    SpecksNear,
}

impl SceneryKind {
    /// All of them, in the order of their numbers.
    pub const ALL: [SceneryKind; 5] = [
        SceneryKind::Papers,
        SceneryKind::Pass,
        SceneryKind::Key,
        SceneryKind::SpecksAfar,
        SceneryKind::SpecksNear,
    ];

    /// How near, in metres, the eye has to be for a kind that is not seen from everywhere; None: a thing with a body,
    /// which the game draws as far as it draws anything.
    pub const fn seen_within(self) -> Option<f32> {
        match self {
            SceneryKind::Papers | SceneryKind::Pass | SceneryKind::Key => None,
            SceneryKind::SpecksAfar => Some(15.0),
            SceneryKind::SpecksNear => Some(5.0),
        }
    }

    pub(crate) const fn number(self) -> u8 {
        match self {
            SceneryKind::Papers => 1,
            SceneryKind::Pass => 2,
            SceneryKind::Key => 3,
            SceneryKind::SpecksAfar => 6,
            SceneryKind::SpecksNear => 7,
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
