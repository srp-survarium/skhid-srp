//! What will be in the next seconds, as far as the server's own men decide it, for a friend who guides the players past them: where
//! each of its men will stand and look ([`men`]), and whether a player would be noticed on his way ([`passage`]).

pub(super) mod men;
pub(super) mod passage;

use std::collections::BTreeMap;

use super::view::Place;

/// A guide who waits asks again after so long, ms.
const ASKS_EVERY_MS: u32 = 500;

/// What a match keeps of the questions of its guides.
#[derive(Clone, Debug, Default)]
pub(super) struct Guides {
    pub(super) ground: Ground,
    asked: BTreeMap<Place, u32>,
}

/// What was found out about the map for an ask, and holds for the next one.
#[derive(Clone, Debug, Default)]
pub(super) struct Ground {
    pub(super) lines: passage::Lines,
    pub(super) ways: men::Ways,
}

impl Guides {
    /// Whether the guide at this place may ask at `now`, and then he has.
    pub(super) fn asks(&mut self, guide: Place, now: u32) -> bool {
        let may = self.asked.get(&guide).is_none_or(|asked| now >= asked + ASKS_EVERY_MS);
        if may {
            self.asked.insert(guide, now);
        }
        may
    }
}
