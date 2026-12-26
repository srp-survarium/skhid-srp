//! What a friend does about the players near him.
//!
//! [`GiveWay::look`] is asked every tick of the man's legs. **A man who stands** gives way to whoever comes: the
//! answer names the sides that he can step to, the best first, and whoever asks takes the first one with clear
//! ground; with none he stays where he is (the player passes through him). **A man on his way** goes on: round a
//! player who stands in his line where there is open ground for that, and else straight through him (two of one
//! side have no body for each other), so that a player can never hold him up. It never turns him: the steps are
//! to his own left, right, back or front.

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
/// A player slower than this over the ground stands: one who walks is gone in a moment and is not walked round.
const STILL_MPS: f32 = 0.5;
/// How far ahead a man on his way begins to go round a player who stands, metres: at a walk about half a second,
/// which a step to the side at 45 degrees needs to get him [`CROWDS_M`] off the player's middle.
const ROUND_AHEAD_M: f32 = 1.8;
/// The open ground that a side must have for a man to go round on it, metres. Where neither side has it, the way
/// is narrow (a doorway is some 2 m wide) and he keeps to its middle.
pub const ROOM_M: f32 = 1.0;
/// The longest a man who has stepped aside stands short of his place because a player is on it: a player who was
/// only passing is gone by then, and longer would read as a man stuck.
const WAITS_MS: u32 = 3_000;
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
    /// His legs are asked to go: he is on his way.
    pub under_way: bool,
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
    /// He goes on, and bears to this side to get round a player who stands in his line.
    Rounds(Step),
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
    /// He stepped out of somebody's way and has not been back at his place since.
    stepped_aside: bool,
    /// Since when he has stood short of his place for a player on it.
    waits_since_ms: Option<u32>,
}

impl GiveWay {
    /// Whether he is giving way: he is no calm man meanwhile, for a calm man only walks straight ahead.
    pub fn is_on(&self) -> bool {
        self.until_ms.is_some()
    }

    /// `open` says whether there is free ground [`ROOM_M`] to that side of the man and on from there.
    pub fn look(&mut self, now_ms: u32, man: &Man, held: Held, players: &[Player], open: impl Fn(Step) -> bool) -> Does {
        if held.is_held() {
            *self = GiveWay::default();
            return Does::Nothing;
        }
        if man.under_way {
            return self.goes_on(now_ms, man, players, open);
        }
        self.gives_way(now_ms, man, players)
    }

    /// A man on his way: he waits short of his place a while for a player on it, goes round one who stands in his
    /// line in the open, and else goes on as before.
    fn goes_on(&mut self, now_ms: u32, man: &Man, players: &[Player], open: impl Fn(Step) -> bool) -> Does {
        if self.stepped_aside && walks_back_into_one(man, players) {
            let since = *self.waits_since_ms.get_or_insert(now_ms);
            if now_ms.saturating_sub(since) < WAITS_MS {
                return Does::Waits;
            }
        }
        self.stepped_aside = false;
        self.waits_since_ms = None;
        let near_m = if self.is_on() { CLEARS_M } else { CROWDS_M };
        let in_line = players.iter().filter(|player| same_floor(man.at, player.at) && stands(player)).find_map(|player| {
            let (x, z) = (player.at[0] - man.at[0], player.at[2] - man.at[2]);
            let ahead = x * man.front[0] + z * man.front[1];
            let left = x * man.left[0] + z * man.left[1];
            (ahead > 0.0 && ahead <= ROUND_AHEAD_M && left.abs() < near_m).then_some(left)
        });
        // Round him on the side that he is not on; dead ahead, on the side that was taken, else on the right.
        let side = in_line.map(|left| match self.last {
            Some(side @ (Step::Left | Step::Right)) if self.is_on() => side,
            _ if left < 0.0 => Step::Left,
            _ => Step::Right,
        });
        let narrow = !(open(Step::Left) || open(Step::Right));
        match side.filter(|&side| !narrow && open(side)) {
            Some(side) => {
                self.until_ms = Some(now_ms + HOLDS_MS);
                self.last = Some(side);
                Does::Rounds(side)
            }
            None => {
                if self.until_ms.is_some_and(|until| now_ms >= until) {
                    *self = GiveWay::default();
                }
                Does::Nothing
            }
        }
    }

    fn gives_way(&mut self, now_ms: u32, man: &Man, players: &[Player]) -> Does {
        let near = |within: f32| players.iter().any(|player| same_floor(man.at, player.at) && passes_m(man.at, player, AHEAD_MS) < within);
        let crowded = near(CROWDS_M) || (self.is_on() && near(CLEARS_M));
        if crowded {
            self.until_ms = Some(now_ms + HOLDS_MS);
        } else if self.until_ms.is_some_and(|until| now_ms >= until) {
            self.until_ms = None;
            self.last = None;
        }
        if !self.is_on() {
            return if walks_back_into_one(man, players) { Does::Waits } else { Does::Nothing };
        }
        if !crowded {
            return Does::Waits;
        }
        let steps = self.sides(man, players);
        self.last = steps.0[0];
        self.stepped_aside |= steps.0[0].is_some();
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

fn stands(player: &Player) -> bool {
    player.velocity[0] * player.velocity[0] + player.velocity[1] * player.velocity[1] < STILL_MPS * STILL_MPS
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
