//! The hands on a gun (`hand_to_weapon_ik_solver`): the arm bends so that the hand is where the gun is held.

use core::simd::f32x4;

use super::rigid::{Rigid, Turn, across, dot};
use super::{Grip, Pace, Stage, between};
use crate::matrix::Matrix;
use crate::skeleton::Skeleton;
use crate::sqrt;

/// Where a hand goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// One of the gun's places for it.
    On(Grip),
    /// The bone the gun's own clips move for it.
    Led,
    /// Where the clips have it.
    Own,
}

impl super::Target for Target {
    fn of(number: u32) -> Option<Self> {
        match number {
            4 => Some(Self::Led),
            5 => Some(Self::Own),
            _ => Grip::ALL.get(number as usize).map(|&grip| Self::On(grip)),
        }
    }

    fn number(self) -> u32 {
        match self {
            Self::On(grip) => grip as u32,
            Self::Led => 4,
            Self::Own => 5,
        }
    }

    /// What a mark of a clip's `left_hand_ik` or `right_hand_ik` tells.
    fn told(mark: u32) -> Option<(Self, Pace)> {
        let target = match mark / 2 {
            0 => Self::Own,
            1 => Self::Led,
            of => Self::On(*Grip::ALL.get(of as usize - 2)?),
        };
        Some((target, Pace::told(mark)))
    }
}

/// Where a gun has a hand: on one of its bones, or at a place against that. The bone's matrix is against the gun.
#[derive(Clone, Copy, Debug)]
pub struct OnGun<'a> {
    pub bone: &'a Matrix,
    pub place: Option<&'a Matrix>,
}

impl OnGun<'_> {
    fn against_gun(&self) -> Rigid {
        let bone = Rigid::of(self.bone);
        self.place.map_or(bone, |place| Rigid::of(place).then(&bone))
    }
}

/// A hand's bone, by its number in the skeleton, and where it is to be; `None`: where the clips have it.
#[derive(Clone, Copy, Debug)]
pub struct Reach<'a> {
    pub hand: usize,
    pub goal: Stage<Option<OnGun<'a>>>,
}

/// An arm, as numbers of a pose's matrices.
struct Arm {
    upper: usize,
    fore: usize,
    hand: usize,
}

/// Puts the hands of a body where they are to be, by bending their arms. `bones` are its matrices against their parents,
/// `gun` its bone the gun hangs on.
pub fn place<'a>(skeleton: &impl Skeleton, bones: &mut [Matrix], gun: usize, hands: impl IntoIterator<Item = Reach<'a>>) {
    let gun = against_object(skeleton, bones, Some(gun));
    // both arms hang on one chest
    let mut chest: Option<(Option<usize>, Rigid)> = None;
    for Reach { hand, goal } in hands {
        if matches!(goal, Stage::At(None) | Stage::Between { from: None, to: None, .. }) {
            continue;
        }
        let above = |bone: usize| skeleton.parent(bone).filter(|&parent| parent != 0);
        let Some((fore, upper)) = above(hand).and_then(|fore| Some((fore, above(fore)?))) else { continue };
        let shoulder = match above(upper) {
            None => Rigid::NONE,
            Some(shoulder) => {
                let hangs_on = above(shoulder);
                let &mut (_, chest) = match &mut chest {
                    Some(known) if known.0 == hangs_on => known,
                    other => other.insert((hangs_on, against_object(skeleton, bones, hangs_on))),
                };
                Rigid::of(&bones[shoulder - 1]).then(&chest)
            }
        };
        let arm = Arm { upper: upper - 1, fore: fore - 1, hand: hand - 1 };
        reach(bones, arm, &shoulder, |own| {
            let place = |goal: Option<OnGun<'_>>| goal.map_or(*own, |on| on.against_gun().then(&gun));
            match goal {
                Stage::At(goal) => place(goal),
                Stage::Between { from, to, part } => {
                    Rigid::of(&between(&place(from).matrix(), &place(to).matrix(), part))
                }
            }
        });
    }
}

/// A bone against the object; the root and what hangs on nothing are the object.
fn against_object(skeleton: &impl Skeleton, bones: &[Matrix], bone: Option<usize>) -> Rigid {
    let above = |bone: &usize| skeleton.parent(*bone).filter(|&parent| parent != 0);
    core::iter::successors(bone.filter(|&bone| bone != 0), above)
        .map(|bone| Rigid::of(&bones[bone - 1]))
        .reduce(|below, bone| below.then(&bone))
        .unwrap_or(Rigid::NONE)
}

/// Turns the two bones of an arm so that its hand is at the goal, which is made of where the hand was. The bones keep their
/// lengths; a hand that cannot get there goes there without its arm.
fn reach(bones: &mut [Matrix], Arm { upper, fore, hand }: Arm, shoulder: &Rigid, goal: impl FnOnce(&Rigid) -> Rigid) {
    let upper_was = Rigid::of(&bones[upper]).then(shoulder);
    let fore_was = Rigid::of(&bones[fore]).then(&upper_was);
    let hand_was = Rigid::of(&bones[hand]).then(&fore_was);
    let goal = goal(&hand_was);

    let elbow_was = fore_was.place - upper_was.place;
    let along_fore = hand_was.place - fore_was.place;
    let to = goal.place - upper_was.place;
    let elbow = elbow(elbow_was, dot(along_fore, along_fore), to);
    let first = Turn::between(elbow_was, elbow);
    let second = Turn::between(first.of(along_fore), to - elbow);

    let upper_turn = upper_was.turn.then(&first);
    let fore_now = Rigid { turn: fore_was.turn.then(&first).then(&second), place: upper_was.place + elbow };
    // the shoulder and the elbow stay where they are in the bones they are in
    fore_now.turn.then(&upper_turn.back()).write(&mut bones[fore]);
    upper_turn.then(&shoulder.turn.back()).write(&mut bones[upper]);
    goal.against(&fore_now).write(&mut bones[hand]);
}

/// Where the elbow goes, from the shoulder: as far from it as it was and as far from `to` as the forearm is long (its
/// square, `fore`), on the side it was on. A place further than the arm reaches, or nearer than it folds: straight there,
/// or straight away from it.
fn elbow(was: f32x4, fore: f32, to: f32x4) -> f32x4 {
    /// Squared, a tenth of a millimetre: a hand that near its shoulder has no direction.
    const NEAR: f32 = 1.0e-8;
    /// An elbow this straight, as the square of its share across, bends to no side of its own.
    const STRAIGHT: f32 = 1.0e-10;
    let (upper, far) = (dot(was, was), dot(to, to));
    if far <= NEAR {
        return was;
    }
    let far_by = 1.0 / sqrt(far);
    let direction = to * f32x4::splat(far_by);
    let reach = sqrt(upper);
    let along = (far + upper - fore) * 0.5 * far_by;
    if along.abs() >= reach {
        // no root of what rounding leaves of `upper` less its square: that would bend a straight arm by a tenth of a millimetre
        return direction * f32x4::splat(reach.copysign(along));
    }
    let across = {
        let side = was - direction * f32x4::splat(dot(was, direction));
        if dot(side, side) > STRAIGHT * upper { side } else { across(direction) }
    };
    let height = sqrt((upper - along * along).max(0.0) / dot(across, across));
    direction * f32x4::splat(along) + across * f32x4::splat(height)
}

#[cfg(test)]
mod tests {
    use engine_math::Vec3;

    use super::super::Target as _;
    use super::super::rigid::finite;
    use super::*;
    use crate::quaternion::Quaternion;
    use crate::skeleton::{Bone, Readers};

    /// The root, a chest, a shoulder with its arm, the gun's bone on the root.
    struct Body;

    const HAND: usize = 5;
    const GUN: usize = 6;

    impl Skeleton for Body {
        fn bone(&self, _: usize) -> Bone {
            Bone { children: 0..0, parts: 1, track: 0, computed_for: Readers(1) }
        }

        fn parent(&self, index: usize) -> Option<usize> {
            match index {
                0 => None,
                GUN => Some(0),
                _ => Some(index - 1),
            }
        }
    }

    fn turned(x: f32, y: f32, z: f32, angle: f32, place: Vec3) -> Matrix {
        Matrix::turned(Quaternion::about(Vec3::new(x, y, z), angle)).then(&Matrix::at(place))
    }

    fn body(bend: f32) -> [Matrix; 6] {
        [
            turned(0.0, 1.0, 0.0, 0.4, Vec3::new(0.0, 1.3, 0.0)),
            turned(1.0, 0.0, 0.0, -0.3, Vec3::new(0.2, 0.1, 0.0)),
            turned(0.6, 0.8, 0.0, 0.9, Vec3::new(0.05, 0.0, 0.0)),
            turned(0.0, 0.0, 1.0, bend, Vec3::new(-0.28, 0.0, 0.0)),
            turned(0.0, 0.6, 0.8, 0.2, Vec3::new(-0.26, 0.0, 0.0)),
            turned(0.0, 1.0, 0.0, 3.0, Vec3::new(0.0, 1.3, 0.4)),
        ]
    }

    fn stands(bones: &[Matrix], bone: usize) -> Matrix {
        against_object(&Body, bones, Some(bone)).matrix()
    }

    fn far(one: &Matrix, other: &Matrix) -> f32 {
        one.0.as_flattened().iter().zip(other.0.as_flattened()).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max)
    }

    #[test]
    fn the_hand_is_on_the_gun_and_the_arm_keeps_its_lengths() {
        let mut bones = body(-1.2);
        let was = bones;
        let on_gun = turned(0.8, 0.0, 0.6, 1.0, Vec3::new(-0.1, 0.05, 0.1));
        place(&Body, &mut bones, GUN, [Reach { hand: HAND, goal: Stage::At(Some(at(&on_gun))) }]);
        assert!(far(&stands(&bones, HAND), &on_gun.then(&stands(&was, GUN))) < 1.0e-5);
        for bone in [3, 4] {
            assert_eq!(bones[bone - 1].0[3], was[bone - 1].0[3], "bone {bone} hangs where it hung");
        }
        assert!((sqrt(dot3(&bones[4])) - 0.26).abs() < 1.0e-5, "the forearm is as long as it was");
        for bone in [1, 2, GUN] {
            assert_eq!(bones[bone - 1], was[bone - 1]);
        }
    }

    fn dot3(matrix: &Matrix) -> f32 {
        let [x, y, z, _] = matrix.0[3];
        x * x + y * y + z * z
    }

    /// On the gun itself.
    fn at(place: &Matrix) -> OnGun<'_> {
        OnGun { bone: &Matrix::IDENTITY, place: Some(place) }
    }

    #[test]
    fn a_hand_out_of_reach_has_a_straight_arm() {
        for step in 0..500 {
            // further and further off, all around
            let (angle, far) = (step as f32 * 0.37, 0.545 + step as f32 * 1.0e-3);
            let was = body(-0.2 - step as f32 * 0.005);
            let mut goal = stands(&was, 3);
            let direction = turned(0.6, 0.0, 0.8, angle, Vec3::ZERO).0[1];
            (0..3).for_each(|axis| goal.0[3][axis] += direction[axis] * far);
            let on_gun = Rigid::of(&goal).against(&Rigid::of(&stands(&was, GUN))).matrix();
            let mut bones = was;
            place(&Body, &mut bones, GUN, [Reach { hand: HAND, goal: Stage::At(Some(at(&on_gun))) }]);
            // the upper arm and the forearm both lie along their own x
            let [_, bend, twist, _] = bones[3].0[0];
            assert!(bend.abs().max(twist.abs()) < 2.0e-6, "{step}: {bend} {twist}");
        }
    }

    #[test]
    fn every_place_has_an_arm() {
        for bend in [0.0, -1.2] {
            let was = body(bend);
            let shoulder = stands(&was, 3);
            let gun = Rigid::of(&stands(&was, GUN));
            for off in [[0.0, 0.0, 0.0], [0.0, 0.0, 1.0e-6], [0.01, 0.0, 0.0], [3.0, 0.0, -2.0], [-0.54, 0.0, 0.0], [0.0, -0.3, 0.0]] {
                let mut goal = shoulder;
                (0..3).for_each(|axis| goal.0[3][axis] += off[axis]);
                let mut bones = was;
                let on_gun = Rigid::of(&goal).against(&gun).matrix();
                place(&Body, &mut bones, GUN, [Reach { hand: HAND, goal: Stage::At(Some(at(&on_gun))) }]);
                assert!(bones.iter().all(finite), "{bend} {off:?}");
                assert!(far(&stands(&bones, HAND), &goal) < 1.0e-5, "{bend} {off:?}");
            }
        }
    }

    #[test]
    fn a_hand_already_there_leaves_its_arm() {
        let mut bones = body(-0.8);
        let was = bones;
        place(&Body, &mut bones, GUN, [Reach { hand: HAND, goal: Stage::At(None) }]);
        assert_eq!(bones, was);
        let on_gun = Rigid::of(&stands(&was, HAND)).against(&Rigid::of(&stands(&was, GUN))).matrix();
        for goal in [
            Stage::At(Some(at(&on_gun))),
            Stage::Between { from: None, to: Some(at(&on_gun)), part: 0.3 },
            Stage::Between { from: Some(at(&on_gun)), to: None, part: 0.0 },
        ] {
            bones = was;
            place(&Body, &mut bones, GUN, [Reach { hand: HAND, goal }]);
            assert!(bones.iter().zip(&was).all(|(now, was)| far(now, was) < 1.0e-5), "{goal:?}");
        }
    }

    #[test]
    fn a_mark_tells_what_the_game_makes_of_it() {
        assert_eq!(Target::told(1), Some((Target::Own, Pace::Quick)));
        assert_eq!(Target::told(2), Some((Target::Led, Pace::Slow)));
        assert_eq!(Target::told(11), Some((Target::On(Grip::Lobby), Pace::Quick)));
        assert_eq!(Target::told(12), None);
        for number in 0..6 {
            assert_eq!(Target::of(number).map(Target::number), Some(number));
        }
        assert_eq!(Target::of(6), None);
    }
}
