//! Setting out: the story's side of a `ready` step ([`mission::story::Ready`]). The step's sequence waits until whoever
//! plays the story says that the squad sets out, and the mission's own clock, by which its time limit goes, begins then.
//! A mission with no such step has set out as it begins.

use std::time::Duration;

use mission::story::Ready;

use super::round::Playing;
use super::sequences::{Pace, Sequence};
use super::{Run, State, World};

/// How far the squad is with setting out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Departure {
    /// The story has not come to its `ready` step.
    NotAsked,
    /// It waits at it.
    Asked,
    /// It set out at this time of the story.
    SetOut(Duration),
}

impl Departure {
    /// What a run goes on with after it has gone back to a checkpoint that kept `kept`, taken at the story's time `at`:
    /// who has set out once does not do so again, and his clock goes on from the checkpoint.
    pub(super) fn after_going_back(self, kept: Departure, at: Duration) -> Departure {
        match (self, kept) {
            (Departure::SetOut(_), Departure::NotAsked | Departure::Asked) => Departure::SetOut(at),
            _ => kept,
        }
    }
}

impl State {
    pub fn has_set_out(&self) -> bool {
        matches!(self.departure, Departure::SetOut(_))
    }

    /// How much of the mission's time has passed: none until the squad has set out.
    pub fn mission_time(&self) -> Duration {
        match self.departure {
            Departure::SetOut(at) => self.time.saturating_sub(at),
            Departure::NotAsked | Departure::Asked => Duration::ZERO,
        }
    }
}

impl Playing<'_> {
    /// A step that the story takes by time: it may be left with nobody waiting for the players, when its stage is left.
    /// Then they are asked no more and have set out.
    pub(super) fn sets_out_unasked(&mut self, at: Duration) {
        let is_waited_for = self.state.sequences.iter().any(|one| one.ready().is_some());
        if self.state.departure == Departure::Asked && !is_waited_for {
            self.state.departure = Departure::SetOut(at);
        }
    }
}

impl Run {
    /// What the players are asked to be ready for now: a sequence that is held asks nobody.
    pub fn asks_ready(&self) -> Option<&Ready> {
        if self.state.end.is_some() {
            return None;
        }
        self.state.sequences.iter().filter(|one| !one.is_held()).find_map(Sequence::ready)
    }

    /// The squad sets out, at this time of the story: whoever waited for that goes on.
    pub fn set_out(&mut self, now: Duration, world: &dyn World) -> super::Round {
        if self.asks_ready().is_none() {
            return super::Round::default();
        }
        self.state.departure = Departure::SetOut(now);
        self.state.sequences.iter_mut().for_each(|one| one.passes_the_ready(now));
        let mut playing = self.playing(world);
        playing.run_sequences(now, Pace::Waits);
        playing.round
    }
}
