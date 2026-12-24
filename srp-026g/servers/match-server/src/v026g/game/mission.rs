//! What the server commands the games of a mission's match ([`mission_rule::Command`]).

use std::time::Instant;

use ::mission::Name;
use mission_rule::{Command, Life, Place, Value};

use super::Game;
use crate::v026g::missions::life_at;
use crate::v026g::registry::Formed;

/// The life with which the body at `index` comes in at this point of its mission's map. None: its games could not begin
/// it, and a body that is in a match without a life ends every game of it, so this one stays out.
pub(super) fn life_of(formed: &Formed, index: usize, at: &Name) -> Option<Life> {
    let mission = formed.mission.as_ref()?;
    let life = life_at(&mission.map, at, &formed.profiles[index]);
    let life = life.inspect_err(|why| {
        log::error!("Match {:#x}: player {index}, a body of the mission, stays out: {why}", formed.match_id);
    });
    life.ok()
}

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
