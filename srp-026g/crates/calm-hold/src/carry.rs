//! A gun carried out of its man's way: turned about his right hand's place, first about the upright and then about the
//! line across him, and moved. The hands on it go with it ([`crate::arm::Arm::carried`]).

use ragdoll::math::sin_cos;
use weapon_modules::Affine;

/// How one gun is carried, in the model's space: a man faces +z, y is up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Carry {
    /// Degrees about the upright: a plus takes what points ahead towards +x.
    pub turn: f32,
    /// Degrees about x, after that: a plus takes what points ahead down.
    pub dip: f32,
    /// Metres along x, y and z.
    pub shift: [f32; 3],
}

impl Carry {
    /// Held where the clip has it.
    pub const NONE: Carry = Carry { turn: 0.0, dip: 0.0, shift: [0.0; 3] };

    /// The motion at `share` of the way, 0 to 1, about the right hand's place `pivot`: none where it moves nothing,
    /// so that nothing is written and the pose stays to the bit as it was.
    pub fn motion(self, pivot: [f32; 3], share: f32) -> Option<Affine> {
        if share <= 0.0 || self == Carry::NONE {
            return None;
        }
        let (sin, cos) = sin_cos(share * self.turn.to_radians());
        let turn = Affine { x: [cos, 0.0, -sin], y: [0.0, 1.0, 0.0], z: [sin, 0.0, cos], t: [0.0; 3] };
        let (sin, cos) = sin_cos(share * self.dip.to_radians());
        let dip = Affine { x: [1.0, 0.0, 0.0], y: [0.0, cos, sin], z: [0.0, -sin, cos], t: [0.0; 3] };
        let [x, y, z] = pivot;
        let [right, up, ahead] = self.shift.map(|way| share * way);
        Some(Affine::translation(-x, -y, -z).then(&turn).then(&dip).then(&Affine::translation(x + right, y + up, z + ahead)))
    }
}

/// A bone's place in the space of the bone before it, which is at `base`, after the motion `by` of the space that
/// `base` is told in. None where `base` cannot be undone.
pub fn moved(local: &Affine, base: &Affine, by: &Affine) -> Option<Affine> {
    Some(local.then(base).then(by).then(&base.inverse()?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arm::Arm;

    fn near(got: Affine, want: Affine) {
        let (got, want) = (got.floats(), want.floats());
        assert!(got.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-4), "{got:?} is not {want:?}");
    }

    /// An arm of 0.3 and 0.25 m, bent at a right angle, whose upper arm hangs on a bone turned and moved.
    fn arm() -> (Arm, Affine) {
        let quarter = Affine { x: [0.0, 1.0, 0.0], y: [-1.0, 0.0, 0.0], ..Affine::IDENTITY };
        let arm = Arm {
            upper: Affine::translation(0.2, 0.0, 0.1),
            fore: Affine { t: [0.3, 0.0, 0.0], ..quarter },
            hand: Affine::translation(0.25, 0.0, 0.0),
        };
        let base = Affine { x: [0.0, 0.0, -1.0], z: [1.0, 0.0, 0.0], t: [0.0, 1.4, 0.0], ..Affine::IDENTITY };
        (arm, base)
    }

    #[test]
    fn a_gun_without_a_carry_is_not_written() {
        assert_eq!(Carry::NONE.motion([0.1, 1.0, 0.2], 1.0), None);
        assert_eq!(Carry { turn: 20.0, ..Carry::NONE }.motion([0.1, 1.0, 0.2], 0.0), None);
    }

    #[test]
    fn it_turns_about_the_right_hand_and_takes_the_muzzle_towards_x() {
        let by = Carry { turn: 20.0, ..Carry::NONE }.motion([0.1, 1.0, 0.2], 1.0).unwrap();
        let at = |x, y, z| Affine::translation(x, y, z).then(&by).t;
        assert!(at(0.1, 1.0, 0.2).iter().zip([0.1, 1.0, 0.2]).all(|(a, b)| (a - b).abs() < 1e-6));
        assert!(at(0.1, 1.0, 1.2)[0] > 0.4);
        let down = Carry { dip: 30.0, ..Carry::NONE }.motion([0.1, 1.0, 0.2], 1.0).unwrap();
        assert!((Affine::translation(0.1, 1.0, 1.2).then(&down).t[1] - 0.5).abs() < 1e-5);
    }

    #[test]
    fn the_hand_goes_with_the_gun_and_the_arm_keeps_its_bones() {
        let (arm, base) = arm();
        let shoulder = arm.upper.then(&base).t;
        for (turn, shift) in [(20.0, [0.0; 3]), (-30.0, [0.03, -0.02, 0.05]), (0.0, [0.0, 0.0, -0.04])] {
            let by = Carry { turn, dip: turn / 2.0, shift }.motion(arm.hand_in(&base).t, 1.0).unwrap();
            let carried = arm.carried(&base, &by).unwrap();
            near(carried.hand_in(&base), arm.hand_in(&base).then(&by));
            let still = carried.upper.then(&base).t.into_iter().zip(shoulder).chain(carried.fore.t.into_iter().zip(arm.fore.t));
            assert!(still.into_iter().all(|(now, was)| (now - was).abs() < 1e-5), "{turn}");
            assert!(carried.hand.t.iter().zip(arm.hand.t).all(|(a, b)| (a - b).abs() < 1e-5), "{turn}");
        }
    }

    #[test]
    fn a_hand_out_of_reach_stops_on_the_way_there() {
        let (arm, base) = arm();
        let far = arm.carried(&base, &Affine::translation(0.0, 0.0, 2.0)).unwrap();
        let [shoulder, hand] = [far.upper.then(&base).t, far.hand_in(&base).t];
        let long: f32 = shoulder.iter().zip(hand).map(|(a, b)| (a - b) * (a - b)).sum();
        assert!(long > 0.54 * 0.54 && long <= 0.55 * 0.55, "{long}");
    }

    #[test]
    fn a_bone_moves_by_the_motion_of_the_space_above_its_own() {
        let (arm, base) = arm();
        let by = Carry { turn: 15.0, shift: [0.02, 0.0, 0.0], ..Carry::NONE }.motion([0.0, 1.0, 0.0], 0.5).unwrap();
        let now = moved(&arm.upper, &base, &by).unwrap();
        near(now.then(&base), arm.upper.then(&base).then(&by));
    }
}
