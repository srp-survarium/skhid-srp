//! A booby trap from its laying to its end: how long it is what it is, whom it spares, how far its disarming has come, which
//! one of a set is laid next, where it may stand and how.

use engine_math::{GameTime, Vec3};

use crate::modifiers::{Modifier, Modifiers};

/// What a trap is, by the game's numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// In nobody's way: in its set.
    Gone = 0,
    Armed = 1,
    Fired = 2,
    Disarmed = 3,
}

impl State {
    pub fn parse(number: u32) -> Option<State> {
        [State::Gone, State::Armed, State::Fired, State::Disarmed].into_iter().find(|&state| state as u32 == number)
    }

    /// What becomes of one whose time in a state is over. An armed one disarms itself.
    pub fn outlived(self) -> State {
        if self == State::Armed { State::Disarmed } else { State::Gone }
    }
}

/// How long a trap of a set stays in each state, ms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lives {
    pub armed: u32,
    pub fired: u32,
    pub disarmed: u32,
}

impl Lives {
    /// How long a trap that becomes this stays so, none for as long as nothing happens to it.
    pub fn of(self, state: State) -> Stay {
        let (left, or) = match state {
            State::Gone => (0, Stay::Ever),
            State::Armed => (self.armed, Stay::Ever),
            State::Fired => (self.fired, Stay::Not),
            State::Disarmed => (self.disarmed, Stay::Not),
        };
        if left == 0 { or } else { Stay::For(left) }
    }
}

/// How long a trap stays what it becomes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stay {
    Ever,
    For(u32),
    /// It is gone at once.
    Not,
}

/// What is left of a trap's time in its state a tick later. None when it is over; one without a time (0) has none.
pub fn left(ms: u32, elapsed: u32) -> Option<u32> {
    if ms == 0 { Some(0) } else { ms.checked_sub(elapsed).filter(|&left| left != 0) }
}

/// Whether a trap leaves who steps into it alone: a mate of its owner's, or the owner, when the owner's skills say so.
pub fn spares(owner: &impl Modifiers, mates: bool) -> bool {
    mates && owner.applied(Modifier::FriendlyTrap, 0.0) > 0.0
}

/// Whether a trap goes off when it is disarmed.
pub fn is_rigged(owner: &impl Modifiers) -> bool {
    owner.applied(Modifier::TrapsExplodeAfterDefuse, 0.0) > 0.0
}

/// What a trap does to who steps into it, of what its set says.
pub fn damage(owner: &impl Modifiers, base: f32) -> f32 {
    owner.applied(Modifier::DeviceDamage, base)
}

/// The number a trap's blast has of each that its owner's skills change. The game takes the skill of the blast's radius for
/// what it does too.
pub fn blast(owner: &impl Modifiers, base: f32) -> f32 {
    owner.applied(Modifier::SplashRadius, base)
}

/// Which of those who step into a trap at once it takes: the nearest, the first of equals.
pub fn nearest(trap: Vec3, who: impl IntoIterator<Item = Vec3>) -> usize {
    let mut least = f32::INFINITY;
    let mut nearest = 0;
    for (index, at) in who.into_iter().enumerate() {
        let away = (at - trap).length();
        if away < least {
            (least, nearest) = (away, index);
        }
    }
    nearest
}

/// How far a trap's disarming is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Disarming {
    /// So much of it is done.
    GoesOn(f32),
    Over,
}

/// `passed` of what the disarming of a trap takes, ms.
pub fn disarming(passed: u32, takes: u32) -> Disarming {
    if passed < takes { Disarming::GoesOn(passed as f32 / takes as f32) } else { Disarming::Over }
}

/// Which trap of a set is laid next, of each one's state and when it was laid: one of the set, else a disarmed one, else the
/// one that lies the longest.
pub fn laid_next(traps: impl Iterator<Item = (State, GameTime)> + Clone) -> Option<usize> {
    let first = |wanted| traps.clone().position(|(state, _)| state == wanted);
    let oldest = || traps.clone().enumerate().min_by_key(|(_, (_, laid))| laid.0).map(|(index, _)| index);
    first(State::Gone).or_else(|| first(State::Disarmed)).or_else(oldest)
}

/// What the ground has to be for a trap to stand on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Needs {
    /// How far up it has to look: the cosine of the steepest slope.
    pub up: f32,
    /// Of a material that things can be put on, and of one that they stick in.
    pub puts: bool,
    pub sticks: bool,
}

/// The ground a player looks at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ground {
    pub normal: Vec3,
    pub puts: bool,
    pub sticks: bool,
}

impl Needs {
    pub fn suit(self, ground: &Ground) -> bool {
        ground.normal.y >= self.up && ground.puts >= self.puts && ground.sticks >= self.sticks
    }
}

/// How long the side of a trap has to be for the way the player looks to turn it: they look along the ground's normal else.
const TURNS: f32 = 0.001;

/// How a trap stands on the ground with this normal: its three axes, turned with the view of who lays it, which has its own
/// to the side and ahead.
pub fn stands(normal: Vec3, side: Vec3, ahead: Vec3) -> [Vec3; 3] {
    let unit = |along: Vec3| along * (1.0 / along.length());
    let turned = normal.cross(ahead);
    if turned.length() > TURNS {
        let right = unit(turned);
        [right, normal, unit(right.cross(normal))]
    } else {
        let front = unit(side.cross(normal));
        [unit(normal.cross(front)), normal, front]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIVES: Lives = Lives { armed: 0, fired: 5000, disarmed: 0 };

    #[test]
    fn an_armed_trap_waits_and_the_others_do_not() {
        let stays = [State::Gone, State::Armed, State::Fired, State::Disarmed].map(|state| LIVES.of(state));
        assert_eq!(stays, [Stay::Ever, Stay::Ever, Stay::For(5000), Stay::Not]);
        assert_eq!([left(0, 50), left(100, 50), left(50, 50), left(20, 50)], [Some(0), Some(50), None, None]);
    }

    #[test]
    fn a_disarming_ends_when_its_time_passed() {
        assert_eq!([disarming(500, 2000), disarming(2000, 2000), disarming(0, 0)], [
            Disarming::GoesOn(0.25),
            Disarming::Over,
            Disarming::Over
        ]);
    }

    #[test]
    fn the_next_trap_is_one_that_lies_nowhere_then_a_disarmed_one_then_the_oldest() {
        let next = |traps: &[(State, u32)]| laid_next(traps.iter().map(|&(state, laid)| (state, GameTime(laid))));
        assert_eq!(next(&[(State::Disarmed, 1), (State::Gone, 9), (State::Gone, 2)]), Some(1));
        assert_eq!(next(&[(State::Armed, 1), (State::Disarmed, 9), (State::Fired, 2)]), Some(1));
        assert_eq!(next(&[(State::Armed, 7), (State::Fired, 3), (State::Armed, 3)]), Some(1));
        assert_eq!(next(&[]), None);
    }

    #[test]
    fn it_takes_the_nearest_of_who_step_into_it() {
        let at = |x| Vec3::new(x, 0.0, 0.0);
        assert_eq!(nearest(at(1.0), [at(4.0), at(2.0), at(0.0)]), 1);
        assert_eq!(nearest(at(1.0), []), 0);
    }

    #[test]
    fn a_trap_stands_up_from_the_ground() {
        let (x, y, z) = (Vec3::new(1.0, 0.0, 0.0), Vec3::Y, Vec3::new(0.0, 0.0, 1.0));
        assert_eq!(stands(y, x, z), [x, y, z]);
        // looking straight down at it: the side of the view says how it is turned
        assert_eq!(stands(y, x, Vec3::new(0.0, -1.0, 0.0)), [x, y, z]);
        let needs = Needs { up: 0.5, puts: true, sticks: false };
        let ground = |up, puts| Ground { normal: Vec3::new(0.0, up, 0.0), puts, sticks: false };
        assert_eq!([(0.5, true), (0.4, true), (1.0, false)].map(|(up, puts)| needs.suit(&ground(up, puts))), [
            true, false, false
        ]);
    }
}
