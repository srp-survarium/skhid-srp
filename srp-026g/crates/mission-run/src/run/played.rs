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
use std::collections::BTreeSet;
use mission::cast::Person;
use mission::{Name, Played, Speaker, Who};

use super::live::Layer;
use super::round::{Playing, Round, Turn};
use super::sequences::Sequence;
use super::shown::broken_off_music;
use super::{Cause, Noted, Run, World};

impl<'a> Playing<'a> {
    /// `play`: the scene begins, unless it has before. One with a post that nobody holds is skipped: it has no steps, so
    /// that it ends at once and nothing waits for it.
    pub(super) fn play_scene(&mut self, name: &Name, of: Layer, at: Duration) {
        let played = Played::Scene(name.clone());
        if !self.state.begun.insert(played.clone()) {
            return;
        }
        let scene = &self.mission.scenes[name];
        let steps = match self.take_parts(&scene.roles, &BTreeSet::new()) {
            Ok(()) => scene.steps.as_slice(),
            Err((part, post)) => {
                self.note(at, Noted::Skipped { scene: name.clone(), part, post });
                &[]
            }
        };
        self.state
            .sequences
            .push(Sequence::new(steps, of, at).of_play(Some(played)));
    }

    /// Gives each part to whoever holds its post now; a part that `may_miss` stays without a man if nobody does. An
    /// error names another part and its post that has nobody; then no part is given.
    pub(super) fn take_parts(
        &mut self,
        roles: &BTreeMap<Name, Name>,
        may_miss: &BTreeSet<Name>,
    ) -> Result<(), (Name, Name)> {
        let mut parts = BTreeMap::new();
        for (part, post) in roles {
            match self.world.holder(post) {
                Some(holder) => {
                    parts.insert(part.clone(), holder);
                }
                None if may_miss.contains(part) => {}
                None => return Err((part.clone(), post.clone())),
            }
        }
        for part in may_miss {
            self.state.parts.remove(part);
        }
        self.state.parts.extend(parts);
        Ok(())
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

    /// Takes what plays out of the story before its end, and leaves in order what its `cleanup` says. False: it did
    /// not play.
    pub(super) fn cut_off(&mut self, played: &Played, now: Duration) -> bool {
        let sequences = &mut self.state.sequences;
        let before = sequences.len();
        let of_it = sequences.iter().filter(|sequence| sequence.play() == Some(played));
        let far: Vec<usize> = of_it.flat_map(|sequence| sequence.far.iter().copied()).collect();
        sequences.retain(|sequence| sequence.play() != Some(played));
        if sequences.len() == before {
            return false;
        }
        if let Played::Cutscene(name) = played
            && self.mission.cutscenes[name].touches_the_music()
        {
            self.round.deeds.push(broken_off_music());
        }
        self.round.put_back.extend(far);
        for step in self.cut_play(played) {
            let turn = self.take(step, Layer::Stage, now);
            self.settle(turn, now);
        }
        true
    }

    /// `on-dead`: cuts what plays, wherever it has come to, and goes to the stage that is named for that. It is not
    /// played to its end, and nothing hears it done.
    pub(super) fn stop_for_death(&mut self, played: &Played, now: Duration) -> bool {
        let mission = self.mission;
        let on_dead = match played {
            Played::Scene(name) => mission.scenes[name].on_dead.as_ref(),
            Played::Cutscene(name) => mission.cutscenes[name].on_dead.as_ref(),
            Played::Talk(_) => return false,
        };
        let is_cut = self.cut_off(played, now);
        if is_cut {
            let goto = on_dead.and_then(|dead| dead.goto.as_ref());
            self.settle(goto.map(Turn::Goto), now);
        }
        is_cut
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
        if playing.cut_off(played, now) {
            playing.run_sequences(now, super::sequences::Pace::Waits);
        }
        playing.round
    }

    /// Cuts this because one who played in it has died, and goes where its `on-dead` says.
    pub fn break_off_for_death(&mut self, played: &Played, now: Duration, world: &dyn World) -> Round {
        let mut playing = self.playing(world);
        if playing.stop_for_death(played, now) {
            playing.run_sequences(now, super::sequences::Pace::Waits);
        }
        playing.round
    }

    /// Holds this where it is, until [`Run::take_up`].
    pub fn hold(&mut self, played: &Played, now: Duration) {
        let of_it = self.state.sequences.iter_mut();
        for sequence in of_it.filter(|sequence| sequence.play() == Some(played)) {
            sequence.hold(now);
        }
    }

    pub fn is_held(&self, played: &Played) -> bool {
        let mut of_it = self.state.sequences.iter().filter(|sequence| sequence.play() == Some(played));
        of_it.any(Sequence::is_held)
    }

    /// Goes on with what was held: first the line `resume`, if there is one, and else the last line that was said.
    pub fn take_up(&mut self, played: &Played, resume: Option<mission::Text>, now: Duration) {
        let of_it = self.state.sequences.iter_mut();
        // Only one of its sequences says it: the first that has said anything.
        let mut resume = Some(resume);
        for sequence in of_it.filter(|sequence| sequence.play() == Some(played)) {
            let speaks = if sequence.has_said() { resume.take() } else { None };
            sequence.take_up(speaks.is_some(), speaks.flatten(), now);
        }
    }

    /// Who said the last line of this.
    pub fn last_speaker(&self, played: &Played) -> Option<&Speaker> {
        let of_it = self.state.sequences.iter().filter(|sequence| sequence.play() == Some(played));
        of_it.filter_map(Sequence::last_speaker).next()
    }
}
