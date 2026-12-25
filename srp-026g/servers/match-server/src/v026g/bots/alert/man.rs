//! A man of a group among his mates ([`Man`]): what he thinks is going on ([`Awareness`]), and whom he waits for.

use std::time::Duration;

use mission::words::Alert;

use super::super::view::Place;
use super::{Awareness, Call, Event, Guard, News, Numbers, Sign, SignKind, Strength, Time, Trouble, Where};

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Man {
    awareness: Awareness,
    /// He goes on waiting for them whatever else happens to him: who is gone is a fact of its own.
    waits_for: Vec<Awaited>,
    /// What he has said of mates who are gone.
    gone: Vec<News>,
    /// His own time for the search that he began last. None: he has begun none, or goes by the level's.
    search: Option<Duration>,
}

/// A mate of whom he should learn something by `due`.
#[derive(Clone, Debug, PartialEq)]
struct Awaited {
    mate: Place,
    /// Where he is to be looked for if he is missed.
    at: Where,
    due: Time,
    why: Why,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Why {
    /// He said that he goes to look, or was told to go.
    GoesToLook,
    /// He is beside him and does not answer. That has not struck the man yet.
    IsSilent,
}

impl Man {
    pub(crate) fn at_post(guard: Guard) -> Self {
        Self { awareness: Awareness::at_post(guard), waits_for: Vec::new(), gone: Vec::new(), search: None }
    }

    /// He gives up the search that he has begun after `search` without the enemy.
    pub(crate) fn searches_for(&mut self, search: Duration) {
        self.search = Some(search);
    }

    pub(crate) fn awareness(&self) -> &Awareness {
        &self.awareness
    }

    /// What he is at `now` if nothing has happened to him since his last step: for his mates, who do not know that he is dead.
    pub(crate) fn by_now(&self, now: Time, numbers: &Numbers) -> Awareness {
        self.clone().step(now, Event::Quiet, numbers).0.awareness
    }

    pub(crate) fn level(&self) -> Alert {
        self.awareness.level().max(self.stops_for())
    }

    /// His level as the story learns of it.
    pub(crate) fn level_told(&self) -> Alert {
        self.awareness.level_told().max(self.stops_for())
    }

    /// Whoever watches a mate go to look has stopped for it.
    fn stops_for(&self) -> Alert {
        if self.waits_for.iter().any(|mate| mate.why == Why::GoesToLook) { Alert::Suspicious } else { Alert::Calm }
    }

    /// The man after `event` at `now`, and what he calls out. The time that has passed since his last step counts first.
    pub(crate) fn step(mut self, now: Time, event: Event, numbers: &Numbers) -> (Self, Vec<Call>) {
        let own = self.search.map(|search| Numbers { search, ..numbers.clone() });
        let numbers = own.as_ref().unwrap_or(numbers);
        let mut calls = Vec::new();
        while let Some(due) = self.waits_for.iter().map(|awaited| awaited.due).filter(|&due| due <= now).min() {
            // What he calls out until then can end the wait.
            self = self.turns(due, Event::Quiet, numbers, &mut calls);
            if let Some(missed) = self.misses_a_mate(due) {
                self = self.turns(due, Event::Sign(missed), numbers, &mut calls);
            }
        }
        self = self.turns(now, Event::Quiet, numbers, &mut calls);
        let event = if self.has_said(event) { Event::Quiet } else { event };
        self.learns_from(now, event, numbers);
        (self.turns(now, event, numbers, &mut calls), calls)
    }

    /// Whether the sign tells him no more of a mate than he has said himself: he comes upon the mate whom he saw fall.
    fn has_said(&self, event: Event) -> bool {
        let Event::Sign(Sign { kind, .. }) = event else {
            return false;
        };
        match kind.strength() {
            Strength::Grave(news) => self.gone.iter().any(|said| said.covers(news)),
            Strength::Weak | Strength::Strong | Strength::Alarm | Strength::Far => false,
        }
    }

    /// His awareness after `event`. Of whom he says that he is gone, he expects no answer.
    fn turns(mut self, now: Time, event: Event, numbers: &Numbers, calls: &mut Vec<Call>) -> Self {
        let called;
        (self.awareness, called) = self.awareness.step(now, event, numbers);
        for call in called {
            if let Call::Trouble(Trouble { news, .. }) = call
                && let Some(mate) = news.mate()
            {
                self.waits_no_longer_for(mate);
                self.gone.push(news);
            }
            calls.push(call);
        }
        self
    }

    /// The mate of whom he should have learned something at `due`: that is a sign by itself.
    fn misses_a_mate(&mut self, due: Time) -> Option<Sign> {
        let &Awaited { mate, at, .. } = self.waits_for.iter().find(|awaited| awaited.due == due)?;
        self.waits_no_longer_for(mate);
        Some(Sign { kind: SignKind::MateMissed(mate), at, time: due })
    }

    /// Whom he waits for after `event`. Whoever calls out is there, and nobody waits for a mate who is known to be gone.
    fn learns_from(&mut self, now: Time, event: Event, numbers: &Numbers) {
        let gone = match event {
            Event::Heard { by, call } => {
                self.waits_no_longer_for(by);
                self.gone.retain(|news| news.mate() != Some(by));
                match call {
                    Call::Look(sign) => {
                        let due = now.after(numbers.walk + numbers.report);
                        self.waits_for.push(Awaited { mate: by, at: sign.at, due, why: Why::GoesToLook });
                        None
                    }
                    Call::Goes { to, until } => {
                        self.waits_for.push(Awaited { mate: by, at: to, due: until.after(numbers.report), why: Why::GoesToLook });
                        None
                    }
                    Call::Nothing(_) | Call::BreaksOff => None,
                    Call::Trouble(Trouble { news, .. }) => news.mate(),
                }
            }
            Event::Sign(sign) => match sign.kind.strength() {
                Strength::Grave(news) => news.mate(),
                Strength::Weak | Strength::Strong | Strength::Alarm | Strength::Far => None,
            },
            // He is as silent at every think: that gives him no more time. Of whom he has said that he is gone, he expects no answer.
            Event::Silent { mate, at } => {
                let due = now.after(numbers.answer);
                let expects_him_sooner = self.waits_for.iter().any(|awaited| awaited.mate == mate && awaited.due <= due);
                if !expects_him_sooner && !self.gone.iter().any(|news| news.mate() == Some(mate)) {
                    self.waits_for.push(Awaited { mate, at, due, why: Why::IsSilent });
                }
                None
            }
            Event::Dead(mate) => Some(mate),
            // He is told once more while he does not come: that gives him no more time.
            Event::MateSent { mate, stands } => {
                if self.waits_for.iter().all(|awaited| awaited.mate != mate) {
                    self.waits_for.push(Awaited { mate, at: stands, due: now.after(numbers.faces), why: Why::GoesToLook });
                }
                None
            }
            Event::Quiet
            | Event::Enemy(_)
            | Event::Bell(_)
            | Event::Group(_)
            | Event::Sent(_)
            | Event::SentByRadio { .. }
            | Event::Arrived
            | Event::Order(_) => None,
        };
        if let Some(mate) = gone {
            self.waits_no_longer_for(mate);
        }
    }

    /// Another man is at the place of this mate from now on: he has said nothing of that one, and waits for no word of him.
    /// He has nothing on his mind that he must see through: he is at his post, waits for nobody and is calm.
    pub(crate) fn has_nothing_on(&self) -> bool {
        matches!(self.awareness, Awareness::AtPost { .. }) && self.waits_for.is_empty() && self.level() == Alert::Calm
    }

    /// Whether he waits to hear from the mate at this place.
    pub(crate) fn waits_for_mate(&self, mate: Place) -> bool {
        self.waits_for.iter().any(|awaited| awaited.mate == mate)
    }

    /// He forgets of whom he has said that they are gone: he knows them by their places, and another man may have one by now.
    pub(crate) fn forgets_whom_he_has_lost(&mut self) {
        self.gone.clear();
    }

    pub(crate) fn knows_no_more_of(&mut self, mate: Place) {
        self.waits_no_longer_for(mate);
        self.gone.retain(|news| news.mate() != Some(mate));
    }

    fn waits_no_longer_for(&mut self, mate: Place) {
        self.waits_for.retain(|awaited| awaited.mate != mate);
    }
}
