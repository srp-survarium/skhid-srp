//! `things.kdl`: what a mission puts at places of its map.

#[cfg(test)]
pub(crate) mod tests;

use std::collections::{BTreeMap, BTreeSet};

use mission::{Name, Seconds};
use mission::things::{Stash, Trap};
use mission::words::ThingKind;

use crate::definitions::Definitions;
use crate::read::Given;
use crate::reader::Reader;

/// So long a stash is searched if its line does not say.
const SEARCH: Seconds = Seconds(3.0);

/// The stashes. What else these files have, but for the traps, is not built yet, and is told in the order of its lines.
pub(crate) fn stashes(definitions: &mut Definitions) -> BTreeMap<Name, Stash> {
    let read = definitions.files("things", |reader, lines| {
        let of_line = |line: Given| match line.word() {
            "thing" => Some((line.one::<Name>("id"), stash(reader, line)?)),
            "door" | "effect" | "target" => {
                reader.not_yet(line);
                None
            }
            _ => None,
        };
        lines.every().filter_map(of_line).collect::<Vec<_>>()
    });
    read.into_iter().flatten().collect()
}

/// The stash of this line. A thing of another kind, and whatever else a line can say of a stash, is not built yet.
fn stash(reader: &mut Reader, line: Given) -> Option<Stash> {
    if line.one::<ThingKind>("kind") != ThingKind::Stash {
        reader.not_yet(line);
        return None;
    }
    let unbuilt = ["model", "title", "shown", "within", "task", "carriers", "hands", "strike", "deliver", "copies", "together"];
    reader.not_yet_values(line, &unbuilt);
    for inner in line.block().every() {
        reader.not_yet(inner);
    }
    let seconds = line.at_most_one("seconds").unwrap_or(SEARCH);
    Some(Stash { at: line.one("at"), seconds })
}

pub(crate) fn traps(definitions: &mut Definitions) -> BTreeMap<Name, Trap> {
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
