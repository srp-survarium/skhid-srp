//! `mission.kdl`: the head of a mission.

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::forms::Format;
use crate::read::{Given, Lines};
use crate::{Fault, Metres, Name, Seconds};

#[derive(Clone, Debug, PartialEq)]
pub struct Mission {
    pub format: Format,
    pub name: Name,
    pub version: i64,
    /// Its name on the card and in Tab.
    pub title: String,
    /// The story on the card.
    pub about: String,
    pub map: String,
    pub humans: Humans,
    /// Then the mission is lost.
    pub time_limit: Seconds,
    /// How often the squad may start again from a checkpoint.
    pub restarts: i64,
    /// The respawn group where the players begin.
    pub start: Name,
    /// The levels offered.
    pub difficulties: Vec<Name>,
    pub distances: Option<Distances>,
    pub facts: Vec<Fact>,
    pub variants: Vec<Variant>,
    /// The stages of the main line, the first one first.
    pub stages: Vec<Name>,
    /// The side tracks that run from the start.
    pub tracks: Vec<Name>,
    /// Silver on top of what a match against bots pays.
    pub bonus: Option<i64>,
}

/// How many may play it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Humans {
    pub least: i64,
    pub most: i64,
}

/// Who gets a body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Distances {
    pub near: Option<Metres>,
    pub far: Option<Metres>,
    /// The bodies owed to each player's surroundings.
    pub floor: Option<i64>,
}

/// A whole number the mission keeps; `min <= start <= max`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fact {
    pub name: Name,
    pub start: i64,
    pub min: i64,
    pub max: i64,
}

/// One of its options is drawn when the match starts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Variant {
    pub name: Name,
    pub options: Vec<Choice>,
}

/// An option of a variant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub name: Name,
    /// None: as often as the others.
    pub weight: Option<i64>,
    pub aliases: Vec<Alias>,
}

/// Another name for a thing, while its option is the one drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Alias {
    pub name: Name,
    pub names: Name,
}

/// What the lists allow and a mission cannot be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unfit {
    Humans(Humans),
    FactBounds(Fact),
    FactStart(Fact),
    /// The option does not give an alias that another option of its variant gives.
    LacksAlias {
        option: Name,
        alias: Name,
    },
    /// An alias that this option or another variant has given already, at the line `first`.
    AliasTwice {
        alias: Name,
        first: u32,
    },
}

/// The most players a mission has places for.
const MOST_HUMANS: i64 = 3;

/// The head in the lines of a `mission.kdl` of this `format`.
pub(crate) fn read(file: Lines, format: Format) -> Result<Mission, Vec<Fault>> {
    let mission = file.once("mission");
    let block = mission.block();

    let mut faults = Vec::new();
    let humans = humans(block.once("humans")).map_err(|fault| faults.push(fault));
    let facts = block
        .all("fact")
        .filter_map(|line| fact(line).map_err(|fault| faults.push(fault)).ok())
        .collect();
    faults.extend(aliases(block));
    let (Ok(humans), []) = (humans, faults.as_slice()) else {
        return Err(faults);
    };
    Ok(Mission {
        format,
        name: mission.one("id"),
        version: mission.one("version"),
        title: block.once("title").one("t"),
        about: block.once("about").one("t"),
        map: block.once("map").one("id"),
        humans,
        time_limit: block.once("time-limit").one("s"),
        restarts: block.once("restarts").one("n"),
        start: block.once("start").one("at"),
        difficulties: block.once("difficulties").many("d"),
        distances: block.at_most_once("distances").map(|line| Distances {
            near: line.at_most_one("near"),
            far: line.at_most_one("far"),
            floor: line.at_most_one("floor"),
        }),
        facts,
        variants: block.all("variant").map(variant).collect(),
        stages: block.once("stages").many("s"),
        tracks: block
            .at_most_once("tracks")
            .map_or_else(Vec::new, |line| line.many("t")),
        bonus: block.at_most_once("pay").map(|line| line.one("bonus")),
    })
}

fn humans(line: Given) -> Result<Humans, Fault> {
    let humans = Humans {
        least: line.one("least"),
        most: line.one("most"),
    };
    if 1 <= humans.least && humans.least <= humans.most && humans.most <= MOST_HUMANS {
        Ok(humans)
    } else {
        Err(Fault::new(line.node.line, Unfit::Humans(humans)))
    }
}

fn fact(line: Given) -> Result<Fact, Fault> {
    let fact = Fact {
        name: line.one("id"),
        start: line.one("start"),
        min: line.one("min"),
        max: line.one("max"),
    };
    if fact.min > fact.max {
        Err(Fault::new(line.node.line, Unfit::FactBounds(fact)))
    } else if !(fact.min..=fact.max).contains(&fact.start) {
        Err(Fault::new(line.node.line, Unfit::FactStart(fact)))
    } else {
        Ok(fact)
    }
}

/// Whatever is drawn, an alias stands for one thing: every option of its variant gives it, once, and no other
/// variant does.
fn aliases(mission: Lines) -> Vec<Fault> {
    let mut faults = Vec::new();
    let mut of_others = BTreeMap::new();
    for variant in mission.all("variant") {
        let mut of_this = BTreeMap::new();
        for option in variant.block().all("option") {
            let mut given = of_others.clone();
            for (alias, line) in aliases_of(option) {
                of_this.entry(alias.clone()).or_insert(line);
                if let Some(first) = given.insert(alias.clone(), line) {
                    faults.push(Fault::new(line, Unfit::AliasTwice { alias, first }));
                }
            }
        }
        for option in variant.block().all("option") {
            let given: BTreeSet<Name> = aliases_of(option).map(|(alias, _)| alias).collect();
            for alias in of_this.keys().filter(|alias| !given.contains(*alias)) {
                let lacks = Unfit::LacksAlias {
                    option: option.one("id"),
                    alias: alias.clone(),
                };
                faults.push(Fault::new(option.node.line, lacks));
            }
        }
        of_others.extend(of_this);
    }
    faults
}

/// The aliases an option gives, with their lines.
fn aliases_of(option: Given) -> impl Iterator<Item = (Name, u32)> {
    let lines = option.block().all("let");
    lines.map(|line| (line.one("alias"), line.node.line))
}

fn variant(line: Given) -> Variant {
    let alias = |line: Given| Alias {
        name: line.one("alias"),
        names: line.one("is"),
    };
    let choice = |line: Given| Choice {
        name: line.one("id"),
        weight: line.at_most_one("weight"),
        aliases: line.block().all("let").map(alias).collect(),
    };
    Variant {
        name: line.one("id"),
        options: line.block().all("option").map(choice).collect(),
    }
}

impl fmt::Display for Unfit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Unfit::Humans(Humans { least, most }) => {
                write!(
                    f,
                    "humans {least} {most}: one to three players, the least first"
                )
            }
            Unfit::FactBounds(Fact { name, min, max, .. }) => {
                write!(
                    f,
                    "the fact '{name}': its least ({min}) is above its most ({max})"
                )
            }
            Unfit::FactStart(Fact {
                name,
                start,
                min,
                max,
            }) => {
                write!(
                    f,
                    "the fact '{name}' starts at {start}, outside its range {min} to {max}"
                )
            }
            Unfit::LacksAlias { option, alias } => {
                write!(
                    f,
                    "the option '{option}' does not give the alias '{alias}', and another option of its variant does"
                )
            }
            Unfit::AliasTwice { alias, first } => {
                write!(
                    f,
                    "the alias '{alias}' is given twice (first at line {first}): once in each option of one variant"
                )
            }
        }
    }
}
