//! The story of a mission as it runs: its present stage, its facts and its tasks.
//!
//! The story knows no body and no map: what a condition asks of the match around it, it asks the [`World`].

#![forbid(unsafe_code)]

mod conditions;
mod state;
#[cfg(test)]
mod tests;
mod unplayable;

pub use conditions::World;
pub use state::{State, Task};
pub use unplayable::Unplayable;

use std::sync::Arc;

use mission::condition::Condition;
use mission::{Drawn, Name};

use conditions::Asked;
use unplayable::first_stage;

/// A mission that is being played.
pub struct Run {
    mission: Arc<Drawn>,
    difficulty: Name,
    state: State,
}

impl Run {
    /// The mission as it stands at its start.
    pub fn begin(mission: Arc<Drawn>, difficulty: Name) -> Result<Run, Unplayable> {
        let facts = mission.head.facts.iter();
        let tasks = mission.objectives.keys();
        let state = State {
            stage: first_stage(&mission, &difficulty)?,
            facts: facts.map(|fact| (fact.name.clone(), fact.start)).collect(),
            tasks: tasks.map(|task| (task.clone(), Task::Hidden)).collect(),
        };
        Ok(Run {
            mission,
            difficulty,
            state,
        })
    }

    pub fn state(&self) -> &State {
        &self.state
    }

    pub fn holds(&self, condition: &Condition, world: &dyn World) -> bool {
        let asked = Asked {
            mission: &self.mission,
            difficulty: &self.difficulty,
            state: &self.state,
            world,
        };
        asked.holds(condition)
    }
}
