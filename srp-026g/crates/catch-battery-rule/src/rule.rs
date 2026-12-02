//! The rule's state and its one transition, a step of the world.

use crate::params::{Limits, Params};
use crate::time::{HeldMs, Time};
use crate::{MAX_BATTERIES, PLACES};

/// Each 10 s of a place's held time counts one holding score event.
pub const MARK_MS: u32 = 10_000;

/// The rule's state, the world's ([`crate::wire`]).
///
/// The batteries in play are the first `batteries` of the rule's items; each
/// keeps the last step it was carried or placed (its return's clock). Each
/// place keeps its held time, never reset (as the kd stats keep its kills
/// across a leave). Before the match's start no battery is in play.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rule {
    pub(crate) batteries: u8,
    pub(crate) touched: [Time; MAX_BATTERIES],
    pub(crate) held: [HeldMs; PLACES],
}

/// Where the match is, by the native time rule: before play (waiting, the
/// countdown), in play, or past the match's time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Play {
    Before,
    Playing,
    TimeOut,
}

/// The places that carry a battery at a step: alive, in the world, a battery
/// in their hands (bit `place`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Carriers(u32);

impl Carriers {
    pub const NONE: Carriers = Carriers(0);

    pub fn with(self, place: u8) -> Carriers {
        if usize::from(place) < PLACES { Carriers(self.0 | 1 << place) } else { self }
    }

    pub fn carries(self, place: usize) -> bool {
        place < PLACES && self.0 & 1 << place != 0
    }
}

/// A battery in play as the world has it at the step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatteryNow {
    /// Someone has it (taking it, carrying it).
    Held,
    /// It lies in the world.
    Lying,
}

/// What the rule reads of the world at a step (the rule's tick: after the
/// time rule's, before the players').
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tick {
    pub now: Time,
    /// The ms since the step before (the world's `atomic_tick`).
    pub dt: u32,
    pub play: Play,
    /// The places in the match.
    pub players: usize,
    pub carriers: Carriers,
    /// The batteries in play, by number (the rest is not read).
    pub batteries: [BatteryNow; MAX_BATTERIES],
}

/// What the game does at a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Battery `battery` comes into play: into the world at a point.
    Place { battery: u8 },
    /// Battery `battery` lay untouched too long: out of the world and in at
    /// another point.
    Return { battery: u8 },
    /// `place` crossed `marks` more 10 s marks of held time: as many holding
    /// score events for its kit.
    Score { place: u8, marks: u8 },
}

/// The actions of one step, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Actions {
    list: [Option<Action>; Actions::MAX],
    len: usize,
}

impl Actions {
    const MAX: usize = PLACES + 2 * MAX_BATTERIES;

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
    pub const NEW: Rule = Rule { batteries: 0, touched: [Time::from_ms(0); MAX_BATTERIES], held: [HeldMs::ZERO; PLACES] };

    /// The batteries in play.
    pub fn batteries(&self) -> u8 {
        self.batteries
    }

    /// Battery `battery`'s clock while it is in play.
    pub fn touched(&self, battery: u8) -> Option<Time> {
        (battery < self.batteries).then(|| self.touched[usize::from(battery)])
    }

    /// The ms at `now` until battery `battery`, lying since its clock, returns
    /// ([`Rule::step`] returns it at 0); none for a battery not in play. Read
    /// by the hud alone.
    pub fn return_left(&self, params: &Params, battery: u8, now: Time) -> Option<u32> {
        let touched = self.touched(battery)?;
        Some(params.return_after_ms().saturating_sub(now.since(touched)))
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

    /// A place held a battery for the goal: the match is decided.
    pub fn reached(&self, limits: Limits) -> bool {
        self.top() >= limits.target()
    }

    /// The winners (bit `place`): every place with the longest held time,
    /// when someone held at all.
    pub fn winners(&self) -> u32 {
        let top = self.top();
        if top == HeldMs::ZERO {
            return 0;
        }
        (0..PLACES).filter(|&place| self.held[place] == top).fold(0, |mask, place| mask | 1 << place)
    }

    /// One step: the held times of the carriers, the batteries' clocks, the
    /// returns and the batteries that come into play. Nothing before play,
    /// past the match's time or once a place reached the goal.
    pub fn step(&mut self, params: &Params, tick: &Tick) -> Actions {
        let mut actions = Actions::new();
        let limits = params.limits();
        if tick.play != Play::Playing || self.reached(limits) {
            return actions;
        }
        for place in 0..PLACES {
            if !tick.carriers.carries(place) {
                continue;
            }
            let before = self.held[place];
            let after = before.plus(tick.dt, limits.target());
            self.held[place] = after;
            let marks = after.ms() / MARK_MS - before.ms() / MARK_MS;
            if marks > 0 {
                actions.push(Action::Score { place: place as u8, marks: marks.min(u32::from(u8::MAX)) as u8 });
            }
        }
        if self.reached(limits) {
            return actions;
        }
        for battery in 0..usize::from(self.batteries) {
            match tick.batteries[battery] {
                BatteryNow::Held => self.touched[battery] = tick.now,
                BatteryNow::Lying if tick.now.since(self.touched[battery]) >= params.return_after_ms() => {
                    self.touched[battery] = tick.now;
                    actions.push(Action::Return { battery: battery as u8 });
                }
                BatteryNow::Lying => {}
            }
        }
        let wanted = params.wanted(tick.players);
        while self.batteries < wanted {
            self.touched[usize::from(self.batteries)] = tick.now;
            actions.push(Action::Place { battery: self.batteries });
            self.batteries += 1;
        }
        actions
    }
}
