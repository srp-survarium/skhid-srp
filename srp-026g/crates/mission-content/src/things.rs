//! `things.kdl`: what a mission puts at places of its map.

#[cfg(test)]
pub(crate) mod tests;

use std::collections::{BTreeMap, BTreeSet};

use mission::things::{Carried, Door, Effect, Find, Found, Levers, Named, Target, Trap};
use mission::words::{ShownHow, ThingKind};
use mission::{Name, Seconds, Text};

use crate::Fault;
use crate::definitions::Definitions;
use crate::unfit::Unfit;
use crate::forms::{DoorStarts, HurtBy};
use crate::read::Given;
use crate::reader::Reader;

/// So long a thing is taken up and put down if its line does not say.
const HANDLING: Seconds = Seconds(3.0);
/// So long a stash is searched, and a document or a key taken, if its line does not say.
const SEARCH: Seconds = Seconds(3.0);

/// A thing of one of the kinds that are built.
enum Thing {
    Carried(Carried),
    Find(Find),
    Levers(Levers),
}

/// The things of a mission by their kinds.
#[derive(Default)]
pub(crate) struct ThingsOf {
    pub carried: BTreeMap<Name, Carried>,
    pub finds: BTreeMap<Name, Find>,
    pub levers: BTreeMap<Name, Levers>,
}

/// The things that are carried, those that are found and the levers. The other kinds are not built yet.
pub(crate) fn things(definitions: &mut Definitions) -> ThingsOf {
    let mut things = ThingsOf::default();
    for (name, thing) in definitions.told("things", "thing", of_thing) {
        match thing {
            Some(Thing::Carried(thing)) => {
                things.carried.insert(name, thing);
            }
            Some(Thing::Find(find)) => {
                things.finds.insert(name, find);
            }
            Some(Thing::Levers(levers)) => {
                things.levers.insert(name, levers);
            }
            None => {}
        }
    }
    things
}

/// None: a thing of another kind, or one that lacks what players need of it.
fn of_thing(reader: &mut Reader, line: Given) -> Option<Thing> {
    match line.one::<ThingKind>("kind") {
        ThingKind::Carried => Some(Thing::Carried(carried(reader, line))),
        ThingKind::Stash => Some(Thing::Find(stash(reader, line))),
        ThingKind::Document => document(reader, line).map(Thing::Find),
        ThingKind::Key => key(reader, line).map(Thing::Find),
        ThingKind::Levers => levers(reader, line).map(Thing::Levers),
    }
}

fn carried(reader: &mut Reader, line: Given) -> Carried {
    reader.not_yet_values(line, &["copies", "together"]);
    // Both hands are the one way of carrying that the lists give, whether it is said or not.
    line.has("hands");
    Carried {
        at: line.one("at"),
        model: line.at_most_one("model"),
        title: line.at_most_one("title"),
        shown: line.at_most_one("shown"),
        within: line.at_most_one("within"),
        task: line.at_most_one("task"),
        seconds: line.at_most_one("seconds").unwrap_or(HANDLING),
        carriers: reader.several(line, "carriers"),
        deliver: line.at_most_one("deliver"),
        strike: line.flag("strike"),
    }
}

/// Whatever else a line can say of a stash than its places and the time of its search is not built yet.
fn stash(reader: &mut Reader, line: Given) -> Find {
    let unbuilt = ["model", "title", "shown", "within", "task", "carriers", "hands", "strike", "deliver", "copies", "together"];
    reader.not_yet_values(line, &unbuilt);
    for inner in line.block().every() {
        reader.not_yet(inner);
    }
    found(line, Found::Stash)
}

/// A document: its name, the one page that is read, and where it lies.
fn document(reader: &mut Reader, line: Given) -> Option<Find> {
    let shows = named(reader, line);
    // A note has no way to turn its page, so it has one.
    let mut pages = line.block().all("page");
    let page = pages.next();
    for another in pages {
        reader.not_yet(another);
    }
    let Some(page) = page else {
        reader.fault(Fault::new(line.node.line, Unfit::NoPage));
        return None;
    };
    Some(found(line, Found::Document { page: page.one("t"), shows: shows? }))
}

fn key(reader: &mut Reader, line: Given) -> Option<Find> {
    for inner in line.block().every() {
        reader.not_yet(inner);
    }
    Some(found(line, Found::Key(named(reader, line)?)))
}

/// What a document and a key have alike. Nothing shows where one lies: the text of its task holds the hint.
fn named(reader: &mut Reader, line: Given) -> Option<Named> {
    let unbuilt = ["within", "carriers", "hands", "strike", "deliver", "copies", "together"];
    reader.not_yet_values(line, &unbuilt);
    if let Some(ShownHow::Exact | ShownHow::Area) = line.at_most_one("shown") {
        let form = Unfit::NotYet("a document or a key with shown=<not hidden>".to_owned());
        reader.fault(Fault::new(line.node.line, form));
    }
    let Some(title) = line.at_most_one("title") else {
        reader.fault(Fault::new(line.node.line, Unfit::NoTitle));
        return None;
    };
    Some(Named { title, model: line.at_most_one("model"), task: line.at_most_one("task") })
}

fn found(line: Given, what: Found) -> Find {
    Find { at: line.one("at"), seconds: line.at_most_one("seconds").unwrap_or(SEARCH), what }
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
    definitions.told("things", "trap", |_, line| {
        let told: Option<Vec<Name>> = line.at_most_one("told");
        Trap {
            at: line.one("at"),
            spares: spared(line),
            told: BTreeSet::from_iter(told.unwrap_or_default()),
        }
    })
}

/// The doors. A calm man who shuts one behind him is not built yet.
pub(crate) fn doors(definitions: &mut Definitions) -> BTreeMap<Name, Door> {
    definitions.told("things", "door", |reader, line| {
        reader.not_yet_values(line, &["keeps"]);
        Door {
            at: line.one("at"),
            title: line.at_most_one("title"),
            starts_open: line.at_most_one("starts") == Some(DoorStarts::Open),
            only: BTreeSet::from_iter(line.at_most_one::<Vec<Name>>("for").unwrap_or_default()),
            locked: line.flag("locked"),
            key: line.at_most_one("key"),
        }
    })
}

/// What is seen at a place and switched by a step: off as the mission begins if its line does not say.
pub(crate) fn effects(definitions: &mut Definitions) -> BTreeMap<Name, Effect> {
    definitions.told("things", "effect", |_, line| Effect {
        kind: line.one("kind"),
        at: line.one("at"),
        on: line.flag("on"),
    })
}

/// The targets that are built: those at one place.
pub(crate) fn targets(definitions: &mut Definitions) -> BTreeMap<Name, Target> {
    let targets = definitions.told("things", "target", target);
    targets.into_iter().filter_map(|(name, target)| Some((name, target?))).collect()
}

fn target(reader: &mut Reader, line: Given) -> Option<Target> {
    reader.not_yet_values(line, &["wrecked"]);
    let not_yet = |reader: &mut Reader, what: &str| reader.fault(Fault::new(line.node.line, Unfit::NotYet(what.to_owned())));
    let hurt_by = line.at_most_one("hurt-by").unwrap_or(HurtBy::Work);
    let life: Option<i64> = line.at_most_one("life");
    // Without `life=` each life is a piece of its own at a place of its own, which one hit breaks.
    if hurt_by != HurtBy::Work && life.is_none() {
        not_yet(reader, "a target that fire hurts without life=");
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
        by_work: hurt_by != HurtBy::Fire,
        fire_life: life.filter(|_| hurt_by != HurtBy::Work).and_then(|life| u16::try_from(life).ok()),
        model: line.at_most_one("model"),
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
