//! The sequences of a story: the steps of a `do`, which run one after another beside the rule that began them, and of
//! which some wait. A sequence belongs to what the rule belongs to, as a clock does, and is cut with it. It is part of the
//! story's state, so that a checkpoint keeps it where it stood.
//!
//! **A line** is waited for as long as it takes to read. The story knows no player's language: what runs the match says
//! how long that is ([`Run::time_lines`]).

use std::collections::VecDeque;
use std::time::Duration;

use mission::Text;
use mission::story::{Deed, Step};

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
            let due = sequences.position(|one| pace == Pace::AtOnce || one.is_due(now));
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
                let branch = if holds { then } else { otherwise };
                for step in branch.into_iter().rev() {
                    self.state.sequences[at].ahead.push_front(step);
                }
            }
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
