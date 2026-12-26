//! What the story asks as it goes, and what of its own memory is ever asked again. The search keeps only that: two places that
//! differ in nothing that anything asks go on alike, so they are one. What can turn the story at all is told by [`super::matters`].

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::Arc;

use mission::condition::{Condition, Quantity, Reading};
use mission::story::{Event, Happening, Rule, Step};
use mission::talk::{Question, Talk};
use mission::words::OnOff;
use mission::{Drawn, Mission, Name, Played};

use super::matters::{Matters, calls, every_list};
use super::men::Men;
use super::super::live;

/// Every condition of the mission: of the rules, of the steps that rules, talks and scenes take, of the questions of a talk
/// and of the clocks.
pub(super) fn conditions(mission: &Mission) -> Vec<&Condition> {
    let mut conditions = conditions_beside_rules(mission);
    mission.every_rule().for_each(|(_, rule)| of_rule(rule, &mut conditions));
    conditions
}

/// The conditions that no rule holds: of the talks, the scenes, the cutscenes and the clocks.
fn conditions_beside_rules(mission: &Mission) -> Vec<&Condition> {
    let mut conditions = Vec::new();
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
    for (_, call) in calls(mission) {
        conditions.extend(&call.only_while);
        of_steps(&call.done, &mut conditions);
    }
    conditions
}

fn of_rule<'a>(rule: &'a Rule, conditions: &mut Vec<&'a Condition>) {
    if let Event::When(condition) = &rule.on {
        conditions.push(condition);
    }
    conditions.extend(&rule.only_if);
    of_steps(&rule.steps, conditions);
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
    lists.extend(calls(mission).map(|(_, call)| call.done.as_slice()));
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

/// The stages that the story can be in from this one on, itself among them: what only another stage asks is asked no more.
fn stages_from(mission: &Mission, from: &Name) -> BTreeSet<Name> {
    // A talk, a scene or a track may lead on from any stage.
    let beside_stages = |steps: &&[Step]| {
        let of_a_stage = mission.stages.values().flat_map(|stage| &stage.rules);
        let of_a_chapter = mission.chapters.values().flat_map(|chapter| &chapter.rules);
        !of_a_stage.chain(of_a_chapter).any(|rule| std::ptr::eq(rule.steps.as_slice(), *steps))
    };
    let mut anywhere = BTreeSet::new();
    every_list(mission).into_iter().filter(beside_stages).for_each(|steps| leads(steps, &mut anywhere));
    let mut reached = BTreeSet::new();
    let mut to_go = vec![from.clone()];
    while let Some(stage) = to_go.pop() {
        if !reached.insert(stage.clone()) {
            continue;
        }
        let mut next = anywhere.clone();
        live::rules(mission, &stage, &[]).for_each(|live| leads(&live.rule.steps, &mut next));
        to_go.extend(next);
    }
    reached
}
}

/// The stages that these steps go to.
fn leads(steps: &[Step], stages: &mut BTreeSet<Name>) {
    Step::walk(steps, &mut |step| {
        if let Step::Goto(stage) = step {
            stages.insert(stage.clone());
        }
    });
}

/// What is still asked at a place of the search: it goes by the stage, and by the tracks that are off for good.
pub(super) struct Memory {
    mission: Arc<Drawn>,
    men: Arc<Men>,
    matters: Arc<Matters>,
    /// The tracks that some step switches on.
    switched_on: BTreeSet<Name>,
    of: BTreeMap<(Name, BTreeSet<Name>), Rc<Remembered>>,
}

impl Memory {
    pub fn new(mission: Arc<Drawn>, men: Arc<Men>, matters: Arc<Matters>) -> Memory {
        let switched_on = switched_on(&mission);
        Memory { mission, men, matters, switched_on, of: BTreeMap::new() }
    }

    /// The same mission with rules that ask nothing any more.
    pub fn renew(&mut self, mission: Arc<Drawn>) {
        self.mission = mission;
        self.of.clear();
    }

    /// What is asked in this stage where these tracks are on.
    pub fn with(&mut self, stage: &Name, on: &[Name]) -> Rc<Remembered> {
        let off = self.mission.tracks.keys().filter(|track| !on.contains(track) && !self.switched_on.contains(*track));
        let spent: BTreeSet<Name> = off.cloned().collect();
        let (mission, men, matters) = (&self.mission, &self.men, &self.matters);
        let remembered = self.of.entry((stage.clone(), spent));
        remembered.or_insert_with_key(|(stage, spent)| Rc::new(Remembered::of(mission, men, matters, stage, spent))).clone()
    }
}

/// Of the story's memory, what something still asks.
pub(super) struct Remembered {
    /// The facts that a condition reads.
    facts: BTreeSet<Name>,
    /// The scenes and cutscenes whose having been played tells.
    played: BTreeSet<Name>,
    /// The characters whose death, or whose not being there yet, tells.
    men: BTreeSet<Name>,
    /// The sites whose radio a condition asks.
    radios: BTreeSet<Name>,
    /// None: something counts the stashes that are found, so each of them tells.
    stashes: Option<BTreeSet<Name>>,
    questions: BTreeSet<Name>,
    talks: BTreeSet<Name>,
    /// The targets whose lives something asks, or whose harm a rule waits for.
    targets: BTreeSet<Name>,
}

impl Remembered {
    /// `stage`: where the story is. `spent`: the tracks that are off for good, whose rules ask nothing any more.
    pub fn of(mission: &Drawn, men: &Men, matters: &Matters, stage: &Name, spent: &BTreeSet<Name>) -> Remembered {
        let tracks: Vec<Name> = mission.tracks.keys().filter(|track| !spent.contains(*track)).cloned().collect();
        let stages = stages_from(mission, stage);
        let rules: Vec<&Rule> = stages.iter().flat_map(|stage| live::rules(mission, stage, &tracks)).map(|live| live.rule).collect();
        let mut remembered = Remembered {
            facts: BTreeSet::new(),
            played: matters.played.clone(),
            men: BTreeSet::new(),
            radios: BTreeSet::new(),
            stashes: Some(BTreeSet::new()),
            questions: BTreeSet::new(),
            talks: BTreeSet::new(),
            targets: BTreeSet::new(),
        };
        let mut conditions = conditions_beside_rules(mission);
        rules.iter().for_each(|rule| of_rule(rule, &mut conditions));
        let mut quantities: Vec<&Quantity> = conditions.into_iter().flat_map(quantities).collect();
        let asked_tasks: BTreeSet<&Name> = quantities
            .iter()
            .filter_map(|quantity| match quantity {
                Quantity::Done(task) | Quantity::Failed(task) => Some(task),
                _ => None,
            })
            .collect();
        // A task's count is asked only where somebody asks how the task stands: else it just leaves the task open longer,
        // which the squad can do anyway.
        let tallies = mission.objectives.iter().filter(|(name, _)| asked_tasks.contains(name));
        quantities.extend(tallies.filter_map(|(_, objective)| objective.count.as_ref()).map(|tally| &tally.counts));
        quantities.iter().for_each(|quantity| remembered.note(quantity));
        let readings = quantities.iter().filter_map(|quantity| match quantity {
            Quantity::Reading(reading) => Some(reading),
            _ => None,
        });
        remembered.men = men.asked_by(mission, readings, &rules);
        for rule in rules {
            // A use asks whether the squad has its key, as a condition would.
            if let Some(key) = &rule.needs {
                remembered.note_stash(key);
            }
            match &rule.on {
                Event::Happening(Happening::Damaged(target) | Happening::Mended(target) | Happening::Destroyed(target)) => {
                    remembered.targets.insert(target.clone());
                }
                Event::Happening(Happening::Found(stash)) => remembered.note_stash(stash),
                // A stage that begins looks back at what was held or played.
                Event::Happening(Happening::Done(Played::Talk(talk))) => {
                    remembered.talks.insert(talk.clone());
                }
                Event::Happening(Happening::Done(Played::Scene(name) | Played::Cutscene(name))) => {
                    remembered.played.insert(name.clone());
                }
                _ => {}
            }
        }
        remembered
    }

    fn note(&mut self, quantity: &Quantity) {
        match quantity {
            Quantity::Fact(fact) => {
                self.facts.insert(fact.clone());
            }
            Quantity::Reading(Reading::Radio(site)) => {
                self.radios.insert(site.clone());
            }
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

    pub fn fact(&self, name: &Name) -> bool {
        self.facts.contains(name)
    }

    pub fn played(&self, what: &Played) -> bool {
        match what {
            Played::Scene(name) | Played::Cutscene(name) => self.played.contains(name),
            Played::Talk(_) => true,
        }
    }

    pub fn man(&self, name: &Name) -> bool {
        self.men.contains(name)
    }

    pub fn radio(&self, site: &Name) -> bool {
        self.radios.contains(site)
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
