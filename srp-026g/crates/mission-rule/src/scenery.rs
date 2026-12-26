//! The things of a mission that the world shows in one of two states: a paper that lies or has been taken, and whatever
//! else is there or gone, whole or broken, on or off: a lamp, a fire and a smoke too. The match's table says where each
//! is and what it looks like, the state which of them the server has turned, and every game shows what the two say. So
//! the picture is the same in every game, right after a rollback and for a game that comes back.
//!
//! A row changes nothing that a game computes with, but for the things that bullets and grenades hurt: their kinds
//! have a box, in which the games count the hits ([`crate::hits`]). That a smoke hides from the bots is the server's
//! to know.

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
    /// A pair of night-vision goggles that lies; taken in its second state.
    Goggles,
    /// The goggles' bag, closed; gone in its second state, as when its open one is put there.
    GogglesBag,
    /// The pair that is taken from the bag first: it stands otherwise than the rest. Taken in its second state.
    GogglesFirst,
    /// The goggles' bag, open; gone in its second state.
    GogglesBagOpen,
    /// A radio relay set that stands on the ground; broken in its second state.
    Relay,
    /// A field radio set; broken in its second state.
    Radio,
    /// Soft specks of light over a thing whose place the players are told: they are seen from afar.
    SpecksAfar,
    /// The same over a thing that is somewhere in a marked area: seen only from near, so that a search ends.
    SpecksNear,
    /// The same as [`SceneryKind::SpecksAfar`] over the thing that is carried: they stand where it lies, wherever it
    /// has come to lie in the game's world, and nowhere while somebody has it. The row's point is where it begins.
    SpecksOnCarried,
}

/// The box in which the hits on a thing are counted: it stands on the row's point, turned by the point's heading, its
/// width across the heading. It is 5 cm larger on every side than the body of the model, so that a bullet meets the box
/// before the body stops it: `height` is its top above the point, and it begins 5 cm under it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HitBox {
    pub half_width: f32,
    pub height: f32,
    pub half_depth: f32,
}

impl SceneryKind {
    /// All of them, in the order of their numbers.
    pub const ALL: [SceneryKind; 15] = [
        SceneryKind::Papers,
        SceneryKind::Pass,
        SceneryKind::Key,
        SceneryKind::Relay,
        SceneryKind::Radio,
        SceneryKind::SpecksAfar,
        SceneryKind::SpecksNear,
        SceneryKind::SpecksOnCarried,
        SceneryKind::Lamp,
        SceneryKind::Fire,
        SceneryKind::Smoke,
        SceneryKind::Goggles,
        SceneryKind::GogglesBag,
        SceneryKind::GogglesFirst,
        SceneryKind::GogglesBagOpen,
    ];

    /// The kind of the model of this name, as a mission's props name the game's models.
    pub fn of_model(model: &str) -> Option<SceneryKind> {
        match model {
            "papers" => Some(SceneryKind::Papers),
            "pass" => Some(SceneryKind::Pass),
            "key" => Some(SceneryKind::Key),
            "relay" => Some(SceneryKind::Relay),
            "radio" => Some(SceneryKind::Radio),
            _ => None,
        }
    }

    /// None of a kind that bullets and grenades do not hurt.
    pub const fn hit_box(self) -> Option<HitBox> {
        match self {
            SceneryKind::Relay => Some(HitBox { half_width: 0.40, height: 1.15, half_depth: 0.30 }),
            SceneryKind::Radio => Some(HitBox { half_width: 0.30, height: 0.75, half_depth: 0.30 }),
            SceneryKind::Papers
            | SceneryKind::Pass
            | SceneryKind::Key
            | SceneryKind::SpecksAfar
            | SceneryKind::SpecksNear
            | SceneryKind::SpecksOnCarried
            | SceneryKind::Lamp
            | SceneryKind::Fire
            | SceneryKind::Smoke
            | SceneryKind::Goggles
            | SceneryKind::GogglesBag
            | SceneryKind::GogglesFirst
            | SceneryKind::GogglesBagOpen => None,
        }
    }

    /// How near, in metres, the eye has to be for a kind that is not seen from everywhere; None: a thing with a body,
    /// which the game draws as far as it draws anything.
    pub const fn seen_within(self) -> Option<f32> {
        match self {
            SceneryKind::Papers
            | SceneryKind::Pass
            | SceneryKind::Key
            | SceneryKind::Relay
            | SceneryKind::Radio
            | SceneryKind::Lamp
            | SceneryKind::Fire
            | SceneryKind::Smoke
            | SceneryKind::Goggles
            | SceneryKind::GogglesBag
            | SceneryKind::GogglesFirst
            | SceneryKind::GogglesBagOpen => None,
            SceneryKind::SpecksAfar | SceneryKind::SpecksOnCarried => Some(15.0),
            SceneryKind::SpecksNear => Some(5.0),
        }
    }

    pub(crate) const fn number(self) -> u8 {
        match self {
            SceneryKind::Papers => 1,
            SceneryKind::Pass => 2,
            SceneryKind::Key => 3,
            SceneryKind::Relay => 4,
            SceneryKind::Radio => 5,
            SceneryKind::SpecksAfar => 6,
            SceneryKind::SpecksNear => 7,
            SceneryKind::Lamp => 8,
            SceneryKind::Fire => 9,
            SceneryKind::Smoke => 10,
            // 8 to 10 are the lamps', fires' and smokes'.
            SceneryKind::SpecksOnCarried => 11,
            // 12 is the stash's crate.
            SceneryKind::Goggles => 13,
            SceneryKind::GogglesBag => 14,
            SceneryKind::GogglesFirst => 15,
            SceneryKind::GogglesBagOpen => 16,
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
