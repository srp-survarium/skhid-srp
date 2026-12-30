//! The queue of the boxes. Nothing opens one but by an event.
use super::super::action::Sound;
use super::body::{Body, Manner};
use super::event::{Action, Around, Event};
use super::message::{DailyBonus, Message};
use super::queue::{Dialog, Queue};
use super::words::{Buttons, Words};
use std::time::Duration;

pub(crate) use super::queue::BoxId;

/// One box is up, and the oldest of the others comes next.
pub(crate) struct Dialogs<T> {
    last: BoxId,
    lobby: Queue<T>,
    /// What was asked for over the results, while they are up. The lobby's
    /// boxes are hidden then.
    over_results: Option<Queue<T>>,
    /// As it was told last.
    bonus: Option<DailyBonus>,
}

/// The box that is up.
#[derive(Debug)]
pub(crate) struct Shown<'a, T> {
    /// With another one the box is a new one, and grows anew.
    pub id: BoxId,
    pub body: &'a Body<T>,
    /// Its text, or the first line. `None` when that is a guest's.
    pub words: Option<Words>,
    pub buttons: Buttons,
}

impl<T: PartialEq> Dialogs<T> {
    pub fn new() -> Self {
        Self {
            last: BoxId(0),
            lobby: Queue::default(),
            over_results: None,
            bonus: None,
        }
    }

    /// The new state, and what is to be done then, in order.
    pub fn apply(&mut self, event: Event<T>, around: Around<'_>) -> Vec<Action<T>> {
        let before = self.up().map(|dialog| dialog.id);
        let mut out = self.step(event, around);
        let after = self.up().map(|dialog| dialog.id);
        if after.is_some() && after != before {
            out.push(Action::Opened);
        }
        out
    }

    fn step(&mut self, event: Event<T>, around: Around<'_>) -> Vec<Action<T>> {
        match event {
            Event::Told(message) => return self.told(message),
            Event::Ask(request) => return self.ask(request.into()),
            Event::Replay(Some(prompt)) => return self.follow(Body::Replay(prompt), around.now),
            Event::Replay(None) => self.remove(|body| matches!(body, Body::Replay(_))),
            Event::Range(Some(range)) => return self.follow(Body::Range(range), around.now),
            Event::Range(None) => self.remove(|body| matches!(body, Body::Range(_))),
            Event::Hold(whose, how) => {
                for body in self.bodies() {
                    if let Body::Guest { guest, hold } = body
                        && *guest == whose
                    {
                        *hold = how;
                    }
                }
            }
            Event::Done(whose) => {
                self.remove(|body| matches!(body, Body::Guest { guest, .. } if *guest == whose));
            }
            Event::ResultsOpened => {
                self.over_results.get_or_insert_default();
            }
            Event::ResultsClosed => {
                if let Some(over) = self.over_results.take() {
                    self.lobby.join(over);
                }
            }
            Event::Match => {
                let queue = match &mut self.over_results {
                    Some(over) if over.up.is_some() => over,
                    _ => &mut self.lobby,
                };
                return queue.step(|body| body.interrupted(around));
            }
            Event::Clock => {
                let calls = self.bodies().filter_map(|body| match body {
                    Body::ChangeName(change) => change.clock(around.now),
                    _ => None,
                });
                return calls.map(Action::Call).collect();
            }
            Event::Input(input) => {
                let queue = self.over_results.as_mut().unwrap_or(&mut self.lobby);
                return queue.step(|body| body.used(input, around));
            }
        }
        Vec::new()
    }

    fn told(&mut self, message: Message) -> Vec<Action<T>> {
        match message {
            Message::Tell { id, text } => self.ask(Body::Told { id, text }),
            Message::Ask { id, text } => self.ask(Body::Asked { id, text }),
            // The top bar keeps it, and asks for the box with it.
            Message::NameCost(_) => Vec::new(),
            Message::NameChecked(answer) => {
                for body in self.bodies() {
                    if let Body::ChangeName(change) = body {
                        change.checked(answer.clone());
                    }
                }
                Vec::new()
            }
            Message::DailyBonus(bonus) => {
                self.bonus = Some(bonus);
                Vec::new()
            }
            Message::ShowDailyBonus => match &self.bonus {
                Some(bonus) => self.ask(Body::DailyBonus(bonus.clone())),
                None => Vec::new(),
            },
        }
    }

    fn ask(&mut self, body: Body<T>) -> Vec<Action<T>> {
        self.remove(|old| body.replaces(old));
        self.last.0 += 1;
        let heard = body.is_heard().then_some(Action::Sound(Sound::Message));
        let manner = body.manner();
        // A refusal is seen over the results: it may be of a card used there.
        let is_over = manner == Manner::AtOnce || matches!(body, Body::Told { .. });
        let new = Dialog {
            id: self.last,
            body,
        };
        match &mut self.over_results {
            Some(over) if is_over => over.add(new, Manner::AtOnce),
            _ => self.lobby.add(new, manner),
        }
        Vec::from_iter(heard)
    }

    /// Another part tells how its box is now. With another text it is a new
    /// one, and until then its numbers move.
    fn follow(&mut self, told: Body<T>, now: Duration) -> Vec<Action<T>> {
        let key = |body: &Body<T>| body.words(now).and_then(|words| words.key());
        let old = self.bodies().find(|old| told.replaces(old));
        if let Some(old) = old
            && key(old) == key(&told)
        {
            *old = told;
            return Vec::new();
        }
        self.ask(told)
    }

    fn queues(&mut self) -> impl Iterator<Item = &mut Queue<T>> {
        std::iter::once(&mut self.lobby).chain(self.over_results.as_mut())
    }

    fn bodies(&mut self) -> impl Iterator<Item = &mut Body<T>> {
        self.queues().flat_map(Queue::bodies)
    }

    fn remove(&mut self, is_it: impl Fn(&Body<T>) -> bool) {
        for queue in self.queues() {
            queue.remove(&is_it);
        }
    }

    fn up(&self) -> Option<&Dialog<T>> {
        self.over_results
            .as_ref()
            .unwrap_or(&self.lobby)
            .up
            .as_ref()
    }

    // What is shown.

    pub fn shown(&self, around: Around<'_>) -> Option<Shown<'_, T>> {
        self.up().map(|Dialog { id, body }| Shown {
            id: *id,
            body,
            words: body.words(around.now),
            buttons: body.buttons(around),
        })
    }

    /// One is up, or waits for the results to close: the lobby's own keys
    /// (R, Enter for Play, the item search) do nothing.
    pub fn is_any(&self) -> bool {
        self.lobby.up.is_some() || self.up().is_some()
    }
}
