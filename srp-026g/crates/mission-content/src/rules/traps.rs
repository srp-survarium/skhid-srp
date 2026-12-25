//! The traps of a mission: whom they catch, and how many there are.

mod comers;
#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::fmt;

use mission::Name;
use mission::things::TRAP_REACH_M;
use mission_rule::TRAPS;

use super::Breach;
use super::draws::Draws;
use crate::files::{FileFault, Sources};
use crate::things::spared;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrapSlip {
    /// It spares every side of the cast.
    CatchesNobody { trap: Name },
    /// With this line the mission has so many places for traps.
    TooMany { places: usize },
    /// In reach of a place where a man of this side, whom it does not spare, can appear.
    WhereTheyComeIn {
        trap: Name,
        point: Name,
        side: Name,
        at: String,
    },
    /// Where one trap lies already: the second one would lie on its trigger.
    OnAnother { trap: Name, point: Name },
}

pub(super) fn faults(sources: &Sources) -> Vec<FileFault> {
    let sides = sources.lines_of("cast", "side");
    let sides: BTreeSet<Name> = sides.map(|(_, side)| side.one("id")).collect();
    let draws = Draws(&sources.head().variants);
    let mut laid: Vec<Name> = Vec::new();
    let mut faults = Vec::new();
    for (file, trap) in sources.lines_of("things", "trap") {
        let mut fault = |slip| faults.push(file.fault(trap.node.line, Breach::Trap(slip)));
        // A cast without a side is told as such.
        if !sides.is_empty() && sides.is_subset(&spared(trap)) {
            let trap = trap.one("id");
            fault(TrapSlip::CatchesNobody { trap });
        }
        let before = laid.len();
        for point in trap.one::<Vec<Name>>("at") {
            let is_there = |other: &Name| draws.can_be_same(&[other.as_str()], &[point.as_str()]);
            if laid.iter().any(is_there) {
                let (trap, point) = (trap.one("id"), point.clone());
                fault(TrapSlip::OnAnother { trap, point });
            }
            laid.push(point);
        }
        let room = usize::from(TRAPS);
        if before <= room && laid.len() > room {
            fault(TrapSlip::TooMany { places: laid.len() });
        }
    }
    faults.extend(comers::faults(sources));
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
                "the traps have {places} places with this line, and the game holds {TRAPS} of them in a match"
            ),
            TrapSlip::WhereTheyComeIn {
                trap,
                point,
                side,
                at,
            } => write!(
                f,
                "'{trap}' lies at '{point}', within {TRAP_REACH_M} m of '{at}', where somebody of the side '{side}' comes \
                 in: it would go off under them"
            ),
            TrapSlip::OnAnother { trap, point } => write!(
                f,
                "a trap lies at '{point}' already, or can in a way the options are drawn: '{trap}' would lie on it"
            ),
        }
    }
}
