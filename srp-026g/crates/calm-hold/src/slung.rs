//! A rifle slung on a man's back lies on his clothes. The clips carry one place for it, the one for light clothes,
//! so on a thicker torso piece it is moved straight out of his back and on a thinner one in, as far as the piece needs ([`torso`]).
//!
//! All of it is read from the pose that is drawn, so it needs no mark of any clip and no time: how much the gun is
//! moved grows as it comes to the slung place and shrinks as it leaves, and a right hand that holds it goes with it,
//! the arm bent at the elbow and turned at the shoulder ([`arm`]). Poses are in the model's space.

mod arm;
mod torso;
#[cfg(test)]
mod tests;

use ragdoll::math::{Pose, Vec3};

pub use arm::{Arm, take_arm_along};
pub use torso::{Depth, depth_of, id_at_end};

/// Where the clips have the slung rifle: the place of the bone `Weapon` in the space of the bone `Chest`, m.
pub const PLACE: Vec3 = Vec3::new(-0.2029, -0.0303, 0.1882);
/// Straight out of his back, in the same space: a direction of length 1.
pub const OUT: Vec3 = Vec3::new(-0.2914, -0.9566, -0.0061);
/// So near its place the gun is moved all the way; so far from it, not at all. Between them it is on its way.
const NEAR_M: f32 = 0.08;
const FAR_M: f32 = 0.30;
/// The right hand has the gun while its bone is so near the bone `Weapon`, and not at all from the second distance on.
const HOLDS_M: f32 = 0.14;
const LET_GO_M: f32 = 0.24;

/// How far the gun and the right hand of a man in bulky armour are moved in this picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shift {
    pub gun: Vec3,
    /// Part of the gun's: all of it while the hand has the gun.
    pub hand: Vec3,
}

/// The shift in a pose with these places of the chest, the gun and the right hand, for a man whose torso piece needs
/// `depth` m (below 0: in toward the back). None where nothing is moved.
pub fn shift(chest: Pose, weapon: Pose, hand: Vec3, depth: f32) -> Option<Shift> {
    let away = (chest.inverse().then(weapon).position - PLACE).length();
    let slung = closeness(away, NEAR_M, FAR_M);
    if slung <= 0.0 || depth == 0.0 {
        return None;
    }
    let gun = chest.rotation.rotate(OUT * (depth * slung));
    let held = closeness((hand - weapon.position).length(), HOLDS_M, LET_GO_M);
    Some(Shift { gun, hand: gun * held })
}

/// 1 up to `near`, 0 from `far` on, and between them a way with no jump and no corner.
fn closeness(distance: f32, near: f32, far: f32) -> f32 {
    let t = ragdoll::math::clamp((far - distance) / (far - near), 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
