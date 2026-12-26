//! What the story asks as it goes, and what of its own memory is ever asked again. The search keeps only that: two places that
//! differ in nothing that anything asks go on alike, so they are one.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::Arc;

use mission::condition::{Condition, Quantity, Reading};
use mission::story::{Deed, Event, Happening, Step};
use mission::talk::{Question, Talk};
use mission::words::{OnOff, TaskVerb};
use mission::{Drawn, Mission, Name, Played};

use super::super::Task;

/// Every condition that can turn the story: of the rules, of the steps that rules, talks and scenes take, and of the
/// questions of a talk.
pub(super) fn conditions(mission: &Mission) -> Vec<&Condition> {
    conditions_but(mission, &BTreeSet::new())
}

/// The same, without the rules of the tracks in `spent`.
fn conditions_but<'a>(mission: &'a Mission, spent: &BTreeSet<Name>) -> Vec<&'a Condition> {
    let mut conditions = Vec::new();
    for (within, rule) in mission.every_rule() {
        if spent.contains(within) {
            continue;
        }
        if let Event::When(condition) = &rule.on {
            conditions.push(condition);
        }
        conditions.extend(&rule.only_if);
        of_steps(&rule.steps, &mut conditions);
    }
    for talk in mission.talks.values() {
        let Talk { with: _, greet, questions, leave, on_fight: _, on_away: _, on_dead: _, cleanup, staged: _ } = talk;
        for steps in [greet, &leave.steps, cleanup] {
            of_steps(steps, &mut conditions);
        }
        for question in questions {
            conditions.extend(question.only_if());
            let answer = match question {
                Question::Topic(topic) => &topic.ask,
                Question::Job(job) => &job.start,
            };
            of_steps(&answer.steps, &mut conditions);
        }
    }
    for scene in mission.scenes.values() {
        for steps in [&scene.steps, &scene.cleanup] {
            of_steps(steps, &mut conditions);
        }
    }
    for cutscene in mission.cutscenes.values() {
        for shot in cutscene.filmed() {
            of_steps(&shot.steps, &mut conditions);
        }
        of_steps(&cutscene.after, &mut conditions);
        of_steps(&cutscene.captions_only, &mut conditions);
    }
    conditions.extend(mission.clocks.values().map(|clock| &clock.condition));
    conditions
}

fn of_steps<'a>(steps: &'a [Step], conditions: &mut Vec<&'a Condition>) {
    Step::walk(steps, &mut |step| {
        if let Step::If { only_if, .. } = step {
            conditions.push(only_if);
        }
    });
}

/// The tracks that some step switches on. One that is off and is not among these is off for good.
pub(super) fn switched_on(mission: &Mission) -> BTreeSet<Name> {
    let mut lists: Vec<&[Step]> = mission.every_rule().map(|(_, rule)| rule.steps.as_slice()).collect();
    for talk in mission.talks.values() {
        lists.extend([talk.greet.as_slice(), &talk.leave.steps, &talk.cleanup]);
        lists.extend(talk.questions.iter().map(|question| match question {
            Question::Topic(topic) => topic.ask.steps.as_slice(),
            Question::Job(job) => &job.start.steps,
        }));
    }
    lists.extend(mission.scenes.values().flat_map(|scene| [scene.steps.as_slice(), &scene.cleanup]));
    for cutscene in mission.cutscenes.values() {
        lists.extend(cutscene.filmed().map(|shot| shot.steps.as_slice()));
        lists.push(&cutscene.after);
        lists.push(&cutscene.captions_only);
    }
    let mut on = BTreeSet::new();
    while let Some(steps) = lists.pop() {
        Step::walk(steps, &mut |step| match step {
            Step::Track { track, to: OnOff::On } => {
                on.insert(track.clone());
            }
            Step::Sequence(steps) | Step::Beside { after: _, steps } | Step::Go { on_timeout: steps, .. } => lists.push(steps),
            _ => {}
        });
    }
    on
}

/// Whether something of the story reads a door: a condition asks how one stands, or a rule waits for one to be opened.
pub(super) fn reads_doors(mission: &Mission) -> bool {
    let asked = conditions(mission).into_iter().flat_map(quantities);
    let mut asked = asked.filter(|quantity| matches!(quantity, Quantity::Reading(Reading::Open(_))));
    let mut waits = mission.every_rule().filter(|(_, rule)| matches!(rule.on, Event::Happening(Happening::Opened { .. })));
    asked.next().is_some() || waits.next().is_some()
}

/// Whether taking these steps can leave the story other than it found it. A rule that only has others do something may have
/// fired or not: it is all the same to what comes. A door that is told to open or to shut is one such, unless the story
/// reads a door (`reads_doors`).
pub(super) fn changes_the_story(steps: &[Step], reads_doors: bool) -> bool {
    steps.iter().any(|step| match step {
        Step::Deed(Deed::Say { shares, .. }) => shares.iter().any(|share| changes_the_story(&share.steps, reads_doors)),
        Step::Deed(Deed::Hint(_) | Deed::Order { .. } | Deed::Release(_) | Deed::Wave { .. } | Deed::Go { .. }) => false,
        Step::Deed(Deed::Door { .. }) => reads_doors,
        Step::Deed(
            Deed::Gesture { .. } | Deed::Face { .. } | Deed::Act { .. } | Deed::Pose { .. } | Deed::Pair(_) | Deed::Pastime { .. } | Deed::PastimeFree(_),
        ) => false,
        // Seen and heard only. That an ambush is sprung is a move of its own ([`super::told`]).
        Step::Deed(Deed::Spring(_) | Deed::Sound { .. } | Deed::SoundOff { .. } | Deed::Blast { .. }) => false,
        // Which plan a group fights by is the match's to see: no rule asks.
        Step::Encounter(_) => false,
        // What is switched on is seen in the match: no rule asks.
        Step::Switch { .. } => false,
        // Pins, shown areas and music are seen and heard only: no condition asks and the search keeps none of them.
        Step::Mark { .. } | Step::Unmark(_) | Step::Reveal { .. } | Step::Deed(Deed::Music { .. } | Deed::MusicOff { .. } | Deed::Light { .. } | Deed::NightVision(_) | Deed::Goggles(_)) => false,
        Step::Sequence(steps) | Step::Beside { after: _, steps } => changes_the_story(steps, reads_doors),
        Step::Wait(_) => false,
        // Where a man goes is the match's; what comes if he is late may be the story's.
        Step::Go { on_timeout, .. } => changes_the_story(on_timeout, reads_doors),
        Step::If { only_if: _, then, otherwise } => changes_the_story(then, reads_doors) || changes_the_story(otherwise, reads_doors),
        Step::Goto(_)
        | Step::Win
        | Step::Fail(_)
        | Step::Set { .. }
        | Step::Add { .. }
        | Step::Timer { .. }
        | Step::Cancel(_)
        | Step::Objective { .. }
        | Step::CutRadio(_)
        | Step::Treat { .. }
        | Step::Relation { .. }
        | Step::Checkpoint { .. }
        | Step::Track { .. }
        | Step::Play(_)
        | Step::Show(_)
        // The answer of a choice is kept.
        | Step::Ask(_)
        // The squad sets out once, and the mission's time goes by it.
        | Step::Ready(_)
        | Step::Deed(Deed::Talk(_) | Deed::EndFight | Deed::Bring { .. } | Deed::Teleport { .. } | Deed::Dismiss(_)) => true,
    })
}

/// Whether all that these steps can still change is to show tasks that are shown already: a task is never hidden again, so a
/// rule that only does that may have fired or not.
pub(super) fn only_shows_the_shown(steps: &[Step], tasks: &BTreeMap<Name, Task>, reads_doors: bool) -> bool {
    steps.iter().all(|step| match step {
        Step::Objective { objective, verb: TaskVerb::Show, why: _ } => tasks[objective] != Task::Hidden,
        other => !changes_the_story(std::slice::from_ref(other), reads_doors),
    })
}

/// What is still asked at a place of the search: it goes by the tracks that are off for good.
pub(super) struct Memory {
    mission: Arc<Drawn>,
    /// The tracks that some step switches on.
    switched_on: BTreeSet<Name>,
    of: BTreeMap<BTreeSet<Name>, Rc<Remembered>>,
}

impl Memory {
    pub fn new(mission: Arc<Drawn>) -> Memory {
        let switched_on = switched_on(&mission);
        Memory { mission, switched_on, of: BTreeMap::new() }
    }

    /// What is asked where these tracks are on.
    pub fn with(&mut self, on: &[Name]) -> Rc<Remembered> {
        let off = self.mission.tracks.keys().filter(|track| !on.contains(track) && !self.switched_on.contains(*track));
        let spent: BTreeSet<Name> = off.cloned().collect();
        let mission = &self.mission;
        self.of.entry(spent).or_insert_with_key(|spent| Rc::new(Remembered::of(mission, spent))).clone()
    }
}

/// The stashes, questions and talks of which something asks whether they have been found, asked or held.
pub(super) struct Remembered {
    /// None: something counts the stashes that are found, so each of them tells.
    stashes: Option<BTreeSet<Name>>,
    questions: BTreeSet<Name>,
    talks: BTreeSet<Name>,
    /// The targets whose lives something asks, or whose harm a rule waits for.
    targets: BTreeSet<Name>,
    doors: bool,
}

impl Remembered {
    /// `spent`: the tracks that are off for good, whose rules ask nothing any more.
    pub fn of(mission: &Drawn, spent: &BTreeSet<Name>) -> Remembered {
        let (stashes, doors) = (Some(BTreeSet::new()), reads_doors(mission));
        let (questions, talks, targets) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
        let mut remembered = Remembered { stashes, questions, talks, targets, doors };
        let mut asked_tasks = BTreeSet::new();
        for quantity in conditions_but(mission, spent).into_iter().flat_map(quantities) {
            if let Quantity::Done(task) | Quantity::Failed(task) = quantity {
                asked_tasks.insert(task);
            }
            remembered.note(quantity);
        }
        // A task's count is asked only where somebody asks how the task stands: else it just leaves the task open longer,
        // which the squad can do anyway.
        for (name, objective) in &mission.objectives {
            if let Some(tally) = objective.count.as_ref().filter(|_| asked_tasks.contains(name)) {
                remembered.note(&tally.counts);
            }
        }
        for (_, rule) in mission.every_rule().filter(|(within, _)| !spent.contains(*within)) {
            // A use asks whether the squad has its key, as a condition would.
            if let Some(key) = &rule.needs {
                remembered.note_stash(key);
            }
            match &rule.on {
                Event::Happening(Happening::Damaged(target) | Happening::Mended(target) | Happening::Destroyed(target)) => {
                    remembered.targets.insert(target.clone());
                }
                Event::Happening(Happening::Found(stash)) => remembered.note_stash(stash),
                // A stage that begins looks back at the talks already held.
                Event::Happening(Happening::Done(Played::Talk(talk))) => {
                    remembered.talks.insert(talk.clone());
                }
                _ => {}
            }
        }
        remembered
    }

    fn note(&mut self, quantity: &Quantity) {
        match quantity {
            Quantity::Reading(Reading::Found(stash)) => self.note_stash(stash),
            Quantity::Reading(Reading::Stashes) => self.stashes = None,
            Quantity::Reading(Reading::Asked(question)) => {
                self.questions.insert(question.clone());
            }
            Quantity::Reading(Reading::Lives(target)) => {
                self.targets.insert(target.clone());
            }
            _ => {}
        }
    }

    fn note_stash(&mut self, stash: &Name) {
        if let Some(stashes) = &mut self.stashes {
            stashes.insert(stash.clone());
        }
    }

    pub fn stash(&self, name: &Name) -> bool {
        self.stashes.as_ref().is_none_or(|stashes| stashes.contains(name))
    }

    pub fn question(&self, name: &Name) -> bool {
        self.questions.contains(name)
    }

    pub fn talk(&self, name: &Name) -> bool {
        self.talks.contains(name)
    }

    pub fn target(&self, name: &Name) -> bool {
        self.targets.contains(name)
    }

    /// Whether something reads a door.
    pub fn doors(&self) -> bool {
        self.doors
    }
}

/// Every quantity that the condition holds against another.
pub(super) fn quantities(condition: &Condition) -> Vec<&Quantity> {
    match condition {
        Condition::All(parts) | Condition::Any(parts) => parts.iter().flat_map(quantities).collect(),
        Condition::Not(part) => quantities(part),
        Condition::Numbers { left, is: _, right } => vec![left, right],
        Condition::Alert { .. }
        | Condition::Alarm { .. }
        | Condition::Relation { .. }
        | Condition::Drawn { .. }
        | Condition::Answered { .. }
        | Condition::Difficulty(_) => Vec::new(),
    }
}
