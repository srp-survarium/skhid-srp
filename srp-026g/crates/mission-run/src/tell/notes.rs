//! The notes that the squad has found, as Tab lists them, and the keys that it holds for something.

use mission::Language;
use mission::Name;
use mission::things::Found;

use super::super::run::Task;
use super::Moment;
use super::line::Line;
use super::words::filled_in;

/// One note's line, and its number: that of its find among the mission's, by which a panel knows it again.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Listed {
    pub number: usize,
    pub line: String,
}

/// The documents that the squad has found, in this order of finding; one that the order does not know comes after those
/// that it does.
pub(super) fn listed(language: Option<Language>, order: &[Name], moment: Moment) -> Vec<Listed> {
    let run = moment.run;
    let found: Vec<&Name> = run.finds().filter(|&(.., is_found)| is_found).map(|(name, ..)| name).collect();
    let known = order.iter().filter(|name| found.contains(name));
    let others = found.iter().copied().filter(|name| !order.contains(name));
    known.chain(others).filter_map(|name| note(name, language, moment)).collect()
}

/// None: what was found is no document.
fn note(name: &Name, language: Option<Language>, moment: Moment) -> Option<Listed> {
    let mission = moment.run.mission();
    let Found::Document { page, shows } = &mission.finds[name].what else {
        return None;
    };
    let number = number(name, moment);
    let is_done = shows.task.as_ref().is_some_and(|task| moment.run.state().tasks[task] == Task::Done);
    let line = Line::Note {
        number,
        is_done,
        name: filled_in(&shows.title, language, moment),
        words: filled_in(page, language, moment),
    };
    Some(Listed { number, line: line.to_string() })
}

pub(super) fn number(name: &Name, moment: Moment) -> usize {
    moment.run.mission().finds.range(..name).count()
}

/// The line that names the keys which the squad has and something still needs.
pub(super) fn keys_line(language: Option<Language>, moment: Moment) -> String {
    let keys = moment.run.keys_still_needed();
    let names = keys.map(|key| filled_in(&key.title, language, moment));
    Line::Keys(names.collect()).to_string()
}
