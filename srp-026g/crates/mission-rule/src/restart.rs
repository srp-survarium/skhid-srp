//! A run's checkpoints and restarts: where the players' lives begin, and the rule when the run begins anew.

use match_place::{PLACES, Place};

use crate::command::PointRow;
use crate::squad::Stance;
use crate::state::{Fault, Lane, Outcome, State};
use crate::tables::{Point, Tables};

/// In milliseconds: nobody can hurt a player for so long after he begins a life in a mission. His own first shot ends
/// it. A choice.
pub const BACK_SAFE_MS: u32 = 3_000;

impl State {
    /// The players' lives begin at `row` from now on. Whoever of them lies stands: the games begin his life anew.
    pub(crate) fn players_begin_at(&mut self, row: PointRow) {
        self.players_from = row;
        for place in (0..PLACES).filter_map(Place::new) {
            if self.lies(place) {
                self.squad.forget(place);
            }
        }
    }

    /// The run begins anew for the `nth` time: the rule of a match's first tick, with the players at the rows from
    /// `from`. What each lane has done stays, by which the server knows that its commands came, and the players stay
    /// held. A command that is not whole yet is dropped. One that has been done and comes again changes nothing.
    pub(crate) fn restart(&mut self, nth: u8, from: PointRow) -> Result<(), Fault> {
        if nth == self.restarts {
            return Ok(());
        }
        if let Outcome::Decided(stands) = self.outcome {
            return Err(Fault::Decided(stands));
        }
        if Some(nth) != self.restarts.checked_add(1) {
            return Err(Fault::NotNext);
        }
        *self = State {
            restarts: nth,
            players_from: from,
            lanes: self.lanes.map(|lane| Lane { coming: None, ..lane }),
            held: self.held,
            // whoever is still in the match stays who he was
            worn: self.worn,
            friendly: self.friendly,
            ..State::EMPTY
        };
        Ok(())
    }

    /// How often the run has begun anew.
    pub fn restarts(&self) -> u8 {
        self.restarts
    }

    /// The row of the table of points at which the first player's life begins.
    pub fn players_from(&self) -> PointRow {
        self.players_from
    }

    /// Whether a rebirth by the clock is what comes next for the dead player at `own`: some other player stands, so the
    /// run does not begin anew at once, and the mission is not over. `alive`: whether the player at a place lives.
    pub fn rebirth_next(&self, tables: &Tables, own: Place, alive: impl Fn(Place) -> bool) -> bool {
        !matches!(self.outcome, Outcome::Decided(_))
            && (0..PLACES)
                .filter_map(Place::new)
                .any(|place| place != own && !tables.bodies().contains(place) && alive(place) && !self.lies(place))
    }

    /// Whether the player at `place` has fallen and is not getting up.
    pub fn lies(&self, place: Place) -> bool {
        matches!(self.stance(place), Stance::Down { .. } | Stance::Dying)
    }

    /// Where the player at `place` begins a life: the players share the run of rows from
    /// [`players_from`](Self::players_from), in the order of their places. None for a body's place, and where the
    /// tables lay no rows for players, so that the point is the game's own choice.
    pub fn players_point(&self, tables: &Tables, place: Place) -> Option<Point> {
        if tables.bodies().contains(place) {
            return None;
        }
        let rows = u16::from(tables.player_rows()?.get());
        let players = (0..place.get()).filter_map(Place::new).filter(|&before| !tables.bodies().contains(before));
        let rank = players.count() as u16;
        tables.point(PointRow::new(self.players_from.get() + rank % rows)?)
    }
}

#[cfg(test)]
mod tests;
