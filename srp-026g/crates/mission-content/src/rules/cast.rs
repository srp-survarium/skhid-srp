//! Whose side the players are on.

use std::fmt;

use mission::Name;

use super::Breach;
use crate::files::{FileFault, Sources};

/// So many sides a mission has at the most: a trap keeps a bit for each side that it spares, all of them in one byte of
/// the match's options.
const MOST_SIDES: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CastSlip {
    /// No side is the players' own.
    NoPlayers,
    /// The side at this line is theirs already.
    TwoForPlayers { first: u32 },
    /// The first side for which there is no room, of so many.
    TooManySides { side: Name, sides: usize },
}

pub(super) fn faults(sources: &Sources) -> Vec<FileFault> {
    let mut faults = Vec::new();
    let casts = sources.own_files();
    let casts = casts.filter(|file| file.checked.block() == "cast");
    let sides = casts.flat_map(|file| {
        let sides = file.checked.lines().all("side");
        sides.map(move |side| (file, side))
    });
    let sides: Vec<_> = sides.collect();
    if let Some((file, side)) = sides.get(MOST_SIDES) {
        let slip = CastSlip::TooManySides {
            side: side.one("id"),
            sides: sides.len(),
        };
        faults.push(file.fault(side.node.line, Breach::Cast(slip)));
    }
    let mut first = None;
    for (file, side) in sides.iter().filter(|(_, side)| side.flag("with-players")) {
        let line = side.node.line;
        match first {
            Some(first) => {
                let slip = CastSlip::TwoForPlayers { first };
                faults.push(file.fault(line, Breach::Cast(slip)));
            }
            None => first = Some(line),
        }
    }
    if first.is_none() {
        let head = sources.head_file();
        let line = head.checked.lines().once("mission").node.line;
        faults.push(head.fault(line, Breach::Cast(CastSlip::NoPlayers)));
    }
    faults
}

impl fmt::Display for CastSlip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CastSlip::NoPlayers => f.write_str(
                "no side of the cast is the players' own: one of them needs with-players=#true",
            ),
            CastSlip::TwoForPlayers { first } => write!(
                f,
                "the players have a side already, at line {first}: only one can be their own"
            ),
            CastSlip::TooManySides { side, sides } => write!(
                f,
                "no room for the side '{side}': the cast has {sides}, and a mission has {MOST_SIDES} at the most, the players' own among them"
            ),
        }
    }
}
