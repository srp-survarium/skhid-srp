//! The sequences of a story: the steps of a `do`, which run one after another beside the rule that began them, and of
//! which some wait. A sequence belongs to what the rule belongs to, as a clock does, and is cut with it. It is part of the
//! story's state, so that a checkpoint keeps it where it stood.
//!
//! **A choice** is waited for until the players have answered it ([`Run::choice`], [`Run::choose`]): the steps of the
//! answer come next.
//!
//! **A line** is waited for as long as it takes to read. The story knows no player's language: what runs the match says
//! how long that is ([`Run::time_lines`]).

use std::collections::VecDeque;
use std::time::Duration;

use mission::{Name, Text};
use mission::story::{Ask, Deed, Step};

use super::live::Layer;
use super::round::{Playing, Round};
use super::{Run, World};

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Sequence {
    ahead: VecDeque<Step>,
    pub(super) of: Layer,
    next: Next,
}

/// When the next step comes.
#[derive(Clone, Debug, PartialEq)]
enum Next {
    At(Duration),
    /// When this line, just said, has been read: nobody has said yet how long that takes.
    AfterLine(Text),
    /// When the players have answered this.
    AfterChoice(Box<Ask>),
}

impl Sequence {
    pub(super) fn new(steps: &[Step], of: Layer, at: Duration) -> Sequence {
        Sequence {
            ahead: steps.iter().cloned().collect(),
            of,
            next: Next::At(at),
        }
    }

    fn is_due(&self, now: Duration) -> bool {
        matches!(self.next, Next::At(at) if at <= now)
    }

    fn choice(&self) -> Option<&Ask> {
        match &self.next {
            Next::AfterChoice(ask) => Some(ask),
            Next::At(_) | Next::AfterLine(_) => None,
        }
    }

    /// Takes these steps before all that it still holds.
    fn puts_ahead(&mut self, steps: Vec<Step>) {
        for step in steps.into_iter().rev() {
            self.ahead.push_front(step);
        }
    }
}

/// How a sequence's waits are taken.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Pace {
    Waits,
    /// Every step at once, for one that asks what a sequence brings about and not when. A choice is still waited for.
    AtOnce,
}

impl<'a> Playing<'a> {
    /// Takes every step that has come by `now`.
    pub(super) fn run_sequences(&mut self, now: Duration, pace: Pace) {
        while self.state.end.is_none() {
            let mut sequences = self.state.sequences.iter_mut();
            let due = sequences.position(|one| one.choice().is_none() && (pace == Pace::AtOnce || one.is_due(now)));
            let Some(at) = due else {
                return;
            };
            let Some(step) = self.state.sequences[at].ahead.pop_front() else {
                self.state.sequences.remove(at);
                continue;
            };
            self.take_in_sequence(at, step, now);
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
                self.state.sequences[at].puts_ahead(if holds { then } else { otherwise });
            }
            Step::Ask(ask) => sequence.next = Next::AfterChoice(ask),
            step => {
                if let Step::Deed(Deed::Say { line, .. }) = &step {
                    sequence.next = Next::AfterLine(line.clone());
                }
                let of = sequence.of;
                let turn = self.take(&step, of, now);
                self.settle(turn, now);
            }
        }
    }

    /// The first sequence that waits for this question goes on with the steps of this answer, which is kept.
    fn choose(&mut self, question: &Name, answer: &Name, now: Duration) {
        let asks = |one: &Sequence| one.choice().is_some_and(|ask| ask.question == *question);
        let Some(at) = self.state.sequences.iter().position(asks) else {
            return;
        };
        let sequence = &mut self.state.sequences[at];
        let Some(ask) = sequence.choice() else {
            return;
        };
        let offered = ask.answers.iter().find(|offered| offered.name == *answer);
        let steps = offered.map(|offered| offered.answer.steps.clone()).unwrap_or_default();
        sequence.puts_ahead(steps);
        sequence.next = Next::At(now);
        self.state.answers.insert(question.clone(), answer.clone());
        self.run_sequences(now, Pace::Waits);
    }
}

impl Run {
    /// The choice that the story waits for the players to make: the first, if sequences wait for more than one.
    pub fn choice(&self) -> Option<&Ask> {
        self.state.sequences.iter().find_map(Sequence::choice)
    }

    /// The players have answered this question.
    pub fn choose(&mut self, question: &Name, answer: &Name, now: Duration, world: &dyn World) -> Round {
        let mut playing = self.playing(world);
        playing.choose(question, answer, now);
        playing.round
    }

    /// The lines that sequences have just said and wait for.
    pub fn lines_to_time(&self) -> impl Iterator<Item = &Text> {
        self.state
            .sequences
            .iter()
            .filter_map(|sequence| match &sequence.next {
                Next::AfterLine(line) => Some(line),
                Next::At(_) | Next::AfterChoice(_) => None,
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
