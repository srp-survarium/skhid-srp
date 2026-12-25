//! `things.kdl`: what a mission puts at places of its map.

#[cfg(test)]
pub(crate) mod tests;

use std::collections::{BTreeMap, BTreeSet};

use mission::things::{Carried, Target, Trap};
use mission::words::{ShownHow, ThingKind};
use mission::{Name, Seconds};

use crate::Fault;
use crate::definitions::Definitions;
use crate::unfit::Unfit;
use crate::forms::HurtBy;
use crate::read::Given;
use crate::reader::Reader;

/// So long a thing is taken up and put down if its line does not say.
const HANDLING: Seconds = Seconds(3.0);

/// The things that are carried. The other kinds are not built yet.
pub(crate) fn carried(definitions: &mut Definitions) -> BTreeMap<Name, Carried> {
    let things = definitions.told("things", "thing", of_thing);
    things.into_iter().filter_map(|(name, thing)| Some((name, thing?))).collect()
}

/// None: a thing of another kind.
fn of_thing(reader: &mut Reader, line: Given) -> Option<Carried> {
    if line.one::<ThingKind>("kind") != ThingKind::Carried {
        reader.not_yet(line);
        return None;
    }
    reader.not_yet_values(line, &["within", "copies", "together"]);
    // Both hands are the one way of carrying that the lists give, whether it is said or not.
    line.has("hands");
    let shown = line.at_most_one("shown");
    if let Some(ShownHow::Area | ShownHow::Hidden) = shown {
        let form = Unfit::NotYet("thing shown=<not exact>".to_owned());
        reader.fault(Fault::new(line.node.line, form));
    }
    Some(Carried {
        at: line.one("at"),
        model: line.at_most_one("model"),
        title: line.at_most_one("title"),
        shown,
        task: line.at_most_one("task"),
        seconds: line.at_most_one("seconds").unwrap_or(HANDLING),
        carriers: reader.several(line, "carriers"),
        deliver: line.at_most_one("deliver"),
        strike: line.flag("strike"),
    })
}

pub(crate) fn traps(definitions: &mut Definitions) -> BTreeMap<Name, Trap> {
    definitions.files("things", |reader, lines| {
        reader.not_yet_lines(lines, &["door", "effect"]);
    });
    definitions.told("things", "trap", |reader, line| {
        reader.not_yet_values(line, &["told"]);
        Trap {
            at: line.one("at"),
            spares: spared(line),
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
