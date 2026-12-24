//! A man of a group among his mates ([`Man`]): what he thinks is going on ([`Awareness`]), and whom he waits for.

use mission::words::Alert;

use super::super::view::Place;
use super::{Awareness, Call, Event, Guard, Numbers, Sign, SignKind, Strength, Time, Trouble, Where};

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Man {
    awareness: Awareness,
    /// He goes on waiting for them whatever else happens to him: who is gone is a fact of its own.
    waits_for: Vec<Awaited>,
}

/// A mate of whom he should hear, and of whom he has learned nothing since.
#[derive(Clone, Debug, PartialEq)]
struct Awaited {
    mate: Place,
    /// Where he looks for him once he misses him.
    at: Where,
    /// When he misses him.
    by: Time,
    why: Why,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Why {
    /// He said that he goes to look.
    WentToLook,
    /// He is beside him and does not answer. That has not struck the man yet.
    IsSilent,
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
        if self.waits_for.iter().any(|mate| mate.why == Why::WentToLook) { Alert::Suspicious } else { Alert::Calm }
    }

    /// The man after `event` at `now`, and what he calls out. The time that has passed since his last step counts first.
    pub(crate) fn step(mut self, now: Time, event: Event, numbers: &Numbers) -> (Self, Vec<Call>) {
        let mut calls = Vec::new();
        let mut called;
        while let Some(missed) = self.misses_a_mate(now) {
            (self.awareness, called) = self.awareness.step(missed.time, Event::Sign(missed), numbers);
            calls.extend(called);
        }
        self.learns_from(now, event, numbers);
        (self.awareness, called) = self.awareness.step(now, event, numbers);
        calls.extend(called);
        (self, calls)
    }

    /// The first mate of whom he should have heard by `now`: that is a sign by itself.
    fn misses_a_mate(&mut self, now: Time) -> Option<Sign> {
        let overdue = self.waits_for.iter().filter(|awaited| awaited.by <= now);
        let &Awaited { mate, at, by, .. } = overdue.min_by_key(|awaited| awaited.by)?;
        self.waits_no_longer_for(mate);
        Some(Sign { kind: SignKind::MateMissed(mate), at, time: by })
    }

    /// Whom he waits for after `event`. Whoever calls out is there, and nobody waits for a mate who is known to be gone.
    fn learns_from(&mut self, now: Time, event: Event, numbers: &Numbers) {
        let gone = match event {
            Event::Heard { by, call } => {
                self.waits_no_longer_for(by);
                match call {
                    Call::Look(sign) => {
                        let back = now.after(numbers.walk + numbers.report);
                        self.waits_for.push(Awaited { mate: by, at: sign.at, by: back, why: Why::WentToLook });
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
            Event::Silent { mate, at } => {
                self.waits_for.push(Awaited { mate, at, by: now.after(numbers.answer), why: Why::IsSilent });
                None
            }
            Event::Dead(mate) => Some(mate),
            Event::Quiet | Event::Enemy(_) | Event::Bell(_) | Event::Group(_) | Event::Sent(_) | Event::Arrived | Event::Order(_) => None,
        };
        if let Some(mate) = gone {
            self.waits_no_longer_for(mate);
        }
    }

    fn waits_no_longer_for(&mut self, mate: Place) {
        self.waits_for.retain(|awaited| awaited.mate != mate);
    }
}
