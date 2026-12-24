//! A man of a group among his mates ([`Man`]): what he thinks is going on ([`Awareness`]), and whom he waits for.

use mission::words::Alert;

use super::super::view::Place;
use super::{Awareness, Call, Event, Guard, Numbers, Sign, SignKind, Strength, Time, Trouble, Where};

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Man {
    awareness: Awareness,
    /// He goes on waiting for them whatever else happens to him: who is gone is a fact of its own.
    waits_for: Vec<GoneToLook>,
}

/// A mate who said that he goes to look, and of whom he has learned nothing since.
#[derive(Clone, Debug, PartialEq)]
struct GoneToLook {
    mate: Place,
    to: Where,
    since: Time,
}

impl GoneToLook {
    /// When he should have been back.
    fn overdue(&self, numbers: &Numbers) -> Time {
        self.since.after(numbers.walk + numbers.report)
    }
}

impl Man {
    pub(crate) fn at_post(guard: Guard) -> Self {
        Self { awareness: Awareness::at_post(guard), waits_for: Vec::new() }
    }

    pub(crate) fn awareness(&self) -> &Awareness {
        &self.awareness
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
        if self.waits_for.is_empty() { Alert::Calm } else { Alert::Suspicious }
    }

    /// The man after `event` at `now`, and what he calls out. The time that has passed since his last step counts first.
    pub(crate) fn step(mut self, now: Time, event: Event, numbers: &Numbers) -> (Self, Vec<Call>) {
        let mut calls = Vec::new();
        let mut called;
        while let Some(missed) = self.misses_a_mate(now, numbers) {
            (self.awareness, called) = self.awareness.step(missed.time, Event::Sign(missed), numbers);
            calls.extend(called);
        }
        self.learns_from(now, event);
        (self.awareness, called) = self.awareness.step(now, event, numbers);
        calls.extend(called);
        (self, calls)
    }

    /// The first mate who should have been back by `now`: that is a sign by itself.
    fn misses_a_mate(&mut self, now: Time, numbers: &Numbers) -> Option<Sign> {
        let overdue = self.waits_for.iter().map(|gone| gone.overdue(numbers)).enumerate();
        let (first, time) = overdue.min_by_key(|&(_, time)| time).filter(|&(_, time)| time <= now)?;
        let GoneToLook { mate, to, .. } = self.waits_for.remove(first);
        Some(Sign { kind: SignKind::MateMissed(mate), at: to, time })
    }

    /// Whom he waits for after `event`. Whoever calls out is there, and nobody waits for a mate who is known to be gone.
    fn learns_from(&mut self, now: Time, event: Event) {
        let gone = match event {
            Event::Heard { by, call } => {
                self.waits_no_longer_for(by);
                match call {
                    Call::Look(sign) => {
                        self.waits_for.push(GoneToLook { mate: by, to: sign.at, since: now });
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
            Event::Dead(mate) => Some(mate),
            Event::Quiet | Event::Enemy(_) | Event::Bell(_) | Event::Group(_) | Event::Sent(_) | Event::Arrived | Event::Order(_) => None,
        };
        if let Some(mate) = gone {
            self.waits_no_longer_for(mate);
        }
    }

    fn waits_no_longer_for(&mut self, mate: Place) {
        self.waits_for.retain(|gone| gone.mate != mate);
    }
}
