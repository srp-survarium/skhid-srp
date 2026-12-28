//! Two men in one motion, the server's side of the `pair` step: where the two stand for it, when they begin, and when it
//! is off. It commands nothing itself: each look says what the match has to do ([`Does`]). A step of which a player is one
//! of the two is [`mission_run::handover`]'s.
//!
//! The story waits for the motion's mark, at most as long as its step says. The two walk to their places and begin in the
//! same tick, and only when both stand right. A fight or a wound breaks it off: before the mark they begin again from the
//! walk, after it the thing has changed hands and it is over. Whoever is in their way is waited for, or they stand
//! elsewhere.
//!
//! Two who sit make theirs where they sit: nobody walks or turns, and the motion begins once both sit as it asks.

use std::f32::consts::FRAC_PI_4;
use std::time::Duration;

use mapdata::Vec3;
use mission::Name;
use mission::story::PlayersPart;
use mission_rule::MotionRow;
use mission_run::handover::{self, ALONG, Halves, Handover, STRAYED_M, Waiting};

use crate::v026g::bots::kin::forward;

/// A man is at his place when he is this near it, metres: the hands of the two meet.
pub(crate) const AT_M: f32 = 0.15;
/// Two seated men satisfy `sit_together` within this horizontal offset error (bots sit within 0.20 m / 10 deg each).
pub(crate) const SEAT_PAIR_AT_M: f32 = 0.45;
/// Nobody else stands this near to one of their places, metres,
const ROOM_M: f32 = 0.8;
/// and nobody this near to the straight line to it.
const BY_THE_WAY_M: f32 = 0.6;
/// How far from between the two they look for other places, metres.
const AROUND_M: f32 = 1.5;
/// The turns of the first man's way that are tried, in eighths of a circle: toward the second, then ever further aside.
const TURNS: [f32; 8] = [0.0, 1.0, -1.0, 2.0, -2.0, 3.0, -3.0, 4.0];

/// A motion of two, from its row of the table of motions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PairAct {
    /// The first man's row of the match's motions, and the second's.
    pub(crate) rows: [MotionRow; 2],
    pub(crate) lasts: Duration,
    /// When the thing has changed hands.
    pub(crate) mark: Duration,
    /// How far the second stands ahead of the first, and to the first one's right.
    pub(crate) apart_m: f32,
    pub(crate) aside_m: f32,
    /// The clips are of men who sit.
    pub(crate) seated: bool,
    /// Each man's clips to wait for a player by. None: the motion has none.
    pub(crate) waiting: Option<[Waiting; 2]>,
}

impl PairAct {
    /// Where the second stands from the first, who looks along `way`.
    pub(crate) fn offset(&self, way: Vec3) -> Vec3 {
        way * self.apart_m + Vec3::new(way.z, 0.0, -way.x) * self.aside_m
    }
}

/// Where a man of the two stands, and along which level way he looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Stand {
    pub(crate) at: Vec3,
    pub(crate) way: Vec3,
}

impl Stand {
    fn is_taken_by(&self, man: &Man) -> bool {
        let [x, z] = forward(man.yaw);
        man.stands_still && level(man.feet - self.at).length() <= AT_M && Vec3::new(x, 0.0, z).dot(self.way) >= ALONG
    }
}

/// What is seen of one of the two.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Man {
    pub(crate) feet: Vec3,
    pub(crate) yaw: f32,
    /// He walks no more: only such a man has taken his place, or he would be eased onto it while he goes on.
    pub(crate) stands_still: bool,
    /// The games have him calm and nothing worries him: only such a man plays a motion.
    pub(crate) is_calm: bool,
    /// He sits on a seat, in the pose of it.
    pub(crate) sits: bool,
    pub(crate) health: f32,
}

/// What a look sees of one pair.
pub(crate) struct Seen<'a> {
    /// The story's time.
    pub(crate) at: Duration,
    /// The match's clock, ms.
    pub(crate) now_ms: u32,
    /// None: one of the two is dead, or not in the match.
    pub(crate) men: Option<[Man; 2]>,
    /// Where everybody else stands, players too.
    pub(crate) others: &'a [Vec3],
    /// Where a step takes whoever stands at a point, if nothing is in the way.
    pub(crate) steps: &'a dyn Fn(Vec3, Vec3) -> Option<Vec3>,
}

/// What the match is to do for a pair.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Does {
    /// Their places have changed: each is to hear of his duty.
    Moves,
    /// Both begin their motion now ([`Meetings::began`] says when the games have it).
    Begins,
    /// Whatever of the motion they play ends.
    Breaks,
    /// The story goes on.
    Tells,
    /// The two are free again, and the pair is forgotten.
    Ends,
}

/// One pair that a step has asked for.
#[derive(Clone, Debug)]
struct Meeting {
    /// The two, by their numbers in the cast.
    men: [usize; 2],
    names: [Name; 2],
    act: PairAct,
    /// The story's time at which the step stops waiting.
    until: Duration,
    phase: Phase,
}

#[derive(Clone, Copy, Debug)]
enum Phase {
    /// They are on their way to their places. `is_waiting`: somebody is in the way, or there is no room, and each stands
    /// where he was.
    Gathers { stands: Option<[Stand; 2]>, is_waiting: bool },
    /// The motion runs.
    Plays { stands: [Stand; 2], began_ms: u32, health: [f32; 2], is_told: bool },
}

const GATHERS: Phase = Phase::Gathers { stands: None, is_waiting: false };

/// The pairs that are under way.
#[derive(Clone, Debug, Default)]
pub(crate) struct Meetings {
    open: Vec<Meeting>,
    with_players: Vec<Handover>,
}

impl Meetings {
    /// These two are to make `act`; the step waits for it until `until` of the story's time. A pair that one of them was
    /// in is forgotten: its men are given back.
    pub(crate) fn ask(&mut self, men: [usize; 2], names: [Name; 2], act: PairAct, until: Duration) -> Vec<usize> {
        let dropped = self.forget(&men);
        self.open.push(Meeting { men, names, act, until, phase: GATHERS });
        dropped
    }

    /// The man is to make `act` with a player, who does what `player` says; the step waits until `until`. A pair that he
    /// was in is forgotten: its men are given back.
    pub(crate) fn ask_with_player(&mut self, man: usize, name: Name, player: PlayersPart, act: PairAct, until: Duration) -> Vec<usize> {
        let dropped = self.forget(&[man]);
        let halves = Halves { rows: act.rows, lasts: act.lasts, mark: act.mark, waiting: act.waiting };
        self.with_players.push(Handover::new(man, name, player, halves, until));
        dropped
    }

    /// Forgets every pair that one of these men is in, and gives its men.
    fn forget(&mut self, men: &[usize]) -> Vec<usize> {
        let (dropped, kept): (Vec<_>, Vec<_>) =
            std::mem::take(&mut self.open).into_iter().partition(|meeting| meeting.men.iter().any(|man| men.contains(man)));
        self.open = kept;
        let mut given_back: Vec<usize> = dropped.into_iter().flat_map(|meeting| meeting.men).collect();
        given_back.extend(self.with_players.iter().map(|pair| pair.man).filter(|man| men.contains(man)));
        self.with_players.retain(|pair| !men.contains(&pair.man));
        given_back
    }

    /// Ends the pair of these two; the story, which waits no longer than it said, goes on without it.
    pub(crate) fn end(&mut self, men: [usize; 2]) {
        self.open.retain(|meeting| meeting.men != men);
    }

    /// Ends the pair of this man with a player; the story goes on without it, as in [`Self::end`].
    pub(crate) fn end_with_player(&mut self, man: usize) {
        self.with_players.retain(|pair| pair.man != man);
    }

    /// Ends every pair under way, when the run is put back: whoever was asked has his own duty again, and the story,
    /// which is put back too, asks anew.
    pub(crate) fn end_all(&mut self) {
        self.open.clear();
        self.with_players.clear();
    }

    /// The men of the pairs with a player that are under way.
    pub(crate) fn men_with_players(&self) -> impl Iterator<Item = usize> + '_ {
        self.with_players.iter().map(|pair| pair.man)
    }

    /// The pair with a player that this man is in.
    pub(crate) fn with_player(&mut self, man: usize) -> Option<&mut Handover> {
        self.with_players.iter_mut().find(|pair| pair.man == man)
    }

    /// The characters who wait for a player to press the use key at them, each with what the player does.
    pub(crate) fn waiting(&self) -> impl Iterator<Item = (&Name, PlayersPart)> {
        self.with_players.iter().filter(|pair| pair.is_waiting()).map(|pair| (&pair.name, pair.player))
    }

    /// What has come of the pair of this man with a player since the last look.
    pub(crate) fn look_with_player(&mut self, man: usize, seen: &handover::Seen) -> Vec<handover::Does> {
        let Some(at) = self.with_players.iter().position(|pair| pair.man == man) else {
            return Vec::new();
        };
        let does = self.with_players[at].look(seen);
        if does.contains(&handover::Does::Ends) {
            self.with_players.remove(at);
        }
        does
    }

    /// The two of each pair under way, by their numbers in the cast.
    pub(crate) fn pairs(&self) -> impl Iterator<Item = [usize; 2]> + '_ {
        self.open.iter().map(|meeting| meeting.men)
    }

    /// Pairs whose motion is actively playing right now.
    pub(crate) fn playing_pairs(&self) -> impl Iterator<Item = [usize; 2]> + '_ {
        self.open.iter().filter(|m| matches!(m.phase, Phase::Plays { .. })).map(|m| m.men)
    }

    /// The names of the two, and their motion's rows.
    pub(crate) fn of(&self, men: [usize; 2]) -> Option<([Name; 2], PairAct)> {
        let meeting = self.open.iter().find(|meeting| meeting.men == men)?;
        Some((meeting.names.clone(), meeting.act))
    }

    /// Where the pair that `man` is in has him stand. None: he is in none, or it has no places yet.
    pub(crate) fn stand_of(&self, man: usize) -> Option<Stand> {
        // two who sit keep their duty and their seats
        let with_player = self.with_players.iter().find(|pair| pair.man == man).and_then(Handover::stand);
        let with_player = with_player.map(|stand| {
            let [x, z] = stand.way;
            Stand { at: Vec3::new(stand.at[0], stand.at[1], stand.at[2]), way: Vec3::new(x, 0.0, z) }
        });
        with_player.or_else(|| self.open.iter().filter(|meeting| !meeting.act.seated).find_map(|meeting| {
            let part = meeting.men.iter().position(|&of| of == man)?;
            let stands = match meeting.phase {
                Phase::Gathers { stands, .. } => stands?,
                Phase::Plays { stands, .. } => stands,
            };
            Some(stands[part])
        }))
    }

    /// The games have the motion of these two from this time of the match's clock on.
    pub(crate) fn began(&mut self, men: [usize; 2], ms: u32) {
        for meeting in self.open.iter_mut().filter(|meeting| meeting.men == men) {
            if let Phase::Plays { began_ms, .. } = &mut meeting.phase {
                *began_ms = ms;
            }
        }
    }

    /// What has come of the pair of these two since the last look, in the order in which it is to be done.
    pub(crate) fn look(&mut self, men: [usize; 2], seen: &Seen) -> Vec<Does> {
        let Some(at) = self.open.iter().position(|meeting| meeting.men == men) else {
            return Vec::new();
        };
        let does = self.open[at].look(seen);
        if does.contains(&Does::Ends) {
            self.open.remove(at);
        }
        does
    }
}

impl Meeting {
    fn look(&mut self, seen: &Seen) -> Vec<Does> {
        match (self.phase, seen.men) {
            (Phase::Gathers { .. }, None) => vec![Does::Tells, Does::Ends],
            (Phase::Gathers { .. }, Some(men)) if seen.at >= self.until => {
                let ways = men.map(|man| {
                    let [x, z] = forward(man.yaw);
                    Vec3::new(x, 0.0, z)
                });
                let err = level(men[1].feet - men[0].feet - self.act.offset(ways[0])).length();
                log::warn!(
                    "pair {:?} timed out gathering (seated={}, calm={:?}, sits={:?}, still={:?}, dot={:.2}, offset_err={:.2}m)",
                    self.names,
                    self.act.seated,
                    men.map(|m| m.is_calm),
                    men.map(|m| m.sits),
                    men.map(|m| m.stands_still),
                    ways[1].dot(ways[0]),
                    err
                );
                vec![Does::Tells, Does::Ends]
            }
            (Phase::Gathers { stands, is_waiting }, Some(men)) => self.gathers(stands, is_waiting, men, seen),
            (Phase::Plays { .. }, None) => vec![Does::Breaks, Does::Tells, Does::Ends],
            (Phase::Plays { stands, began_ms, health, is_told }, Some(men)) => {
                self.plays(stands, began_ms, health, is_told, men, seen)
            }
        }
    }

    fn gathers(&mut self, stands: Option<[Stand; 2]>, is_waiting: bool, men: [Man; 2], seen: &Seen) -> Vec<Does> {
        // whoever is in a fight has other things to do than to walk here
        if !men.iter().all(|man| man.is_calm) {
            return Vec::new();
        }
        if self.act.seated {
            return self.sit_together(men, seen.now_ms);
        }
        let feet = men.map(|man| man.feet);
        let is_good = |stands: &[Stand; 2]| !is_waiting && is_free(stands, feet, seen.others);
        if let Some(stands) = stands.filter(is_good) {
            if !stands.iter().zip(&men).all(|(stand, man)| stand.is_taken_by(man)) {
                return Vec::new();
            }
            let health = men.map(|man| man.health);
            self.phase = Phase::Plays { stands, began_ms: seen.now_ms, health, is_told: false };
            return vec![Does::Begins];
        }
        if let Some(found) = places(feet, &self.act, seen) {
            self.phase = Phase::Gathers { stands: Some(found), is_waiting: false };
            return vec![Does::Moves];
        }
        if is_waiting {
            return Vec::new();
        }
        let way = way_between(feet);
        let here = [Stand { at: feet[0], way }, Stand { at: feet[1], way: -way }];
        self.phase = Phase::Gathers { stands: Some(here), is_waiting: true };
        vec![Does::Moves]
    }

    /// Begins once both sit still, look the same way and are as far from each other as the motion's hands reach.
    fn sit_together(&mut self, men: [Man; 2], now_ms: u32) -> Vec<Does> {
        let ways = men.map(|man| {
            let [x, z] = forward(man.yaw);
            Vec3::new(x, 0.0, z)
        });
        let is_beside = level(men[1].feet - men[0].feet - self.act.offset(ways[0])).length() <= SEAT_PAIR_AT_M;
        if !(men.iter().all(|man| man.sits && man.stands_still) && ways[1].dot(ways[0]) >= ALONG && is_beside) {
            return Vec::new();
        }
        let stands = [0, 1].map(|part| Stand { at: men[part].feet, way: ways[part] });
        self.phase = Phase::Plays { stands, began_ms: now_ms, health: men.map(|man| man.health), is_told: false };
        vec![Does::Begins]
    }

    fn plays(&mut self, stands: [Stand; 2], began_ms: u32, health: [f32; 2], is_told: bool, men: [Man; 2], seen: &Seen) -> Vec<Does> {
        // the games may have it a little after this look's time
        let ran = Duration::from_millis(seen.now_ms.saturating_sub(began_ms).into());
        let is_broken = men.iter().zip(stands).zip(health).any(|((man, stand), before)| {
            !man.is_calm || man.health < before || level(man.feet - stand.at).length() > STRAYED_M
        });
        if is_broken {
            // after its mark it has happened, and before it nothing has
            if ran >= self.act.mark || seen.at >= self.until {
                return vec![Does::Breaks, Does::Tells, Does::Ends];
            }
            self.phase = GATHERS;
            return vec![Does::Breaks, Does::Moves];
        }
        if ran >= self.act.lasts {
            return vec![Does::Tells, Does::Ends];
        }
        if !is_told && ran >= self.act.mark {
            self.phase = Phase::Plays { stands, began_ms, health, is_told: true };
            return vec![Does::Tells];
        }
        Vec::new()
    }
}

/// Places at which both can stand as the motion asks, with free air between them and nobody else near: between the two
/// first, then where either stands, then around.
fn places(feet: [Vec3; 2], act: &PairAct, seen: &Seen) -> Option<[Stand; 2]> {
    let toward = way_between(feet);
    let middle = (feet[0] + feet[1]) * 0.5;
    let near = [middle - act.offset(toward) * 0.5, feet[0], feet[1] - act.offset(toward)];
    let around = TURNS.iter().map(|&turn| middle + turned(toward, turn) * AROUND_M);
    // a step from between them finds the floor under a place, and whether it can be walked to
    let firsts = near.into_iter().chain(around).filter_map(|at| if feet.contains(&at) { Some(at) } else { (seen.steps)(middle, at) });
    firsts.into_iter().find_map(|first| {
        TURNS.iter().find_map(|&turn| {
            let way = turned(toward, turn);
            let second = (seen.steps)(first, first + act.offset(way))?;
            let stands = [Stand { at: first, way }, Stand { at: second, way: -way }];
            is_free(&stands, feet, seen.others).then_some(stands)
        })
    })
}

/// Whether nobody else stands at these places or in the two men's way to them.
fn is_free(stands: &[Stand; 2], feet: [Vec3; 2], others: &[Vec3]) -> bool {
    stands.iter().zip(feet).all(|(stand, feet)| {
        others.iter().all(|&other| {
            level(other - stand.at).length() >= ROOM_M && from_the_line(other, feet, stand.at) >= BY_THE_WAY_M
        })
    })
}

/// How far `point` is from the straight way from `from` to `to`, on the ground; a point behind the man is not in his way.
fn from_the_line(point: Vec3, from: Vec3, to: Vec3) -> f32 {
    let (line, out) = (level(to - from), level(point - from));
    let along = out.dot(line) / line.dot(line).max(f32::EPSILON);
    if along <= 0.0 { f32::INFINITY } else { (out - line * along.min(1.0)).length() }
}

/// The level way from the first man to the second; for two who stand on one spot, any.
fn way_between(feet: [Vec3; 2]) -> Vec3 {
    let way = level(feet[1] - feet[0]);
    let length = way.length();
    if length > 1e-3 { way * (1.0 / length) } else { Vec3::new(0.0, 0.0, 1.0) }
}

/// `way` turned by so many eighths of a circle.
fn turned(way: Vec3, eighths: f32) -> Vec3 {
    let (sin, cos) = (eighths * FRAC_PI_4).sin_cos();
    Vec3::new(way.x * cos + way.z * sin, 0.0, way.z * cos - way.x * sin)
}

fn level(way: Vec3) -> Vec3 {
    Vec3::new(way.x, 0.0, way.z)
}

#[cfg(test)]
mod tests;
