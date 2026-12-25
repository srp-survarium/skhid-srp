//! The sequences of a story: the steps of a `do`, which run one after another beside the rule that began them, and of
//! which some wait. A sequence belongs to what the rule belongs to, as a clock does, and is cut with it. It is part of the
//! story's state, so that a checkpoint keeps it where it stood.
//!
//! **A choice** is waited for until the players have answered it ([`Run::choice`], [`Run::choose`]): the steps of the
//! answer come next.
//!
//! **A line** is waited for as long as it takes to read. The story knows no player's language: what runs the match says
//! how long that is ([`Run::time_lines`]). The steps at a share of a line's time are a sequence of their own, which
//! waits for that share of it.
//!
//! **An act** of a man is waited for to the moment at which it has happened, whatever becomes of him meanwhile.

use std::collections::VecDeque;
use std::time::Duration;

use mission::{Name, Percent, Text};
use mission::story::{Ask, AtShare, Deed, Pairing, Step};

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
    /// When so much of the time of this line, just said, has passed.
    InLine(Text, Percent),
    /// When the two of this step have made their motion ([`Run::pair_is_over`]), and at this time at the latest.
    AfterPair(Box<Pairing>, Duration),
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
        matches!(self.next, Next::At(at) | Next::AfterPair(_, at) if at <= now)
    }

    fn choice(&self) -> Option<&Ask> {
        match &self.next {
            Next::AfterChoice(ask) => Some(ask),
            Next::At(_) | Next::AfterLine(_) | Next::InLine(..) | Next::AfterPair(..) => None,
        }
    }

    /// A motion of two that it was waiting for is not being made any more: it begins that step again.
    pub(super) fn begins_its_pair_again(&mut self) {
        if let Next::AfterPair(pairing, _) = &self.next {
            self.ahead.push_front(Step::Deed(Deed::Pair((**pairing).clone())));
            self.next = Next::At(Duration::ZERO);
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
    /// The steps at shares of the time of a line that is being said now, each share beside whatever said it.
    pub(super) fn run_beside_line(&mut self, line: &Text, shares: &[AtShare], of: Layer) {
        let beside = shares.iter().map(|share| Sequence {
            ahead: share.steps.iter().cloned().collect(),
            of,
            next: Next::InLine(line.clone(), share.percent),
        });
        self.state.sequences.extend(beside);
    }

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
                match &step {
                    Step::Deed(Deed::Say { line, .. }) => sequence.next = Next::AfterLine(line.clone()),
                    Step::Deed(Deed::Act { who: _, act }) => {
                        let waited = self.mission.shared.motions.acts[act].waited();
                        sequence.next = Next::At(now.saturating_add(waited));
                    }
                    Step::Deed(Deed::Pair(pairing)) => {
                        let until = now.saturating_add(pairing.within.duration());
                        sequence.next = Next::AfterPair(Box::new(pairing.clone()), until);
                    }
                    _ => {}
                }
                let of = sequence.of;
                let turn = self.take(&step, of, now);
                self.settle(turn, now);
            }
        }
    }

    /// The first sequence that waits for this question goes on with the steps of this answer, which is kept.
    fn choose(&mut self, question: &Name, answer: &Name, now: Duration) {
        let asks = |one: &&mut Sequence| one.choice().is_some_and(|ask| ask.question == *question);
        let Some(sequence) = self.state.sequences.iter_mut().find(asks) else {
            return;
        };
        let Next::AfterChoice(ask) = std::mem::replace(&mut sequence.next, Next::At(now)) else {
            return;
        };
        let chosen = ask.answers.into_iter().find(|offered| offered.name == *answer);
        sequence.puts_ahead(chosen.map_or_else(Vec::new, |offered| offered.answer.steps));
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

    /// The motion of these two is over, or will never be: whoever waits for it goes on with the next look.
    pub fn pair_is_over(&mut self, men: &[Name; 2], now: Duration) {
        let waits = |one: &&mut Sequence| matches!(&one.next, Next::AfterPair(pairing, _) if pairing.men == *men);
        self.state.sequences.iter_mut().filter(waits).for_each(|sequence| sequence.next = Next::At(now));
    }

    /// The lines that sequences have just said and wait for.
    pub fn lines_to_time(&self) -> impl Iterator<Item = &Text> {
        self.state
            .sequences
            .iter()
            .filter_map(|sequence| match &sequence.next {
                Next::AfterLine(line) | Next::InLine(line, _) => Some(line),
                Next::At(_) | Next::AfterChoice(_) | Next::AfterPair(..) => None,
            })
    }

    /// Says how long from `now` each of [`Run::lines_to_time`] is read, in their order.
    pub fn time_lines(&mut self, now: Duration, read_for: impl IntoIterator<Item = Duration>) {
        let untimed = self
            .state
            .sequences
            .iter_mut()
            .filter(|sequence| matches!(sequence.next, Next::AfterLine(_) | Next::InLine(..)));
        for (sequence, time) in untimed.zip(read_for) {
            let waited = match sequence.next {
                Next::InLine(_, share) => share.of(time),
                Next::At(_) | Next::AfterLine(_) | Next::AfterChoice(_) | Next::AfterPair(..) => time,
            };
            sequence.next = Next::At(now.saturating_add(waited));
        }
    }

    /// The steps at shares of the time of a line of a talk, which has said how long its line lasts: each beside the talk,
    /// as part of the stage.
    pub(crate) fn run_beside_talk(&mut self, shares: &[AtShare], now: Duration, lasts: Duration) {
        let beside = shares
            .iter()
            .map(|share| Sequence::new(&share.steps, Layer::Stage, now.saturating_add(share.percent.of(lasts))));
        self.state.sequences.extend(beside);
    }

    /// Takes all that the sequences still hold, without their waits.
    pub(super) fn finish_sequences(&mut self, now: Duration, world: &dyn World) -> Round {
        let mut playing = self.playing(world);
        playing.run_sequences(now, Pace::AtOnce);
        playing.round
    }
}
