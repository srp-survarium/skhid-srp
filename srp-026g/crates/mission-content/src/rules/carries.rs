//! The thing that is carried: who may take it, and who is told to.

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::fmt;

use mission::Name;
use mission::words::ThingKind;

use super::draws::Draws;
use super::{Breach, conditions};
use crate::files::{File, FileFault, Sources};
use crate::forms::{EventKind, OrderKind, ReadingKind, StepKind};
use crate::read::{Given, Lines, Mention};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CarrySlip {
    /// It says nobody who may carry it.
    NoCarriers { thing: Name },
    /// The game has room for one, and the mission has this one already.
    Second { first: Name },
    /// A rule, an order or a condition is about its being carried, and it is of another kind.
    NeverCarried { thing: Name },
    /// He is ordered to carry it, and it does not name him.
    MayNot { who: String, thing: Name },
}

pub(super) fn faults(sources: &Sources) -> Vec<FileFault> {
    let mut faults = of_things(sources);
    for file in sources.own_files() {
        let mut never = |line: u32, thing: Name| {
            if !is_carried(sources, &thing) {
                faults.push(file.fault(line, Breach::Carry(CarrySlip::NeverCarried { thing })));
            }
        };
        for line in file.checked.lines().deep() {
            if let Some(thing) = in_line(line) {
                never(line.node.line, thing);
            }
        }
        for (line, _, written) in conditions(file) {
            for asked in written.readings() {
                if let ReadingKind::Carried | ReadingKind::HeldBy | ReadingKind::Delivered =
                    asked.kind
                {
                    never(
                        line,
                        Name::new(&asked.about[0]).expect("a name that was looked up"),
                    );
                }
            }
        }
    }
    for (file, ambush) in sources.lines_of("encounters", "ambush") {
        let spring = ambush.block().once("spring");
        if let Some(thing) = spring.at_most_one::<Name>("carrier-of")
            && !is_carried(sources, &thing)
        {
            faults.push(file.fault(spring.node.line, Breach::Carry(CarrySlip::NeverCarried { thing })));
        }
    }
    for (file, who, order) in carries(sources) {
        let thing: Name = order.one("thing");
        if is_carried(sources, &thing) && !may_carry(sources, &who, &thing) {
            let Mention(who) = who;
            let slip = CarrySlip::MayNot { who, thing };
            faults.push(file.fault(order.node.line, Breach::Carry(slip)));
        }
    }
    faults
}

fn of_things(sources: &Sources) -> Vec<FileFault> {
    let mut faults = Vec::new();
    let mut first: Option<Name> = None;
    let carried = sources.things();
    for (file, line) in
        carried.filter(|(_, line)| line.one::<ThingKind>("kind") == ThingKind::Carried)
    {
        let mut fault = |slip| faults.push(file.fault(line.node.line, Breach::Carry(slip)));
        let thing: Name = line.one("id");
        if !line.has("carriers") {
            fault(CarrySlip::NoCarriers {
                thing: thing.clone(),
            });
        }
        match &first {
            Some(first) => fault(CarrySlip::Second {
                first: first.clone(),
            }),
            None => first = Some(thing),
        }
    }
    faults
}

fn is_carried(sources: &Sources, thing: &Name) -> bool {
    sources.thing(thing).one::<ThingKind>("kind") == ThingKind::Carried
}

/// The thing that this rule or remark waits for, or that this order is about, if only one that is carried will do.
fn in_line(line: Given) -> Option<Name> {
    match line.word() {
        "on" | "remark" => {
            let event = line.event();
            let word = event.word();
            let is_of_carried = matches!(
                EventKind::of(word)?,
                EventKind::Taken | EventKind::Dropped | EventKind::Delivered
            );
            is_of_carried.then(|| event.one(word))
        }
        word => match OrderKind::of(word)? {
            OrderKind::Carry => Some(line.one("thing")),
            OrderKind::Hunt => Some(line.one("carrier-of")),
            _ => None,
        },
    }
}

/// Every order to carry something, with whoever is given it.
fn carries(sources: &Sources) -> Vec<(&File, Mention, Given<'_>)> {
    let mut given: Vec<(&File, Mention, Lines)> = Vec::new();
    for file in sources.own_files() {
        for line in file.checked.lines().deep() {
            let (who, orders) = match line.step() {
                Some(StepKind::Order) => (line.one("w"), Some(line.block())),
                Some(StepKind::Wave) => {
                    let order = line.block().at_most_once("order");
                    (line.one("g"), order.map(Given::block))
                }
                _ => continue,
            };
            given.extend(orders.map(|orders| (file, who, orders)));
        }
    }
    for (file, encounter) in sources.lines_of("encounters", "encounter") {
        let tasks = encounter.block().all("task");
        given.extend(tasks.map(|task| (file, encounter.one("group"), task.block())));
    }
    let each = given.into_iter().flat_map(|(file, who, orders)| {
        let carries = orders
            .every()
            .filter(|line| OrderKind::of(line.word()) == Some(OrderKind::Carry));
        carries.map(move |order| (file, who.clone(), order))
    });
    each.collect()
}

/// Whether the thing names him or, of several, one of them, whatever is drawn.
fn may_carry(sources: &Sources, Mention(who): &Mention, thing: &Name) -> bool {
    let carriers: Option<Vec<Mention>> = sources.thing(thing).at_most_one("carriers");
    let carriers = carriers.unwrap_or_default();
    let mut ways = Draws(&sources.head().variants).all();
    ways.all(|meant| {
        let names = names_of(sources, &meant(who));
        let mut carriers = carriers.iter();
        carriers.any(|Mention(carrier)| names.iter().any(|name| name.as_str() == meant(carrier)))
    })
}

/// Everything that names him or, of several, one of them, in a list of people.
fn names_of(sources: &Sources, who: &str) -> BTreeSet<Name> {
    let mut names = BTreeSet::new();
    for (_, group) in sources.groups() {
        let characters = group.block().all("character");
        let characters: Vec<Name> = characters.map(|line| line.one("id")).collect();
        let whole: [Name; 2] = [group.one("id"), group.one("side")];
        if whole.iter().any(|name| name.as_str() == who) {
            names.extend(characters);
            names.extend(whole);
        } else if let Some(own) = characters.into_iter().find(|name| name.as_str() == who) {
            names.insert(own);
            names.extend(whole);
        }
    }
    names
}

impl fmt::Display for CarrySlip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CarrySlip::NoCarriers { thing } => write!(
                f,
                "nobody may carry '{thing}': it needs carriers=, the people who can take it"
            ),
            CarrySlip::Second { first } => write!(
                f,
                "a mission has one thing that is carried, and '{first}' is one already"
            ),
            CarrySlip::NeverCarried { thing } => {
                write!(
                    f,
                    "nobody ever carries '{thing}': it is not of the kind 'carried'"
                )
            }
            CarrySlip::MayNot { who, thing } => write!(
                f,
                "'{who}' may not carry '{thing}': its carriers= names neither him nor his group nor his side"
            ),
        }
    }
}
