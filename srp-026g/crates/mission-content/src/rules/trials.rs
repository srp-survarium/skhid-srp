//! The tests of a mission: each is for a match that the mission takes, at a level that it offers, with draws that it
//! can make; and a player says his word to a friend.

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use mission::Name;
use mission::words::ThingKind;

use super::{Breach, men};
use crate::files::{FileFault, Sources};
use crate::read::Given;
use crate::trial;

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
    /// The test has a thing lie where it has no place.
    NotAPlace { thing: Name, point: Name },
    /// The test says twice where this thing lies.
    LaidTwice(Name),
    /// A player would search what is no stash.
    NotAStash(Name),
    /// The test names a player that its run has not.
    NoSuchPlayer { player: u8, humans: i64 },
    /// A player is to fall, or to be helped up, in a run of one: nobody is there to help.
    NobodyToHelp,
}

pub(super) fn faults(sources: &Sources) -> Vec<FileFault> {
    let head = sources.head();
    let taken = head.humans;
    let (least, most) = (taken.least, taken.most);
    let foes = foes(sources);
    let places = places(sources);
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
        let mut laid = BTreeSet::new();
        for line in test.block().all("lies") {
            let (thing, point): (Name, Name) = (line.one("t"), line.one("p"));
            let has_it = places.of(&thing).is_none_or(|at| places.may_be(&point, at));
            if !has_it {
                told(line, TrialSlip::NotAPlace { thing: thing.clone(), point });
            }
            if !laid.insert(thing.clone()) {
                told(line, TrialSlip::LaidTwice(thing));
            }
        }
        let acts = test
            .block()
            .at_most_once("do")
            .into_iter()
            .flat_map(|line| line.block().every());
        let hints = test
            .block()
            .all("at")
            .flat_map(|stage| stage.block().every());
        for line in acts.chain(hints) {
            match line.word() {
                "tell" => {
                    let character: Name = line.one("c");
                    if foes.contains(&character) {
                        told(line, TrialSlip::Foe(character));
                    }
                }
                "search" => {
                    let stash: Name = line.one("s");
                    if !places.stashes.contains(&stash) {
                        told(line, TrialSlip::NotAStash(stash));
                    }
                }
                word @ ("fall" | "help" | "disconnect") => {
                    let player = trial::player(line);
                    if i64::from(player) > humans {
                        told(line, TrialSlip::NoSuchPlayer { player, humans });
                    } else if word != "disconnect" && humans < 2 {
                        told(line, TrialSlip::NobodyToHelp);
                    }
                }
                _ => {}
            }
        }
    }
    faults
}

/// Where the mission's things may lie.
struct Places {
    /// The places of each thing, as its line writes them.
    of_things: BTreeMap<Name, Vec<Name>>,
    stashes: BTreeSet<Name>,
    /// The names that stand for another with each option of a variant.
    aliases: BTreeSet<Name>,
}

impl Places {
    fn of(&self, thing: &Name) -> Option<&[Name]> {
        self.of_things.get(thing).map(Vec::as_slice)
    }

    /// Whether the point can be one of these places. Where an alias stands for either, only a match knows.
    fn may_be(&self, point: &Name, places: &[Name]) -> bool {
        places.contains(point) || self.aliases.contains(point) || places.iter().any(|place| self.aliases.contains(place))
    }
}

fn places(sources: &Sources) -> Places {
    let things = sources.lines_of("things", "thing").map(|(_, thing)| thing);
    let mut places = Places {
        of_things: BTreeMap::new(),
        stashes: BTreeSet::new(),
        aliases: sources
            .head()
            .variants
            .iter()
            .flat_map(|variant| &variant.options)
            .flat_map(|option| &option.aliases)
            .map(|alias| alias.name.clone())
            .collect(),
    };
    for thing in things {
        let name: Name = thing.one("id");
        if thing.one::<ThingKind>("kind") == ThingKind::Stash {
            places.stashes.insert(name.clone());
        }
        places.of_things.insert(name, thing.one("at"));
    }
    places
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
            TrialSlip::NotAPlace { thing, point } => {
                write!(f, "the thing '{thing}' has no place '{point}'")
            }
            TrialSlip::LaidTwice(thing) => {
                write!(f, "the test says twice where the thing '{thing}' lies")
            }
            TrialSlip::NotAStash(thing) => write!(f, "'{thing}' is no stash: it is not searched"),
            TrialSlip::NoSuchPlayer { player, humans } => {
                write!(f, "player {player} in a test with humans={humans}")
            }
            TrialSlip::NobodyToHelp => f.write_str("a player is helped up by another, and this test has one player"),
            TrialSlip::Foe(character) => write!(
                f,
                "'{character}' fights the players: a player's word is for a friend"
            ),
        }
    }
}
