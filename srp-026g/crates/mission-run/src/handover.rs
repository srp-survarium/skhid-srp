//! The `pair` step of which a player is one of the two: the man waits where he stands, whoever presses the use key at him is
//! the other, and only the man plays a motion. The player's body plays none and nobody's keys are held. It commands nothing:
//! each look says what the match has to do ([`Does`]).
//!
//! A motion may have clips to wait by ([`Waiting`]): the man then reaches out as soon as he waits, holds his part out until
//! a player presses, and hands it over from there. A press while he still reaches out waits for that to end. When the time
//! runs out, or the player dies, he puts it away again. Without those clips he waits as he stands and plays the whole of
//! his half at the press.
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

/// A clip that a man is told to play.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clip {
    pub row: MotionRow,
    /// How long it keeps him.
    pub lasts: Duration,
}

/// The clips by which a man waits for the player with his half held out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Waiting {
    /// From his stand until his half is held out, and a while longer, standing still.
    pub reach: Clip,
    /// How long into `reach` his half is held out: from then on any of the other three can follow.
    pub reached: Duration,
    /// The held stand, round and round.
    pub hold: MotionRow,
    /// From the held stand to the end of the hand-over.
    pub hand_over: Clip,
    /// When in `hand_over` the thing has changed hands.
    pub mark: Duration,
    /// From the held stand back to where he stood, when nobody takes it.
    pub put_away: Clip,
}

/// The motion of two, as far as one man's half of it needs it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Halves {
    /// The row of whoever has the thing first, and of whoever gets it.
    pub rows: [MotionRow; 2],
    pub lasts: Duration,
    /// When the thing has changed hands.
    pub mark: Duration,
    /// Each man's clips to wait by. None: the motion has none.
    pub waiting: Option<[Waiting; 2]>,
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
    /// He begins this clip now ([`Handover::began`] says when the games have it).
    Begins(Clip),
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
    Waits { stand: Stand, shows: Shows },
    /// The player at `place` has pressed, and the man turns to him.
    Turns { stand: Stand, shows: Shows, place: usize, since: Duration },
    /// His half of the hand-over runs. `health`: the man's and the player's as it began.
    Plays { stand: Stand, place: usize, began_ms: u32, health: [f32; 2], is_told: bool },
    /// Nobody took it, and he puts it away.
    PutsAway { stand: Stand, began_ms: u32 },
}

/// What a man who waits shows of his half.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Shows {
    /// He only stands: the motion has no clips to wait by.
    Nothing,
    /// He reaches out, since this time of the match's clock.
    Reaches { since_ms: u32 },
    /// He holds it out.
    HoldsOut,
}

impl Handover {
    pub fn new(man: usize, name: Name, player: PlayersPart, halves: Halves, until: Duration) -> Handover {
        Handover { man, name, player, halves, until, phase: Phase::Busy }
    }

    pub fn partners(&self) -> Partners {
        Partners::Player { man: self.name.clone(), player: self.player }
    }

    /// Which of the two halves is the man's: of whoever has the thing first when the player takes it.
    fn half(&self) -> usize {
        match self.player {
            PlayersPart::Takes => 0,
            PlayersPart::Gives => 1,
        }
    }

    fn waiting(&self) -> Option<Waiting> {
        self.halves.waiting.map(|waiting| waiting[self.half()])
    }

    /// What he plays of the hand-over once the player has pressed, and when in it the thing has changed hands.
    fn hand_over(&self) -> (Clip, Duration) {
        match self.waiting() {
            Some(waiting) => (waiting.hand_over, waiting.mark),
            None => (Clip { row: self.halves.rows[self.half()], lasts: self.halves.lasts }, self.halves.mark),
        }
    }

    /// Where it has the man stand. None: it lets him be.
    pub fn stand(&self) -> Option<Stand> {
        match self.phase {
            Phase::Busy => None,
            Phase::Waits { stand, .. } | Phase::Turns { stand, .. } => Some(stand),
            Phase::Plays { stand, .. } | Phase::PutsAway { stand, .. } => Some(stand),
        }
    }

    /// Whether a player may press for it now.
    pub fn is_waiting(&self) -> bool {
        matches!(self.phase, Phase::Waits { .. })
    }

    /// The place of the player who has pressed.
    pub fn player_at(&self) -> Option<usize> {
        match self.phase {
            Phase::Busy | Phase::Waits { .. } | Phase::PutsAway { .. } => None,
            Phase::Turns { place, .. } | Phase::Plays { place, .. } => Some(place),
        }
    }

    /// The player at `place` has pressed, at this time of the story. False: somebody was first, or the man does not wait.
    pub fn joined(&mut self, place: usize, at: Duration) -> bool {
        let Phase::Waits { stand, shows } = self.phase else {
            return false;
        };
        self.phase = Phase::Turns { stand, shows, place, since: at };
        true
    }

    /// The games have the clip that he began last from this time of the match's clock on.
    pub fn began(&mut self, ms: u32) {
        match &mut self.phase {
            Phase::Waits { shows: Shows::Reaches { since_ms }, .. } | Phase::Turns { shows: Shows::Reaches { since_ms }, .. } => {
                *since_ms = ms;
            }
            Phase::Plays { began_ms, .. } | Phase::PutsAway { began_ms, .. } => *began_ms = ms,
            Phase::Busy | Phase::Waits { .. } | Phase::Turns { .. } => {}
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
            (Phase::PutsAway { .. }, None) => vec![Does::Ends],
            (Phase::Busy | Phase::Waits { .. } | Phase::Turns { .. }, None) => vec![Does::Tells, Does::Ends],
            (Phase::Busy, Some(_)) if is_late => vec![Does::Tells, Does::Ends],
            (Phase::Busy, Some(man)) => self.free(man, seen.now_ms),
            (Phase::Waits { stand, shows }, Some(man)) => self.waits(stand, shows, man, seen),
            (Phase::Turns { stand, shows, place, since }, Some(man)) => self.turns(stand, shows, place, since, man, seen),
            (Phase::Plays { .. }, Some(man)) => self.plays(man, seen),
            (Phase::PutsAway { stand, began_ms }, Some(man)) => self.puts(stand, began_ms, man, seen.now_ms),
        }
    }

    /// A man who is calm takes his place and waits, reaching out if he has a clip for that.
    fn free(&mut self, man: Man, now_ms: u32) -> Vec<Does> {
        if !man.is_calm {
            return Vec::new();
        }
        let reach = self.waiting().map(|waiting| waiting.reach);
        let shows = if reach.is_some() { Shows::Reaches { since_ms: now_ms } } else { Shows::Nothing };
        self.phase = Phase::Waits { stand: Stand { at: man.feet, way: man.faces }, shows };
        [Does::Moves, Does::Looks].into_iter().chain(reach.map(Does::Begins)).collect()
    }

    /// What he shows now: one who has reached out holds it out.
    fn reached(&self, shows: Shows, now_ms: u32) -> Shows {
        match (shows, self.waiting()) {
            (Shows::Reaches { since_ms }, Some(waiting)) if ran(since_ms, now_ms) >= waiting.reached => Shows::HoldsOut,
            _ => shows,
        }
    }

    /// Has him go on holding it out, where he stands.
    fn holds_out(&self, at: Duration) -> Option<Does> {
        // at the most until the step's time is over, and then as long as he takes to put it away
        let waiting = self.waiting()?;
        let lasts = self.until.saturating_sub(at).saturating_add(waiting.put_away.lasts);
        Some(Does::Begins(Clip { row: waiting.hold, lasts }))
    }

    /// Nobody will take it: the story goes on, and a man who holds it out puts it away first. One who has not reached out
    /// yet breaks off.
    fn gives_up(&mut self, stand: Stand, shows: Shows, now_ms: u32) -> Vec<Does> {
        match (shows, self.waiting()) {
            (Shows::HoldsOut, Some(waiting)) => {
                self.phase = Phase::PutsAway { stand, began_ms: now_ms };
                vec![Does::Begins(waiting.put_away), Does::Tells]
            }
            (Shows::Reaches { .. }, _) => vec![Does::Breaks, Does::Tells, Does::Ends],
            (Shows::Nothing | Shows::HoldsOut, _) => vec![Does::Tells, Does::Ends],
        }
    }

    /// He is not to be asked any more where he stood: what he showed ends.
    fn leaves_off(&mut self, shows: Shows) -> Vec<Does> {
        self.phase = Phase::Busy;
        let breaks = (shows != Shows::Nothing).then_some(Does::Breaks);
        breaks.into_iter().chain([Does::Moves]).collect()
    }

    fn waits(&mut self, stand: Stand, shows: Shows, man: Man, seen: &Seen) -> Vec<Does> {
        if !is_there(stand, man) {
            return self.leaves_off(shows);
        }
        let now = self.reached(shows, seen.now_ms);
        self.phase = Phase::Waits { stand, shows: now };
        // one who is reaching out ends that first, however late it is
        if seen.at >= self.until && !matches!(now, Shows::Reaches { .. }) {
            return self.gives_up(stand, now, seen.now_ms);
        }
        if now == shows { Vec::new() } else { self.holds_out(seen.at).into_iter().collect() }
    }

    fn turns(&mut self, stand: Stand, shows: Shows, place: usize, since: Duration, man: Man, seen: &Seen) -> Vec<Does> {
        if !is_there(stand, man) {
            return self.leaves_off(shows);
        }
        let now = self.reached(shows, seen.now_ms);
        let (feet, health) = match seen.player {
            Some(Player::Stands { feet, health, fires: false }) if level_to(man.feet, feet) <= AWAY_M => (feet, health),
            Some(Player::Dead) => return self.gives_up(stand, now, seen.now_ms),
            Some(Player::Stands { .. } | Player::Out) | None => {
                // the next look finds what has come of the reaching out, and of the time
                self.phase = Phase::Waits { stand, shows };
                return vec![Does::Looks];
            }
        };
        self.phase = Phase::Turns { stand, shows: now, place, since };
        if matches!(now, Shows::Reaches { .. }) {
            return Vec::new();
        }
        let to = [feet[0] - man.feet[0], feet[2] - man.feet[2]];
        let faces_him = man.faces[0] * to[0] + man.faces[1] * to[1] >= ALONG * to[0].hypot(to[1]);
        if !faces_him && seen.at < since.saturating_add(TURNS_WITHIN) {
            // he has finished reaching out while he turns
            let holds_out = if now == shows { None } else { self.holds_out(seen.at) };
            return holds_out.into_iter().collect();
        }
        self.phase = Phase::Plays { stand, place, began_ms: seen.now_ms, health: [man.health, health], is_told: false };
        vec![Does::Begins(self.hand_over().0)]
    }

    fn plays(&mut self, man: Man, seen: &Seen) -> Vec<Does> {
        let Phase::Plays { stand, place, began_ms, health, is_told } = self.phase else {
            return Vec::new();
        };
        let (clip, mark) = self.hand_over();
        let ran = ran(began_ms, seen.now_ms);
        let has_happened = ran >= mark;
        let is_broken = !is_there(stand, man) || man.health < health[0];
        if !has_happened {
            let player_stops = match seen.player {
                Some(Player::Stands { feet, health: now, fires }) => {
                    fires || now < health[1] || level_to(stand.at, feet) > AWAY_M
                }
                Some(Player::Out | Player::Dead) | None => true,
            };
            let is_dead = seen.player == Some(Player::Dead);
            if is_broken && !is_dead && seen.at < self.until {
                self.phase = Phase::Busy;
                return vec![Does::Breaks, Does::Moves];
            }
            if is_broken {
                return vec![Does::Breaks, Does::Tells, Does::Ends];
            }
            if player_stops {
                return self.takes_it_back(stand, is_dead, seen);
            }
        }
        let mut does = Vec::new();
        if has_happened && !is_told {
            self.phase = Phase::Plays { stand, place, began_ms, health, is_told: true };
            does.push(Does::Tells);
        }
        if is_broken {
            does.extend([Does::Breaks, Does::Ends]);
        } else if ran >= clip.lasts {
            does.push(Does::Ends);
        }
        does
    }

    /// The player has stopped before the thing changed hands, and the man has not: he holds it out again, or puts it away.
    /// Without clips to wait by, what he plays ends.
    fn takes_it_back(&mut self, stand: Stand, is_dead: bool, seen: &Seen) -> Vec<Does> {
        let is_over = is_dead || seen.at >= self.until;
        if self.waiting().is_none() {
            if is_over {
                return vec![Does::Breaks, Does::Tells, Does::Ends];
            }
            self.phase = Phase::Busy;
            return vec![Does::Breaks, Does::Moves];
        }
        if is_over {
            return self.gives_up(stand, Shows::HoldsOut, seen.now_ms);
        }
        self.phase = Phase::Waits { stand, shows: Shows::HoldsOut };
        self.holds_out(seen.at).into_iter().chain([Does::Looks]).collect()
    }

    fn puts(&mut self, stand: Stand, began_ms: u32, man: Man, now_ms: u32) -> Vec<Does> {
        let lasts = self.waiting().map_or(Duration::ZERO, |waiting| waiting.put_away.lasts);
        if !is_there(stand, man) {
            vec![Does::Breaks, Does::Ends]
        } else if ran(began_ms, now_ms) >= lasts {
            vec![Does::Ends]
        } else {
            Vec::new()
        }
    }
}

/// How long a clip has run that the games have since `since_ms` of the match's clock, which may be a little after the
/// time of the look that began it.
fn ran(since_ms: u32, now_ms: u32) -> Duration {
    Duration::from_millis(now_ms.saturating_sub(since_ms).into())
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
