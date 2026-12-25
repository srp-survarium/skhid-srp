//! Encounters: a group plans by what it knows itself, and `done` stands where a man can finish.

#[cfg(test)]
mod tests;

use std::fmt;

use mission::Name;

use super::Breach;
use super::draws::Draws;
use crate::condition::{Asked, Written};
use crate::files::{File, FileFault, Sources};
use crate::forms::{OrderKind, ReadingKind};
use crate::read::{Given, Lines};

/// A plan that a group cannot make, or a call for help whose end does nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EncounterSlip {
    /// This reading of its own group gives the truth, and a man may lie dead where none of the others has been.
    Unknowable { reading: String, group: Name },
    /// `done` beside an order that nobody finishes.
    NeverDone,
    /// A step or a wave orders it, and only a task has a `done`.
    CallWithoutTask,
}

pub(super) fn faults(sources: &Sources) -> Vec<FileFault> {
    let draws = Draws(&sources.head().variants);
    let mut faults = Vec::new();
    for file in sources.own_files() {
        let mut slips = calls_without_task(file);
        if file.checked.block() == "encounters" {
            let encounters = file.checked.lines().all("encounter");
            slips.extend(encounters.flat_map(|encounter| of_encounter(encounter, draws)));
        }
        let told = slips.into_iter();
        faults.extend(told.map(|(line, slip)| file.fault(line.node.line, Breach::Encounter(slip))));
    }
    faults
}

fn of_encounter<'a>(encounter: Given<'a>, draws: Draws) -> Vec<(Given<'a>, EncounterSlip)> {
    let group: Name = encounter.one("group");
    let block = encounter.block();
    let mut slips = Vec::new();
    let tasks = block.all("task").map(|task| (task, task.at_most_one("while")));
    let broken = block.at_most_once("broken");
    let broken = broken.map(|line| (line, Some(line.one("while"))));
    let conditions: Vec<(Given, Option<Written>)> = tasks.chain(broken).collect();
    for (line, condition) in conditions {
        let readings = condition.iter().flat_map(Written::readings);
        let truths = readings.filter(|asked| is_truth_of(asked, &group, draws));
        slips.extend(truths.map(|asked| {
            let (reading, group) = (asked.to_string(), group.clone());
            (line, EncounterSlip::Unknowable { reading, group })
        }));
    }
    for task in block.all("task") {
        let done = task.block().at_most_once("done");
        let ends = has_order(
            task.block(),
            &[OrderKind::CallHelp, OrderKind::LookForMissing],
        );
        slips.extend(
            done.filter(|_| !ends)
                .map(|done| (done, EncounterSlip::NeverDone)),
        );
    }
    slips
}

/// Whether it counts the men of the `group` as they are, and not as the group knows of them.
fn is_truth_of(asked: &Asked, group: &Name, draws: Draws) -> bool {
    let counts = matches!(
        asked.kind,
        ReadingKind::Alive | ReadingKind::Left | ReadingKind::Killed
    );
    counts && draws.can_be_same(&[group.as_str()], &[asked.about[0].as_str()])
}

fn calls_without_task(file: &File) -> Vec<(Given<'_>, EncounterSlip)> {
    let lines = file.checked.lines().deep().into_iter();
    let orders = lines.filter(|line| line.word() == "order");
    let calls = orders.filter(|line| {
        let order = line.inner();
        order.is_some_and(|order| has_order(order, &[OrderKind::CallHelp]))
    });
    calls
        .map(|line| (line, EncounterSlip::CallWithoutTask))
        .collect()
}

fn has_order(block: Lines, kinds: &[OrderKind]) -> bool {
    let mut orders = block.every().filter_map(|line| OrderKind::of(line.word()));
    orders.any(|kind| kinds.contains(&kind))
}

impl fmt::Display for EncounterSlip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EncounterSlip::Unknowable { reading, group } => write!(
                f,
                "'{group}' cannot know {reading}, for a man of theirs may lie dead unseen: counted({group}) is how many they count on"
            ),
            EncounterSlip::NeverDone => {
                f.write_str("nobody ever finishes this order, so its 'done' never comes: only a call for help ends")
            }
            EncounterSlip::CallWithoutTask => f.write_str(
                "a call for help stands in a task of an encounter: its 'done' says what comes of it",
            ),
        }
    }
}
