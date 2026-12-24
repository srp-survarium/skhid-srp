//! Whose side the players are on.

use std::fmt;

use mission::Name;

use super::Breach;
use super::draws::Draws;
use crate::files::{FileFault, Sources};
use crate::forms::StepKind;
use crate::read::{Given, Mention};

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
    /// A template group has a person of its own: waves make its people.
    PeopleInTemplate { group: Name },
    /// A mix in a group that no wave draws from.
    MixOfNoTemplate { group: Name },
    /// A wave of a group that has no mix to draw its people from.
    WaveOfNoMix { group: Name },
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
    faults.extend(templates(sources));
    faults.extend(waves(sources));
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

/// A template group has a mix and no people; any other group has people and no mix.
fn templates(sources: &Sources) -> Vec<FileFault> {
    let slips = sources.groups().filter_map(|(file, group)| {
        let name: Name = group.one("id");
        let block = group.block();
        let has = |word| block.all(word).next().is_some();
        let slip = match group.flag("template") {
            true if has("character") || has("characters") => {
                CastSlip::PeopleInTemplate { group: name }
            }
            false if has("mix") => CastSlip::MixOfNoTemplate { group: name },
            true | false => return None,
        };
        Some(file.fault(group.node.line, Breach::Cast(slip)))
    });
    slips.collect()
}

/// Every group that a wave can stand for has a mix.
fn waves(sources: &Sources) -> Vec<FileFault> {
    let mixed: Vec<Name> = sources
        .groups()
        .filter(|(_, group)| group.flag("template") && group.block().all("mix").next().is_some())
        .map(|(_, group)| group.one("id"))
        .collect();
    let draws = Draws(&sources.head().variants);
    let mut faults = Vec::new();
    for file in sources.own_files() {
        let lines = file.checked.lines().deep().into_iter();
        for wave in lines.filter(|line| line.step() == Some(StepKind::Wave)) {
            faults.extend(without_mix(wave, &mixed, draws).map(|group| {
                let slip = CastSlip::WaveOfNoMix { group };
                file.fault(wave.node.line, Breach::Cast(slip))
            }));
        }
    }
    faults
}

fn without_mix(wave: Given, mixed: &[Name], draws: Draws) -> Option<Name> {
    let Mention(word) = wave.one("g");
    let mut names = draws.names(&word).into_iter();
    let none = names.find(|name| !mixed.iter().any(|own| own.as_str() == *name))?;
    Name::new(none)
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
            CastSlip::PeopleInTemplate { group } => write!(
                f,
                "the template group '{group}' has nobody of its own: waves make its people, from its mix"
            ),
            CastSlip::MixOfNoTemplate { group } => write!(
                f,
                "mix is the people of a template group, and '{group}' is none: it needs template=#true"
            ),
            CastSlip::WaveOfNoMix { group } => write!(
                f,
                "a wave brings new people of a template group with a mix, and '{group}' has none"
            ),
        }
    }
}
