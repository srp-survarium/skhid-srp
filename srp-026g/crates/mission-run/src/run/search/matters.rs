//! What of the story's memory can ever turn the story, and the story without what never does. A fact that only chooses a
//! line, or a scene that only shows something, takes it nowhere: whether it is set or was played changes neither a stage nor
//! a task, a count of men or a clock.

use std::collections::{BTreeMap, BTreeSet};

use mission::condition::{Condition, Quantity};
use mission::encounter;
use mission::story::{Deed, Event, Happening, Order, Step};
use mission::condition::Reading;
use mission::talk::{Question, Talk};
use mission::words::TaskVerb;
use mission::{Drawn, Mission, Name, Played, Who};

use super::reads::{conditions, quantities, reads_doors};
use super::super::Task;

/// What can turn the story of one mission.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Matters {
    /// The facts that a turning condition reads.
    pub facts: BTreeSet<Name>,
    /// The scenes and cutscenes whose playing changes the story.
    pub played: BTreeSet<Name>,
    /// Something reads a door.
    pub doors: bool,
    /// The encounters in which a call for help, once made, changes the story.
    pub plans: BTreeSet<Name>,
    /// The carried things that the story asks about: a condition reads one, or a rule waits for what comes of it.
    pub carried: BTreeSet<Name>,
    /// Those whose orders tell what becomes of such a thing: an order to carry it, and any that takes the place of one.
    pub carriers: BTreeSet<Who>,
}

impl Matters {
    /// The least that holds together: a condition turns the story if a step it leads to changes the story, and a step that
    /// sets a fact changes it only if a turning condition reads the fact. So both are found together, from nothing, until
    /// nothing is added.
    pub fn of(mission: &Mission) -> Matters {
        let carried = carried(mission);
        let carriers = carriers(mission, &carried);
        let mut matters = Matters { doors: reads_doors(mission), carried, carriers, ..Matters::default() };
        loop {
            let next = matters.one_step_further(mission);
            if next == matters {
                return matters;
            }
            matters = next;
        }
    }

    fn one_step_further(&self, mission: &Mission) -> Matters {
        let mut turning = Vec::new();
        for (_, rule) in mission.every_rule() {
            if changes_the_story(&rule.steps, self) {
                if let Event::When(condition) = &rule.on {
                    turning.push(condition);
                }
                turning.extend(&rule.only_if);
            }
        }
        for steps in every_list(mission) {
            turning_ifs(steps, self, &mut turning);
        }
        let mut plans = self.plans.clone();
        for (plan, call) in calls(mission) {
            if changes_the_story(&call.done, self) {
                plans.insert(plan.clone());
                turning.extend(&call.only_while);
            }
        }
        // What a talk offers is asked as it is picked, and what a clock runs by as it runs.
        for talk in mission.talks.values() {
            turning.extend(talk.questions.iter().filter_map(Question::only_if));
        }
        turning.extend(mission.clocks.values().map(|clock| &clock.condition));
        let mut next = Matters { plans, ..self.clone() };
        let tallies = mission.objectives.values().filter_map(|objective| objective.count.as_ref());
        let read = turning.into_iter().flat_map(quantities).chain(tallies.map(|tally| &tally.counts));
        next.facts.extend(read.filter_map(|quantity| match quantity {
            Quantity::Fact(fact) => Some(fact.clone()),
            _ => None,
        }));
        let scenes = mission.scenes.iter().filter(|(_, scene)| {
            changes_the_story(&scene.steps, self) || changes_the_story(&scene.cleanup, self)
        });
        next.played.extend(scenes.map(|(name, _)| name.clone()));
        let cutscenes = mission.cutscenes.iter().filter(|(_, cutscene)| {
            cutscene.filmed().any(|shot| changes_the_story(&shot.steps, self))
                || changes_the_story(&cutscene.after, self)
                || changes_the_story(&cutscene.captions_only, self)
        });
        next.played.extend(cutscenes.map(|(name, _)| name.clone()));
        let waited_for = mission.every_rule().filter(|(_, rule)| changes_the_story(&rule.steps, self));
        next.played.extend(waited_for.filter_map(|(_, rule)| match &rule.on {
            Event::Happening(Happening::Done(Played::Scene(name) | Played::Cutscene(name))) => Some(name.clone()),
            _ => None,
        }));
        next
    }
}

fn carried(mission: &Mission) -> BTreeSet<Name> {
    let read = conditions(mission).into_iter().flat_map(quantities).filter_map(|quantity| match quantity {
        Quantity::Reading(Reading::Carried(thing) | Reading::Delivered(thing)) => Some(thing),
        _ => None,
    });
    let waited_for = mission.every_rule().filter_map(|(_, rule)| match &rule.on {
        Event::Happening(
            Happening::Taken { thing, .. } | Happening::Delivered { thing, .. } | Happening::Dropped(thing),
        ) => Some(thing),
        _ => None,
    });
    read.chain(waited_for).cloned().collect()
}

/// Whoever is ordered to carry one of `carried`, and whoever else is told something that reaches one of those men.
fn carriers(mission: &Mission, carried: &BTreeSet<Name>) -> BTreeSet<Who> {
    let mut carry = BTreeSet::new();
    let mut told = BTreeSet::new();
    for steps in every_list(mission) {
        Step::walk(steps, &mut |step| match step {
            Step::Deed(Deed::Order { who, order }) => {
                if matches!(order, Order::Carry { thing, .. } if carried.contains(thing)) {
                    carry.extend(mission.cast.of(who));
                }
                told.insert(who.clone());
            }
            Step::Deed(Deed::Release(who)) => {
                told.insert(who.clone());
            }
            _ => {}
        });
    }
    told.retain(|who| mission.cast.of(who).iter().any(|man| carry.contains(man)));
    told
}

/// Every call for help that a fight plan may make, by the encounter it stands in.
pub(super) fn calls(mission: &Mission) -> impl Iterator<Item = (&Name, &encounter::Task)> {
    let tasks = mission.encounters.iter().flat_map(|(name, encounter)| encounter.tasks.iter().map(move |task| (name, task)));
    tasks.filter(|(_, task)| matches!(task.order, Order::CallHelp { .. }))
}

/// Every list of steps that the mission takes: of the rules, the talks, the scenes, the cutscenes and the calls for help.
pub(super) fn every_list(mission: &Mission) -> Vec<&[Step]> {
    let mut lists: Vec<&[Step]> = mission.every_rule().map(|(_, rule)| rule.steps.as_slice()).collect();
    for talk in mission.talks.values() {
        let Talk { with: _, greet, questions, leave, on_fight: _, on_away: _, on_dead: _, cleanup, staged: _ } = talk;
        lists.extend([greet.as_slice(), &leave.steps, cleanup]);
        lists.extend(questions.iter().map(|question| match question {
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
    lists
}

/// The conditions of these steps whose branches change the story.
pub(super) fn turning_ifs<'a>(steps: &'a [Step], matters: &Matters, conditions: &mut Vec<&'a Condition>) {
    Step::walk(steps, &mut |step| {
        if let Step::If { only_if, then, otherwise } = step
            && (changes_the_story(then, matters) || changes_the_story(otherwise, matters))
        {
            conditions.push(only_if);
        }
    });
}

/// Whether taking these steps can leave the story other than it found it. A rule that only has others do something may have
/// fired or not: it is all the same to what comes. A door that is told to open or to shut is one such, unless the story
/// reads a door.
pub(super) fn changes_the_story(steps: &[Step], matters: &Matters) -> bool {
    steps.iter().any(|step| match step {
        Step::Deed(Deed::Say { shares, .. }) => shares.iter().any(|share| changes_the_story(&share.steps, matters)),
        Step::Deed(Deed::Order { who, .. } | Deed::Release(who)) => matters.carriers.contains(who),
        Step::Deed(Deed::Hint(_) | Deed::Wave { .. } | Deed::Go { .. }) => false,
        Step::Deed(Deed::Door { .. }) => matters.doors,
        Step::Deed(
            Deed::Gesture { .. } | Deed::Face { .. } | Deed::Act { .. } | Deed::Pose { .. } | Deed::Pair(_) | Deed::Pastime { .. } | Deed::PastimeFree(_),
        ) => false,
        // Seen and heard only. That an ambush is sprung is a move of its own ([`super::told`]).
        Step::Deed(Deed::Spring(_) | Deed::Alarm(_) | Deed::Sound { .. } | Deed::SoundOff { .. } | Deed::Blast { .. }) => false,
        // Which plan a group fights by tells only where its call for help changes the story.
        Step::Encounter(plan) => matters.plans.contains(plan),
        // What is switched on is seen in the match: no rule asks.
        Step::Switch { .. } => false,
        // Pins, shown areas and music are seen and heard only: no condition asks and the search keeps none of them.
        Step::Mark { .. } | Step::Unmark(_) | Step::Reveal { .. } | Step::Deed(Deed::Music { .. } | Deed::MusicOff { .. } | Deed::Light { .. } | Deed::NightVision(_) | Deed::Goggles { .. } | Deed::Wear { .. }) => false,
        Step::Sequence(steps) | Step::Beside { after: _, steps } => changes_the_story(steps, matters),
        Step::Wait(_) => false,
        // Where a man goes is the match's; what comes if he is late may be the story's.
        Step::Go { on_timeout, .. } => changes_the_story(on_timeout, matters),
        Step::If { only_if: _, then, otherwise } => changes_the_story(then, matters) || changes_the_story(otherwise, matters),
        Step::Set { fact, .. } | Step::Add { fact, .. } => matters.facts.contains(fact),
        // A scene that changes nothing may have been played or not.
        Step::Play(name) | Step::Show(name) => matters.played.contains(name),
        Step::Goto(_)
        | Step::Win
        | Step::Fail(_)
        | Step::Timer { .. }
        | Step::Cancel(_)
        | Step::Objective { .. }
        | Step::CutRadio(_)
        | Step::Treat { .. }
        | Step::Relation { .. }
        | Step::Checkpoint { .. }
        | Step::Track { .. }
        // The answer of a choice is kept.
        | Step::Ask(_)
        // The squad sets out once, and the mission's time goes by it.
        | Step::Ready(_)
        | Step::Deed(Deed::Talk(_) | Deed::EndFight | Deed::Bring { .. } | Deed::Teleport { .. } | Deed::Dismiss(_)) => true,
    })
}

/// Whether all that these steps can still change is to show tasks that are shown already: a task is never hidden again, so a
/// rule that only does that may have fired or not.
pub(super) fn only_shows_the_shown(steps: &[Step], tasks: &BTreeMap<Name, Task>, matters: &Matters) -> bool {
    steps.iter().all(|step| match step {
        Step::Objective { objective, verb: TaskVerb::Show, why: _ } => tasks[objective] != Task::Hidden,
        other => !changes_the_story(std::slice::from_ref(other), matters),
    })
}

/// Takes every "if" out of the story both of whose branches change nothing. The free world would answer its condition in
/// every way, and each would be played to the same end.
pub(super) fn without_idle_ifs(story: &mut Mission, matters: &Matters) {
    for_every_list(story, &mut |steps| drop_idle_ifs(steps, matters));
}

fn drop_idle_ifs(steps: &mut Vec<Step>, matters: &Matters) {
    steps.retain(|step| match step {
        Step::If { only_if: _, then, otherwise } => changes_the_story(then, matters) || changes_the_story(otherwise, matters),
        _ => true,
    });
    for step in steps {
        match step {
            Step::If { only_if: _, then, otherwise } => {
                drop_idle_ifs(then, matters);
                drop_idle_ifs(otherwise, matters);
            }
            Step::Sequence(steps) | Step::Beside { after: _, steps } | Step::Go { on_timeout: steps, .. } => {
                drop_idle_ifs(steps, matters);
            }
            Step::Deed(Deed::Say { shares, .. }) => {
                shares.iter_mut().for_each(|share| drop_idle_ifs(&mut share.steps, matters));
            }
            Step::Ask(ask) => ask.answers.iter_mut().for_each(|offered| drop_idle_ifs(&mut offered.answer.steps, matters)),
            _ => {}
        }
    }
}

fn for_every_list(mission: &mut Mission, edit: &mut dyn FnMut(&mut Vec<Step>)) {
    let stages = mission.stages.values_mut().flat_map(|stage| &mut stage.rules);
    let chapters = mission.chapters.values_mut().flat_map(|chapter| &mut chapter.rules);
    let tracks = mission.tracks.values_mut().flat_map(|track| &mut track.rules);
    stages.chain(chapters).chain(tracks).for_each(|rule| edit(&mut rule.steps));
    for talk in mission.talks.values_mut() {
        edit(&mut talk.greet);
        edit(&mut talk.leave.steps);
        edit(&mut talk.cleanup);
        for question in &mut talk.questions {
            match question {
                Question::Topic(topic) => edit(&mut topic.ask.steps),
                Question::Job(job) => edit(&mut job.start.steps),
            }
        }
    }
    for scene in mission.scenes.values_mut() {
        edit(&mut scene.steps);
        edit(&mut scene.cleanup);
    }
    for cutscene in mission.cutscenes.values_mut() {
        cutscene.filmed_mut().for_each(|shot| edit(&mut shot.steps));
        edit(&mut cutscene.after);
        edit(&mut cutscene.captions_only);
    }
    for task in mission.encounters.values_mut().flat_map(|encounter| &mut encounter.tasks) {
        edit(&mut task.done);
    }
}

/// Of the facts that only go up and are held against numbers alone, the value from which on every one answers alike: one
/// above the highest number that anybody asks for. A fact that goes down, or is held against anything else, has none.
pub(super) fn caps(mission: &Drawn) -> BTreeMap<Name, i64> {
    let mut highest: BTreeMap<Name, i64> = mission.head.facts.iter().map(|fact| (fact.name.clone(), 0)).collect();
    let mut open = BTreeSet::new();
    for steps in every_list(mission) {
        Step::walk(steps, &mut |step| {
            if let Step::Add { fact, by } = step
                && *by < 0
            {
                open.insert(fact.clone());
            }
        });
    }
    for condition in conditions(mission) {
        held_against(condition, &mut highest, &mut open);
    }
    let tallies = mission.objectives.values().filter_map(|objective| objective.count.as_ref());
    open.extend(tallies.filter_map(|tally| match &tally.counts {
        Quantity::Fact(fact) => Some(fact.clone()),
        _ => None,
    }));
    highest.retain(|fact, _| !open.contains(fact));
    highest.values_mut().for_each(|highest| *highest = highest.saturating_add(1));
    highest
}

fn held_against(condition: &Condition, highest: &mut BTreeMap<Name, i64>, open: &mut BTreeSet<Name>) {
    match condition {
        Condition::All(parts) | Condition::Any(parts) => parts.iter().for_each(|part| held_against(part, highest, open)),
        Condition::Not(part) => held_against(part, highest, open),
        Condition::Numbers { left, is: _, right } => {
            for (one, other) in [(left, right), (right, left)] {
                let Quantity::Fact(fact) = one else {
                    continue;
                };
                match other {
                    Quantity::Number(number) => {
                        if let Some(highest) = highest.get_mut(fact) {
                            *highest = (*highest).max(number.ceil() as i64);
                        }
                    }
                    _ => {
                        open.insert(fact.clone());
                    }
                }
            }
        }
        _ => {}
    }
}
