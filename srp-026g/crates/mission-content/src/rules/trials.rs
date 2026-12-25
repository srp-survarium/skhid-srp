//! The tests of a mission: each is for a match that the mission takes, at a level that it offers, with draws that it
//! can make; and a player says his word to a friend.

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::fmt;

use mission::Name;

use super::{Breach, men};
use crate::files::{FileFault, Sources};
use crate::read::Given;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrialSlip {
    /// A run of so many players could never be made.
    Players { humans: i64, least: i64, most: i64 },
    /// The mission is not played at this level.
    Level(Name),
    /// The variant has no such option.
    Option { variant: Name, option: Name },
    /// The test names an option of this variant twice.
    DrawnTwice(Name),
    /// A player would say his word to one who fights the players.
    Foe(Name),
}

pub(super) fn faults(sources: &Sources) -> Vec<FileFault> {
    let head = sources.head();
    let taken = head.humans;
    let (least, most) = (taken.least, taken.most);
    let foes = foes(sources);
    let mut faults = Vec::new();
    for (file, test) in sources.lines_of("test-file", "test") {
        let mut told =
            |line: Given, slip| faults.push(file.fault(line.node.line, Breach::Trial(slip)));
        let humans: i64 = test.one("humans");
        if !(least..=most).contains(&humans) {
            told(
                test,
                TrialSlip::Players {
                    humans,
                    least,
                    most,
                },
            );
        }
        let level: Option<Name> = test.at_most_one("difficulty");
        if let Some(level) = level.filter(|level| !head.difficulties.contains(level)) {
            told(test, TrialSlip::Level(level));
        }
        let mut drawn = BTreeSet::new();
        for line in test.block().all("draw") {
            let (variant, option): (Name, Name) = (line.one("v"), line.one("o"));
            let own = head.variants.iter().find(|one| one.name == variant);
            if own.is_some_and(|own| own.options.iter().all(|one| one.name != option)) {
                told(
                    line,
                    TrialSlip::Option {
                        variant: variant.clone(),
                        option,
                    },
                );
            }
            if !drawn.insert(variant.clone()) {
                told(line, TrialSlip::DrawnTwice(variant));
            }
        }
        let hints = test
            .block()
            .all("at")
            .flat_map(|stage| stage.block().every());
        for line in hints.filter(|line| line.word() == "tell") {
            let character: Name = line.one("c");
            if foes.contains(&character) {
                told(line, TrialSlip::Foe(character));
            }
        }
    }
    faults
}

/// The characters of the sides that are hostile to the players at the start.
fn foes(sources: &Sources) -> BTreeSet<Name> {
    let Some(cast) = men::sides(sources) else {
        return BTreeSet::new();
    };
    let foes = cast.foes();
    let groups = sources
        .groups()
        .filter(|(_, group)| foes.contains(&group.one::<Name>("side")));
    let characters = groups.flat_map(|(_, group)| group.block().all("character"));
    characters.map(|line| line.one("id")).collect()
}

impl fmt::Display for TrialSlip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TrialSlip::Players {
                humans,
                least,
                most,
            } => {
                write!(
                    f,
                    "a test with humans={humans}, and the mission takes {least} to {most} players"
                )
            }
            TrialSlip::Level(level) => write!(
                f,
                "a test at '{level}', a difficulty that the mission does not offer"
            ),
            TrialSlip::Option { variant, option } => {
                write!(f, "the variant '{variant}' has no option '{option}'")
            }
            TrialSlip::DrawnTwice(variant) => {
                write!(f, "the test draws the variant '{variant}' twice")
            }
            TrialSlip::Foe(character) => write!(
                f,
                "'{character}' fights the players: a player's word is for a friend"
            ),
        }
    }
}
