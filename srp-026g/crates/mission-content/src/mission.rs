//! `mission.kdl`: the head of a mission.

#[cfg(test)]
mod tests;

use std::fmt;

use crate::check::check;
use crate::forms::Format;
use crate::read::Given;
use crate::{Fault, Metres, Name, Seconds, format, kdl};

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
}

/// What the lists call the lines of this file.
const FILE: &str = "mission-file";

/// The most players a mission has places for.
const MOST_HUMANS: i64 = 3;

/// The head in the text of a `mission.kdl`.
pub fn read(text: &str) -> Result<Mission, Vec<Fault>> {
    let nodes = kdl::read(text)?;
    let format = format::read(&nodes).map_err(|fault| vec![fault])?;
    let mission = check(&nodes, FILE, format, 1)?.once("mission");
    let block = mission.block();

    let mut faults = Vec::new();
    let humans = humans(block.once("humans")).map_err(|fault| faults.push(fault));
    let facts = block
        .all("fact")
        .filter_map(|line| fact(line).map_err(|fault| faults.push(fault)).ok())
        .collect();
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
        }
    }
}
