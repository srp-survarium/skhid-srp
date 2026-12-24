//! What a mission puts at places of its map.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::Name;
use crate::names::{Asks, NameKind, all};

/// So many the game's own set of traps holds, and a mission has one set.
pub const TRAP_PLACES: usize = 24;

/// A body whose feet are this near a trap's point, over the ground, sets it off.
pub const TRAP_REACH_M: f64 = 0.6;

/// Further apart in height than this, two points are on floors of their own.
pub const TRAP_FLOOR_M: f64 = 1.0;

/// Bear traps, one at each of these points.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trap {
    /// As the file orders them.
    pub at: Vec<Name>,
    /// The sides whose men it does not catch.
    pub spares: BTreeSet<Name>,
}

impl Asks for Trap {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Trap { at, spares } = self;
        all(NameKind::Point, at, each);
        let sides = std::mem::take(spares).into_iter();
        spares.extend(sides.map(|mut side| {
            each(NameKind::Side, &mut side);
            side
        }));
    }
}
