//! The traps of a mission: whom they catch, and how many there are.

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::fmt;

use mission::Name;

use super::Breach;
use crate::files::{FileFault, Sources};
use crate::things::spared;

/// So many the game's own set of traps holds, and a mission has one set.
const MOST: usize = 24;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrapSlip {
    /// It spares every side of the cast.
    CatchesNobody { trap: Name },
    /// With this line the mission has so many places for traps.
    TooMany { places: usize },
}

pub(super) fn faults(sources: &Sources) -> Vec<FileFault> {
    let sides = sources.lines_of("cast", "side");
    let sides: BTreeSet<Name> = sides.map(|(_, side)| side.one("id")).collect();
    let mut places = 0;
    let mut faults = Vec::new();
    for (file, trap) in sources.lines_of("things", "trap") {
        let mut fault = |slip| faults.push(file.fault(trap.node.line, Breach::Trap(slip)));
        // A cast without a side is told as such.
        if !sides.is_empty() && sides.is_subset(&spared(trap)) {
            let trap = trap.one("id");
            fault(TrapSlip::CatchesNobody { trap });
        }
        let before = places;
        places += trap.one::<Vec<Name>>("at").len();
        if before <= MOST && places > MOST {
            fault(TrapSlip::TooMany { places });
        }
    }
    faults
}

impl fmt::Display for TrapSlip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TrapSlip::CatchesNobody { trap } => write!(
                f,
                "the trap '{trap}' spares every side of the cast, so it catches nobody"
            ),
            TrapSlip::TooMany { places } => write!(
                f,
                "the traps have {places} places with this line, and the game holds {MOST} of them in a match"
            ),
        }
    }
}
