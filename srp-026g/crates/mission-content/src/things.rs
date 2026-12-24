//! `things.kdl`: what a mission puts at places of its map.

#[cfg(test)]
pub(crate) mod tests;

use std::collections::{BTreeMap, BTreeSet};

use mission::Name;
use mission::things::Trap;

use crate::definitions::Definitions;
use crate::read::Given;

pub(crate) fn traps(definitions: &mut Definitions) -> BTreeMap<Name, Trap> {
    definitions.files("things", |reader, lines| {
        reader.not_yet_lines(lines, &["thing", "door", "effect", "target"]);
    });
    definitions.told("things", "trap", |reader, line| {
        reader.not_yet_values(line, &["told"]);
        Trap {
            at: line.one("at"),
            spares: spared(line),
        }
    })
}

/// The sides whose men the `trap` does not catch: those that it names, or else the one that laid it by the story.
pub(crate) fn spared(trap: Given) -> BTreeSet<Name> {
    let spares: Option<Vec<Name>> = trap.at_most_one("spares");
    let of: Option<Name> = trap.at_most_one("of");
    BTreeSet::from_iter(spares.unwrap_or_else(|| of.into_iter().collect()))
}
