//! The tasks of a mission: what is shown ends, and what ends was shown.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use mission::Name;
use mission::text::Number;
use mission::words::TaskVerb;

use super::stages::StageFile;
use super::{Breach, shown_texts};
use crate::files::{File, FileFault, Sources};
use crate::forms::StepKind;
use crate::read::Given;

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
    /// It names a number without what is counted, or what is counted without a number.
    HalfCount(Name),
    /// A number more for each player, of a task that counts nothing.
    MoreOfNothing(Name),
    /// A win ticks the present goal anyway: only an optional task needs to say so.
    AtWinNotOptional(Name),
    TwoTexts(Name),
    /// A text for a place where no thing of the task lies.
    TextElsewhere {
        task: Name,
        point: Name,
    },
    /// The task's thing can lie there, and no text is told for that.
    PlaceUntold {
        task: Name,
        point: Name,
    },
    /// A reason on a step that does not fail its task.
    ReasonUnheard(Name),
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
    faults.extend(lines_at_odds(sources));
    faults.extend(reasons_unheard(sources));
    faults.extend(texts_of_places(sources));
    faults
}

/// The tasks whose texts for places do not cover the places of their thing.
fn texts_of_places(sources: &Sources) -> Vec<FileFault> {
    let mut faults = Vec::new();
    let objectives = sources.own_files().filter(|file| file.checked.block() == "objectives");
    for file in objectives {
        for line in file.checked.lines().all("objective") {
            let task: Name = line.one("id");
            let texts: Vec<_> = line.block().all("text").collect();
            let points: Vec<Name> = texts.iter().filter_map(|text| text.at_most_one("at")).collect();
            if points.is_empty() {
                continue;
            }
            let things = sources.things().map(|(_, thing)| thing);
            let its_things = things.filter(|thing| thing.at_most_one::<Name>("task") == Some(task.clone()));
            let places: Vec<Name> = its_things.flat_map(|thing| thing.one::<Vec<Name>>("at")).collect();
            let elsewhere = points.iter().filter(|point| !places.contains(point));
            let mut slips: Vec<_> = elsewhere
                .map(|point| TaskSlip::TextElsewhere { task: task.clone(), point: point.clone() })
                .collect();
            if texts.len() == points.len() {
                let untold = places.iter().filter(|place| !points.contains(place));
                slips.extend(untold.map(|point| TaskSlip::PlaceUntold { task: task.clone(), point: point.clone() }));
            }
            if (1..points.len()).any(|one| points[..one].contains(&points[one])) {
                slips.push(TaskSlip::TwoTexts(task.clone()));
            }
            faults.extend(slips.into_iter().map(|slip| file.fault(line.node.line, Breach::Task(slip))));
        }
    }
    faults
}

/// The tasks whose own words do not go together.
fn lines_at_odds(sources: &Sources) -> Vec<FileFault> {
    let mut faults = Vec::new();
    for file in sources.own_files() {
        if file.checked.block() != "objectives" {
            continue;
        }
        for line in file.checked.lines().all("objective") {
            let texts = line.block().all("text").filter(|text| !text.has("at"));
            type SlipCheck = (bool, fn(Name) -> TaskSlip);
            let slips: [SlipCheck; 4] = [
                (line.has("count") != line.has("counts"), TaskSlip::HalfCount),
                (line.has("per-player") && !line.has("counts"), TaskSlip::MoreOfNothing),
                (line.has("at-win") && !line.flag("optional"), TaskSlip::AtWinNotOptional),
                (texts.count() > 1, TaskSlip::TwoTexts),
            ];
            let found = slips.into_iter().filter(|(is_so, _)| *is_so);
            faults.extend(found.map(|(_, slip)| {
                file.fault(line.node.line, Breach::Task(slip(line.one("id"))))
            }));
        }
    }
    faults
}

/// The reasons given to steps that fail nothing: no screen would ever show them.
fn reasons_unheard(sources: &Sources) -> Vec<FileFault> {
    let mut faults = Vec::new();
    for file in sources.own_files() {
        let lines = file.checked.lines().deep().into_iter();
        for step in lines.filter(|line| line.step() == Some(StepKind::Objective)) {
            if step.has("why") && !matches!(step.one("verb"), TaskVerb::Failed) {
                let slip = TaskSlip::ReasonUnheard(step.one("id"));
                faults.push(file.fault(step.node.line, Breach::Task(slip)));
            }
        }
    }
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
            TaskSlip::HalfCount(task) => write!(
                f,
                "the task '{task}': count= and counts= stand together, the number and what is counted"
            ),
            TaskSlip::MoreOfNothing(task) => write!(
                f,
                "the task '{task}': per-player= adds to count=, and the task counts nothing"
            ),
            TaskSlip::AtWinNotOptional(task) => write!(
                f,
                "the task '{task}': at-win= is for an optional task, and a win ticks the present goal anyway"
            ),
            TaskSlip::TwoTexts(task) => write!(
                f,
                "the task '{task}' has two texts, and Tab shows one"
            ),
            TaskSlip::TextElsewhere { task, point } => write!(
                f,
                "the task '{task}': no thing of this task can lie at '{point}', so this text is never shown"
            ),
            TaskSlip::PlaceUntold { task, point } => write!(
                f,
                "the task '{task}': its thing can lie at '{point}', and it has no text for that: text .. at={point}"
            ),
            TaskSlip::ReasonUnheard(task) => write!(
                f,
                "the task '{task}': why= is shown of a failed task alone"
            ),
        }
    }
}
