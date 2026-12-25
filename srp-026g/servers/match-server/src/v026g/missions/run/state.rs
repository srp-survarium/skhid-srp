//! What a story remembers.

use std::collections::{BTreeMap, BTreeSet};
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
    /// What each target has left; none with no life is ever whole again.
    pub lives: BTreeMap<Name, u8>,
    /// None while the mission is played.
    pub end: Option<End>,
    /// The sites whose radio is dead.
    pub(super) cut_radios: BTreeSet<Name>,
    /// By group, the encounter that it fights by.
    pub(super) encounters: BTreeMap<Name, Name>,
    /// By group, what breaks it in that encounter, as of the last round.
    pub(super) shaken: BTreeMap<Name, Shaken>,
    /// By encounter, its calls for help that were made: closed for the rest of the run.
    pub(super) called: BTreeSet<(Name, Name)>,
    /// The clocks that run, and when each runs out.
    pub(super) clocks: BTreeMap<Name, Duration>,
    /// When it last went to another stage or ticked a task.
    pub(super) moved: Duration,
    /// When each rule of the stage last fired. A rule is known by its place in the stage.
    pub(super) fired: BTreeMap<usize, Duration>,
    /// The rules of the stage whose awaited condition held when it was last looked at.
    pub(super) held: BTreeSet<usize>,
    /// How often each question of a talk was asked.
    pub(super) asked: BTreeMap<Name, u32>,
    /// The talks that were held to their end.
    pub(super) talked: BTreeSet<Name>,
}

/// Whether a group is broken, and whether it can be anew.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Shaken {
    /// What breaks it held: it breaks again only once that has been otherwise.
    pub(super) held: bool,
    /// It does not attack before then.
    pub(super) until: Duration,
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
