//! What players have done to the men on their own side: the pain that each player's fire has taken off each body.
//!
//! The games find the hits themselves, each in its own simulation, and add them here; the match server reads the sums
//! from the worlds and decides what they mean. So a sum only ever grows, past its largest number round to zero, and
//! what a reader goes by is how much it has grown. Whole numbers added in any order give the same sum. Unlike what else
//! a run keeps, the sums are never begun at zero: a reader would take that for growth.

use match_place::{PLACES, Place};

use crate::state::State;
use crate::tables::Tables;

/// How many players' sums are kept, by their rank among the players' places.
pub const FRIENDLY_PLAYERS: usize = 4;

/// What a sum counts in one pool of pain: a man's whole pool is so much.
pub const PAIN_UNITS: f32 = 10_000.0;

/// The pain that one player has taken off one body, in [`PAIN_UNITS`]: by what struck him, a bullet or a blow of the
/// player's own aim, and by what only burst near him, a grenade or a trap.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pain {
    pub struck: u16,
    pub burst: u16,
}

/// Every body's sums, by player.
pub type Friendly = [[Pain; FRIENDLY_PLAYERS]; PLACES as usize];

impl Tables {
    /// Which player of the mission has this place, counted from 0 in the order of the places; none for a body's place
    /// and for a fifth player.
    pub fn player_rank(&self, place: Place) -> Option<usize> {
        let is_player = |place: Place| !self.bodies().contains(place);
        let before = (0..place.get())
            .filter_map(Place::new)
            .filter(|&before| is_player(before))
            .count();
        (is_player(place) && before < FRIENDLY_PLAYERS).then_some(before)
    }
}

impl State {
    /// A hit of the player at `by` took `pain` pools off the man at `victim`, who is on his side. `burst`: no bullet
    /// or blow struck him. Nothing for a hit that no player made or that no body took.
    pub fn hurt_own(&mut self, tables: &Tables, victim: Place, by: Place, pain: f32, burst: bool) {
        let Some(player) = tables
            .player_rank(by)
            .filter(|_| tables.bodies().contains(victim))
        else {
            return;
        };
        // A hit too small for a unit still counts as one.
        let units = (pain * PAIN_UNITS + 0.5).clamp(1.0, f32::from(u16::MAX)) as u16;
        let sum = &mut self.friendly[usize::from(victim.get())][player];
        let part = if burst {
            &mut sum.burst
        } else {
            &mut sum.struck
        };
        *part = part.wrapping_add(units);
    }

    /// Every body's sums.
    pub fn friendly(&self) -> &Friendly {
        &self.friendly
    }

    /// The sums of the body at `victim` for the player of this rank ([`Tables::player_rank`]).
    pub fn own_pain(&self, victim: Place, player: usize) -> Pain {
        self.friendly[usize::from(victim.get())]
            .get(player)
            .copied()
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests;
