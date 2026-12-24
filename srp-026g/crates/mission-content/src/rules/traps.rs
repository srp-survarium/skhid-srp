//! The traps of a mission: whom they catch, and how many there are.

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::fmt;

use mission::Name;

use super::Breach;
use crate::files::{FileFault, Sources};
use crate::read::Given;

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
    let sides = sides(sources);
    let mut places = 0;
    let mut faults = Vec::new();
    let files = sources.own_files();
    for file in files.filter(|file| file.checked.block() == "things") {
        for trap in file.checked.lines().all("trap") {
            let mut fault = |slip| faults.push(file.fault(trap.node.line, Breach::Trap(slip)));
            if sides.is_subset(&spared(trap)) {
                let trap = trap.one("id");
                fault(TrapSlip::CatchesNobody { trap });
            }
            let before = places;
            places += trap.one::<Vec<Name>>("at").len();
            if before <= MOST && places > MOST {
                fault(TrapSlip::TooMany { places });
            }
        }
    }
    faults
}

fn sides(sources: &Sources) -> BTreeSet<Name> {
    let files = sources.own_files();
    let casts = files.filter(|file| file.checked.block() == "cast");
    let sides = casts.flat_map(|file| file.checked.lines().all("side"));
    sides.map(|side| side.one("id")).collect()
}

/// The sides whose men the `trap` does not catch.
fn spared(trap: Given) -> BTreeSet<Name> {
    let spares: Option<Vec<Name>> = trap.at_most_one("spares");
    let of: Option<Name> = trap.at_most_one("of");
    BTreeSet::from_iter(spares.unwrap_or_else(|| of.into_iter().collect()))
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
