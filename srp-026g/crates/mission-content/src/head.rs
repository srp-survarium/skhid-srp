//! `mission.kdl`: the head of a mission.

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};

use mission::{Alias, Choice, Distances, Fact, Head, Humans, Name, Outcome, Variant};

use crate::condition::Written;
use crate::definitions::Definitions;
use crate::read::{Given, Lines};
use crate::{Fault, Unfit};

/// The most players a mission has places for.
const MOST_HUMANS: i64 = 3;

/// The most restarts a mission may ask for: a match counts them in eight bits.
const MOST_RESTARTS: i64 = u8::MAX as i64;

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
    let restarts = restarts(block.once("restarts")).map_err(|fault| faults.push(fault));
    let (Ok(humans), Ok(restarts), []) = (humans, restarts, faults.as_slice()) else {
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
        restarts,
        start: block.once("start").one("at"),
        light: block.at_most_once("light").map(|line| line.one("n")),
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
        left_behind: block.at_most_once("left-behind").map(|line| line.one("m")),
        outcomes: Vec::new(),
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

fn restarts(line: Given) -> Result<i64, Fault> {
    let restarts = line.one("n");
    if (0..=MOST_RESTARTS).contains(&restarts) {
        Ok(restarts)
    } else {
        Err(Fault::new(line.node.line, Unfit::Restarts(restarts)))
    }
}

pub(crate) fn outcomes(definitions: &mut Definitions) -> Vec<Outcome> {
    definitions
        .files("mission-file", |reader, file| {
            file.once("mission")
                .block()
                .all("outcome")
                .map(|line| {
                    let written: Written = line.one("if");
                    let when: Option<Written> = line.at_most_one("when");
                    Outcome {
                        label: line.one("label"),
                        condition: reader.condition(&written),
                        good: line.one("good"),
                        other: line.one("other"),
                        when: when.as_ref().map(|written| reader.condition(written)),
                    }
                })
                .collect::<Vec<_>>()
        })
        .into_iter()
        .flatten()
        .collect()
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
