//! The tasks of a mission: what is shown ends, and what ends was shown.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use mission::Name;
use mission::words::TaskVerb;

use super::stages::StageFile;
use super::{Breach, shown_texts};
use crate::files::{File, FileFault, Sources};
use crate::forms::StepKind;
use crate::read::Given;
use crate::shown_text::Number;

/// A task that the players would see wrongly.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TaskSlip {
    /// Another one has this place in the list, too.
    SamePlace {
        task: Name,
        other: Name,
    },
    /// A line says how much of it is left, and it does not count.
    NothingLeft(Name),
    NeverEnds(Name),
    NeverShown(Name),
}

/// The first line that does something with a task.
type First<'a> = BTreeMap<Name, (&'a File, u32)>;

/// What the mission's files do with its tasks.
struct Tasks<'a> {
    stages: Vec<StageFile<'a>>,
    shown: First<'a>,
    /// Ticked or failed.
    ended: First<'a>,
}

impl<'a> Tasks<'a> {
    fn of(sources: &'a Sources) -> Tasks<'a> {
        let mut shown = First::new();
        let mut ended = First::new();
        for file in sources.own_files() {
            let lines = file.checked.lines().deep().into_iter();
            for step in lines.filter(|line| line.step() == Some(StepKind::Objective)) {
                let first = match step.one("verb") {
                    TaskVerb::Show => &mut shown,
                    TaskVerb::Done | TaskVerb::Failed => &mut ended,
                };
                first
                    .entry(step.one("id"))
                    .or_insert((file, step.node.line));
            }
        }
        Tasks {
            stages: StageFile::all(sources),
            shown,
            ended,
        }
    }

    fn goal_of(&self, task: &Name) -> impl Iterator<Item = &StageFile<'a>> {
        let stages = self.stages.iter();
        stages.filter(move |stage| stage.goal.as_ref() == Some(task))
    }

    /// What is wrong with the task that this `line` defines, apart from its place, and where.
    fn slip(&self, line: Given) -> Option<(&'a File, u32, TaskSlip)> {
        let task: Name = line.one("id");
        match (self.shown.get(&task), self.ended.get(&task)) {
            (Some((file, shown)), None) => {
                // The present goal is ticked when the mission is won.
                let wins = |stage: &StageFile| stage.has(&self.stages, &[StepKind::Win]);
                let ends =
                    line.has("counts") || line.has("at-win") || self.goal_of(&task).any(wins);
                (!ends).then_some((*file, *shown, TaskSlip::NeverEnds(task)))
            }
            (None, Some((file, ended))) => {
                let is_goal = self.goal_of(&task).next().is_some();
                (!is_goal).then_some((*file, *ended, TaskSlip::NeverShown(task)))
            }
            (Some(_), Some(_)) | (None, None) => None,
        }
    }
}

pub(super) fn faults(sources: &Sources) -> Vec<FileFault> {
    let tasks = Tasks::of(sources);
    let mut faults = Vec::new();
    let mut places: BTreeMap<i64, Name> = BTreeMap::new();
    for file in sources.own_files() {
        if file.checked.block() != "objectives" {
            continue;
        }
        for line in file.checked.lines().all("objective") {
            let task: Name = line.one("id");
            if let Some(other) = places.insert(line.one("order"), task.clone()) {
                let slip = TaskSlip::SamePlace { task, other };
                faults.push(file.fault(line.node.line, Breach::Task(slip)));
            }
            let slip = tasks.slip(line);
            faults.extend(slip.map(|(file, line, slip)| file.fault(line, Breach::Task(slip))));
        }
    }
    faults.extend(nothing_left(sources));
    faults
}

/// The lines that say what is left of a task which does not count.
fn nothing_left(sources: &Sources) -> Vec<FileFault> {
    let of_tasks = sources
        .own_files()
        .filter(|file| file.checked.block() == "objectives");
    let tasks = of_tasks.flat_map(|file| file.checked.lines().all("objective"));
    let counting = tasks.filter(|task| task.has("counts"));
    let counting: BTreeSet<Name> = counting.map(|task| task.one("id")).collect();
    let mut faults = Vec::new();
    for file in sources.own_files() {
        for (line, text) in shown_texts(file) {
            for number in text.numbers() {
                if let Number::Left(task) = number
                    && !counting.contains(task)
                {
                    let slip = TaskSlip::NothingLeft(task.clone());
                    faults.push(file.fault(line, Breach::Task(slip)));
                }
            }
        }
    }
    faults
}

impl fmt::Display for TaskSlip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TaskSlip::SamePlace { task, other } => write!(
                f,
                "the tasks '{other}' and '{task}' have the same order=, and Tab lists them by it"
            ),
            TaskSlip::NothingLeft(task) => write!(
                f,
                "{{left:{task}}}: the task '{task}' does not count, so nothing of it is ever left"
            ),
            TaskSlip::NeverEnds(task) => write!(
                f,
                "the task '{task}' is shown, and no step ever ticks or fails it: a win ticks the present goal alone"
            ),
            TaskSlip::NeverShown(task) => write!(
                f,
                "the task '{task}' is ticked or failed, and nothing ever shows it"
            ),
        }
    }
}
