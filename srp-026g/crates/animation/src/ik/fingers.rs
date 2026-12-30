//! The fingers around a gun (`fingers_to_weapon_corrector`): a gun has a set of turns for them for each of its grips.

use super::rigid::{Rigid, copy};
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
        Some((target, Pace::told(mark)))
    }
}

/// A gun's set of the places its locators have for a hand and its fingers.
pub fn set(hand: &Matrix, joints: &[Matrix; JOINTS]) -> Set {
    core::array::from_fn(|at| {
        let hangs_on = if at % OF_A_FINGER == 0 { hand } else { &joints[at - 1] };
        Rigid::of(&joints[at]).against(&Rigid::of(hangs_on)).matrix()
    })
}

/// Where a hand's fingers are, if it is the gun alone that says it: at one of its sets or between two. What the clips have
/// for them is of no use then, and nobody need mix it.
pub fn on_the_gun(stage: Stage<Option<&Set>>) -> Option<Stage<&Set>> {
    match stage {
        Stage::At(set) => set.map(Stage::At),
        Stage::Between { from, to, part } => from.zip(to).map(|(from, to)| Stage::Between { from, to, part }),
    }
}

/// Each joint of fingers that are on the gun, by its number in [`NAMES`].
pub fn each_on_the_gun(stage: Stage<&Set>, mut visit: impl FnMut(usize, &Matrix)) {
    for at in 0..JOINTS {
        match stage {
            Stage::At(set) => visit(at, &set[at]),
            Stage::Between { from, to, part } => visit(at, &between(&from[at], &to[at], part)),
        }
    }
}

/// Puts a hand's fingers to the sets they are at or between; where there is none they stay as the clips have them. `joints`:
/// the body's matrices of them against their parents, in the order of [`NAMES`].
pub fn place(mut joints: [&mut Matrix; JOINTS], stage: Stage<Option<&Set>>) {
    if let Some(stage) = on_the_gun(stage) {
        return each_on_the_gun(stage, |at, joint| copy(joint, joints[at]));
    }
    if let Stage::Between { from, to, part } = stage
        && (from.is_some() || to.is_some())
    {
        for (at, joint) in joints.into_iter().enumerate() {
            let (from, to) = (from.map_or(&*joint, |set| &set[at]), to.map_or(&*joint, |set| &set[at]));
            *joint = between(from, to, part);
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
        assert_eq!(Target::told(8), Some((Target::Around(Grip::Lobby), Pace::Slow)));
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
        place(bones.each_mut(), Stage::At(None));
        place(bones.each_mut(), Stage::Between { from: None, to: None, part: 0.5 });
        assert_eq!(bones, own);
        let set = [Matrix::at(Vec3::ZERO); JOINTS];
        place(bones.each_mut(), Stage::Between { from: None, to: Some(&set), part: 0.25 });
        assert!(near(&bones[7], &Matrix::at(Vec3::new(0.0, 0.75, 0.0))));
        place(bones.each_mut(), Stage::At(Some(&set)));
        assert_eq!(bones, set);
    }

    #[test]
    fn fingers_go_from_one_set_to_another() {
        let set = |angle| [turned(Vec3::Y, angle, Vec3::new(angle, 0.0, 0.0)); JOINTS];
        let (from, to) = (set(0.2), set(1.2));
        let mut bones = [Matrix([[f32::NAN; 4]; 4]); JOINTS];
        place(bones.each_mut(), Stage::Between { from: Some(&from), to: Some(&to), part: 0.3 });
        assert!(bones.iter().zip(set(0.5)).all(|(bone, wanted)| near(bone, &wanted)));
    }

    /// Fingers are on the gun just when what the clips have for them, any numbers or none, leaves no trace.
    #[test]
    fn fingers_on_the_gun_ask_nothing_of_the_clips() {
        let sets = [0.2, 0.9].map(|angle| [turned(Vec3::Y, angle, Vec3::new(angle, 0.0, 0.1)); JOINTS]);
        let own = [turned(Vec3::Y, 1.3, Vec3::Y); JOINTS];
        let of = [None, Some(&sets[0]), Some(&sets[1])];
        let between = of.iter().flat_map(|from| of.iter().map(|to| Stage::Between { from: *from, to: *to, part: 0.4 }));
        for stage in of.iter().map(|set| Stage::At(*set)).chain(between) {
            let placed = [own, [Matrix([[f32::NAN; 4]; 4]); JOINTS]].map(|mut bones| {
                place(bones.each_mut(), stage);
                bones
            });
            let on_the_gun = on_the_gun(stage);
            assert_eq!(on_the_gun.is_some(), placed[0] == placed[1], "{stage:?}");
            if let Some(stage) = on_the_gun {
                let mut seen = 0;
                each_on_the_gun(stage, |at, joint| {
                    assert_eq!(*joint, placed[0][at]);
                    seen += 1;
                });
                assert_eq!(seen, JOINTS);
            }
        }
    }
}
