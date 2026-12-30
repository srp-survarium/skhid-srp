//! How a player's body goes along with their clips: so far in a step of the world, and in the air as their keys steer it.

use crate::posture::{Leap, Way};
use engine_math::{Vec3, trig};

/// Three directions, a row each: a player's right, up and ahead, as the world has them.
pub type Facing = [[f32; 3]; 3];

/// How a body that has turned by `yaw`, in radians, faces.
pub fn turned(yaw: f32) -> Facing {
    let (sine, cosine) = (trig::sine(yaw) as f32, trig::cosine(yaw) as f32);
    [[cosine, 0.0, sine], [0.0, 1.0, 0.0], [-sine, 0.0, cosine]]
}

/// Whoever stands or walks goes where their clip has them, but on the ground no further than `most`. Up and down it is
/// the clip alone that says.
pub fn on_the_ground(way: Vec3, most: f32) -> Vec3 {
    if most * most > way.z * way.z + way.x * way.x {
        return way;
    }
    let length = core::f32::math::sqrt(way.x * way.x + way.z * way.z);
    let along = if length == 0.0 { 0.0 } else { 1.0 / length };
    Vec3::new(way.x * along * most, way.y, way.z * along * most)
}

/// How a jump is steered by the keys, a second's worth. Ahead out of a sprint nobody gets any faster.
pub fn in_the_air(way: Way, leap: Leap, facing: &Facing, speed: f32) -> Vec3 {
    // Between two ways it is as fast as along one.
    let slant = 1.0 / core::f32::math::sqrt(2.0);
    let (right, ahead) = match way {
        Way::Nowhere => (0.0, 0.0),
        Way::Forward if leap.is_long() => (0.0, 0.0),
        Way::Forward => (0.0, 1.0),
        Way::ForwardRight => (slant, slant),
        Way::Right => (1.0, 0.0),
        Way::BackRight => (slant, -slant),
        Way::Back => (0.0, -1.0),
        Way::BackLeft => (-slant, -slant),
        Way::Left => (-1.0, 0.0),
        Way::ForwardLeft => (-slant, slant),
    };
    let ([to_right, _, to_ahead], right, ahead) = (facing, right * speed, ahead * speed);
    Vec3::from_array(core::array::from_fn(|axis| to_ahead[axis] * ahead + to_right[axis] * right))
}

/// How fast a body went along the ground on its way of `ms` milliseconds, m/s.
pub fn speed(way: Vec3, ms: u32) -> f32 {
    core::f32::math::sqrt(way.z * way.z + way.x * way.x) * 1000.0 / ms as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    const AHEAD: Facing = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

    #[test]
    fn a_step_is_as_long_as_its_clip_up_to_a_length() {
        let of = |x, y, z| on_the_ground(Vec3::new(x, y, z), 5.0).to_array();
        assert_eq!(of(3.0, 9.0, 0.0), [3.0, 9.0, 0.0]);
        assert_eq!(of(30.0, 9.0, 40.0), [3.0, 9.0, 4.0]);
        assert_eq!(on_the_ground(Vec3::ZERO, 0.0), Vec3::ZERO);
    }

    #[test]
    fn a_jump_is_steered_every_way_but_ahead_of_a_sprint() {
        let of = |way, leap| in_the_air(way, leap, &AHEAD, 2.0).to_array();
        assert_eq!(of(Way::Forward, Leap::Up), [0.0, 0.0, 2.0]);
        assert_eq!(of(Way::Forward, Leap::LongLeft), [0.0; 3]);
        assert_eq!(of(Way::Left, Leap::Long), [-2.0, 0.0, 0.0]);
        let [right, _, ahead] = of(Way::BackRight, Leap::Back);
        assert!(right == -ahead && (right * right * 2.0 - 4.0).abs() < 1.0e-5);
    }

    #[test]
    fn it_is_steered_as_one_faces() {
        let to_the_left = [[0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]];
        assert_eq!(in_the_air(Way::Forward, Leap::Up, &to_the_left, 2.0).to_array(), [-2.0, 0.0, 0.0]);
        assert_eq!(in_the_air(Way::Right, Leap::Up, &to_the_left, 2.0).to_array(), [0.0, 0.0, 2.0]);
    }

    #[test]
    fn a_turn_goes_round() {
        assert_eq!(turned(0.0), AHEAD);
        let [right, up, ahead] = turned(core::f32::consts::FRAC_PI_2);
        assert_eq!((right[2], up, ahead[0]), (1.0, [0.0, 1.0, 0.0], -1.0));
    }

    #[test]
    fn a_speed_is_along_the_ground() {
        assert_eq!(speed(Vec3::new(0.3, 7.0, 0.4), 50), 10.0);
    }
}
