//! The tasks that the players know of, as Tab and the results screen list them: one list for both.

use std::num::NonZeroU8;

use mission::{Language, Name};
use mission::story::{Objective, Tally};
use survarium::v026g::lobby::{Reason, TaskFacts, TaskState};

use super::super::run::{End, Task};
use super::Moment;
use super::words::filled_in;

pub(super) struct Listed {
    /// The task's number, as the goal's line names it.
    pub number: usize,
    pub facts: TaskFacts,
    /// What it asks, for Tab; empty: the mission says nothing of it.
    pub asks: String,
}

/// Those with a short name that the players know of, in the mission's order.
pub(super) fn listed(language: Option<Language>, moment: Moment) -> Vec<Listed> {
    let (mission, state) = (moment.run.mission(), moment.run.state());
    let goal = mission.stages[&state.stage].goal.as_ref().map(|goal| &goal.objective);
    let is_lost = matches!(state.end, Some(End::Lost(_)));
    let mut known = Vec::new();
    for (number, (name, objective)) in mission.objectives.iter().enumerate() {
        let Objective { short: Some(short), .. } = objective else {
            continue;
        };
        let task_state = match state.tasks[name] {
            Task::Hidden => continue,
            Task::Open => TaskState::Open,
            Task::Done => TaskState::Done,
            Task::Failed => TaskState::Failed,
        };
        let why = state.why_failed.get(name);
        let facts = TaskFacts {
            state: task_state,
            optional: objective.is_optional,
            lost_the_mission: is_lost && goal == Some(name),
            counted: match &objective.count {
                Some(tally) => Some(counted(tally, moment)),
                None => lives_of_its_thing(name, moment),
            },
            title: filled_in(short, language, moment),
            why: why.map_or(Reason::Nothing, |why| Reason::Told(filled_in(why, language, moment))),
        };
        let asks = objective.text.as_ref().map(|text| filled_in(text, language, moment));
        let listed = Listed { number, facts, asks: asks.unwrap_or_default() };
        known.push((objective.order, listed));
    }
    known.sort_by_key(|&(order, _)| order);
    known.into_iter().map(|(_, listed)| listed).collect()
}

/// What is left of the lives of the task's thing. Of a destroyed one nothing is counted any more.
fn lives_of_its_thing(task: &Name, moment: Moment) -> Option<(u8, NonZeroU8)> {
    let mut targets = moment.run.mission().targets.iter();
    let (name, target) = targets.find(|(_, target)| target.task.as_ref() == Some(task))?;
    let left = moment.run.state().lives[name];
    let whole = NonZeroU8::new(target.lives)?;
    (left > 0).then_some((left, whole))
}

/// So many of so many, as far as a byte counts.
fn counted(tally: &Tally, moment: Moment) -> (u8, NonZeroU8) {
    let of = u8::try_from(tally.of).ok().and_then(NonZeroU8::new).unwrap_or(NonZeroU8::MAX);
    let done = moment.run.count_of(tally, moment.world).clamp(0, of.get().into());
    (done as u8, of)
}
