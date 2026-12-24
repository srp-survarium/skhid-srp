//! `mission.kdl`: the head of a mission.

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use mission::{Alias, Choice, Distances, Fact, Head, Humans, Name, Variant};

use crate::Fault;
use crate::read::{Given, Lines};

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

/// The head in the lines of a `mission.kdl`.
pub(crate) fn read(file: Lines) -> Result<Head, Vec<Fault>> {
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
    Ok(Head {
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
