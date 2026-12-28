//! The story's side of a talk held inside a short scene ([`mission::talk::Staged`]): the scene waits in it for the
//! players' questions. An answer is steps of the scene's own sequence, with the camera on the topic's shot if it has
//! one, and after it the scene waits again.

use std::time::Duration;

use mission::reading::time_to_read;
use mission::story::{Deed, Step};
use mission::{Name, Played};

use super::round::{Playing, Round};
use super::sequences::{Ahead, Next, Sequence};
use super::{Run, World};

/// So long after a pick the answer begins at the least and at the most.
const SHORTEST_BEAT: Duration = Duration::from_millis(1200);
const LONGEST_BEAT: Duration = Duration::from_millis(2000);

/// The beat between a pick and its answer, in which the picked question is read: as long as it takes to read,
/// within the beat's ends. It is part of the answer, so no press is taken in it.
fn beat(question: &str) -> Duration {
    time_to_read(question).clamp(SHORTEST_BEAT, LONGEST_BEAT)
}

impl Run {
    /// The staged talk in which the scene that holds the players waits for their next question; none while an answer
    /// plays, and with no such talk.
    pub fn asking(&self) -> Option<&Name> {
        self.state.sequences.iter().find_map(|sequence| match &sequence.next {
            Next::Asking(talk) => Some(talk),
            _ => None,
        })
    }

    /// The players ask this topic of the talk that waits, at this time of the scene's own: its answer comes after the
    /// beat in which the question is read, and then the talk waits again.
    pub fn puts_question(&mut self, topic: &Name, now: Duration, world: &dyn World) {
        let mission = self.mission.clone();
        let Some((seq_idx, talk, scene)) = self.state.sequences.iter().enumerate().find_map(|(idx, sequence)| {
            let Next::Asking(talk) = &sequence.next else { return None };
            let Some(Played::Cutscene(scene)) = sequence.play() else { return None };
            Some((idx, talk.clone(), scene.clone()))
        }) else {
            return;
        };
        let Some(asked) = mission.talks[&talk].questions.iter().find_map(|question| question.topic().filter(|one| one.name == *topic)) else {
            return;
        };
        self.state.asked.insert(topic.clone());
        let has_more_topics = {
            let asked_view = super::conditions::Asked { mission: &mission, state: &self.state, world };
            mission.talks[&talk].questions.iter().filter_map(|q| q.topic()).any(|t| {
                !self.state.asked.contains(&t.name) && t.only_if.as_ref().is_none_or(|cond| asked_view.holds(cond))
            })
        };
        let sequence = &mut self.state.sequences[seq_idx];
        let steps = |steps: &[Step]| steps.iter().cloned().map(Ahead::Step).collect::<Vec<_>>();
        let answer = match mission.cutscenes[&scene].topic_shot(&talk, topic) {
            Some((place, shot)) => {
                let mut answer = vec![Ahead::Shot(place)];
                answer.extend(steps(&shot.steps));
                answer.push(Ahead::ShotEnd);
                // Return to the list picture only when another visible unasked topic remains;
                // otherwise avoid a brief flash of the list camera before the next scene shot.
                if has_more_topics {
                    answer.extend(sequence.camera.map(Ahead::Camera));
                }
                answer
            }
            None => steps(&asked.ask.steps),
        };
        let again = Ahead::Step(Step::Deed(Deed::Talk(talk)));
        for ahead in answer.into_iter().chain([again]).rev() {
            sequence.ahead.push_front(ahead);
        }
        sequence.next = Next::At(now.saturating_add(beat(asked.ask.label.written())));
    }

    /// The talk that waits is over, and the scene goes on.
    pub fn ends_asking(&mut self, now: Duration, world: &dyn World) -> Round {
        let story = self.state.time;
        let waits = |sequence: &&mut Sequence| matches!(sequence.next, Next::Asking(_));
        let Some(sequence) = self.state.sequences.iter_mut().find(waits) else {
            return Round::default();
        };
        let Next::Asking(talk) = std::mem::replace(&mut sequence.next, Next::At(now)) else {
            return Round::default();
        };
        let mut playing = self.playing(world);
        playing.staged_is_over(talk, story);
        playing.round
    }
}

impl Playing<'_> {
    /// A staged talk counts as held, however it ended: the story's `done` of it comes, at its own time.
    pub(super) fn staged_is_over(&mut self, talk: Name, story: Duration) {
        self.state.talked.insert(talk.clone());
        self.played_to_end(Played::Talk(talk), story);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_beat_is_the_questions_reading_time_from_1200_to_2000_ms() {
        assert_eq!(beat("Why?"), Duration::from_millis(1200));
        assert_eq!(beat("Is the oven lit?"), Duration::from_millis(1400));
        assert_eq!(beat("And who is it that has the key to the box upstairs?"), Duration::from_millis(2000));
    }
}
