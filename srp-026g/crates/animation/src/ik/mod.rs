//! What is done to a body's bones after its pose: the hands go to where the gun is held ([`hands`]) and the fingers
//! around it ([`fingers`]). Both are only for the picture: who asks for the bones a bullet hits gets the pose alone.
//!
//! Each is a function of the pose, the gun's bones, the moment and what [`Change`] says, and keeps nothing else: a frame
//! without it leaves the bones as the clips have them, and the next frame with it is as if there had been no other.

pub mod fingers;
pub mod hands;
mod rigid;

use engine_math::GameTime;

use crate::blend::Blend;
use crate::matrix::Matrix;
use crate::quaternion::Quaternion;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// The places a gun has for a hand, each for what is done with it. A gun may have only the first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grip {
    Idle,
    Reload,
    ReloadPivot,
    Lobby,
}

impl Grip {
    pub const ALL: [Self; 4] = [Self::Idle, Self::Reload, Self::ReloadPivot, Self::Lobby];

    /// By the end of a locator's name, with the nought after it.
    fn named(name: &[u8]) -> Option<Self> {
        const NAMES: [&[u8]; 4] = [b"idle\0", b"reload\0", b"reload_pivot\0", b"lobby\0"];
        NAMES.iter().position(|of| name.starts_with(of)).map(|at| Self::ALL[at])
    }
}

/// A part of a hand that has a place on a gun.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Hand,
    /// A joint of a finger, by its number in its side's [`fingers::NAMES`].
    Finger(usize),
}

/// What one of a gun's locators is to a hand, by its name: `LeftHand_idle`, `RightIndex2_reload_pivot`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hold {
    pub side: Side,
    pub part: Part,
    pub grip: Grip,
}

/// A locator's name as a model has it: in room for this many letters, a nought after the last.
pub type Name = [u8; 0x20];

impl Hold {
    pub fn named(name: &Name) -> Option<Self> {
        if let Some((side, grip)) = Self::of_a_hand(name) {
            return Some(Self { side, part: Part::Hand, grip });
        }
        let end = name.iter().position(|&letter| letter == b'_')?;
        let (joint, grip) = (&name[..end], Grip::named(&name[end + 1..])?);
        [Side::Left, Side::Right].into_iter().find_map(|side| {
            let at = fingers::NAMES[side as usize].iter().position(|name| name.as_bytes() == joint)?;
            Some(Self { side, part: Part::Finger(at), grip })
        })
    }

    /// The same of a hand's locator alone: most of a gun's are its fingers', and this is asked of all of them whenever a world
    /// is loaded.
    pub fn of_a_hand(name: &Name) -> Option<(Side, Grip)> {
        const LEFT: u64 = u64::from_ne_bytes(*b"LeftHand");
        const RIGHT: u64 = u64::from_ne_bytes(*b"RightHan");
        let (start, rest) = name.split_first_chunk()?;
        let (side, rest) = match u64::from_ne_bytes(*start) {
            LEFT => (Side::Left, rest.strip_prefix(b"_")?),
            RIGHT => (Side::Right, rest.strip_prefix(b"d_")?),
            _ => return None,
        };
        Some((side, Grip::named(rest)?))
    }
}

/// Where a hand can go, or what its fingers can do.
pub trait Target: Copy + PartialEq {
    /// By the number the game keeps.
    fn of(number: u32) -> Option<Self>;
    fn number(self) -> u32;
    /// What a mark of its clips' channel tells.
    fn told(mark: u32) -> Option<(Self, Pace)>;
}

/// How long a hand takes to where it goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pace {
    Quick,
    Slow,
}

impl Pace {
    /// Of a mark in a clip's channel for a hand or its fingers.
    fn told(mark: u32) -> Self {
        if mark % 2 == 1 { Self::Quick } else { Self::Slow }
    }

    fn milliseconds(self) -> u32 {
        match self {
            Self::Quick => 100,
            Self::Slow => 300,
        }
    }
}

/// Where a hand is, or its fingers are, between what it did and what it does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage<T> {
    At(T),
    /// `part` of the way is behind it.
    Between { from: T, to: T, part: f32 },
}

impl<T> Stage<T> {
    pub fn map<U>(self, mut to: impl FnMut(T) -> U) -> Stage<U> {
        match self {
            Self::At(at) => Stage::At(to(at)),
            Self::Between { from, to: end, part } => Stage::Between { from: to(from), to: to(end), part },
        }
    }
}

/// What a hand goes to or its fingers do, and since when: all that is kept of them from one moment to the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Change<T> {
    pub to: T,
    pub from: T,
    pub ends: GameTime,
    /// Milliseconds the whole of it takes.
    pub takes: u32,
}

impl<T: Copy + PartialEq> Change<T> {
    /// It has always been there.
    pub fn at(to: T, from: T) -> Self {
        Self { to, from, ends: GameTime(0), takes: 0 }
    }

    /// Milliseconds until it is there, `None` when it is.
    fn left(&self, now: GameTime) -> Option<u32> {
        let left = self.ends.elapsed(now);
        (self.from != self.to && left != 0 && left <= self.takes).then_some(left)
    }

    pub fn stage(&self, now: GameTime) -> Stage<T> {
        /// How far from its ends the curve is cut.
        const EDGE: f32 = 0.005;
        let Some(left) = self.left(now) else { return Stage::At(self.to) };
        let seconds = |milliseconds: u32| milliseconds as f32 * 0.001;
        let part = Blend::Soft { seconds: seconds(self.takes), edge: EDGE }.part(seconds(self.takes - left));
        Stage::Between { from: self.from, to: self.to, part }
    }

    /// It goes to `to` from `now` on. Back to where it comes from, it has as much of the way before it as it had behind it:
    /// the curve is the same from both ends, so it turns where it is.
    pub fn goes(self, to: T, pace: Pace, now: GameTime) -> Self {
        if to == self.to {
            return self;
        }
        let takes = pace.milliseconds();
        let left = match self.left(now) {
            Some(left) if to == self.from => (takes * (self.takes - left) + self.takes / 2) / self.takes,
            _ => takes,
        };
        Self { to, from: self.to, ends: now.after(left), takes }
    }
}

/// From one place and turn to another, the shorter way round.
fn between(from: &Matrix, to: &Matrix, part: f32) -> Matrix {
    let Matrix(turned) = Matrix::turned(Quaternion::of(from).towards(Quaternion::of(to), part));
    let [i, j, k, _] = turned;
    let place = core::array::from_fn(|at| crate::blend::between(from.0[3][at], to.0[3][at], part));
    Matrix([i, j, k, place])
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;

    const START: GameTime = GameTime(5000);

    fn name(text: &str) -> Name {
        // what is after the nought is anything
        let mut name = [b'x'; 0x20];
        name[..text.len()].copy_from_slice(text.as_bytes());
        name[text.len()] = 0;
        name
    }

    #[test]
    fn a_locator_is_known_by_its_name() {
        let hold = |side, part, grip| Some(Hold { side, part, grip });
        for (text, holds) in [
            ("LeftHand_idle", hold(Side::Left, Part::Hand, Grip::Idle)),
            ("RightHand_reload", hold(Side::Right, Part::Hand, Grip::Reload)),
            ("RightPinky3_reload_pivot", hold(Side::Right, Part::Finger(14), Grip::ReloadPivot)),
            ("LeftThumb1_lobby", hold(Side::Left, Part::Finger(0), Grip::Lobby)),
        ] {
            assert_eq!(Hold::named(&name(text)), holds, "{text}");
        }
        for text in ["aim", "LeftHand", "LeftHand_", "LeftHand_idle2", "RightHand_reload_pivo", "LeftIndex4_idle", "leftHand_idle", ""] {
            assert_eq!(Hold::named(&name(text)), None, "{text}");
        }
    }

    #[test]
    fn it_takes_its_pace_and_is_there() {
        let change = Change::at('a', 'b').goes('c', Pace::Slow, START);
        for (into, gone) in [(0, 0.0), (150, 0.5)] {
            let Stage::Between { from: 'a', to: 'c', part } = change.stage(START.after(into)) else { panic!("{into}") };
            assert!((part - gone).abs() < 1.0e-6, "{into}: {part}");
        }
        assert_eq!(change.stage(START.after(300)), Stage::At('c'));
        assert_eq!(change.stage(START.after(100_000)), Stage::At('c'));
        assert_eq!(change.goes('c', Pace::Quick, START.after(20)), change, "it goes there already");
    }

    #[test]
    fn turning_back_starts_where_it_is() {
        for (first, second) in [(Pace::Slow, Pace::Slow), (Pace::Slow, Pace::Quick), (Pace::Quick, Pace::Slow)] {
            let there = Change::at('a', 'a').goes('b', first, START);
            for into in 0..first.milliseconds() {
                let now = START.after(into);
                let gone = |stage| match stage {
                    Stage::Between { from: 'a', part, .. } => part,
                    Stage::Between { part, .. } => 1.0 - part,
                    Stage::At('a') => 0.0,
                    Stage::At(_) => 1.0,
                };
                let (before, after) = (gone(there.stage(now)), gone(there.goes('a', second, now).stage(now)));
                // half a millisecond of the quicker one is what rounding to a whole one can move it
                assert!((before - after).abs() < 0.015, "{first:?} {second:?} {into}: {before} {after}");
            }
        }
    }

    #[test]
    fn a_change_over_the_clocks_end_goes_on() {
        let start = GameTime(u32::MAX - 50);
        let change = Change::at(1, 1).goes(2, Pace::Slow, start);
        assert!(matches!(change.stage(start.after(200)), Stage::Between { .. }));
        assert_eq!(change.stage(start.after(301)), Stage::At(2));
    }
}
