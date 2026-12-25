//! What the groups of a mission are to do in a fight, by the encounters that the story has begun.

use mission::Name;
use mission::encounter::Task;

use super::Run;
use super::conditions::World;

/// What a group is to do from now on.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub group: Name,
    /// The tasks that are open now, the first of them first.
    pub tasks: Vec<Task>,
}

impl Run {
    /// The plan of every group that has an encounter.
    pub fn plans(&self, world: &dyn World) -> Vec<Plan> {
        let plans = self.state.encounters.iter().map(|(group, encounter)| {
            let tasks = self.mission.encounters[encounter].tasks.iter();
            let is_open = |task: &&Task| task.only_while.as_ref().is_none_or(|holds| self.holds(holds, world));
            Plan { group: group.clone(), tasks: tasks.filter(is_open).cloned().collect() }
        });
        plans.collect()
    }
}
