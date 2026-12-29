//! The fingers around a gun (`fingers_to_weapon_corrector`): a gun has a set of turns for them for each of its grips.

use super::rigid::Rigid;
use super::{Grip, Pace, Stage, between};
use crate::matrix::Matrix;

macro_rules! joints {
    ($side:literal: $($joint:literal)*) => { [$(concat!($side, $joint)),*] };
}
/// The finger joints of the left hand and the right one, the knuckle first; each hangs on the one before it, a knuckle on the
/// hand.
pub const NAMES: [[&str; JOINTS]; 2] = [
    joints!("Left": "Thumb1" "Thumb2" "Thumb3" "Index1" "Index2" "Index3" "Middle1" "Middle2" "Middle3" "Ring1" "Ring2" "Ring3"
        "Pinky1" "Pinky2" "Pinky3"),
    joints!("Right": "Thumb1" "Thumb2" "Thumb3" "Index1" "Index2" "Index3" "Middle1" "Middle2" "Middle3" "Ring1" "Ring2" "Ring3"
        "Pinky1" "Pinky2" "Pinky3"),
];
pub const JOINTS: usize = 15;
const OF_A_FINGER: usize = 3;

/// Each joint against the bone it hangs on.
pub type Set = [Matrix; JOINTS];

/// What the fingers of a hand do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// They are around the gun, by one of its sets.
    Around(Grip),
    /// What the clips say.
    Own,
}

impl super::Target for Target {
    fn of(number: u32) -> Option<Self> {
        match number {
            4 => Some(Self::Own),
            _ => Grip::ALL.get(number as usize).map(|&grip| Self::Around(grip)),
        }
    }

    fn number(self) -> u32 {
        match self {
            Self::Around(grip) => grip as u32,
            Self::Own => 4,
        }
    }

    /// What a mark of a clip's `left_hand_corrector` or `right_hand_corrector` tells.
    fn told(mark: u32) -> Option<(Self, Pace)> {
        let target = match mark / 2 {
            0 => Self::Own,
            of => Self::Around(*Grip::ALL.get(of as usize - 1)?),
        };
        // the last quick one is missing in the original (0x390AC1..0x390AD7), which takes its time
        let pace = if mark % 2 == 1 && mark != 9 { Pace::Quick } else { Pace::Slow };
        Some((target, pace))
    }
}

/// A gun's set of the places its locators have for a hand and its fingers.
pub fn set(hand: &Matrix, joints: &[Matrix; JOINTS]) -> Set {
    core::array::from_fn(|at| {
        let hangs_on = if at % OF_A_FINGER == 0 { hand } else { &joints[at - 1] };
        Rigid::of(&joints[at]).against(&Rigid::of(hangs_on)).matrix()
    })
}

/// Puts a hand's fingers in `bones`, the body's matrices against their parents, to the sets it is at or between; where
/// there is none they stay as the clips have them. `joints`: which of the matrices are the fingers'.
pub fn place(bones: &mut [Matrix], joints: [usize; JOINTS], stage: Stage<Option<&Set>>) {
    match stage {
        Stage::At(None) | Stage::Between { from: None, to: None, .. } => {}
        Stage::At(Some(set)) => each(bones, joints, |at, _| set[at]),
        Stage::Between { from: None, to: Some(set), part } => each(bones, joints, |at, own| between(own, &set[at], part)),
        Stage::Between { from: Some(set), to: None, part } => each(bones, joints, |at, own| between(&set[at], own, part)),
        Stage::Between { from: Some(from), to: Some(to), part } => {
            each(bones, joints, |at, _| between(&from[at], &to[at], part));
        }
    }
}

fn each(bones: &mut [Matrix], joints: [usize; JOINTS], of: impl Fn(usize, &Matrix) -> Matrix) {
    for (at, joint) in joints.into_iter().enumerate() {
        // a skeleton without the joint has nothing to turn
        if let Some(bone) = bones.get_mut(joint) {
            *bone = of(at, bone);
        }
    }
}

#[cfg(test)]
mod tests {
    use engine_math::Vec3;

    use super::super::Target as _;
    use super::*;
    use crate::quaternion::Quaternion;

    fn turned(axis: Vec3, angle: f32, place: Vec3) -> Matrix {
        Matrix::turned(Quaternion::about(axis, angle)).then(&Matrix::at(place))
    }

    fn near(one: &Matrix, other: &Matrix) -> bool {
        one.0.as_flattened().iter().zip(other.0.as_flattened()).all(|(a, b)| (a - b).abs() < 1.0e-5)
    }

    #[test]
    fn a_set_brings_the_joints_where_the_locators_are() {
        let hand = turned(Vec3::new(0.6, 0.0, 0.8), 1.1, Vec3::new(0.1, -0.2, 0.3));
        let joints: [Matrix; JOINTS] = core::array::from_fn(|at| {
            let at = at as f32;
            turned(Vec3::new(0.0, 0.6, -0.8), at * 0.3 - 2.0, Vec3::new(at * 0.01, 0.02, -0.03 * at))
        });
        let set = set(&hand, &joints);
        for finger in 0..JOINTS / OF_A_FINGER {
            let mut at = hand;
            for joint in finger * OF_A_FINGER..(finger + 1) * OF_A_FINGER {
                at = set[joint].then(&at);
                assert!(near(&at, &joints[joint]), "{joint}");
            }
        }
    }

    #[test]
    fn a_mark_tells_what_the_game_makes_of_it() {
        assert_eq!(Target::told(0), Some((Target::Own, Pace::Slow)));
        assert_eq!(Target::told(3), Some((Target::Around(Grip::Idle), Pace::Quick)));
        assert_eq!(Target::told(9), Some((Target::Around(Grip::Lobby), Pace::Slow)));
        assert_eq!(Target::told(10), None);
        for number in 0..5 {
            assert_eq!(Target::of(number).map(Target::number), Some(number));
        }
        assert_eq!(Target::of(5), None);
    }

    #[test]
    fn fingers_without_a_set_stay_as_they_are() {
        let own = [Matrix::at(Vec3::Y); JOINTS];
        let mut bones = own;
        let joints = core::array::from_fn(|at| at);
        place(&mut bones, joints, Stage::At(None));
        place(&mut bones, joints, Stage::Between { from: None, to: None, part: 0.5 });
        assert_eq!(bones, own);
        let set = [Matrix::at(Vec3::ZERO); JOINTS];
        place(&mut bones, joints, Stage::Between { from: None, to: Some(&set), part: 0.25 });
        assert!(near(&bones[7], &Matrix::at(Vec3::new(0.0, 0.75, 0.0))));
        place(&mut bones, joints, Stage::At(Some(&set)));
        assert_eq!(bones, set);
    }
}
