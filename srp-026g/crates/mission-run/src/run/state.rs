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
    /// Why a task failed, of those that the story gave a reason.
    pub why_failed: BTreeMap<Name, Text>,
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
    /// How often the squad has gone back to a checkpoint. No checkpoint keeps it.
    pub restarts_used: u32,
}

impl State {
    /// What a checkpoint keeps of it, as of `time`. Every field is named: a new one has to be decided here.
    pub fn as_kept(&self, time: Duration) -> State {
        State {
            time,
            stage: self.stage.clone(),
            facts: self.facts.clone(),
            tasks: self.tasks.clone(),
            why_failed: self.why_failed.clone(),
            lives: self.lives.clone(),
            end: self.end.clone(),
            cut_radios: self.cut_radios.clone(),
            encounters: self.encounters.clone(),
            shaken: self.shaken.clone(),
            called: self.called.clone(),
            clocks: self.clocks.clone(),
            moved: self.moved,
            fired: self.fired.clone(),
            held: self.held.clone(),
            asked: self.asked.clone(),
            talked: self.talked.clone(),
            restarts_used: 0,
        }
    }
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
