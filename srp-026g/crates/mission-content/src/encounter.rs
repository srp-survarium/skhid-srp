//! The encounters of a mission: what a group does by a list of tasks.

#[cfg(test)]
pub(crate) mod tests;

use std::cmp::Reverse;
use std::collections::BTreeMap;

use mission::Name;
use mission::encounter::{Broken, Encounter, Task};

use crate::definitions::Definitions;
use crate::read::Given;
use crate::reader::Reader;
use crate::story::{order_among, steps};

pub(crate) fn read(definitions: &mut Definitions) -> BTreeMap<Name, Encounter> {
    definitions.files("encounters", |reader, lines| {
        reader.not_yet_lines(lines, &["ambush"]);
    });
    let encounters = definitions.told("encounters", "encounter", |reader, line| {
        let block = line.block();
        let broken = block.at_most_once("broken");
        Some(Encounter {
            group: line.one("group"),
            tasks: tasks(reader, line)?,
            broken: broken.map(|line| Broken {
                holds: reader.condition(&line.one("while")),
                lasts: line.one("for"),
            }),
        })
    });
    let encounters = encounters.into_iter();
    encounters
        .filter_map(|(name, encounter)| Some((name, encounter?)))
        .collect()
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
