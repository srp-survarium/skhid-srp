//! Whom the story has a man go at to fight them ([`Quarry`]). He goes to where one of them was: as the story said it at its
//! order, and later as a man of his group has seen or heard one and told. Never to where one of them is.

use std::sync::Arc;

use mapdata::Vec3;
use mission::Who;

use super::super::view::Place;
use super::Ground;

/// The ground round a place where one of them was is this wide: what a man who has come there goes over and then holds. A choice.
const REACH_M: f32 = 10.0;

/// Where one of them was, and when, on the match's clock.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LastKnown {
    pub(crate) ground: Arc<Ground>,
    pub(crate) ms: u32,
}

impl LastKnown {
    pub(crate) fn at(place: Vec3, ms: u32) -> Self {
        Self { ground: Arc::new(Ground::round(place, REACH_M)), ms }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Quarry {
    /// Whom the order names.
    pub(crate) of: Who,
    /// The places of the match that they have now.
    pub(crate) foes: Vec<Place>,
    /// What the story said at the order. None: it has said nothing yet, as none of them has been in the match.
    pub(crate) told: Option<LastKnown>,
    /// What is attacked while nothing is known of any of them.
    pub(crate) otherwise: Option<Arc<Ground>>,
}

/// Which places they have changes as men come into the match, and it stays the same quarry.
impl PartialEq for Quarry {
    fn eq(&self, other: &Self) -> bool {
        self.of == other.of && self.told == other.told && self.otherwise == other.otherwise
    }
}
