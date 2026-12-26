//! The waves of a mission's story: each has a number, and its people are part of the cast of a match.

use crate::story::{Deed, Rule, Step, Timing};
use crate::talk::{Answer, Question};
use crate::{Mission, Name};

/// What a wave brings, as the story writes it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Size {
    pub wave: u16,
    pub group: Name,
    pub count: i64,
    pub per_player: Option<f64>,
    /// The level's factor is for how many come: not for a pressure's "at most".
    pub takes_factor: bool,
}

impl Mission {
    /// Gives each wave a number from 0 up, in the order of the stages by their names, then of the talks and of the
    /// encounters by theirs, and in each of them as the steps stand.
    pub fn number_waves(&mut self) {
        let mut next = 0;
        self.each_step(&mut |step| {
            if let Step::Deed(Deed::Wave { wave, .. }) = step {
                *wave = next;
                next += 1;
            }
        });
        // Those who return for the dead come after the story's waves, in the order of their groups.
        for returns in self.cast.groups.values_mut().flat_map(|group| &mut group.returns) {
            returns.wave = next;
            next += 1;
        }
    }

    /// Every wave, in the order of its number.
    pub(crate) fn waves(&mut self) -> Vec<Size> {
        let mut waves = Vec::new();
        self.each_step(&mut |step| {
            if let Step::Deed(Deed::Wave {
                wave,
                group,
                count,
                per_player,
                timing,
                ..
            }) = step
            {
                waves.push(Size {
                    takes_factor: !matches!(timing, Timing::Pressure(_)),
                    wave: *wave,
                    group: group.clone(),
                    count: *count,
                    per_player: *per_player,
                });
            }
        });
        waves
    }

    /// Every step of the mission, wherever it stands: a rule, a talk or a group's task, those inside an "if" too.
    pub fn every_step<'a>(&'a self, mut each: impl FnMut(&'a Step)) {
        let mut all = |steps: &'a [Step]| Step::walk(steps, &mut each);
        for rule in self.rules() {
            all(&rule.steps);
        }
        for talk in self.talks.values() {
            all(&talk.greet);
            for question in &talk.questions {
                all(match question {
                    Question::Topic(topic) => &topic.ask.steps,
                    Question::Job(job) => &job.start.steps,
                });
            }
            all(&talk.leave.steps);
            all(&talk.cleanup);
        }
        for encounter in self.encounters.values() {
            for task in &encounter.tasks {
                all(&task.done);
            }
            if let Some(order) = &encounter.order_back {
                all(&order.done);
            }
        }
    }

    /// The rules of the chapters, of the stages and of the side tracks.
    pub fn rules(&self) -> impl Iterator<Item = &Rule> {
        let chapters = self.chapters.values().map(|chapter| &chapter.rules);
        let stages = self.stages.values().map(|stage| &stage.rules);
        let tracks = self.tracks.values().map(|track| &track.rules);
        chapters.chain(stages).chain(tracks).flatten()
    }

    pub fn each_step(&mut self, each: &mut dyn FnMut(&mut Step)) {
        let mut all = |steps: &mut Vec<Step>| Step::walk_mut(steps, each);
        let chapters = self.chapters.values_mut().map(|chapter| &mut chapter.rules);
        let stages = self.stages.values_mut().map(|stage| &mut stage.rules);
        let tracks = self.tracks.values_mut().map(|track| &mut track.rules);
        for rules in chapters.chain(stages).chain(tracks) {
            for rule in rules {
                all(&mut rule.steps);
            }
        }
        for talk in self.talks.values_mut() {
            all(&mut talk.greet);
            for question in &mut talk.questions {
                let answer: &mut Answer = match question {
                    Question::Topic(topic) => &mut topic.ask,
                    Question::Job(job) => &mut job.start,
                };
                all(&mut answer.steps);
            }
            all(&mut talk.leave.steps);
            all(&mut talk.cleanup);
        }
        for scene in self.scenes.values_mut() {
            all(&mut scene.steps);
            all(&mut scene.cleanup);
        }
        for cutscene in self.cutscenes.values_mut() {
            cutscene.shots.iter_mut().for_each(|shot| all(&mut shot.steps));
            all(&mut cutscene.after);
            all(&mut cutscene.captions_only);
        }
        for encounter in self.encounters.values_mut() {
            for task in &mut encounter.tasks {
                all(&mut task.done);
            }
            if let Some(order) = &mut encounter.order_back {
                all(&mut order.done);
            }
        }
    }
}
