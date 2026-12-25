//! The `pair` step of which a player is one of the two: the man waits where he stands, whoever presses the use key at him is
//! the other, and only the man plays a motion. The player's body plays none and nobody's keys are held. It commands nothing:
//! each look says what the match has to do ([`Does`]).
//!
//! Before the motion's mark nothing has happened: what breaks it off has him wait again. From the mark on the thing has
//! changed hands, whatever the player does.
//!
//! Places are of the map frame, `[x, y, z]` with `y` up; a way is a level unit vector, `[x, z]`.

#![forbid(unsafe_code)]

use std::time::Duration;

use mission::Name;
use mission::story::{Partners, PlayersPart};
use mission_rule::MotionRow;

/// A man looks along a way when the angle between the two has at least this cosine: 12 degrees.
pub const ALONG: f32 = 0.978;
/// A man who is this far from his place while the motion runs has walked away, metres.
pub const STRAYED_M: f32 = 0.6;
/// A player who is further from the man than this has walked away, metres: somewhat more than the use key reaches.
const AWAY_M: f32 = 3.0;
/// How long the man may take to turn to the player before he begins all the same (a choice).
const TURNS_WITHIN: Duration = Duration::from_millis(1500);

/// The motion of two, as far as one man's half of it needs it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Halves {
    /// The row of whoever has the thing first, and of whoever gets it.
    pub rows: [MotionRow; 2],
    pub lasts: Duration,
    /// When the thing has changed hands.
    pub mark: Duration,
}

/// Where the man stands, and along which way he looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand {
    pub at: [f32; 3],
    pub way: [f32; 2],
}

/// What is seen of the man.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Man {
    pub feet: [f32; 3],
    /// The way that his body faces.
    pub faces: [f32; 2],
    /// The games have him calm and nothing worries him: only such a man plays a motion.
    pub is_calm: bool,
    pub health: f32,
}

/// What is seen of the player who has pressed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Player {
    Stands { feet: [f32; 3], health: f32, fires: bool },
    /// He lies, or has left the match.
    Out,
    Dead,
}

/// What a look sees of a man and the player of his pair.
#[derive(Clone, Copy, Debug)]
pub struct Seen {
    /// The story's time.
    pub at: Duration,
    /// The match's clock, ms.
    pub now_ms: u32,
    /// None: he is dead, or not in the match any more.
    pub man: Option<Man>,
    /// None: nobody has pressed.
    pub player: Option<Player>,
}

/// What the match is to do for such a pair.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Does {
    /// The man's duty changes.
    Moves,
    /// He is to look at whoever is nearest.
    Looks,
    /// He begins his motion now ([`Handover::began`] says when the games have it).
    Begins,
    /// Whatever of it he plays ends.
    Breaks,
    /// The story goes on.
    Tells,
    /// He is free again, and the pair is forgotten.
    Ends,
}

/// One pair that a step has asked for.
#[derive(Clone, Debug)]
pub struct Handover {
    /// The man, by his number in the cast.
    pub man: usize,
    pub name: Name,
    pub player: PlayersPart,
    pub halves: Halves,
    /// The story's time at which the step stops waiting.
    pub until: Duration,
    phase: Phase,
}

#[derive(Clone, Copy, Debug)]
enum Phase {
    /// He is not to be asked now: he is not calm, or no look has seen him yet.
    Busy,
    /// He stands there, and whoever presses is the one.
    Waits(Stand),
    /// The player at `place` has pressed, and the man turns to him.
    Turns { stand: Stand, place: usize, since: Duration },
    /// His motion runs. `health`: the man's and the player's as it began.
    Plays { stand: Stand, place: usize, began_ms: u32, health: [f32; 2], is_told: bool },
}

impl Handover {
    pub fn new(man: usize, name: Name, player: PlayersPart, halves: Halves, until: Duration) -> Handover {
        Handover { man, name, player, halves, until, phase: Phase::Busy }
    }

    pub fn partners(&self) -> Partners {
        Partners::Player { man: self.name.clone(), player: self.player }
    }

    /// The row of the man's half: of whoever has the thing first when the player takes it.
    pub fn row(&self) -> MotionRow {
        let [first, second] = self.halves.rows;
        match self.player {
            PlayersPart::Takes => first,
            PlayersPart::Gives => second,
        }
    }

    /// Where it has the man stand. None: it lets him be.
    pub fn stand(&self) -> Option<Stand> {
        match self.phase {
            Phase::Busy => None,
            Phase::Waits(stand) | Phase::Turns { stand, .. } | Phase::Plays { stand, .. } => Some(stand),
        }
    }

    /// Whether a player may press for it now.
    pub fn is_waiting(&self) -> bool {
        matches!(self.phase, Phase::Waits(_))
    }

    /// The place of the player who has pressed.
    pub fn player_at(&self) -> Option<usize> {
        match self.phase {
            Phase::Busy | Phase::Waits(_) => None,
            Phase::Turns { place, .. } | Phase::Plays { place, .. } => Some(place),
        }
    }

    /// The player at `place` has pressed, at this time of the story. False: somebody was first, or the man does not wait.
    pub fn joined(&mut self, place: usize, at: Duration) -> bool {
        let Phase::Waits(stand) = self.phase else {
            return false;
        };
        self.phase = Phase::Turns { stand, place, since: at };
        true
    }

    /// The games have his motion from this time of the match's clock on.
    pub fn began(&mut self, ms: u32) {
        if let Phase::Plays { began_ms, .. } = &mut self.phase {
            *began_ms = ms;
        }
    }

    /// What has come of it since the last look, in the order in which it is to be done.
    pub fn look(&mut self, seen: &Seen) -> Vec<Does> {
        let is_late = seen.at >= self.until;
        match (self.phase, seen.man) {
            (Phase::Plays { is_told, .. }, None) => {
                let tells = (!is_told).then_some(Does::Tells);
                [Some(Does::Breaks), tells, Some(Does::Ends)].into_iter().flatten().collect()
            }
            (Phase::Busy | Phase::Waits(_) | Phase::Turns { .. }, None) => vec![Does::Tells, Does::Ends],
            (Phase::Busy | Phase::Waits(_), Some(_)) if is_late => vec![Does::Tells, Does::Ends],
            (Phase::Busy, Some(man)) => {
                if !man.is_calm {
                    return Vec::new();
                }
                self.phase = Phase::Waits(Stand { at: man.feet, way: man.faces });
                vec![Does::Moves, Does::Looks]
            }
            (Phase::Waits(stand), Some(man)) => {
                if is_there(stand, man) {
                    return Vec::new();
                }
                self.phase = Phase::Busy;
                vec![Does::Moves]
            }
            (Phase::Turns { stand, place, since }, Some(man)) => self.turns(stand, place, since, man, seen),
            (Phase::Plays { .. }, Some(man)) => self.plays(man, seen),
        }
    }

    fn turns(&mut self, stand: Stand, place: usize, since: Duration, man: Man, seen: &Seen) -> Vec<Does> {
        if !is_there(stand, man) {
            self.phase = Phase::Busy;
            return vec![Does::Moves];
        }
        let (feet, health) = match seen.player {
            Some(Player::Stands { feet, health, fires: false }) if level_to(man.feet, feet) <= AWAY_M => (feet, health),
            Some(Player::Dead) => return vec![Does::Tells, Does::Ends],
            Some(Player::Stands { .. } | Player::Out) | None => {
                self.phase = Phase::Waits(stand);
                return vec![Does::Looks];
            }
        };
        let to = [feet[0] - man.feet[0], feet[2] - man.feet[2]];
        let faces_him = man.faces[0] * to[0] + man.faces[1] * to[1] >= ALONG * to[0].hypot(to[1]);
        if !faces_him && seen.at < since.saturating_add(TURNS_WITHIN) {
            return Vec::new();
        }
        self.phase = Phase::Plays { stand, place, began_ms: seen.now_ms, health: [man.health, health], is_told: false };
        vec![Does::Begins]
    }

    fn plays(&mut self, man: Man, seen: &Seen) -> Vec<Does> {
        let Phase::Plays { stand, place, began_ms, health, is_told } = self.phase else {
            return Vec::new();
        };
        // the games may have it a little after this look's time
        let ran = Duration::from_millis(seen.now_ms.saturating_sub(began_ms).into());
        let has_happened = ran >= self.halves.mark;
        let is_broken = !is_there(stand, man) || man.health < health[0];
        if !has_happened {
            if seen.player == Some(Player::Dead) {
                return vec![Does::Breaks, Does::Tells, Does::Ends];
            }
            let player_stops = match seen.player {
                Some(Player::Stands { feet, health: now, fires }) => {
                    fires || now < health[1] || level_to(stand.at, feet) > AWAY_M
                }
                Some(Player::Out | Player::Dead) | None => true,
            };
            if is_broken || player_stops {
                if seen.at >= self.until {
                    return vec![Does::Breaks, Does::Tells, Does::Ends];
                }
                self.phase = Phase::Busy;
                return vec![Does::Breaks, Does::Moves];
            }
        }
        let mut does = Vec::new();
        if has_happened && !is_told {
            self.phase = Phase::Plays { stand, place, began_ms, health, is_told: true };
            does.push(Does::Tells);
        }
        if is_broken {
            does.extend([Does::Breaks, Does::Ends]);
        } else if ran >= self.halves.lasts {
            does.push(Does::Ends);
        }
        does
    }
}

/// How far the one is from the other on the ground, metres.
fn level_to(from: [f32; 3], to: [f32; 3]) -> f32 {
    (to[0] - from[0]).hypot(to[2] - from[2])
}

/// Whether he is calm and has not left his spot.
fn is_there(stand: Stand, man: Man) -> bool {
    man.is_calm && level_to(stand.at, man.feet) <= STRAYED_M
}

#[cfg(test)]
mod tests;
