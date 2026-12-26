//! What the groups of a mission are to do in a fight, by the encounters that the story has begun.

use mission::Name;
use mission::encounter::{OrderBack, Retreat, Task};
use mission::story::Order;

use super::Run;
use super::conditions::World;

/// What a group is to do from now on.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub group: Name,
    /// The tasks that are open now, the first of them first.
    pub tasks: Vec<Task>,
    /// When and where it gives ground.
    pub retreat: Option<Retreat>,
    /// When it leaves for good for there, and whom it takes with it.
    pub order_back: Option<OrderBack>,
}

impl Run {
    /// The plan of every group that has an encounter.
    pub fn plans(&self, world: &dyn World) -> Vec<Plan> {
        let plans = self.state.encounters.iter().map(|(group, encounter)| {
            let retreat = self.mission.encounters[encounter].retreat.clone();
            let order_back = self.mission.encounters[encounter].order_back.clone();
            let tasks = self.mission.encounters[encounter].tasks.iter();
            let is_broken = self.state.shaken.get(group).is_some_and(|shaken| self.state.time < shaken.until);
            let attacks = |task: &Task| matches!(task.order, Order::Attack(_) | Order::AttackThem { .. });
            let was_called = |task: &Task| self.state.called.contains(&(encounter.clone(), task.name.clone()));
            let is_open = |task: &&Task| {
                let is_shut = was_called(task) || is_broken && attacks(task);
                !is_shut && task.only_while.as_ref().is_none_or(|holds| self.holds(holds, world))
            };
            Plan { group: group.clone(), tasks: tasks.filter(is_open).cloned().collect(), retreat, order_back }
        });
        plans.collect()
    }
}
