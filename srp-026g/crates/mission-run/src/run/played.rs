//! What plays for the players under its own name and ends: a sequence that a rule's `on done=` hears. Each plays once in
//! a run. A scene in the world is one: its steps run as such a sequence, and so does every `do` among them; it has ended
//! when all of them have.
//!
//! **Parts.** A part of a scene is played by whoever holds its post as the scene begins. The part's name stands in the
//! steps as a character's does, and what runs the match says who is meant ([`Run::parts`]).
//!
//! **Broken off.** What is cut before its end leaves its `cleanup` in order and is not counted as played to its end; the
//! story does not hear a `done` of it.

use std::collections::BTreeMap;
use std::time::Duration;

use mission::story::{Deed, Event, Happening, Step};
use mission::cast::Person;
use mission::{Name, Played, Who};

use super::live::Layer;
use super::round::{Playing, Round};
use super::sequences::Sequence;
use super::{Cause, Run, World};

impl<'a> Playing<'a> {
    /// `play`: the scene begins, unless it has before. One with a post that nobody holds is skipped: it has no steps, so
    /// that it ends at once and nothing waits for it.
    pub(super) fn play_scene(&mut self, name: &Name, of: Layer, at: Duration) {
        let played = Played::Scene(name.clone());
        if !self.state.begun.insert(played.clone()) {
            return;
        }
        let scene = &self.mission.scenes[name];
        let steps = if self.take_parts(&scene.roles) { scene.steps.as_slice() } else { &[] };
        self.state
            .sequences
            .push(Sequence::new(steps, of, at).of_play(Some(played)));
    }

    /// Gives each part to whoever holds its post now. False: one of the posts has nobody, and no part is given.
    pub(super) fn take_parts(&mut self, roles: &BTreeMap<Name, Name>) -> bool {
        let parts: Option<BTreeMap<Name, usize>> = roles
            .iter()
            .map(|(part, post)| Some((part.clone(), self.world.holder(post)?)))
            .collect();
        match parts {
            Some(parts) => {
                self.state.parts.extend(parts);
                true
            }
            None => false,
        }
    }

    /// Its last sequence has run out.
    pub(super) fn played_to_end(&mut self, played: Played, at: Duration) {
        self.let_parts_go(&played);
        self.state.over.insert(played.clone());
        let event = Event::Happening(Happening::Done(played));
        let turn = self.fire(self.rules_on(&event), Cause::Came, at);
        self.settle(turn, at);
        self.remark_on(&event, at);
    }

    /// Ends the parts of what was cut, and gives what it leaves in order: without its lines, which nobody is to hear.
    pub(super) fn cut_play(&mut self, played: &Played) -> impl Iterator<Item = &'a Step> + use<'a> {
        self.let_parts_go(played);
        let cleanup: &'a [Step] = match played {
            Played::Scene(name) => &self.mission.scenes[name].cleanup,
            Played::Talk(_) | Played::Cutscene(_) => &[],
        };
        let is_said = |step: &&Step| matches!(step, Step::Deed(Deed::Say { .. }));
        cleanup.iter().filter(move |step| !is_said(step))
    }

    /// Those who played a part go back to their own lives.
    fn let_parts_go(&mut self, played: &Played) {
        let mission = self.mission;
        let roles = match played {
            Played::Scene(name) => &mission.scenes[name].roles,
            Played::Cutscene(name) => &mission.cutscenes[name].roles,
            Played::Talk(_) => return,
        };
        for part in roles.keys() {
            if self.state.parts.contains_key(part) {
                let who = Who::Character(part.clone());
                self.round.deeds.push(Deed::Release(who));
            }
        }
    }
}

impl Run {
    /// Who plays each part of the scenes that have begun: a man by his place among the mission's people.
    pub fn parts(&self) -> &BTreeMap<Name, usize> {
        &self.state.parts
    }

    /// The man who is meant by this name, by his place among the mission's people: the one who plays the part of that
    /// name, or else the character.
    pub fn man(&self, name: &Name) -> usize {
        let part = self.state.parts.get(name).copied();
        part.unwrap_or_else(|| self.mission.cast.man(name))
    }

    /// How [`Run::man`] looks and is called.
    pub fn person(&self, name: &Name) -> &Person {
        self.mission.cast.men()[self.man(name)].person
    }

    /// What plays now.
    pub fn playing_now(&self) -> impl Iterator<Item = &Played> {
        let tags = self.state.sequences.iter();
        let mut tags: Vec<&Played> = tags.filter_map(Sequence::play).collect();
        tags.sort_unstable();
        tags.dedup();
        tags.into_iter()
    }

    /// Cuts this before its end.
    pub fn break_off(&mut self, played: &Played, now: Duration, world: &dyn World) -> Round {
        let mut playing = self.playing(world);
        let sequences = &mut playing.state.sequences;
        let before = sequences.len();
        sequences.retain(|sequence| sequence.play() != Some(played));
        if sequences.len() == before {
            return playing.round;
        }
        for step in playing.cut_play(played) {
            let turn = playing.take(step, Layer::Stage, now);
            playing.settle(turn, now);
        }
        playing.run_sequences(now, super::sequences::Pace::Waits);
        playing.round
    }

    /// Holds this where it is, until [`Run::take_up`].
    pub fn hold(&mut self, played: &Played) {
        let of_it = self.state.sequences.iter_mut();
        for sequence in of_it.filter(|sequence| sequence.play() == Some(played)) {
            sequence.hold();
        }
    }

    /// Goes on with what was held: first the line `resume`, if there is one, and else the last line that was said.
    pub fn take_up(&mut self, played: &Played, resume: Option<mission::Text>, now: Duration) {
        let of_it = self.state.sequences.iter_mut();
        let mut resume = resume;
        for sequence in of_it.filter(|sequence| sequence.play() == Some(played)) {
            sequence.take_up(resume.take(), now);
        }
    }
}
