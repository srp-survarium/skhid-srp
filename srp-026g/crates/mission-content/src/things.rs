//! `things.kdl`: what a mission puts at places of its map.

#[cfg(test)]
pub(crate) mod tests;

use std::collections::{BTreeMap, BTreeSet};

use mission::Name;
use mission::things::{Target, Trap};

use crate::Fault;
use crate::definitions::Definitions;
use crate::unfit::Unfit;
use crate::forms::HurtBy;
use crate::read::Given;
use crate::reader::Reader;

pub(crate) fn traps(definitions: &mut Definitions) -> BTreeMap<Name, Trap> {
    definitions.files("things", |reader, lines| {
        reader.not_yet_lines(lines, &["thing", "door", "effect"]);
    });
    definitions.told("things", "trap", |_, line| {
        let told: Option<Vec<Name>> = line.at_most_one("told");
        Trap {
            at: line.one("at"),
            spares: spared(line),
            told: BTreeSet::from_iter(told.unwrap_or_default()),
        }
    })
}

/// The targets that are built: hurt by work, at one place.
pub(crate) fn targets(definitions: &mut Definitions) -> BTreeMap<Name, Target> {
    let targets = definitions.told("things", "target", target);
    targets.into_iter().filter_map(|(name, target)| Some((name, target?))).collect()
}

fn target(reader: &mut Reader, line: Given) -> Option<Target> {
    reader.not_yet_values(line, &["life", "model", "wrecked"]);
    let not_yet = |reader: &mut Reader, what: &str| reader.fault(Fault::new(line.node.line, Unfit::NotYet(what.to_owned())));
    match line.at_most_one("hurt-by") {
        None | Some(HurtBy::Work) => {}
        Some(HurtBy::Fire) => not_yet(reader, "target hurt-by=fire"),
        Some(HurtBy::Both) => not_yet(reader, "target hurt-by=both"),
    }
    let places: Vec<Name> = line.one("at");
    let [at] = places.as_slice() else {
        not_yet(reader, "a target at several places");
        return None;
    };
    // The lists hold it to 1 to 9.
    let lives: i64 = line.one("lives");
    Some(Target {
        at: at.clone(),
        title: line.one("title"),
        lives: u8::try_from(lives).ok()?,
        mend: line.at_most_one("mend"),
        work: line.at_most_one("work"),
        of: line.at_most_one("of"),
        task: line.at_most_one("task"),
    })
}

/// The sides whose men the `trap` does not catch: those that it names, or else the one that laid it by the story.
pub(crate) fn spared(trap: Given) -> BTreeSet<Name> {
    let spares: Option<Vec<Name>> = trap.at_most_one("spares");
    let of: Option<Name> = trap.at_most_one("of");
    BTreeSet::from_iter(spares.unwrap_or_else(|| of.into_iter().collect()))
}
