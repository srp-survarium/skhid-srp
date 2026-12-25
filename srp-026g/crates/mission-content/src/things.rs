//! `things.kdl`: what a mission puts at places of its map.

#[cfg(test)]
pub(crate) mod tests;

use std::collections::{BTreeMap, BTreeSet};

use mission::things::{Carried, Levers, Stash, Target, Trap};
use mission::words::{ShownHow, ThingKind};
use mission::{Name, Seconds, Text};

use crate::Fault;
use crate::definitions::Definitions;
use crate::unfit::Unfit;
use crate::forms::HurtBy;
use crate::read::Given;
use crate::reader::Reader;

/// So long a thing is taken up and put down if its line does not say.
const HANDLING: Seconds = Seconds(3.0);
/// So long a stash is searched if its line does not say.
const SEARCH: Seconds = Seconds(3.0);

/// A thing of one of the kinds that are built.
enum Thing {
    Carried(Carried),
    Stash(Stash),
    Levers(Levers),
}

/// The things of a mission by their kinds.
#[derive(Default)]
pub(crate) struct ThingsOf {
    pub carried: BTreeMap<Name, Carried>,
    pub stashes: BTreeMap<Name, Stash>,
    pub levers: BTreeMap<Name, Levers>,
}

/// The things that are carried, the stashes and the levers. The other kinds are not built yet.
pub(crate) fn things(definitions: &mut Definitions) -> ThingsOf {
    let mut things = ThingsOf::default();
    for (name, thing) in definitions.told("things", "thing", of_thing) {
        match thing {
            Some(Thing::Carried(thing)) => {
                things.carried.insert(name, thing);
            }
            Some(Thing::Stash(stash)) => {
                things.stashes.insert(name, stash);
            }
            Some(Thing::Levers(levers)) => {
                things.levers.insert(name, levers);
            }
            None => {}
        }
    }
    things
}

/// None: a thing of another kind.
fn of_thing(reader: &mut Reader, line: Given) -> Option<Thing> {
    match line.one::<ThingKind>("kind") {
        ThingKind::Carried => Some(Thing::Carried(carried(reader, line))),
        ThingKind::Stash => Some(Thing::Stash(stash(reader, line))),
        ThingKind::Levers => levers(reader, line).map(Thing::Levers),
        _ => {
            reader.not_yet(line);
            None
        }
    }
}

fn carried(reader: &mut Reader, line: Given) -> Carried {
    reader.not_yet_values(line, &["within", "copies", "together"]);
    // Both hands are the one way of carrying that the lists give, whether it is said or not.
    line.has("hands");
    let shown = line.at_most_one("shown");
    if let Some(ShownHow::Area | ShownHow::Hidden) = shown {
        let form = Unfit::NotYet("thing shown=<not exact>".to_owned());
        reader.fault(Fault::new(line.node.line, form));
    }
    Carried {
        at: line.one("at"),
        model: line.at_most_one("model"),
        title: line.at_most_one("title"),
        shown,
        task: line.at_most_one("task"),
        seconds: line.at_most_one("seconds").unwrap_or(HANDLING),
        carriers: reader.several(line, "carriers"),
        deliver: line.at_most_one("deliver"),
        strike: line.flag("strike"),
    }
}

/// Whatever else a line can say of a stash than its places and the time of its search is not built yet.
fn stash(reader: &mut Reader, line: Given) -> Stash {
    let unbuilt = ["model", "title", "shown", "within", "task", "carriers", "hands", "strike", "deliver", "copies", "together"];
    reader.not_yet_values(line, &unbuilt);
    for inner in line.block().every() {
        reader.not_yet(inner);
    }
    Stash { at: line.one("at"), seconds: line.at_most_one("seconds").unwrap_or(SEARCH) }
}

/// None: a line that lacks what makes them levers.
fn levers(reader: &mut Reader, line: Given) -> Option<Levers> {
    let unbuilt = ["model", "shown", "within", "task", "carriers", "hands", "strike", "deliver", "copies"];
    reader.not_yet_values(line, &unbuilt);
    for inner in line.block().every() {
        reader.not_yet(inner);
    }
    let at: Vec<Name> = line.one("at");
    let together: Option<Seconds> = line.at_most_one("together");
    let title: Option<Text> = line.at_most_one("title");
    let mut fault = |unfit| reader.fault(Fault::new(line.node.line, unfit));
    if !(2..=3).contains(&at.len()) {
        fault(Unfit::LeverPlaces(at.len()));
    }
    if together.is_none() {
        fault(Unfit::LeversLack("together"));
    }
    if title.is_none() {
        fault(Unfit::LeversLack("title"));
    }
    let seconds = line.at_most_one("seconds").unwrap_or(HANDLING);
    Some(Levers { at, seconds, together: together?, title: title? })
}

pub(crate) fn traps(definitions: &mut Definitions) -> BTreeMap<Name, Trap> {
    definitions.files("things", |reader, lines| {
        reader.not_yet_lines(lines, &["door", "effect"]);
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
