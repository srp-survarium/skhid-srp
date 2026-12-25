//! The director: when a paced wave comes.
//!
//! It keeps how hard each player is pressed, his **stress**, from 0 to 1. It rises with the health that he loses and with whoever dies
//! near him, a mate more than anybody, and it wears off with time, but not while he is being shot at. The director goes by the most
//! pressed of them through four phases: it **builds up**, holds its **peak**, **fades** and **rests**. A paced wave comes only while it
//! builds up. A wave that the story sends at once is none of its business.
//!
//! All its numbers are choices: how much pressure players take has not been measured.

#![forbid(unsafe_code)]

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use mission::map::Position;

use super::watch::Sight;

/// The stress that one percent of health adds as it is lost: a player who loses all of it has all the stress there is.
const PER_HEALTH: f64 = 0.01;
/// The stress of a player near whom one of the mission's people dies.
const KILL_NEAR: f64 = 0.1;
/// The stress of a player near whom a mate falls or dies.
const MATE_FALLS_NEAR: f64 = 0.3;
/// In metres: how near a death is felt.
const NEAR: f64 = 20.0;
/// The stress that wears off in a second.
const WEARS_OFF: f64 = 0.025;
/// The stress at which the build-up has reached its peak.
const PEAK: f64 = 0.7;
/// How long the peak is held.
const PEAK_HELD: Duration = Duration::from_secs(5);
/// Below this stress the peak has faded.
const FADED: f64 = 0.35;
/// How long nothing new comes after a peak.
const REST: Duration = Duration::from_secs(30);
/// The least time from one paced wave to the next: two that wait come one after the other, not as one.
const APART: Duration = Duration::from_secs(15);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Phase {
    #[default]
    BuildUp,
    Peak {
        until: Duration,
    },
    Fade,
    Rest {
        until: Duration,
    },
}

/// A player as the director last saw him.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pressed {
    stress: f64,
    stood: Option<Stood>,
}

/// A player who stood.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Stood {
    feet: Position,
    health: f64,
}

/// A wave that the story has sent and the director still holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Held {
    wave: u16,
    /// The story wants it no earlier.
    not_before: Duration,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Director {
    looked: Duration,
    phase: Phase,
    players: BTreeMap<usize, Pressed>,
    /// Where each of the mission's people stood who lived at the last look.
    men: BTreeMap<usize, Position>,
    /// As the story sent them.
    held: Vec<Held>,
    /// When the last wave was let come.
    released: Option<Duration>,
}

impl Director {
    /// The story sends this wave; it comes no earlier than `not_before`.
    pub fn holds(&mut self, wave: u16, not_before: Duration) {
        self.held.push(Held { wave, not_before });
    }

    /// What a checkpoint keeps of it: the waves that wait. Whoever goes back to it begins unpressed.
    pub fn as_kept(&self) -> Director {
        Director { held: self.held.clone(), ..Director::default() }
    }

    /// No wave that is held comes any more.
    pub fn calls_off(&mut self) {
        self.held.clear();
    }

    /// Takes the players' stress on to the moment of this sight. Gives the wave that comes now, if one does.
    pub fn round(&mut self, sight: &Sight) -> Option<u16> {
        let passed = sight.at.saturating_sub(self.looked);
        self.looked = sight.at;
        self.press(sight, passed);
        self.go_on(sight.at);
        self.release(sight.at)
    }

    fn press(&mut self, sight: &Sight, passed: Duration) {
        let kills = self.men.iter().filter(|(man, _)| sight.dead_men.contains(man)).map(|(_, &at)| at);
        let kills = kills.collect::<Vec<_>>();
        let falls = self.fallen_since(sight);
        let gone: BTreeSet<usize> = sight.dead.iter().chain(sight.down.keys()).copied().collect();
        for (place, player) in &sight.players {
            let before = self.players.get(place).copied();
            let mut stress = before.map_or(0.0, |before| before.stress);
            if !sight.under_fire.contains(place) {
                stress -= WEARS_OFF * passed.as_secs_f64();
            }
            stress = stress.max(0.0);
            let had = before.and_then(|before| before.stood);
            stress += PER_HEALTH * had.map_or(0.0, |had| (had.health - player.health).max(0.0));
            let near = |at: &&Position| at.distance(player.feet) <= NEAR;
            stress += KILL_NEAR * kills.iter().filter(near).count() as f64;
            stress += MATE_FALLS_NEAR * falls.iter().filter(near).count() as f64;
            let stood = Some(Stood { feet: player.feet, health: player.health });
            self.players.insert(*place, Pressed { stress: stress.min(1.0), stood });
        }
        // Whoever falls or dies has been hit as hard as he can be; it wears off while he lies, and so when he is helped up.
        for (place, pressed) in &mut self.players {
            if gone.contains(place) {
                let hurt = pressed.stood.take().map_or(0.0, |stood| PER_HEALTH * stood.health);
                let calmer = pressed.stress - WEARS_OFF * passed.as_secs_f64();
                pressed.stress = (calmer.max(0.0) + hurt).min(1.0);
            }
        }
        self.players.retain(|place, _| sight.players.contains_key(place) || gone.contains(place));
        self.men = sight.men.clone();
    }

    /// Where the players stood who have fallen or died since the last look.
    fn fallen_since(&self, sight: &Sight) -> Vec<Position> {
        let gone = |place: &usize| sight.dead.contains(place) || sight.down.contains_key(place);
        let players = self.players.iter().filter(|(place, _)| gone(place));
        players.filter_map(|(_, pressed)| Some(pressed.stood?.feet)).collect()
    }

    fn go_on(&mut self, at: Duration) {
        let most = self.players.values().map(|player| player.stress).fold(0.0, f64::max);
        self.phase = match self.phase {
            Phase::BuildUp if most >= PEAK => Phase::Peak { until: at.saturating_add(PEAK_HELD) },
            Phase::Peak { until } if at >= until => Phase::Fade,
            Phase::Fade if most < FADED => Phase::Rest { until: at.saturating_add(REST) },
            Phase::Rest { until } if at >= until => Phase::BuildUp,
            phase => phase,
        };
    }

    fn release(&mut self, at: Duration) -> Option<u16> {
        let is_room = self.released.is_none_or(|last| at >= last.saturating_add(APART));
        if self.phase != Phase::BuildUp || !is_room {
            return None;
        }
        let ready = self.held.iter().position(|held| held.not_before <= at)?;
        self.released = Some(at);
        Some(self.held.remove(ready).wave)
    }
}
