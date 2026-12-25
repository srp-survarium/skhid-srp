//! The music of a mission's match: what a step asks for, and the fight that ends what plays.

use std::time::{Duration, Instant};

use ::mission::Seconds;
use mission_rule::{Command, Cue, Fading, Track};

use super::Game;

/// So long a track takes to come up or to fall silent where its step does not say (the game's own themes').
const USUAL: Seconds = Seconds(2.0);
/// A fight's beginning ends the music this fast (a choice: heard as cut off by the fight, without a click).
const AT_A_FIGHT: Seconds = Seconds(1.0);
/// So long nobody is threatened before the next threat is another fight (as long as a talk waits to open again).
const QUIET_BEFORE: Duration = Duration::from_secs(5);

/// When a fight begins: a track that a step starts in the middle of one is not ended by it.
#[derive(Default)]
pub(super) struct FightWatch {
    last_threat: Option<Duration>,
}

impl FightWatch {
    /// `at`: the story's time. Whether a fight begins with this look.
    pub(super) fn begins(&mut self, at: Duration, is_anyone_threatened: bool) -> bool {
        if !is_anyone_threatened {
            return false;
        }
        let quiet_since = self.last_threat.replace(at);
        quiet_since.is_none_or(|last| at.saturating_sub(last) >= QUIET_BEFORE)
    }
}

impl Game {
    /// A step starts `track`, or ends the music: none. `fade`: what the step says of it.
    pub(super) fn cue_music(&mut self, track: Option<Track>, fade: Option<Seconds>, now: Instant) {
        self.cue(Cue { track, fading: fading(fade.unwrap_or(USUAL)) }, now);
    }

    pub(super) fn end_music_for_a_fight(&mut self, now: Instant) {
        self.cue(Cue { track: None, fading: fading(AT_A_FIGHT) }, now);
    }

    fn cue(&mut self, cue: Cue, now: Instant) {
        self.with_people(|game, people| {
            log::info!("Match {:#x}: the music: {cue:?}", game.id);
            game.command(people, Command::Music(cue), now);
        });
    }
}

/// The rule's tenths of a second; a longer fade than it can say is its longest.
fn fading(fade: Seconds) -> Fading {
    Fading::tenths((fade.0 * 10.0).round().clamp(0.0, f64::from(u8::MAX)) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fight_begins_once_until_it_has_been_quiet_for_a_while() {
        let mut watch = FightWatch::default();
        let begins: Vec<bool> = [(1, false), (2, true), (3, true), (4, false), (7, true), (12, true)]
            .into_iter()
            .map(|(at, threatened)| watch.begins(Duration::from_secs(at), threatened))
            .collect();
        assert_eq!(begins, [false, true, false, false, false, true]);
    }
}
