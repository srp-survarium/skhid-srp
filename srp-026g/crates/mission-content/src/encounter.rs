//! The encounters of a mission: what a group does by a list of tasks.

#[cfg(test)]
pub(crate) mod tests;

use std::cmp::Reverse;
use std::collections::BTreeMap;

use mission::encounter::{Broken, Encounter, Nerve, OrderBack, OrderWay, Refuge, Retreat, Task};
use mission::{Name, Seconds};

use crate::definitions::Definitions;
use crate::forms::{NerveWord, OrderWayWord};
use crate::read::Given;
use crate::reader::Reader;
use crate::story::{order_among, steps};
use crate::{Fault, Unfit};

pub(crate) fn read(definitions: &mut Definitions) -> BTreeMap<Name, Encounter> {
    let encounters = definitions.told("encounters", "encounter", |reader, line| {
        let block = line.block();
        let broken = block.at_most_once("broken");
        let retreat = block.at_most_once("retreat");
        let retreat = retreat.and_then(|line| retreat_of(reader, line));
        Some(Encounter {
            group: line.one("group"),
            tasks: tasks(reader, line)?,
            broken: broken.map(|line| Broken {
                when: reader.condition(&line.one("when")),
                lasts: line.one("for"),
            }),
            retreat,
            order_back: block.at_most_once("order-back").map(|line| order_back(reader, line)),
        })
    });
    let encounters = encounters.into_iter();
    encounters
        .filter_map(|(name, encounter)| Some((name, encounter?)))
        .collect()
}

/// How many dead send a small camp away, and how long its report takes, where the line says neither.
pub(crate) const AFTER_DEAD: u32 = 3;
const REPORT: Seconds = Seconds(6.0);

fn order_back(reader: &mut Reader, line: Given) -> OrderBack {
    let after_dead = line.at_most_one::<i64>("after-dead").and_then(|dead| u32::try_from(dead).ok());
    let done = line.block().at_most_once("done");
    let done_by = done.and_then(|done| done.at_most_one::<OrderWayWord>("by")).map(|way| match way {
        OrderWayWord::Radio => OrderWay::Radio,
        OrderWayWord::Shout => OrderWay::Shout,
    });
    OrderBack {
        after_dead: after_dead.unwrap_or(AFTER_DEAD),
        calls: line.at_most_one("calls").unwrap_or_default(),
        report: line.at_most_one("report").unwrap_or(REPORT),
        done: done.map(|done| steps(reader, done.block())).unwrap_or_default(),
        done_by,
    }
}

/// None: it does not say one place to go to.
fn retreat_of(reader: &mut Reader, line: Given) -> Option<Retreat> {
    let to = match (line.at_most_one("to"), line.at_most_one("site")) {
        (Some(area), None) => Refuge::Area(area),
        (None, Some(site)) => Refuge::Site(site),
        _ => {
            reader.fault(Fault::new(line.node.line, Unfit::RetreatToOnePlace));
            return None;
        }
    };
    let nerve = match line.at_most_one::<NerveWord>("nerve") {
        Some(NerveWord::Quick) => Nerve::Quick,
        Some(NerveWord::Stubborn) => Nerve::Stubborn,
        Some(NerveWord::Steady) | None => Nerve::Steady,
    };
    Some(Retreat { to, nerve })
}

/// The highest priority first, and of two with the same one the one that is written first. None: one of them has no order
/// that can be compiled.
fn tasks(reader: &mut Reader, encounter: Given) -> Option<Vec<Task>> {
    let mut lines: Vec<Given> = encounter.block().all("task").collect();
    lines.sort_by_key(|line| Reverse(line.one::<i64>("prio")));
    let tasks: Vec<Option<Task>> = lines.into_iter().map(|line| task(reader, line)).collect();
    tasks.into_iter().collect()
}

fn task(reader: &mut Reader, line: Given) -> Option<Task> {
    let block = line.block();
    let orders = block.every().filter(|line| line.word() != "done");
    let order = order_among(reader, line, orders.collect());
    let done = block.at_most_once("done");
    let done = done.map(|line| steps(reader, line.block()));
    Some(Task {
        name: line.one("id"),
        count: line.at_most_one("count"),
        only_while: line
            .at_most_one("while")
            .map(|written| reader.condition(&written)),
        order: order?,
        done: done.unwrap_or_default(),
    })
}
