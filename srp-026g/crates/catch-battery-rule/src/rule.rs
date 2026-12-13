//! The rule's state and its one transition.

use crate::geometry::Position;
use crate::roster::Place;

use crate::params::{Limits, Params};
use crate::place::choose;
use crate::time::{HeldMs, Time};
use crate::{MAX_ARTEFACTS, ORIGIN, PLACES};

/// Each 10 s of a place's held time counts one holding score event.
pub const MARK_MS: u32 = 10_000;

/// An artefact in play.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Artefact {
    /// Still at `at` (a place of the map's, or where it was dropped), untouched since `since`: its
    /// return's clock.
    Lying { at: Position, since: Time },
    /// A place has it.
    Carried { by: Place },
}

/// The rule's state, the world's ([`crate::wire`]).
///
/// The artefacts in play are the first `count`; the rest of the list is never read. Each place
/// keeps its held time, never reset (as the kd stats keep its kills across a leave). Before the
/// match's start no artefact is in play.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rule {
    pub(crate) count: u8,
    pub(crate) artefacts: [Artefact; MAX_ARTEFACTS],
    pub(crate) held: [HeldMs; PLACES],
}

/// Where the match is, by the native time rule: before play (waiting, the countdown), in play, or
/// past the match's time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Play {
    Before,
    Playing,
    TimeOut,
}

/// What the rule reads of the world at a step (the rule's tick: after the time rule's, before the
/// players').
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tick {
    pub now: Time,
    /// The ms since the step before (the world's `atomic_tick`).
    pub dt: u32,
    pub play: Play,
    /// The places in the match.
    pub players: usize,
    /// The match's seed (its options'): the places' draw.
    pub seed: u32,
    /// Each place's feet while it is alive and in the world.
    pub living: [Option<Position>; PLACES],
    /// The ground under a place that is in the world and not alive (asked for the carriers only:
    /// where a dead carrier's artefact falls).
    pub fallen: [Option<Position>; PLACES],
}

/// What happens to the rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// A step of the world.
    Tick(Tick),
    /// `place` pressed Use with the view taking lying artefact `artefact` ([`Params::takes`]).
    Take { place: Place, artefact: u8 },
    /// `place` pressed Drop over `ground` (the ground under its feet).
    Drop { place: Place, ground: Position, now: Time },
}

/// What the game does, or shows, after an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// `place` crossed `marks` more 10 s marks of held time: as many holding score events for its
    /// kit.
    Score { place: u8, marks: u8 },
    /// Artefact `artefact` appeared at a place of the map (in play, or returned).
    Appeared { artefact: u8 },
    /// `by` took artefact `artefact` (the use key's press is the rule's).
    Taken { artefact: u8, by: Place },
    /// Artefact `artefact` was let go of where its carrier stood (the Drop key, a death).
    Dropped { artefact: u8 },
}

/// The actions of one event, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Actions {
    list: [Option<Action>; Actions::MAX],
    len: usize,
}

impl Actions {
    const MAX: usize = PLACES + 2 * MAX_ARTEFACTS;

    const fn new() -> Actions {
        Actions { list: [None; Actions::MAX], len: 0 }
    }

    fn push(&mut self, action: Action) {
        if let Some(slot) = self.list.get_mut(self.len) {
            *slot = Some(action);
            self.len += 1;
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = Action> + '_ {
        self.list.iter().take(self.len).flatten().copied()
    }
}

impl Rule {
    /// A match before its start.
    pub const NEW: Rule = Rule {
        count: 0,
        artefacts: [Artefact::Lying { at: ORIGIN, since: Time::from_ms(0) }; MAX_ARTEFACTS],
        held: [HeldMs::ZERO; PLACES],
    };

    /// The artefacts in play, by number.
    pub fn artefacts(&self) -> &[Artefact] {
        &self.artefacts[..usize::from(self.count)]
    }

    /// Artefact `artefact`, when it is in play.
    pub fn artefact(&self, artefact: u8) -> Option<Artefact> {
        self.artefacts().get(usize::from(artefact)).copied()
    }

    /// The artefact `place` carries.
    pub fn carried_by(&self, place: Place) -> Option<u8> {
        self.artefacts().iter().position(|artefact| *artefact == Artefact::Carried { by: place }).map(|at| at as u8)
    }

    /// The places that carry an artefact, by the artefacts' order.
    pub fn carriers(&self) -> impl Iterator<Item = Place> + '_ {
        self.artefacts().iter().filter_map(|artefact| match artefact {
            Artefact::Carried { by } => Some(*by),
            Artefact::Lying { .. } => None,
        })
    }

    /// The ms at `now` until artefact `artefact`, lying, returns ([`Rule::step`] returns it at 0);
    /// none for one not lying.
    pub fn return_left(&self, params: &Params, artefact: u8, now: Time) -> Option<u32> {
        match self.artefact(artefact)? {
            Artefact::Lying { since, .. } => Some(params.return_after_ms().saturating_sub(now.since(since))),
            Artefact::Carried { .. } => None,
        }
    }

    /// `place`'s held time (none past the places).
    pub fn held(&self, place: usize) -> HeldMs {
        self.held.get(place).copied().unwrap_or(HeldMs::ZERO)
    }

    /// Every place's held time.
    pub fn held_all(&self) -> &[HeldMs; PLACES] {
        &self.held
    }

    /// The longest held time.
    pub fn top(&self) -> HeldMs {
        self.held.iter().copied().max().unwrap_or(HeldMs::ZERO)
    }

    /// A place held an artefact for the goal: the match is decided.
    pub fn reached(&self, limits: Limits) -> bool {
        self.top() >= limits.target()
    }

    /// The winners (bit `place`): every place with the longest held time, when someone held at
    /// all.
    pub fn winners(&self) -> u32 {
        let top = self.top();
        if top == HeldMs::ZERO {
            return 0;
        }
        (0..PLACES).filter(|&place| self.held[place] == top).fold(0, |mask, place| mask | 1 << place)
    }

    /// The one transition: the rule after `event`, and what the game does. Total over the events;
    /// an event the state does not allow (a take of an artefact that does not lie, by a place that
    /// carries one; a drop by a place that carries none) changes nothing.
    pub fn step(&mut self, params: &Params, event: Event) -> Actions {
        let mut actions = Actions::new();
        match event {
            Event::Tick(tick) => self.tick(params, &tick, &mut actions),
            Event::Take { place, artefact } => {
                let lies = matches!(self.artefact(artefact), Some(Artefact::Lying { .. }));
                if lies && self.carried_by(place).is_none() {
                    self.artefacts[usize::from(artefact)] = Artefact::Carried { by: place };
                    actions.push(Action::Taken { artefact, by: place });
                }
            }
            Event::Drop { place, ground, now } => {
                if let Some(artefact) = self.carried_by(place) {
                    self.artefacts[usize::from(artefact)] = Artefact::Lying { at: params.dropped_at(ground), since: now };
                    actions.push(Action::Dropped { artefact });
                }
            }
        }
        actions
    }

    /// A step: the carriers' held time, a fallen carrier's artefact on the ground under him, the
    /// returns and the artefacts that come into play. Nothing before play, past the match's time
    /// or once a place reached the goal.
    fn tick(&mut self, params: &Params, tick: &Tick, actions: &mut Actions) {
        let limits = params.limits();
        if tick.play != Play::Playing || self.reached(limits) {
            return;
        }
        // A carrier gone from the world with it (a leave): it appears at another place.
        let mut lost = [false; MAX_ARTEFACTS];
        for number in 0..usize::from(self.count) {
            let Artefact::Carried { by } = self.artefacts[number] else { continue };
            if tick.living[by.index()].is_some() {
                let before = self.held[by.index()];
                let after = before.plus(tick.dt, limits.target());
                self.held[by.index()] = after;
                let marks = after.ms() / MARK_MS - before.ms() / MARK_MS;
                if marks > 0 {
                    actions.push(Action::Score { place: by.get(), marks: marks.min(u32::from(u8::MAX)) as u8 });
                }
            } else if let Some(ground) = tick.fallen[by.index()] {
                self.artefacts[number] = Artefact::Lying { at: params.dropped_at(ground), since: tick.now };
                actions.push(Action::Dropped { artefact: number as u8 });
            } else {
                lost[number] = true;
            }
        }
        if self.reached(limits) {
            return;
        }
        for number in 0..usize::from(self.count) {
            let due = match self.artefacts[number] {
                Artefact::Lying { since, .. } => tick.now.since(since) >= params.return_after_ms(),
                Artefact::Carried { .. } => lost[number],
            };
            if due {
                self.appear(params, tick, number);
                actions.push(Action::Appeared { artefact: number as u8 });
            }
        }
        let wanted = params.wanted(tick.players);
        while self.count < wanted {
            // Drawn before it is in play: the lying ones it keeps away from are the others.
            let number = usize::from(self.count);
            self.appear(params, tick, number);
            self.count += 1;
            actions.push(Action::Appeared { artefact: number as u8 });
        }
    }

    /// Artefact `number` at a place drawn among the map's: nobody living near, no lying artefact
    /// (a returning one not where it lay).
    fn appear(&mut self, params: &Params, tick: &Tick, number: usize) {
        let mut near = [ORIGIN; PLACES + MAX_ARTEFACTS];
        let mut len = 0;
        let lying = self.artefacts().iter().filter_map(|artefact| match artefact {
            Artefact::Lying { at, .. } => Some(*at),
            Artefact::Carried { .. } => None,
        });
        for at in tick.living.iter().flatten().copied().chain(lying) {
            near[len] = at;
            len += 1;
        }
        let spawners = params.spawners();
        if let Some(at) = choose(spawners, &near[..len], tick.seed, tick.now, number as u8).and_then(|index| spawners.get(index)) {
            self.artefacts[number] = Artefact::Lying { at: *at, since: tick.now };
        }
    }
}
