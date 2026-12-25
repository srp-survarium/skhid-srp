//! What a story remembers.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use mission::words::TaskVerb;
use mission::{Name, Text};

use super::live::{Clock, RuleAt};

/// All that the story remembers. Every time in it is counted from the mission's start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    /// The last round's.
    pub time: Duration,
    pub stage: Name,
    /// The side tracks that are switched on, in the order in which they were.
    pub tracks: Vec<Name>,
    pub facts: BTreeMap<Name, i64>,
    pub tasks: BTreeMap<Name, Task>,
    /// What each target has left; none with no life is ever whole again.
    pub lives: BTreeMap<Name, u8>,
    /// None while the mission is played.
    pub end: Option<End>,
    /// The sites whose radio is dead.
    pub(super) cut_radios: BTreeSet<Name>,
    /// The clocks that run.
    pub(super) clocks: BTreeMap<Name, Clock>,
    /// When it last went to another stage or ticked a task.
    pub(super) moved: Duration,
    /// When each live rule last fired.
    pub(super) fired: BTreeMap<RuleAt, Duration>,
    /// The live rules whose awaited condition held when it was last looked at.
    pub(super) held: BTreeSet<RuleAt>,
    /// How often each question of a talk was asked.
    pub(super) asked: BTreeMap<Name, u32>,
    /// The talks that were held to their end.
    pub(super) talked: BTreeSet<Name>,
    /// The story has ended the fight, for good.
    pub(super) fight_over: bool,
}

impl State {
    /// When the clock of this name runs out; None while none of it runs.
    pub fn clock_ends(&self, clock: &Name) -> Option<Duration> {
        self.clocks.get(clock).map(|clock| clock.ends)
    }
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
    Lost(Loss),
}

/// Why a mission is lost.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Loss {
    TimeLimit,
    /// The story says it, in these words.
    Told(Text),
    /// None of the players stands.
    SquadDown,
}
