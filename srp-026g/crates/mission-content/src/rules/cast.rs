//! Whose side the players are on.

use std::fmt;

use super::Breach;
use crate::files::{FileFault, Sources};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CastSlip {
    /// No side is the players' own.
    NoPlayers,
    /// The side at this line is theirs already.
    TwoForPlayers { first: u32 },
}

pub(super) fn faults(sources: &Sources) -> Vec<FileFault> {
    let mut faults = Vec::new();
    let mut first = None;
    let casts = sources.own_files();
    for file in casts.filter(|file| file.checked.block() == "cast") {
        let sides = file.checked.lines().all("side");
        for side in sides.filter(|side| side.flag("with-players")) {
            let line = side.node.line;
            match first {
                Some(first) => {
                    let slip = CastSlip::TwoForPlayers { first };
                    faults.push(file.fault(line, Breach::Cast(slip)));
                }
                None => first = Some(line),
            }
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
        }
    }
}
