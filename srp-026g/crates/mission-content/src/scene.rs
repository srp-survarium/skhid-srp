//! The scenes of a mission that play in the match.

#[cfg(test)]
pub(crate) mod tests;

use std::collections::{BTreeMap, BTreeSet};

use mission::Name;
use mission::scene::{Dead, Scene};
use mission::words::{Audience, IfNobody};

use crate::definitions::Definitions;
use crate::{Fault, Unfit};
use crate::read::{Given, Lines};
use crate::reader::Reader;
use crate::story::steps_among;
use crate::talk::{away, fight, steps_of};

/// The lines of a scene that set it up; all others in its block are its steps.
const SETTINGS: [&str; 6] = [
    "actors", "role", "on-fight", "on-away", "on-dead", "cleanup",
];

pub(crate) fn read(definitions: &mut Definitions) -> BTreeMap<Name, Scene> {
    definitions.told("scene-file", "scene", |reader, line| {
        let block = line.block();
        Scene {
            heard: line.at_most_one("heard").unwrap_or(Audience::Near),
            roles: {
                // A scene of the world has no forms of its own for an empty part yet.
                if !may_miss(block).is_empty() {
                    reader.fault(Fault::new(line.node.line, Unfit::NotYet("if-nobody=without in a scene".to_owned())));
                }
                roles(reader, block)
            },
            actors: actors(block),
            on_fight: block.at_most_once("on-fight").map(fight),
            on_away: block.at_most_once("on-away").map(away),
            on_dead: block.at_most_once("on-dead").map(dead),
            cleanup: steps_of(reader, block.at_most_once("cleanup")),
            steps: steps_among(reader, block.without(&SETTINGS)),
        }
    })
}

pub(crate) fn dead(line: Given) -> Dead {
    Dead {
        does: line.at_most_one("mode"),
        goto: line.at_most_one("goto"),
    }
}

pub(crate) fn actors(block: Lines) -> Vec<Name> {
    let actors = block.at_most_once("actors");
    actors.map_or_else(Vec::new, |line| line.many("a"))
}

/// The parts that may go without a man.
pub(crate) fn may_miss(block: Lines) -> BTreeSet<Name> {
    let lines = block.all("role").filter(|line: &Given| {
        line.at_most_one::<IfNobody>("if-nobody") == Some(IfNobody::Without)
    });
    lines.map(|line| line.one("id")).collect()
}

/// The post of each part.
pub(crate) fn roles(reader: &mut Reader, block: Lines) -> BTreeMap<Name, Name> {
    let lines = block.all("role");
    let roles = lines.filter_map(|line: Given| {
        // Any one of a group is not built.
        reader.not_yet_values(line, &["any-of"]);
        let post = line.at_most_one("holder-of")?;
        Some((line.one("id"), post))
    });
    roles.collect()
}
