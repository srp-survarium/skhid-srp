//! The `pair` step of which a player is one of the two: the man waits where he stands, whoever presses the use key at him is
//! the other, and only the man plays a motion. The player's body plays none and nobody's keys are held.
//!
//! Before the motion's mark nothing has happened: what breaks it off has him wait again. From the mark on the thing has
//! changed hands, whatever the player does.

use std::time::Duration;

use mapdata::Vec3;
use mission::Name;
use mission::story::{Partners, PlayersPart};
use mission_rule::MotionRow;

use super::{ALONG, Man, PairAct, STRAYED_M, Stand, level};
use crate::v026g::bots::kin::forward;

/// A player who is further from the man than this has walked away, metres: somewhat more than the use key reaches.
const AWAY_M: f32 = 3.0;
/// How long the man may take to turn to the player before he begins all the same (a choice).
const TURNS_WITHIN: Duration = Duration::from_millis(1500);

/// What is seen of the player who has pressed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Player {
    Stands { feet: Vec3, health: f32, fires: bool },
    /// He lies, or has left the match.
    Out,
    Dead,
}

/// What a look sees of a man and the player of his pair.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SeenWithPlayer {
    /// The story's time.
    pub(crate) at: Duration,
    /// The match's clock, ms.
    pub(crate) now_ms: u32,
    /// None: he is dead, or not in the match any more.
    pub(crate) man: Option<Man>,
    /// None: nobody has pressed.
    pub(crate) player: Option<Player>,
}

/// What the match is to do for such a pair.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DoesWithPlayer {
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
pub(crate) struct Handover {
    /// The man, by his number in the cast.
    pub(crate) man: usize,
    pub(crate) name: Name,
    pub(crate) player: PlayersPart,
    pub(crate) act: PairAct,
    /// The story's time at which the step stops waiting.
    pub(crate) until: Duration,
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
    pub(crate) fn new(man: usize, name: Name, player: PlayersPart, act: PairAct, until: Duration) -> Handover {
        Handover { man, name, player, act, until, phase: Phase::Busy }
    }

    pub(crate) fn partners(&self) -> Partners {
        Partners::Player { man: self.name.clone(), player: self.player }
    }

    /// The row of the man's part: the first one's of the two when he has the thing first.
    pub(crate) fn row(&self) -> MotionRow {
        let [first, second] = self.act.rows;
        match self.player {
            PlayersPart::Takes => first,
            PlayersPart::Gives => second,
        }
    }

    /// Where it has the man stand. None: it lets him be.
    pub(crate) fn stand(&self) -> Option<Stand> {
        match self.phase {
            Phase::Busy => None,
            Phase::Waits(stand) | Phase::Turns { stand, .. } | Phase::Plays { stand, .. } => Some(stand),
        }
    }

    /// Whether a player may press for it now.
    pub(crate) fn is_waiting(&self) -> bool {
        matches!(self.phase, Phase::Waits(_))
    }

    /// The place of the player who has pressed.
    pub(crate) fn player_at(&self) -> Option<usize> {
        match self.phase {
            Phase::Busy | Phase::Waits(_) => None,
            Phase::Turns { place, .. } | Phase::Plays { place, .. } => Some(place),
        }
    }

    /// The player at `place` has pressed, at this time of the story. False: somebody was first, or the man does not wait.
    pub(crate) fn joined(&mut self, place: usize, at: Duration) -> bool {
        let Phase::Waits(stand) = self.phase else {
            return false;
        };
        self.phase = Phase::Turns { stand, place, since: at };
        true
    }

    /// The games have his motion from this time of the match's clock on.
    pub(crate) fn began(&mut self, ms: u32) {
        if let Phase::Plays { began_ms, .. } = &mut self.phase {
            *began_ms = ms;
        }
    }

    /// What has come of it since the last look, in the order in which it is to be done.
    pub(crate) fn look(&mut self, seen: &SeenWithPlayer) -> Vec<DoesWithPlayer> {
        use DoesWithPlayer::{Breaks, Ends, Looks, Moves, Tells};
        let is_late = seen.at >= self.until;
        match (self.phase, seen.man) {
            (Phase::Plays { began_ms, is_told, .. }, None) => {
                let has_happened = is_told || self.ran(began_ms, seen) >= self.act.mark;
                let tells = (!has_happened || !is_told).then_some(Tells);
                [Some(Breaks), tells, Some(Ends)].into_iter().flatten().collect()
            }
            (Phase::Busy | Phase::Waits(_) | Phase::Turns { .. }, None) => vec![Tells, Ends],
            (Phase::Busy | Phase::Waits(_), Some(_)) if is_late => vec![Tells, Ends],
            (Phase::Busy, Some(man)) => {
                if !man.is_calm {
                    return Vec::new();
                }
                let [x, z] = forward(man.yaw);
                self.phase = Phase::Waits(Stand { at: man.feet, way: Vec3::new(x, 0.0, z) });
                vec![Moves, Looks]
            }
            (Phase::Waits(stand), Some(man)) => {
                if is_there(stand, man) {
                    return Vec::new();
                }
                self.phase = Phase::Busy;
                vec![Moves]
            }
            (Phase::Turns { stand, place, since }, Some(man)) => self.turns(stand, place, since, man, seen),
            (Phase::Plays { stand, place, began_ms, health, is_told }, Some(man)) => {
                let ran = self.ran(began_ms, seen);
                let has_happened = ran >= self.act.mark;
                let is_broken = !is_there(stand, man) || man.health < health[0];
                let player_stops = match seen.player {
                    Some(Player::Stands { feet, health: now, fires }) => {
                        fires || now < health[1] || level(feet - stand.at).length() > AWAY_M
                    }
                    Some(Player::Out | Player::Dead) | None => true,
                };
                if !has_happened && seen.player == Some(Player::Dead) {
                    return vec![Breaks, Tells, Ends];
                }
                if !has_happened && (is_broken || player_stops) {
                    if is_late {
                        return vec![Breaks, Tells, Ends];
                    }
                    self.phase = Phase::Busy;
                    return vec![Breaks, Moves];
                }
                let mut does = Vec::new();
                if has_happened && !is_told {
                    self.phase = Phase::Plays { stand, place, began_ms, health, is_told: true };
                    does.push(Tells);
                }
                if is_broken {
                    does.extend([Breaks, Ends]);
                } else if ran >= self.act.lasts {
                    does.push(Ends);
                }
                does
            }
        }
    }

    fn turns(&mut self, stand: Stand, place: usize, since: Duration, man: Man, seen: &SeenWithPlayer) -> Vec<DoesWithPlayer> {
        use DoesWithPlayer::{Begins, Ends, Looks, Moves, Tells};
        if !is_there(stand, man) {
            self.phase = Phase::Busy;
            return vec![Moves];
        }
        let (feet, health) = match seen.player {
            Some(Player::Stands { feet, health, fires: false }) if level(feet - man.feet).length() <= AWAY_M => (feet, health),
            Some(Player::Dead) => return vec![Tells, Ends],
            Some(Player::Stands { .. } | Player::Out) | None => {
                self.phase = Phase::Waits(stand);
                return vec![Looks];
            }
        };
        let [x, z] = forward(man.yaw);
        let to = level(feet - man.feet);
        let faces = Vec3::new(x, 0.0, z).dot(to) >= ALONG * to.length();
        if !faces && seen.at < since.saturating_add(TURNS_WITHIN) {
            return Vec::new();
        }
        self.phase = Phase::Plays { stand, place, began_ms: seen.now_ms, health: [man.health, health], is_told: false };
        vec![Begins]
    }

    fn ran(&self, began_ms: u32, seen: &SeenWithPlayer) -> Duration {
        // the games may have it a little after this look's time
        Duration::from_millis(seen.now_ms.saturating_sub(began_ms).into())
    }
}

/// Whether he is calm and has not left his spot.
fn is_there(stand: Stand, man: Man) -> bool {
    man.is_calm && level(man.feet - stand.at).length() <= STRAYED_M
}
