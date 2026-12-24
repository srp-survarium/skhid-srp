//! The rule's state, and what changes it: a command's value, a body's death, a body's entry.

use weapon_pickup::{PLACES, Place};

use crate::command::{Command, Life, Verdict};
use crate::traps::{Laid, TRAPS, Trap};
use crate::value::{Bits, Code, DATA_BITS, Payload, Value};

/// A mission match's rule in its world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State {
    /// Each place that is a body: one the server has given a character. A player's place never is.
    pub(crate) bodies: [Option<Body>; PLACES as usize],
    /// The mission's own traps, those that the server has laid.
    pub(crate) traps: [Option<Laid>; TRAPS as usize],
    /// The commands travel as the profile inputs of a place, any place's: its lane.
    pub(crate) lanes: [Lane; PLACES as usize],
    pub(crate) verdict: Option<Verdict>,
}

/// A place whose lives the server gives out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Body {
    /// Its next life, or the one it lives: kept until the server commands another.
    pub(crate) life: Life,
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
pub enum Stepped {
    /// A command begins.
    Begun,
    /// More of the command coming.
    Received,
    /// Its last value: the command is done.
    Done(Command),
    /// What the server never sends.
    Fault(Fault),
}

/// A value the server never sends on a lane. A command it ends is gone; the rest is as it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// A code while the command before it was not whole. The new command has begun.
    Dropped,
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
        traps: [None; TRAPS as usize],
        lanes: [Lane {
            done: 0,
            coming: None,
        }; PLACES as usize],
        verdict: None,
    };

    /// `lane`'s value at its tick played: the one transition, total over the values.
    pub fn step(&mut self, lane: Place, value: Value) -> Stepped {
        let at = usize::from(lane.get());
        match (value, self.lanes[at].coming) {
            (Value::Code(code), before) => {
                self.lanes[at].coming = Some(Coming::begun(code));
                match before {
                    None => Stepped::Begun,
                    Some(_) => Stepped::Fault(Fault::Dropped),
                }
            }
            (Value::Data(_), None) => Stepped::Fault(Fault::DataWithoutCode),
            (Value::Data(bits), Some(coming)) => {
                let coming = coming.with(bits);
                if !coming.is_whole() {
                    self.lanes[at].coming = Some(coming);
                    return Stepped::Received;
                }
                self.lanes[at].coming = None;
                match self.finish(coming) {
                    Ok(command) => {
                        self.lanes[at].done = self.lanes[at].done.wrapping_add(1);
                        Stepped::Done(command)
                    }
                    Err(fault) => Stepped::Fault(fault),
                }
            }
        }
    }

    /// The effect of a command that has come whole.
    fn finish(&mut self, whole: Coming) -> Result<Command, Fault> {
        let command = Command::unpack(whole.code, whole.payload).ok_or(Fault::NoCommand)?;
        match command {
            Command::Spawn { place, life } => {
                let body = &mut self.bodies[usize::from(place.get())];
                let held = body.is_some_and(|body| body.held);
                *body = Some(Body { life, held });
            }
            Command::End(verdict) => match self.verdict {
                Some(stands) if stands != verdict => return Err(Fault::Decided(stands)),
                _ => self.verdict = Some(verdict),
            },
            Command::LayTrap { trap, laid } => self.traps[usize::from(trap.get())] = Some(laid),
            Command::TakeTrap(trap) => self.traps[usize::from(trap.get())] = None,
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
    pub fn life(&self, place: Place) -> Option<Life> {
        self.body(place).map(|body| body.life)
    }

    fn body(&self, place: Place) -> Option<Body> {
        self.bodies[usize::from(place.get())]
    }

    /// How `trap` was laid, until the server takes it away: also once it has caught somebody or was
    /// disarmed. The trap itself is the game's, which lays it or takes it away at the step that
    /// changes this. So one that went off is taken away before it is laid as it was.
    pub fn trap(&self, trap: Trap) -> Option<Laid> {
        self.traps[usize::from(trap.get())]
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
