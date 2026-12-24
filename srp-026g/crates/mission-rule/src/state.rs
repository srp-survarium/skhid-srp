//! The rule's state, and what changes it: a command's value, a body's death, a body's entry.

use weapon_pickup::{PLACES, Place};

use crate::command::{Arrival, Command, Verdict};
use crate::value::{Bits, Code, DATA_BITS, Payload, Value};

/// A mission match's rule in its world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State {
    /// Each place that is a body: one the server has given a character. A player's place never is.
    pub(crate) bodies: [Option<Body>; PLACES as usize],
    /// The commands travel as the profile inputs of a place, any place's: its lane.
    pub(crate) lanes: [Lane; PLACES as usize],
    pub(crate) verdict: Option<Verdict>,
}

/// A place whose lives the server gives out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Body {
    /// Its next life, or the one it lives: kept until the server commands another.
    pub(crate) arrival: Arrival,
    /// It died and has not entered the match since.
    pub(crate) held: bool,
}

/// What a lane has brought.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Lane {
    /// The commands done on it, modulo 256: by it the server sees that a game's copy is its own.
    pub(crate) done: u8,
    pub(crate) coming: Option<Coming>,
}

/// A command that is not whole yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Coming {
    pub(crate) code: Code,
    /// The data values that have come, fewer than the code's.
    pub(crate) got: u8,
    pub(crate) payload: Payload,
}

impl Coming {
    pub(crate) fn begun(code: Code) -> Coming {
        Coming {
            code,
            got: 0,
            payload: Payload::default(),
        }
    }

    pub(crate) fn with(self, bits: Bits<DATA_BITS>) -> Coming {
        Coming {
            got: self.got + 1,
            payload: self.payload.with(self.got, bits),
            ..self
        }
    }

    pub(crate) fn is_whole(self) -> bool {
        self.got >= self.code.data()
    }
}

/// What a value did at its lane's tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Played {
    /// A command begins. `dropped`: the one before it was not whole and is gone, which the server
    /// never leaves: a fault, logged.
    Begun { dropped: bool },
    /// More of the command coming.
    Received,
    /// Its last value: the command is done.
    Done(Command),
    /// What the server never sends. A command it ends is gone; the rest is as it was.
    Fault(Fault),
}

/// A value the server never sends on a lane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// Data with no command coming.
    DataWithoutCode,
    /// The code and its data are no command.
    NoCommand,
    /// Another verdict than the one that stands.
    Decided(Verdict),
}

impl State {
    /// The state a match starts with.
    pub const EMPTY: State = State {
        bodies: [None; PLACES as usize],
        lanes: [Lane {
            done: 0,
            coming: None,
        }; PLACES as usize],
        verdict: None,
    };

    /// `lane`'s value at its tick played: the one transition, total over the values.
    pub fn step(&mut self, lane: Place, value: Value) -> Played {
        let at = usize::from(lane.get());
        match (value, self.lanes[at].coming) {
            (Value::Code(code), before) => {
                self.lanes[at].coming = Some(Coming::begun(code));
                Played::Begun {
                    dropped: before.is_some(),
                }
            }
            (Value::Data(_), None) => Played::Fault(Fault::DataWithoutCode),
            (Value::Data(bits), Some(coming)) => {
                let coming = coming.with(bits);
                if !coming.is_whole() {
                    self.lanes[at].coming = Some(coming);
                    return Played::Received;
                }
                self.lanes[at].coming = None;
                match self.finish(coming) {
                    Ok(command) => {
                        self.lanes[at].done = self.lanes[at].done.wrapping_add(1);
                        Played::Done(command)
                    }
                    Err(fault) => Played::Fault(fault),
                }
            }
        }
    }

    /// The effect of a command that has come whole.
    fn finish(&mut self, whole: Coming) -> Result<Command, Fault> {
        let command = Command::unpack(whole.code, whole.payload).ok_or(Fault::NoCommand)?;
        match command {
            Command::Spawn { place, arrival } => {
                let body = &mut self.bodies[usize::from(place.get())];
                let held = body.is_some_and(|body| body.held);
                *body = Some(Body { arrival, held });
            }
            Command::End(verdict) => match self.verdict {
                Some(stands) if stands != verdict => return Err(Fault::Decided(stands)),
                _ => self.verdict = Some(verdict),
            },
        }
        Ok(command)
    }

    /// Whoever lived at `place` died. A body stays dead until the server lets it enter again; a
    /// player comes back by the game's own rule.
    pub fn died(&mut self, place: Place) {
        if let Some(body) = &mut self.bodies[usize::from(place.get())] {
            body.held = true;
        }
    }

    /// `place` entered the match: a body's new life.
    pub fn entered(&mut self, place: Place) {
        if let Some(body) = &mut self.bodies[usize::from(place.get())] {
            body.held = false;
        }
    }

    /// Whether `place` is a body that died and must not come back by itself.
    pub fn held(&self, place: Place) -> bool {
        self.body(place).is_some_and(|body| body.held)
    }

    /// Where a life of `place` begins, and as whom; none for a player's place, whose spawn is the
    /// game's own.
    pub fn arrival(&self, place: Place) -> Option<Arrival> {
        self.body(place).map(|body| body.arrival)
    }

    fn body(&self, place: Place) -> Option<Body> {
        self.bodies[usize::from(place.get())]
    }

    /// How the mission ended, once it has.
    pub fn verdict(&self) -> Option<Verdict> {
        self.verdict
    }

    /// The commands done on `lane`, modulo 256.
    pub fn commands_done(&self, lane: Place) -> u8 {
        self.lanes[usize::from(lane.get())].done
    }
}
