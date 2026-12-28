//! Encounters: a group plans by what it knows itself, and `done` stands where a man can finish.

mod order_back;
#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::fmt;

use mission::Name;

use super::Breach;
use super::draws::Draws;
use crate::condition::{Asked, Written};
use crate::encounter::AFTER_DEAD;
use crate::files::{File, FileFault, Sources};
use crate::forms::{OrderKind, ReadingKind};
use crate::read::{Given, Lines};

/// A plan that a group cannot make, or a call for help that does nothing or that several make at once.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EncounterSlip {
    /// This reading gives the truth about men of the group's own side, and one of them may lie dead where nobody has been.
    Unknowable {
        reading: String,
        group: Name,
        /// Whom it can ask `counted` about instead.
        counted: String,
    },
    /// `done` beside an order that nobody finishes.
    NeverDone,
    /// `order-back` with no `retreat` beside it: nobody knows where to.
    OrderBackNowhere,
    /// Its `calls` names the camp itself, or a group twice.
    CalledTwice(Name),
    /// Its `calls` names a group of another side.
    CalledStranger(Name),
    /// A warning: no radio at one end, so nobody is ever told.
    NobodyRadios,
    /// A warning: so many dead are the whole camp.
    NobodyLeft,
    /// A step or a wave orders it, and only a task has a `done`.
    CallWithoutTask,
    CallOfMany,
}

pub(super) fn faults(sources: &Sources) -> Vec<FileFault> {
    let mut faults = Vec::new();
    for file in sources.own_files() {
        let mut slips = calls_without_task(file);
        if file.checked.block() == "encounters" {
            for encounter in file.checked.lines().all("encounter") {
                slips.extend(unknowable(sources, encounter));
                slips.extend(order_back::faults(sources, encounter));
                let tasks = encounter.block().all("task");
                slips.extend(tasks.flat_map(of_calls));
            }
        }
        let told = slips.into_iter();
        faults.extend(told.map(|(line, slip)| file.fault(line.node.line, Breach::Encounter(slip))));
    }
    faults
}

pub(super) fn warnings(sources: &Sources) -> Vec<FileFault> {
    let mut warnings = Vec::new();
    for file in sources.own_files().filter(|file| file.checked.block() == "encounters") {
        let encounters = file.checked.lines().all("encounter");
        let slips = encounters.flat_map(|encounter| order_back::warnings(sources, encounter));
        warnings.extend(slips.map(|(line, slip)| file.fault(line.node.line, Breach::Encounter(slip))));
    }
    warnings
}

/// What the conditions of the `encounter` ask and its group cannot know.
fn unknowable<'a>(sources: &Sources, encounter: Given<'a>) -> Vec<(Given<'a>, EncounterSlip)> {
    let group: Name = encounter.one("group");
    let own = sides_of(sources, group.as_str());
    let block = encounter.block();
    let tasks = block.all("task");
    let tasks = tasks.map(|task| (task, task.at_most_one("while")));
    let broken = block.at_most_once("broken");
    let broken = broken.map(|line| (line, Some(line.one("when"))));
    let conditions: Vec<(Given, Option<Written>)> = tasks.chain(broken).collect();
    let mut slips = Vec::new();
    for (line, condition) in conditions {
        let readings = condition.iter().flat_map(Written::readings);
        let truths = readings.filter(|asked| is_truth_about(sources, asked, &own));
        slips.extend(truths.map(|asked| {
            let slip = EncounterSlip::Unknowable {
                reading: asked.to_string(),
                group: group.clone(),
                counted: member(sources, asked).unwrap_or_else(|| group.to_string()),
            };
            (line, slip)
        }));
    }
    slips
}

/// Whether it tells the deaths of men of these sides as they are, and not as the men know of them.
fn is_truth_about(sources: &Sources, asked: &Asked, sides: &BTreeSet<Name>) -> bool {
    match asked.kind {
        ReadingKind::Alive | ReadingKind::Left | ReadingKind::Killed | ReadingKind::Health => {
            !sides_of(sources, &asked.about[0]).is_disjoint(sides)
        }
        // It counts everybody who is hostile to the players, and any side but their own can become that.
        ReadingKind::FoesIn => !sides.iter().all(|side| sources.is_players_side(side)),
        _ => false,
    }
}

/// The character or the group that a reading asks about, if it asks about one.
fn member(sources: &Sources, asked: &Asked) -> Option<String> {
    let about = asked.about.first()?;
    let is_side = sides(sources).iter().any(|side| side.as_str() == about);
    (asked.kind != ReadingKind::FoesIn && !is_side).then(|| about.clone())
}

/// The sides of whomever this word can stand for: a side, a group, a character or an alias of a group.
fn sides_of(sources: &Sources, who: &str) -> BTreeSet<Name> {
    let names = Draws(&sources.head().variants).names(who);
    let mut own: BTreeSet<Name> = sides(sources);
    own.retain(|side| names.contains(side.as_str()));
    for (_, group) in sources.groups() {
        let characters = group.block().all("character");
        let mut people = characters.map(|line| line.one::<Name>("id"));
        let is_named = names.contains(group.one::<Name>("id").as_str())
            || people.any(|character| names.contains(character.as_str()));
        if is_named {
            own.insert(group.one("side"));
        }
    }
    own
}

fn sides(sources: &Sources) -> BTreeSet<Name> {
    let sides = sources.lines_of("cast", "side");
    sides.map(|(_, side)| side.one("id")).collect()
}

fn of_calls(task: Given) -> Vec<(Given, EncounterSlip)> {
    let calls = has_order(task.block(), OrderKind::CallHelp);
    let done = task.block().at_most_once("done").filter(|_| !calls);
    let never_done = done.map(|done| (done, EncounterSlip::NeverDone));
    let is_of_many = calls && task.at_most_one::<i64>("count") != Some(1);
    let of_many = is_of_many.then_some((task, EncounterSlip::CallOfMany));
    never_done.into_iter().chain(of_many).collect()
}

fn calls_without_task(file: &File) -> Vec<(Given<'_>, EncounterSlip)> {
    let lines = file.checked.lines().deep().into_iter();
    let orders = lines.filter(|line| line.word() == "order");
    let calls = orders.filter(|line| {
        let order = line.inner();
        order.is_some_and(|order| has_order(order, OrderKind::CallHelp))
    });
    calls
        .map(|line| (line, EncounterSlip::CallWithoutTask))
        .collect()
}

fn has_order(block: Lines, kind: OrderKind) -> bool {
    let mut orders = block.every().filter_map(|line| OrderKind::of(line.word()));
    orders.any(|own| own == kind)
}

impl fmt::Display for EncounterSlip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EncounterSlip::Unknowable {
                reading,
                group,
                counted,
            } => write!(
                f,
                "'{group}' cannot know {reading}, for a mate may lie dead unseen: counted({counted}) is on how many they count"
            ),
            EncounterSlip::NeverDone => {
                f.write_str("nobody ever finishes this order, so its 'done' never comes: only a call for help ends")
            }
            EncounterSlip::CallOfMany => {
                f.write_str("one man calls for help while the others fight: his task has count=1")
            }
            EncounterSlip::OrderBackNowhere => {
                f.write_str("'order-back' goes where 'retreat' goes, and this encounter has no 'retreat' line")
            }
            EncounterSlip::CalledTwice(group) => {
                write!(f, "'calls' names '{group}' once too often: the camp goes back by itself, and a group is called once")
            }
            EncounterSlip::CalledStranger(group) => write!(f, "'{group}' is of another side: it takes no order back from this camp"),
            EncounterSlip::NobodyRadios => f.write_str(
                "no radio at the camp's own site or at the site it retreats to: nobody is told, and only those who hear its men shout go back",
            ),
            EncounterSlip::NobodyLeft => f.write_str("after so many dead nobody of this camp is left to go back"),
            EncounterSlip::CallWithoutTask => f.write_str(
                "a call for help stands in a task of an encounter: its 'done' says what comes of it",
            ),
        }
    }
}
