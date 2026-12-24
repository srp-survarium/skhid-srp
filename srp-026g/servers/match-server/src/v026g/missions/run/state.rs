//! What a story remembers.

use std::collections::BTreeMap;
use std::time::Duration;

use mission::words::TaskVerb;
use mission::{Name, Text};

/// All that the story remembers. Every time in it is counted from the mission's start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    /// The last round's.
    pub time: Duration,
    pub stage: Name,
    pub facts: BTreeMap<Name, i64>,
    pub tasks: BTreeMap<Name, Task>,
    /// None while the mission is played.
    pub end: Option<End>,
    /// The clocks that run, and when each runs out.
    pub(super) clocks: BTreeMap<Name, Duration>,
    /// When each rule of the stage last fired. A rule is known by its place in the stage.
    pub(super) fired: BTreeMap<usize, Duration>,
}

/// How far the players are with an objective.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Task {
    /// The players do not know of it.
    Hidden,
    Open,
    Done,
    Failed,
}

impl Task {
    /// A task that has ended stays as it ended.
    pub(super) fn after(self, verb: TaskVerb) -> Task {
        match (self, verb) {
            (Task::Done | Task::Failed, _) => self,
            (Task::Hidden | Task::Open, TaskVerb::Show) => Task::Open,
            (Task::Hidden | Task::Open, TaskVerb::Done) => Task::Done,
            (Task::Hidden | Task::Open, TaskVerb::Failed) => Task::Failed,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum End {
    Won,
    /// The story says why, in these words.
    Lost(Text),
}
