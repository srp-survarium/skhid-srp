//! The notifications without their picture: one state, changed by what is
//! told, the clock and the player.
use super::super::action::Sound;
use super::event::{Action, Event, Input};
use super::message::Message;
use super::notice::{LineId, Notice};
use super::popups::{Life, Popups};
use super::replay::{self, Prompt};
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum History {
    Closed,
    Open,
}

#[derive(Debug)]
pub(crate) struct Notifications {
    /// Every one since the game was started, the oldest first.
    lines: Vec<Notice>,
    history: History,
    popups: Popups,
    prompt: Option<Prompt>,
}

impl Notifications {
    pub fn new() -> Self {
        Self {
            lines: Vec::new(),
            history: History::Closed,
            popups: Popups::new(),
            prompt: None,
        }
    }

    /// The new state, and what to do then, in order.
    pub fn apply(&mut self, event: Event, now: Duration) -> Vec<Action> {
        match event {
            Event::Told(message) => return self.told(message, now),
            Event::Bought(item) => self.add(Notice::Bought(item), now),
            Event::Match(line) => self.add(Notice::Match(line), now),
            Event::ResultsOpened => self.popups.results_opened(),
            Event::ResultsClosed => self.popups.results_closed(now),
            Event::Crowded => self.popups.crowded(now),
            Event::Input(input) => return self.used(input, now),
            Event::Clock => {
                self.popups.clock(now);
                return self.replay(replay::Event::Clock, now);
            }
        }
        Vec::new()
    }

    fn told(&mut self, message: Message, now: Duration) -> Vec<Action> {
        let heard = Action::Sound(Sound::Invitation);
        match message {
            Message::Plain(text) => {
                self.add(Notice::Plain(text), now);
                Vec::new()
            }
            Message::Mission(mission) => {
                self.add(Notice::Mission(mission), now);
                Vec::new()
            }
            Message::Referral(referral) => {
                self.add(Notice::Referral(referral), now);
                vec![heard]
            }
            Message::Rank(rank) => {
                self.add(Notice::Rank(rank.clone()), now);
                vec![heard, Action::Rank(rank)]
            }
            Message::Level(level) => {
                self.add(Notice::Level(level), now);
                vec![heard, Action::Level(level)]
            }
            Message::Replay { id, replay } => self.replay(replay::Event::Told(id, replay), now),
            // The server was started again: it knows of no ask.
            Message::NoReplayAsked => Vec::new(),
        }
    }

    fn add(&mut self, notice: Notice, now: Duration) {
        if self.history == History::Closed {
            let line = LineId(self.lines.len());
            self.popups.come(line, notice.stays(), now);
        }
        self.lines.push(notice);
    }

    fn used(&mut self, input: Input, now: Duration) -> Vec<Action> {
        match input {
            Input::Press(line) => return self.press(line, now),
            Input::Dismiss(line) => self.popups.dismiss(line, now),
            Input::PressElsewhere => self.popups.pressed_elsewhere(now),
            Input::History => match self.history {
                // The button is grey.
                History::Closed if self.lines.is_empty() => {}
                History::Closed => {
                    self.history = History::Open;
                    self.popups.history_opened();
                    return vec![Action::HistoryOpened];
                }
                History::Open => return self.leave_history(),
            },
            Input::LeaveHistory => return self.leave_history(),
            Input::Watch(id) => return self.replay(replay::Event::Watch(id), now),
            Input::Accept => return self.replay(replay::Event::Accept, now),
            Input::ClosePrompt => return self.replay(replay::Event::Close, now),
        }
        Vec::new()
    }

    fn press(&mut self, line: LineId, now: Duration) -> Vec<Action> {
        match &self.lines[line.0] {
            Notice::Match(line) => vec![Action::Report(line.id)],
            Notice::Rank(rank) => {
                let dialog = Action::Rank(rank.clone());
                self.popups.dismiss(line, now);
                vec![dialog]
            }
            Notice::Plain(_)
            | Notice::Bought(_)
            | Notice::Mission(_)
            | Notice::Referral(_)
            | Notice::Level(_) => Vec::new(),
        }
    }

    fn leave_history(&mut self) -> Vec<Action> {
        match std::mem::replace(&mut self.history, History::Closed) {
            History::Open => vec![Action::HistoryClosed],
            History::Closed => Vec::new(),
        }
    }

    fn replay(&mut self, event: replay::Event, now: Duration) -> Vec<Action> {
        let (prompt, call) = Prompt::step(self.prompt, event, now);
        self.prompt = prompt;
        call.map(Action::Call).into_iter().collect()
    }

    /// On the screen, from the top down. One that goes has no place among the
    /// others any more: they close up under it.
    pub fn popups(&self) -> impl Iterator<Item = (LineId, &Notice, Life)> {
        let shown = self.popups.iter();
        shown.map(|(line, life)| (line, &self.lines[line.0], life))
    }

    /// History's rows, from the top down. Its button is grey while there is
    /// none.
    pub fn lines(&self) -> impl ExactSizeIterator<Item = (LineId, &Notice)> {
        let lines = self.lines.iter().enumerate();
        lines.map(|(place, notice)| (LineId(place), notice))
    }

    pub fn history(&self) -> History {
        self.history
    }

    /// The dialog of the replay asked for.
    pub fn prompt(&self) -> Option<Prompt> {
        self.prompt
    }
}
