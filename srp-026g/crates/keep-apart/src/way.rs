//! A friend steps out of a player's way.
//!
//! [`GiveWay::look`] is asked every tick of the man's legs. It answers with the sides that he can step to, the
//! best first: whoever asks takes the first one with clear ground, and with none he stays where he is (in a door
//! the way is back through it, and if that is shut too, the player passes through him). It never turns him: the
//! steps are to his own left, right, back or front.

use ragdoll::math::sqrt;

/// A player crowds a man whom his way passes this near, metres.
const CROWDS_M: f32 = 0.7;
/// A man who has begun to give way goes on until every player's way passes him this far off.
const CLEARS_M: f32 = 1.0;
/// How far ahead a player's way is taken from how he moves, to say whom he crowds.
const AHEAD_MS: u32 = 800;
/// And to say which step gets a man off it: a step back along a player's way only puts off their meeting.
const LINE_MS: u32 = 4_000;
/// How long a man holds on after the last player who crowded him, so that he does not step to and fro.
const HOLDS_MS: u32 = 600;
/// Players this far apart in height from a man are on another floor.
const FLOOR_M: f32 = 1.2;
/// The step that a side is judged by, metres.
const STEP_M: f32 = 0.6;
/// A side is worth a step only if it takes him at least this much farther from the players' ways.
const GAINS_M: f32 = 0.15;
/// A step to the side is taken rather than one back or on that gains this much more: he keeps his distance to
/// what he does.
const SIDEWAYS_M: f32 = 0.2;
/// A man who walks gives way only to a player ahead of him: the cosine of the angle from his front.
const AHEAD_COS: f32 = 0.3;
/// A man does not walk back to his place while a player stands this near it and he is this near to it.
const NEAR_PLACE_M: f32 = 1.5;

/// A living player of the man's side. Positions are world coordinates, y up.
#[derive(Clone, Copy, Debug)]
pub struct Player {
    pub at: [f32; 3],
    /// Over the ground, x and z, metres a second.
    pub velocity: [f32; 2],
}

/// The man who may have to give way.
#[derive(Clone, Copy, Debug)]
pub struct Man {
    pub at: [f32; 3],
    /// His front and his left over the ground, x and z, of length one.
    pub front: [f32; 2],
    pub left: [f32; 2],
    pub walks: bool,
    /// Where he is on his way to.
    pub place: Option<[f32; 3]>,
}

/// What holds a man where he is, whoever comes. What he carries does not: a man with a case steps aside too.
#[derive(Clone, Copy, Debug, Default)]
pub struct Held {
    /// He sits, or is in a pose.
    pub posed: bool,
    /// He is at a motion with another man, or lies in wait.
    pub paired: bool,
    /// He is on an errand: a rescue, a bell, a radio.
    pub errand: bool,
    /// He plays a gesture.
    pub gestures: bool,
    /// His hands or his legs are taken: a use, a door, a fight's own keys.
    pub busy: bool,
}

impl Held {
    pub fn is_held(self) -> bool {
        self.posed || self.paired || self.errand || self.gestures || self.busy
    }
}

/// A step, by the man's own sides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Left,
    Right,
    Back,
    Forward,
}

/// The sides worth a step, the best first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Steps([Option<Step>; 4]);

impl Steps {
    pub fn iter(&self) -> impl Iterator<Item = Step> + '_ {
        self.0.iter().map_while(|step| *step)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Does {
    /// What he did before.
    Nothing,
    /// He gives way: he takes the first of these that he can, and stands if he can take none.
    Steps(Steps),
    /// He stands: he is out of the way, or he would walk back into a player.
    Waits,
}

/// What a man keeps between two looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GiveWay {
    /// Until when he gives way.
    until_ms: Option<u32>,
    /// The step that he took last: taken again while it is worth taking.
    last: Option<Step>,
}

impl GiveWay {
    /// Whether he is giving way: he is no calm man meanwhile, for a calm man only walks straight ahead.
    pub fn is_on(&self) -> bool {
        self.until_ms.is_some()
    }

    pub fn look(&mut self, now_ms: u32, man: &Man, held: Held, players: &[Player]) -> Does {
        if held.is_held() {
            *self = GiveWay::default();
            return Does::Nothing;
        }
        // The steps that he takes to give way are no walk of his: beside him or behind, a player still crowds him.
        let man = &Man { walks: man.walks && !self.is_on(), ..*man };
        let near = |within: f32| players.iter().any(|player| comes_in_his_way(man, player) && passes_m(man.at, player, AHEAD_MS) < within);
        let crowded = near(CROWDS_M) || (self.is_on() && near(CLEARS_M));
        if crowded {
            self.until_ms = Some(now_ms + HOLDS_MS);
        } else if self.until_ms.is_some_and(|until| now_ms >= until) {
            *self = GiveWay::default();
        }
        if !self.is_on() {
            return if walks_back_into_one(man, players) { Does::Waits } else { Does::Nothing };
        }
        if !crowded {
            return Does::Waits;
        }
        let steps = self.sides(man, players);
        self.last = steps.0[0];
        if steps.0[0].is_none() && !near(CROWDS_M) { Does::Waits } else { Does::Steps(steps) }
    }

    /// The sides that take him farther from the players: first those that take him off their lines, then those that
    /// only put off the meeting (in a door the way is back), and last those that only take him from where they are.
    fn sides(&self, man: &Man, players: &[Player]) -> Steps {
        let room = |at: [f32; 3], ahead_ms| {
            let on_floor = players.iter().filter(|p| same_floor(man.at, p.at));
            on_floor.map(|p| passes_m(at, p, ahead_ms)).fold(f32::MAX, f32::min)
        };
        let horizons = [LINE_MS, AHEAD_MS, 0];
        let now = horizons.map(|ahead_ms| room(man.at, ahead_ms));
        let [front, left] = [man.front, man.left];
        let mut found = [(Step::Left, left, 1.0), (Step::Right, left, -1.0), (Step::Back, front, -1.0), (Step::Forward, front, 1.0)]
            .map(|(step, axis, sign)| {
                let at = [man.at[0] + axis[0] * sign * STEP_M, man.at[1], man.at[2] + axis[1] * sign * STEP_M];
                let aside = matches!(step, Step::Left | Step::Right);
                let extra = if aside { SIDEWAYS_M } else { 0.0 } + if self.last == Some(step) { GAINS_M } else { 0.0 };
                horizons.iter().zip(now).enumerate().find_map(|(tier, (&ahead_ms, now))| {
                    let after = room(at, ahead_ms);
                    (after >= now + GAINS_M).then_some(((horizons.len() - tier, after + extra), step))
                })
            });
        // The best first, those that are not worth a step behind; of equals the one named first.
        found.sort_unstable_by(|a, b| {
            let [a, b] = [a, b].map(|one| one.map_or(((0, 0.0), 0), |(rank, step)| (rank, step as u8)));
            b.0.0.cmp(&a.0.0).then(b.0.1.total_cmp(&a.0.1)).then(a.1.cmp(&b.1))
        });
        Steps(found.map(|one| one.map(|(_, step)| step)))
    }
}

fn same_floor(a: [f32; 3], b: [f32; 3]) -> bool {
    (a[1] - b[1]).abs() < FLOOR_M
}

/// Whether this player is one whom the man minds: on his floor, and for a man who walks ahead of him (one whom
/// he leaves behind, or who walks beside him, is no one in his way).
fn comes_in_his_way(man: &Man, player: &Player) -> bool {
    if !same_floor(man.at, player.at) {
        return false;
    }
    let (x, z) = (player.at[0] - man.at[0], player.at[2] - man.at[2]);
    !man.walks || x * man.front[0] + z * man.front[1] > AHEAD_COS * sqrt(x * x + z * z)
}

/// How near the player's way comes to `at`, over the ground: from where he is to where he is in `ahead_ms`.
fn passes_m(at: [f32; 3], player: &Player, ahead_ms: u32) -> f32 {
    let seconds = ahead_ms as f32 / 1000.0;
    let way = [player.velocity[0] * seconds, player.velocity[1] * seconds];
    let to = [at[0] - player.at[0], at[2] - player.at[2]];
    let long = way[0] * way[0] + way[1] * way[1];
    let along = if long > 0.0 { ((to[0] * way[0] + to[1] * way[1]) / long).clamp(0.0, 1.0) } else { 0.0 };
    let (x, z) = (to[0] - way[0] * along, to[1] - way[1] * along);
    sqrt(x * x + z * z)
}

fn walks_back_into_one(man: &Man, players: &[Player]) -> bool {
    let Some(place) = man.place else { return false };
    let flat = |a: [f32; 3], b: [f32; 3]| sqrt((a[0] - b[0]) * (a[0] - b[0]) + (a[2] - b[2]) * (a[2] - b[2]));
    let near = |p: &Player| same_floor(place, p.at) && flat(place, p.at) < CROWDS_M;
    flat(man.at, place) < NEAR_PLACE_M && players.iter().any(near)
}

#[cfg(test)]
mod tests;
