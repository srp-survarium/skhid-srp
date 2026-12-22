//! The tuning each crew of a match plays by, as the match is set up with them.
//!
//! A match has one tuning, and the bench's one-sided runs (`SRP_BENCH_ONE_SIDE`, head to head) give the second crew (team 1)
//! another. A decision of a bot or a side that read the first crew's tuning would then mix the rules of the two sides without a
//! sound, so the tunings by crew go to `SideStates::new` alone, which keeps each in its crew's state: a decision reaches its own
//! with `SideStates::tuning`, and what exists once for the match (the map's tactics, the bodies' reckoning, the use ray of the
//! tactics and the tracker) is read with `SideStates::match_wide`, whose name says it is nobody's decision.

use std::sync::Arc;

use super::Tuning;
use super::super::side::{Crew, Side};
#[cfg(test)]
use super::super::view::Place;

/// The tunings of a match's crews.
pub(crate) struct CrewTunings {
    /// The first crew's, and the second's too unless a one-sided run gives it another.
    first: Arc<Tuning>,
    /// The real-map bench's one-sided runs: the second crew plays by this tuning instead (`real_bot_cost`, `SRP_BENCH_ONE_SIDE`).
    #[cfg(test)]
    second: Option<Arc<Tuning>>,
    /// The real-map bench's two arms in one room of lone players (`SRP_BENCH_ARMS`): which of its places the first crew has.
    #[cfg(test)]
    first_has: Option<FirstHas>,
}

/// The places of the first crew in a room of lone players that is two arms (`SRP_BENCH_ARMS`); the second crew has the others.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FirstHas {
    Even,
    Odd,
}

#[cfg(test)]
impl FirstHas {
    fn crew_of(self, place: Place) -> Crew {
        let first = match self {
            Self::Even => place.is_multiple_of(2),
            Self::Odd => !place.is_multiple_of(2),
        };
        Crew::ALL[usize::from(!first)]
    }
}

impl CrewTunings {
    /// Every crew plays by `tuning`.
    pub(crate) fn new(tuning: Arc<Tuning>) -> Self {
        Self {
            first: tuning,
            #[cfg(test)]
            second: None,
            #[cfg(test)]
            first_has: None,
        }
    }

    /// The crew `side`'s bots are of: a team's, or all the lone ones' ([`Crew::of`]).
    pub(crate) fn crew_of(&self, side: Side) -> Crew {
        #[cfg(test)]
        if let (Some(first_has), Side::Lone(place)) = (self.first_has, side) {
            return first_has.crew_of(place);
        }
        Crew::of(side)
    }

    /// The tuning `crew` plays by.
    #[cfg_attr(not(test), allow(unused_variables))]
    pub(crate) fn of(&self, crew: Crew) -> &Arc<Tuning> {
        #[cfg(test)]
        if let Some(tuning) = self.second.as_ref().filter(|_| crew.index() == 1) {
            return tuning;
        }
        &self.first
    }

    /// The tuning of what exists once for the match: the first crew's.
    pub(crate) fn match_wide(&self) -> &Arc<Tuning> {
        &self.first
    }

    /// The bench's two arms in one room of lone players: the first crew has the places `first_has` names.
    #[cfg(test)]
    pub(crate) fn split_by_place(&mut self, first_has: FirstHas) {
        self.first_has = Some(first_has);
    }

    /// The bench's one-sided runs, and its two arms in one room: the second crew plays by `tuning`.
    #[cfg(test)]
    pub(crate) fn give_second(&mut self, tuning: Arc<Tuning>) {
        self.second = Some(tuning);
    }

    /// The tuning `side`'s bots will play by, for the bench's setup before the match's states are made.
    #[cfg(test)]
    pub(crate) fn of_side(&self, side: Side) -> &Arc<Tuning> {
        self.of(self.crew_of(side))
    }
}
