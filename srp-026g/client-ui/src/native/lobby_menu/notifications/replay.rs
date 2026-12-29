//! The prompt that "Watch replay" on a match's line opens
//! (`docs/notes/replay_watch.md`). The server says how far the replay is
//! only when polled, and makes one in the order they are asked for.
use super::super::ids::MatchId;
use super::action::Action as Call;
use super::message::{NoReplay, Replay};
use std::num::NonZeroU64;
use std::time::Duration;

const EVERY: Duration = Duration::from_secs(1);
/// Thirty polls, and a second for the answer to the last.
const FIRST_ANSWER: Duration = Duration::from_secs(31);
const MADE: Duration = Duration::from_secs(180);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Progress {
    /// The server has not said a word of it.
    Asked,
    /// Its place in the line, 1 the one made now. `None` when not known.
    BeingMade(Option<NonZeroU64>),
}

/// An ask the server has not decided.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Wait {
    id: MatchId,
    /// The prompt says how long ago that was.
    pub asked: Duration,
    /// The next poll is due.
    poll: Duration,
    pub progress: Progress,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Ending {
    Refused(NoReplay),
    NoAnswer,
    /// It is made all the same, and can be asked for later.
    StillBeingMade,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Prompt {
    Waiting(Wait),
    /// The one with a Download.
    Ready {
        bytes: u64,
    },
    Ended(Ending),
    /// The updater downloads it and starts the game anew.
    Started,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Event {
    Watch(MatchId),
    Told(MatchId, Replay),
    Clock,
    Accept,
    Close,
}

impl Wait {
    fn new(id: MatchId, now: Duration) -> Self {
        Self {
            id,
            asked: now,
            poll: now + EVERY,
            progress: Progress::Asked,
        }
    }

    fn told(self, replay: Replay) -> Prompt {
        match replay {
            Replay::Preparing(place) => Prompt::Waiting(Self {
                progress: Progress::BeingMade(place),
                ..self
            }),
            Replay::Ready(bytes) => Prompt::Ready { bytes },
            Replay::Not(why) => Prompt::Ended(Ending::Refused(why)),
        }
    }

    /// A poll is due: it is sent, or was the last.
    fn second(self) -> (Prompt, Option<Call>) {
        let (patience, ending) = match self.progress {
            Progress::Asked => (FIRST_ANSWER, Ending::NoAnswer),
            Progress::BeingMade(_) => (MADE, Ending::StillBeingMade),
        };
        if self.poll - self.asked >= patience {
            return (Prompt::Ended(ending), None);
        }
        let next = Self {
            poll: self.poll + EVERY,
            ..self
        };
        (Prompt::Waiting(next), Some(Call::PollReplay))
    }
}

impl Prompt {
    /// The prompt after it, `None` for none, and the call to make.
    pub(super) fn step(
        prompt: Option<Self>,
        event: Event,
        now: Duration,
    ) -> (Option<Self>, Option<Call>) {
        match (prompt, event) {
            // The server keeps one ask of a player.
            (Some(Self::Waiting(_)), Event::Watch(_)) => (prompt, None),
            (_, Event::Watch(id)) => {
                let wait = Self::Waiting(Wait::new(id, now));
                (Some(wait), Some(Call::AskReplay(id)))
            }
            // An answer to the ask before is of another match.
            (Some(Self::Waiting(wait)), Event::Told(id, replay)) if id == wait.id => {
                (Some(wait.told(replay)), None)
            }
            (Some(Self::Waiting(wait)), Event::Clock) if now > wait.poll => {
                let (prompt, call) = wait.second();
                (Some(prompt), call)
            }
            (_, Event::Told(..) | Event::Clock) => (prompt, None),
            (Some(Self::Ready { .. }), Event::Accept) => {
                (Some(Self::Started), Some(Call::Download))
            }
            // Enter in a prompt that has nothing but a Close.
            (_, Event::Accept | Event::Close) => (None, None),
        }
    }
}
