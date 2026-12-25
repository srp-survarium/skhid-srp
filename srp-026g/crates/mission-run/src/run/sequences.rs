//! The sequences of a story: the steps of a `do`, which run one after another beside the rule that began them, and of
//! which some wait. A sequence belongs to what the rule belongs to, as a clock does, and is cut with it. It is part of the
//! story's state, so that a checkpoint keeps it where it stood.
//!
//! **A line** is waited for as long as it takes to read. The story knows no player's language: what runs the match says
//! how long that is ([`Run::time_lines`]).

use std::collections::VecDeque;
use std::time::Duration;

use mission::story::{Deed, Step};
use mission::{Played, Speaker, Text};

use super::live::Layer;
use super::round::{Playing, Round};
use super::{Run, World};

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Sequence {
    ahead: VecDeque<Step>,
    pub(super) of: Layer,
    next: Next,
    /// What it is a part of, if that plays under its own name.
    play: Option<Played>,
    /// It takes no step while this holds.
    is_held: bool,
    /// Who said the last line of it, and the line.
    last_said: Option<(Speaker, Text)>,
}

/// When the next step comes.
#[derive(Clone, Debug, PartialEq)]
enum Next {
    At(Duration),
    /// When this line, just said, has been read: nobody has said yet how long that takes.
    AfterLine(Text),
}

impl Sequence {
    pub(super) fn new(steps: &[Step], of: Layer, at: Duration) -> Sequence {
        Sequence {
            ahead: steps.iter().cloned().collect(),
            of,
            next: Next::At(at),
            play: None,
            is_held: false,
            last_said: None,
        }
    }

    pub(super) fn of_play(self, play: Option<Played>) -> Sequence {
        Sequence { play, ..self }
    }

    pub(super) fn play(&self) -> Option<&Played> {
        self.play.as_ref()
    }

    pub(super) fn hold(&mut self) {
        self.is_held = true;
    }

    /// Goes on from now. Whoever was held says `resume`, or without one his last line again, and then what was to come.
    pub(super) fn take_up(&mut self, resume: Option<Text>, now: Duration) {
        if !std::mem::replace(&mut self.is_held, false) {
            return;
        }
        if let Some((speaker, last)) = self.last_said.clone() {
            let line = resume.unwrap_or(last);
            let again = Deed::Say {
                speaker,
                line,
                gesture: None,
            };
            self.ahead.push_front(Step::Deed(again));
        }
        self.next = Next::At(now);
    }

    fn is_due(&self, now: Duration) -> bool {
        !self.is_held && matches!(self.next, Next::At(at) if at <= now)
    }
}

/// How a sequence's waits are taken.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Pace {
    Waits,
    /// Every step at once, for one that asks what a sequence brings about and not when.
    AtOnce,
}

impl<'a> Playing<'a> {
    /// Takes every step that has come by `now`.
    pub(super) fn run_sequences(&mut self, now: Duration, pace: Pace) {
        while self.state.end.is_none() {
            let mut sequences = self.state.sequences.iter_mut();
            let due = sequences.position(|one| match pace {
                Pace::Waits => one.is_due(now),
                Pace::AtOnce => !one.is_held,
            });
            let Some(at) = due else {
                return;
            };
            let Some(step) = self.state.sequences[at].ahead.pop_front() else {
                self.run_out(at, now);
                continue;
            };
            self.take_in_sequence(at, step, now);
        }
    }

    /// The sequence at this place has no step left.
    fn run_out(&mut self, at: usize, now: Duration) {
        let Some(play) = self.state.sequences.remove(at).play else {
            return;
        };
        let goes_on = self.state.sequences.iter();
        if !goes_on.map(Sequence::play).any(|other| other == Some(&play)) {
            self.played_to_end(play, now);
        }
    }

    /// One step of the sequence at this place. A step that changes the stage may cut the sequence itself.
    fn take_in_sequence(&mut self, at: usize, step: Step, now: Duration) {
        let sequence = &mut self.state.sequences[at];
        match step {
            Step::Wait(time) => sequence.next = Next::At(now.saturating_add(time.duration())),
            // What it decides between may wait, so its steps are the sequence's own.
            Step::If {
                only_if,
                then,
                otherwise,
            } => {
                let holds = self.asked().holds(&only_if);
                let branch = if holds { then } else { otherwise };
                for step in branch.into_iter().rev() {
                    self.state.sequences[at].ahead.push_front(step);
                }
            }
            step => {
                if let Step::Deed(Deed::Say { speaker, line, .. }) = &step {
                    sequence.next = Next::AfterLine(line.clone());
                    sequence.last_said = Some((speaker.clone(), line.clone()));
                }
                let of = sequence.of;
                // A `do` among its steps is a part of the same.
                self.within = sequence.play.clone();
                let turn = self.take(&step, of, now);
                self.within = None;
                self.settle(turn, now);
            }
        }
    }
}

impl Run {
    /// The lines that sequences have just said and wait for.
    pub fn lines_to_time(&self) -> impl Iterator<Item = &Text> {
        self.state
            .sequences
            .iter()
            .filter_map(|sequence| match &sequence.next {
                Next::AfterLine(line) => Some(line),
                Next::At(_) => None,
            })
    }

    /// Says how long from `now` each of [`Run::lines_to_time`] is read, in their order.
    pub fn time_lines(&mut self, now: Duration, read_for: impl IntoIterator<Item = Duration>) {
        let untimed = self
            .state
            .sequences
            .iter_mut()
            .filter(|sequence| matches!(sequence.next, Next::AfterLine(_)));
        for (sequence, time) in untimed.zip(read_for) {
            sequence.next = Next::At(now.saturating_add(time));
        }
    }

    /// Takes all that the sequences still hold, without their waits.
    pub(super) fn finish_sequences(&mut self, now: Duration, world: &dyn World) -> Round {
        let mut playing = self.playing(world);
        playing.run_sequences(now, Pace::AtOnce);
        playing.round
    }
}
