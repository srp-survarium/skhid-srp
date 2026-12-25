//! What bullets and grenades have done to the things that they hurt: the points of damage, by the one who dealt them.
//!
//! The games find the hits themselves, each in its own simulation, and add them here; the match server reads the sums
//! from the worlds and decides what they cost. So a sum only ever grows, past its largest number round to zero, and
//! what a reader goes by is how much it has grown. Whole numbers added in any order give the same sum, so no order of
//! hits matters. A run that begins anew begins its sums at zero.

use match_place::{PLACES, Place};

use crate::command::SceneryRow;
use crate::scenery::scenery_rows;
use crate::state::State;
use crate::tables::Tables;

/// How many things of a mission bullets and grenades hurt, at the most.
pub const HIT_THINGS: usize = 4;

/// Whose points a thing's sums are: each of the first four players by his rank among the players' places, and last
/// everyone else, a man of the mission or nobody.
pub const SHOOTERS: usize = 5;

/// The sums of one thing, by shooter.
pub type Sums = [u16; SHOOTERS];

impl Tables {
    /// Which of the things that are hurt `row` is, counted in the order of the rows; none for a row that is not.
    pub(crate) fn hit_thing(&self, row: SceneryRow) -> Option<usize> {
        self.scenery(row)?.1.kind.hit_box()?;
        let before = scenery_rows().take(usize::from(row.get()));
        Some(before.filter(|&before| self.scenery(before).is_some_and(|(_, of)| of.kind.hit_box().is_some())).count())
    }

    /// Where the sum of `by`'s points stands among a thing's.
    fn shooter(&self, by: Option<Place>) -> usize {
        let everyone_else = SHOOTERS - 1;
        let Some(by) = by.filter(|&by| !self.bodies().contains(by)) else { return everyone_else };
        let players = (0..by.get().min(PLACES)).filter_map(Place::new).filter(|&before| !self.bodies().contains(before));
        players.count().min(everyone_else)
    }
}

impl State {
    /// `by` has done `points` of damage to the thing of `row`. Nothing for a row that nothing hurts.
    pub fn add_hit(&mut self, tables: &Tables, row: SceneryRow, by: Option<Place>, points: u16) {
        if let Some(thing) = tables.hit_thing(row) {
            let sum = &mut self.hits[thing][tables.shooter(by)];
            *sum = sum.wrapping_add(points);
        }
    }

    /// The points that the thing of `row` has taken, by shooter; none for a row that nothing hurts.
    pub fn hits(&self, tables: &Tables, row: SceneryRow) -> Option<Sums> {
        tables.hit_thing(row).map(|thing| self.hits[thing])
    }
}

#[cfg(test)]
mod tests;
