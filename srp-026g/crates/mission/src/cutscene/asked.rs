//! A staged talk of a short scene: the players ask in the middle of it, and a topic may have a shot of its own. The
//! shots of a talk are the scene's: they stand in its camera's table after those of its own run.

use serde::{Deserialize, Serialize};

use super::{Cutscene, Shot};
use crate::names::{Asks, NameKind};
use crate::Name;
use crate::story::{Deed, Step};
use crate::units::Seconds;

/// A staged talk that a shot of the scene opens.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Asked {
    pub talk: Name,
    /// So long the talk takes new questions.
    pub lasts: Seconds,
    /// The shots of its topics, of those that have one.
    pub shots: Vec<TopicShot>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TopicShot {
    pub topic: Name,
    pub shot: Shot,
}

impl Cutscene {
    /// Every shot that its camera can be told to show, by its place: those of its own run, then those of the topics.
    pub fn filmed(&self) -> impl Iterator<Item = &Shot> {
        let topics = self.asked.iter().flat_map(|asked| asked.shots.iter().map(|topic| &topic.shot));
        self.shots.iter().chain(topics)
    }

    /// The shot at this place of [`Cutscene::filmed`].
    pub fn shot(&self, place: usize) -> &Shot {
        self.filmed().nth(place).expect("a shot of the scene")
    }

    /// The same to change them.
    pub fn filmed_mut(&mut self) -> impl Iterator<Item = &mut Shot> {
        let topics = self.asked.iter_mut().flat_map(|asked| asked.shots.iter_mut().map(|topic| &mut topic.shot));
        self.shots.iter_mut().chain(topics)
    }

    /// The shots whose steps have run by the end of the one at this place of [`Cutscene::filmed`]: those of the run up
    /// to it, and for a topic's shot those up to the one that opens its talk, and itself.
    pub fn run_up_to(&self, place: usize) -> Vec<&Shot> {
        if let Some(own) = self.shots.get(..=place) {
            return own.iter().collect();
        }
        let topic = self.shot(place);
        let mut topics = self.asked.iter().flat_map(|asked| asked.shots.iter().map(move |one| (&asked.talk, &one.shot)));
        let talk = topics.nth(place - self.shots.len()).map(|(talk, _)| talk);
        let opens = |shot: &Shot| {
            let mut opens = false;
            Step::walk(&shot.steps, &mut |step| {
                opens |= matches!(step, Step::Deed(Deed::Talk(name)) if Some(name) == talk);
            });
            opens
        };
        let opener = self.shots.iter().position(opens).map_or(self.shots.len(), |at| at + 1);
        self.shots[..opener].iter().chain([topic]).collect()
    }

    /// The place in [`Cutscene::filmed`] of the shot of this topic of this talk, and the shot; none: it has no shot.
    pub fn topic_shot(&self, talk: &Name, topic: &Name) -> Option<(usize, &Shot)> {
        let topics = self.asked.iter().flat_map(|asked| asked.shots.iter().map(move |one| (&asked.talk, one)));
        let found = topics.enumerate().find(|(_, (of, one))| *of == talk && one.topic == *topic);
        found.map(|(place, (_, one))| (self.shots.len() + place, &one.shot))
    }
}

impl Asks for Asked {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Asked { talk, lasts: _, shots } = self;
        each(NameKind::Talk, talk);
        shots.iter_mut().for_each(|topic| topic.shot.asks(each));
    }
}
