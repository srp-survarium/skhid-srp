//! What bullets and grenades have done to the things that they hurt: the points of damage, by the one who dealt them.
//!
//! The games find the hits themselves, each in its own simulation, and add them here; the match server reads the sums
//! from the worlds and decides what they cost. So a sum only ever grows, past its largest number round to zero, and
//! what a reader goes by is how much it has grown. Whole numbers added in any order give the same sum, so no order of
//! hits matters. A run that begins anew begins its sums at zero.

use match_place::Place;

use crate::command::SceneryRow;
use crate::scenery::scenery_rows;
use crate::state::State;
use crate::tables::{RANKED_PLAYERS, Tables};

/// How many things of a mission bullets and grenades hurt, at the most.
pub const HIT_THINGS: usize = 4;

/// Whose points a thing's sums are: each ranked player ([`Tables::player_rank`]), and last everyone else, a man of the
/// mission or nobody.
pub const SHOOTERS: usize = RANKED_PLAYERS + 1;

/// The sums of one thing, by shooter.
pub type Sums = [u16; SHOOTERS];

impl Tables {
    /// Which of the things that are hurt `row` is, counted in the order of the rows; none for a row that is not.
    pub(crate) fn hit_thing(&self, row: SceneryRow) -> Option<usize> {
        self.scenery(row)?.1.kind.hit_box()?;
        let before = scenery_rows().take(usize::from(row.get()));
        Some(before.filter(|&before| self.scenery(before).is_some_and(|(_, of)| of.kind.hit_box().is_some())).count())
    }
}

impl State {
    /// `by` has done `points` of damage to the thing of `row`. Nothing for a row that nothing hurts.
    pub fn add_hit(&mut self, tables: &Tables, row: SceneryRow, by: Option<Place>, points: u16) {
        if let Some(thing) = tables.hit_thing(row) {
            let shooter = by.and_then(|by| tables.player_rank(by)).unwrap_or(SHOOTERS - 1);
            let sum = &mut self.hits[thing][shooter];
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
