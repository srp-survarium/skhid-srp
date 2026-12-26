//! Side tracks that only ride along. Such a track ticks tasks, cuts radios and sends away people that nothing else goes by, so
//! the story goes the same way with its rules and without them: whether the mission can be won is searched without them, and
//! each is then searched once with the story, for its own rules and tasks. Searched all together, the states of the tracks
//! would multiply each other's.

use std::collections::BTreeSet;

use mission::condition::{Condition, Quantity, Reading};
use mission::story::{Deed, Event, Step};
use mission::talk::{Question, Talk};
use mission::cast::People;
use mission::{Mission, Name, NameKind};

use super::reads::{changes_the_story, quantities, reads_doors};

/// A riding track.
pub(super) struct Rider {
    pub track: Name,
    /// The tasks that its rules tick.
    pub tasks: BTreeSet<Name>,
}

/// What the rules of a track change, beside the track itself.
#[derive(Default)]
struct Changes<'a> {
    tasks: BTreeSet<&'a Name>,
    radios: BTreeSet<&'a Name>,
    /// The groups whose people it sends out of the story.
    dismissed: BTreeSet<&'a Name>,
    reads_doors: bool,
}

/// The riding tracks of the mission.
pub(super) fn of(mission: &Mission) -> Vec<Rider> {
    mission.tracks.keys().filter_map(|track| rider(mission, track)).collect()
}

/// The story with no rules on its riding tracks, but for those of `kept`.
pub(super) fn muted(story: &Mission, riders: &[Rider], kept: Option<&Name>) -> Mission {
    let mut muted = story.clone();
    for rider in riders.iter().filter(|rider| Some(&rider.track) != kept) {
        muted.tracks.get_mut(&rider.track).expect("a track of the mission").rules.clear();
    }
    muted
}

fn rider(mission: &Mission, track: &Name) -> Option<Rider> {
    let mut changes = Changes { reads_doors: reads_doors(mission), ..Changes::default() };
    let rules = &mission.tracks[track].rules;
    if !rules.iter().all(|rule| changes.are_all_its_own(&rule.steps, track)) {
        return None;
    }
    let others = mission.tracks.iter().filter(|(other, _)| *other != track);
    let mut others = others.flat_map(|(_, other)| &other.rules);
    let is_shared = others.any(|rule| ticks_any(&rule.steps, &changes.tasks));
    let is_asked = gone_by(mission, track).into_iter().flat_map(quantities).any(|quantity| changes.is_asked_by(quantity))
        || mission.objectives.values().filter_map(|objective| objective.count.as_ref()).any(|tally| changes.is_asked_by(&tally.counts));
    let is_missed = is_any_asked_for(mission, track, &changes.dismissed);
    let tasks = changes.tasks.into_iter().cloned().collect();
    (!is_shared && !is_asked && !is_missed).then(|| Rider { track: track.clone(), tasks })
}

/// Whether the story outside this track names one of these groups, its side or one of its characters. Who is named nowhere
/// is missed by nothing when he is gone.
fn is_any_asked_for(mission: &Mission, track: &Name, groups: &BTreeSet<&Name>) -> bool {
    if groups.is_empty() {
        return false;
    }
    let asked = mission.story_asks_beside(track);
    let is_asked = |kinds: &[NameKind], name: &Name| kinds.iter().any(|&kind| asked.contains(&(kind, name.clone())));
    groups.iter().any(|&group| {
        let of = &mission.cast.groups[group];
        let mut characters = of.people.iter().filter_map(|people| match people {
            People::Character(character) => Some(&character.name),
            People::Unnamed { .. } | People::Wave { .. } => None,
        });
        is_asked(&[NameKind::Group, NameKind::Counted], group)
            || is_asked(&[NameKind::Side, NameKind::Counted], &of.side)
            || characters.any(|name| is_asked(&[NameKind::Character], name))
    })
}

impl<'a> Changes<'a> {
    /// Whether these steps of the track change nothing but the track itself and what is noted here.
    fn are_all_its_own(&mut self, steps: &'a [Step], track: &Name) -> bool {
        steps.iter().all(|step| match step {
            Step::Objective { objective, .. } => {
                self.tasks.insert(objective);
                true
            }
            Step::CutRadio(site) => {
                self.radios.insert(site);
                true
            }
            Step::Track { track: switched, to: _ } => switched == track,
            Step::Deed(Deed::Dismiss(group)) => {
                self.dismissed.insert(group);
                true
            }
            Step::If { only_if: _, then, otherwise } => {
                self.are_all_its_own(then, track) && self.are_all_its_own(otherwise, track)
            }
            Step::Sequence(steps) | Step::Beside { after: _, steps } => self.are_all_its_own(steps, track),
            other => !changes_the_story(std::slice::from_ref(other), self.reads_doors),
        })
    }

    fn is_asked_by(&self, quantity: &Quantity) -> bool {
        match quantity {
            Quantity::Done(task) | Quantity::Failed(task) => self.tasks.contains(task),
            Quantity::Reading(Reading::Radio(site)) => self.radios.contains(site),
            _ => false,
        }
    }
}

fn ticks_any(steps: &[Step], tasks: &BTreeSet<&Name>) -> bool {
    steps.iter().any(|step| match step {
        Step::Objective { objective, .. } => tasks.contains(objective),
        Step::If { only_if: _, then, otherwise } => ticks_any(then, tasks) || ticks_any(otherwise, tasks),
        _ => false,
    })
}

/// The conditions outside this track by which the story goes one way or another: not those that only decide what others are
/// told to do.
fn gone_by<'a>(mission: &'a Mission, track: &Name) -> Vec<&'a Condition> {
    let reads_doors = reads_doors(mission);
    let mut conditions = Vec::new();
    let of_others = mission.every_rule().filter(|(within, _)| *within != track);
    for (_, rule) in of_others {
        if changes_the_story(&rule.steps, reads_doors) {
            if let Event::When(condition) = &rule.on {
                conditions.push(condition);
            }
            conditions.extend(&rule.only_if);
        }
        turning(&rule.steps, reads_doors, &mut conditions);
    }
    for talk in mission.talks.values() {
        let Talk { with: _, greet, questions, leave, on_fight: _, on_away: _, on_dead: _, cleanup, staged: _ } = talk;
        for steps in [greet, &leave.steps, cleanup] {
            turning(steps, reads_doors, &mut conditions);
        }
        for question in questions {
            conditions.extend(question.only_if());
            let answer = match question {
                Question::Topic(topic) => &topic.ask,
                Question::Job(job) => &job.start,
            };
            turning(&answer.steps, reads_doors, &mut conditions);
        }
    }
    for scene in mission.scenes.values() {
        for steps in [&scene.steps, &scene.cleanup] {
            turning(steps, reads_doors, &mut conditions);
        }
    }
    for cutscene in mission.cutscenes.values() {
        for shot in cutscene.filmed() {
            turning(&shot.steps, reads_doors, &mut conditions);
        }
        turning(&cutscene.after, reads_doors, &mut conditions);
        turning(&cutscene.captions_only, reads_doors, &mut conditions);
    }
    conditions.extend(mission.clocks.values().map(|clock| &clock.condition));
    conditions
}

/// The conditions of these steps whose branches change the story.
fn turning<'a>(steps: &'a [Step], reads_doors: bool, conditions: &mut Vec<&'a Condition>) {
    Step::walk(steps, &mut |step| {
        if let Step::If { only_if, then, otherwise } = step
            && (changes_the_story(then, reads_doors) || changes_the_story(otherwise, reads_doors))
        {
            conditions.push(only_if);
        }
    });
}
