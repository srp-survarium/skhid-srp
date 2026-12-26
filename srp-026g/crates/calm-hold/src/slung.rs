//! A rifle slung on a man's back lies on his clothes. The clips carry one place for it, the one for light clothes,
//! so on a thicker torso piece or over a back pack it is moved straight out of his back, and on a thinner torso in, as
//! far as what he wears needs ([`torso`]). A back bent forward, as in kneeling over something, has its own need.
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
pub use torso::{Depth, Need, back_depth_of, depth_of, id_at_end};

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
/// His back is straight while his hips are no more than the first distance inward of his chest (along [`OUT`]), and
/// bent from the second on. Standing, crouching and running have them 7 cm in, kneeling over a body 14 to 21 cm.
/// `scripts/slung-depth/measure.py` measures by the same two numbers.
const STRAIGHT_M: f32 = 0.09;
const BENT_M: f32 = 0.18;

/// Who is drawn, as far as his slung rifle is concerned.
#[derive(Clone, Copy, Debug)]
pub struct Drawn {
    /// The match is a mission.
    pub mission: bool,
    pub alive: bool,
    /// His tree has a clip of the mission's motions, one on its way out too. The game's own clips bring a gun past the
    /// slung place as well (a gun put away or taken out, a reload, a pistol's sprint), and those stay.
    pub motion: bool,
    /// The picture is drawn out of his own eyes: the arms and the gun are what the one who plays him holds.
    pub own_eyes: bool,
}

impl Drawn {
    /// A living man of a mission at one of its motions, seen from outside, whether the server moves him or a player does.
    pub fn is_laid(self) -> bool {
        self.mission && self.alive && self.motion && !self.own_eyes
    }
}

/// How far the gun and the right hand are moved in this picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shift {
    pub gun: Vec3,
    /// Part of the gun's: all of it while the hand has the gun.
    pub hand: Vec3,
}

/// How bent the back is, 0 to 1, in a pose with these places of the chest and the hips.
pub fn bend(chest: Pose, hips: Vec3) -> f32 {
    let inward = -chest.inverse().then(Pose::new(chest.rotation, hips)).position.dot(OUT);
    1.0 - closeness(inward, STRAIGHT_M, BENT_M)
}

/// The shift in a pose with these places of the chest, the hips, the gun and the right hand, for a man whose clothes
/// need `need`. None where nothing is moved.
pub fn shift(chest: Pose, hips: Vec3, weapon: Pose, hand: Vec3, need: Need) -> Option<Shift> {
    let depth = need.metres(bend(chest, hips));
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
