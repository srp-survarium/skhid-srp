//! What a story remembers.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use mission::cast::Changed;
use mission::story::{Goggled, Treats};
use mission::words::{TaskVerb, WornThing};
use mission::{Name, Played, Spot, Text};

use super::departure::Departure;
use super::live::{Clock, ClockTime, RuleAt};
use super::sequences::Sequence;
use super::pressure::Running;
use super::sight::Revealed;

/// A lever in a player's hold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Held {
    pub levers: Name,
    pub at: Name,
    pub until: Duration,
}

/// All that the story remembers. Every time in it is counted from the mission's start.
#[derive(Clone, Debug, PartialEq)]
pub struct State {
    /// The last round's.
    pub time: Duration,
    pub stage: Name,
    /// The side tracks that are switched on, in the order in which they were.
    pub tracks: Vec<Name>,
    pub facts: BTreeMap<Name, i64>,
    pub tasks: BTreeMap<Name, Task>,
    /// Why a task failed, of those that the story gave a reason.
    pub why_failed: BTreeMap<Name, Text>,
    /// What each target has left; none with no life is ever whole again.
    pub lives: BTreeMap<Name, u8>,
    /// The pins that steps have set and none has taken away, in the order in which they were set.
    pub marks: Vec<Marked>,
    /// What steps have revealed of hidden things.
    pub(super) revealed: BTreeMap<Name, Revealed>,
    /// Of each target that fire hurts, the points of damage that have reached it towards the life that goes next.
    pub(super) hurt: BTreeMap<Name, u16>,
    /// The stashes, documents and keys that the squad has found.
    pub(super) found: BTreeSet<Name>,
    /// The rules that needed a key or a document and have fired: in whose file each stands, and its line there. Unlike a
    /// rule's times they outlast the stage: what such a rule needed is not asked for by it again.
    pub(super) unlocked: BTreeSet<(Name, u32)>,
    /// The ambushes that have been sprung.
    pub(super) sprung: BTreeSet<Name>,
    /// The pressures whose last man has come.
    pub(super) spent: BTreeSet<Name>,
    /// The levers that were thrown, by the name of their thing.
    pub(super) thrown: BTreeSet<Name>,
    /// The lever that each player holds, by his place. No checkpoint keeps it.
    pub(super) pulled: BTreeMap<usize, Held>,
    /// None while the mission is played.
    pub end: Option<End>,
    /// What steps have said of how enemies treat friends of the players, by character.
    pub(super) treats: BTreeMap<Name, Treats>,
    /// How sides stand to each other where steps have changed it.
    pub(super) relations: Changed,
    /// The sites whose radio is dead.
    pub(super) cut_radios: BTreeSet<Name>,
    /// The lamps, fires and smokes that are on.
    pub(super) effects_on: BTreeSet<Name>,
    /// What the story last said of the squad's night vision.
    pub(super) night_vision: Goggled,
    /// The men of the cast who have had their own night vision put on them.
    pub(super) goggled: BTreeSet<Name>,
    /// The named men who have their goggles pushed up.
    pub(super) pushed_up: BTreeSet<Name>,
    /// The men of the cast who wear a thing on their back, and which.
    pub(super) wearing: BTreeMap<Name, WornThing>,
    /// By group, the encounter that it fights by.
    pub(super) encounters: BTreeMap<Name, Name>,
    /// By group, what breaks it in that encounter, as of the last round.
    pub(super) shaken: BTreeMap<Name, Shaken>,
    /// By encounter, its calls for help that were made: closed for the rest of the run.
    pub(super) called: BTreeSet<(Name, Name)>,
    /// The clocks that run.
    pub(super) clocks: BTreeMap<Name, Clock>,
    /// When it last went to another stage or ticked a task.
    pub(super) moved: Duration,
    /// When each live rule last fired.
    pub(super) fired: BTreeMap<RuleAt, Duration>,
    /// The live rules whose awaited condition held when it was last looked at.
    pub(super) held: BTreeSet<RuleAt>,
    /// The questions of a talk that were asked.
    pub(super) asked: BTreeSet<Name>,
    /// The talks that were held to their end.
    pub(super) talked: BTreeSet<Name>,
    /// What the players answered to the choices that the story has put to them, by the question.
    pub(super) answers: BTreeMap<Name, Name>,
    /// How often the squad has gone back to a checkpoint. No checkpoint keeps it.
    pub restarts_used: u32,
    /// Whoever has set out stays set out, also back at a checkpoint from before.
    pub(super) departure: Departure,
    /// No checkpoint keeps it either.
    pub(super) pardon: Pardon,
    /// The story has ended the fight, for good.
    pub(super) fight_over: bool,
    /// The pressures that run, by the numbers of their waves.
    pub(super) pressures: BTreeMap<u16, Running>,
    /// The tracks that are switched on and have not begun yet, in the order in which they were. A round leaves none;
    /// a checkpoint that is met while some wait keeps them.
    pub(super) waiting: Vec<Name>,
    /// Set in what a stage's checkpoint keeps: the chapter that goes on when its stage begins again.
    pub(super) goes_on: Option<Name>,
    /// When each remark was last made, and by which of its lines. Unlike a rule's times they outlast the stage.
    pub(super) remarked: BTreeMap<Name, Remarked>,
    /// The remarks whose awaited condition held when it was last looked at.
    pub(super) remarks_held: BTreeSet<Name>,
    /// What each group counted at the last round, for the story to see it lose a man.
    pub(super) counted: BTreeMap<Name, u32>,
    /// Those that run, in the order in which they began.
    pub(super) sequences: Vec<Sequence>,
    /// What plays under its own name and has begun: none begins twice in a run.
    pub(super) begun: BTreeSet<Played>,
    /// Those of them that played to their end.
    pub(super) over: BTreeSet<Played>,
    /// Who plays each part of a scene, by his place among the mission's people.
    pub(super) parts: BTreeMap<Name, usize>,
}

impl State {
    /// What a checkpoint keeps of it, as of `time`. Every field is named: a new one has to be decided here.
    pub fn as_kept(&self, time: Duration, goes_on: Option<Name>) -> State {
        State {
            time,
            stage: self.stage.clone(),
            tracks: self.tracks.clone(),
            facts: self.facts.clone(),
            tasks: self.tasks.clone(),
            why_failed: self.why_failed.clone(),
            lives: self.lives.clone(),
            marks: self.marks.clone(),
            revealed: self.revealed.clone(),
            hurt: self.hurt.clone(),
            end: self.end.clone(),
            treats: self.treats.clone(),
            relations: self.relations.clone(),
            cut_radios: self.cut_radios.clone(),
            effects_on: self.effects_on.clone(),
            night_vision: self.night_vision,
            goggled: self.goggled.clone(),
            pushed_up: self.pushed_up.clone(),
            wearing: self.wearing.clone(),
            encounters: self.encounters.clone(),
            shaken: self.shaken.clone(),
            called: self.called.clone(),
            clocks: self.clocks.clone(),
            moved: self.moved,
            fired: self.fired.clone(),
            held: self.held.clone(),
            asked: self.asked.clone(),
            talked: self.talked.clone(),
            answers: self.answers.clone(),
            found: self.found.clone(),
            unlocked: self.unlocked.clone(),
            sprung: self.sprung.clone(),
            spent: self.spent.clone(),
            thrown: self.thrown.clone(),
            pulled: BTreeMap::new(),
            restarts_used: 0,
            departure: self.departure,
            pardon: Pardon::None,
            remarked: self.remarked.clone(),
            remarks_held: self.remarks_held.clone(),
            // The match puts the groups back: they are counted anew.
            counted: BTreeMap::new(),
            sequences: self.sequences.clone(),
            begun: self.begun.clone(),
            over: self.over.clone(),
            parts: self.parts.clone(),
            fight_over: self.fight_over,
            pressures: self.pressures.clone(),
            waiting: self.waiting.clone(),
            goes_on,
        }
    }

    /// How long it has been in this stage with no task ticked.
    pub fn standstill(&self) -> Duration {
        self.time.saturating_sub(self.moved)
    }

    /// Where the clock of this name is; None if none of it was started, or it has run out or been stopped.
    pub fn clock(&self, clock: &Name) -> Option<ClockTime> {
        self.clocks.get(clock).map(|clock| clock.time)
    }
}

/// A place that a step has marked, and what its pin is called.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Marked {
    pub at: Spot,
    pub label: Text,
    /// It stands in the world too.
    pub in_world: bool,
}

/// The one restart of a mission that is not counted: of a friend's death that put a player out. The squad did not
/// lose him.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) enum Pardon {
    #[default]
    None,
    /// The friend of this name died so, and the restart for it has not been asked for.
    Waits(Name),
    /// The restart that is asked for is not counted.
    Due,
    Spent,
}

/// Whether a group is broken, and whether it can be anew.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Shaken {
    /// What breaks it held: it breaks again only once that has been otherwise.
    pub(super) held: bool,
    /// It does not attack before then.
    pub(super) until: Duration,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Remarked {
    pub at: Duration,
    pub line: usize,
    /// Of a remark that says each of its lines once a run: those that have been said, by their places. A restart from a
    /// checkpoint keeps them ([`super::Run::put_back`]).
    ///
    /// **This only chooses a line.** No rule, condition or verdict reads it, so the search for a win leaves it out, as it
    /// leaves out all remarks.
    pub said: BTreeSet<usize>,
}

/// How far the players are with an objective.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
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
