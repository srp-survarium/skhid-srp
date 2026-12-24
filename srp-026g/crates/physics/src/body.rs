//! What makes a body harder or easier to move and to turn, and a push on it: Bullet 2.79's `btRigidBody`, in the order of
//! operations of 0.26g.

use crate::bounds::AXES;
use crate::motion::Motion;
use crate::pair_detector::Vec3;

/// One over what it weighs; nothing moves what weighs nothing (`setMassProps` 0x8C170).
pub fn inverse_mass(mass: f32) -> f32 {
    if mass == 0.0 { 0.0 } else { 1.0 / mass }
}

/// One over a body's moment of inertia about the world's axes, by the turn it stands at and what it is about its own
/// (`updateInertiaTensor` 0x8C2E0).
pub fn inverse_inertia_there(basis: &[[f32; 3]; 3], own: Vec3) -> [[f32; 3]; 3] {
    AXES.map(|row| {
        let weighed = AXES.map(|k| basis[row][k] * own[k]);
        AXES.map(|column| {
            let [x, y, z] = AXES.map(|k| weighed[k] * basis[column][k]);
            // ORDER: as the original's compiler left it
            if row == 0 && column != 1 { (x + z) + y } else { (y + z) + x }
        })
    })
}

/// How a body moves once it was pushed at a place `lever` from its middle (`applyImpulse` 0xC0560). Its factors are left
/// out: 1 for every body the game makes.
pub fn pushed(motion: &Motion, inverse_mass: f32, inverse_inertia: &[[f32; 3]; 3], push: Vec3, lever: Vec3) -> Motion {
    if inverse_mass == 0.0 {
        return *motion;
    }
    let ([px, py, pz], [lx, ly, lz]) = (push, lever);
    let torque = [ly * pz - lz * py, lz * px - lx * pz, lx * py - ly * px];
    let spin = inverse_inertia.map(|row| (row[1] * torque[1] + row[2] * torque[2]) + row[0] * torque[0]);
    Motion {
        linear: AXES.map(|k| motion.linear[k] + inverse_mass * push[k]),
        angular: AXES.map(|k| motion.angular[k] + spin[k]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turned_body_is_as_hard_to_turn_about_its_own_axes() {
        let turned = inverse_inertia_there(&[[0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]], [1.0, 2.0, 3.0]);
        assert_eq!(turned, [[3.0, 0.0, 0.0], [0.0, 2.0, 0.0], [0.0, 0.0, 1.0]]);
    }

    #[test]
    fn a_push_off_the_middle_turns_too() {
        let still = Motion { linear: [0.0; 3], angular: [0.0; 3] };
        let easy = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let after = pushed(&still, 0.5, &easy, [2.0, 0.0, 0.0], [0.0, 0.0, 0.0]);
        assert_eq!((after.linear, after.angular), ([1.0, 0.0, 0.0], [0.0; 3]));
        let after = pushed(&still, 0.5, &easy, [2.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        assert_eq!((after.linear, after.angular), ([1.0, 0.0, 0.0], [0.0, 0.0, -2.0]));
        assert_eq!(pushed(&after, 0.0, &easy, [2.0, 0.0, 0.0], [0.0, 1.0, 0.0]).linear, after.linear);
    }
}
