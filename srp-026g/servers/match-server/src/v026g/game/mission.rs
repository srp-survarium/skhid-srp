//! What the server commands the games of a mission's match ([`mission_rule::Command`]).

use std::time::Instant;

use mission_rule::{Command, Life, Place, Value};

use super::Game;

impl Game {
    /// Commands the next life of the body at `index`, by its own place's values. Gives the first time at which it may
    /// enter the match: every game has the whole command by then.
    pub(super) fn command_life(&mut self, index: usize, life: Life, now: Instant) -> u32 {
        let place = u8::try_from(index).ok().and_then(Place::new);
        let place = place.expect("a match has no more places than a command can name");
        let command = Command::Spawn { place, life };
        self.relay_own(index, command.values().map(Value::byte), 0, now)
    }
}
