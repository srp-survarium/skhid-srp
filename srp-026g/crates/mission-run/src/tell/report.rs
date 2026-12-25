//! What a player's results screen is told of his mission ([`MissionFacts`]).

use mission::Language;
use survarium::v026g::lobby::{Level, MissionFacts, Reason, TaskFacts, TaskState};

use super::super::run::{End, Loss, Task};
use super::Moment;
use super::words::filled_in;

/// The tasks that the players know of, in the mission's order.
fn tasks(language: Option<Language>, moment: Moment) -> Vec<TaskFacts> {
    let (mission, state) = (moment.run.mission(), moment.run.state());
    let goal = mission.stages[&state.stage].goal.as_ref().map(|goal| &goal.objective);
    let is_lost = matches!(state.end, Some(End::Lost(_)));
    let known = mission.objectives.iter().filter_map(|(name, objective)| {
        let task_state = match state.tasks[name] {
            Task::Hidden => return None,
            Task::Open => TaskState::Open,
            Task::Done => TaskState::Done,
            Task::Failed => TaskState::Failed,
        };
        let task = TaskFacts {
            state: task_state,
            // Not compiled from a mission's files yet: no task is optional or counted, and none has a reason of its own.
            optional: false,
            counted: None,
            why: Reason::Nothing,
            lost_the_mission: is_lost && goal == Some(name),
            title: filled_in(&objective.goal, language, moment),
        };
        Some((objective.order, task))
    });
    let mut known: Vec<_> = known.collect();
    known.sort_by_key(|&(order, _)| order);
    known.into_iter().map(|(_, task)| task).collect()
}

/// The results screen's facts, as the mission stands now.
pub(super) fn facts(language: Option<Language>, moment: Moment) -> MissionFacts {
    let (mission, state) = (moment.run.mission(), moment.run.state());
    MissionFacts {
        title: filled_in(&mission.head.title, language, moment),
        map: mission.head.map.clone(),
        level: match mission.level().as_str() {
            "easy" => Level::Easy,
            "hard" => Level::Hard,
            _ => Level::Normal,
        },
        lost: match &state.end {
            Some(End::Lost(Loss::TimeLimit)) => Reason::TimeOut,
            Some(End::Lost(Loss::SquadDown)) => Reason::NobodyStanding,
            Some(End::Lost(Loss::Told(why))) => Reason::Told(filled_in(why, language, moment)),
            Some(End::Won) | None => Reason::Nothing,
        },
        seconds: u32::try_from(state.time.as_secs()).unwrap_or(u32::MAX),
        tasks: tasks(language, moment),
    }
}
