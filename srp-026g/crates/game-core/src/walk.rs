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
    // The original's sums and products, in its order: the way along the ground is made one long, by its length's inverse,
    // then `most` long, and what that has of up and down, which is nothing, is added to the clip's.
    let along = ahead(way.x, way.z);
    Vec3::new(along.x * most, along.y * most + way.y, along.z * most)
}

/// The way (x, 0, z) made one long, as the engine does it: nothing of one that has no length, or next to none beside the
/// larger of the two.
fn ahead(x: f32, z: f32) -> Vec3 {
    let length = core::f32::math::sqrt(x * x + z * z);
    let larger = if x.abs() > z.abs() { x.abs() } else { z.abs() };
    let none = if length > larger { false } else { larger == 0.0 || 1.0e-7 > length / larger };
    if none {
        return Vec3::ZERO;
    }
    let inverse = 1.0 / length;
    Vec3::new(inverse * x, inverse * 0.0, inverse * z)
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
        // A fiftieth is no float: its thirty times five are a bit less than three.
        assert_eq!(of(30.0, 9.0, 40.0), [2.999_999_8, 9.0, 3.999_999_8]);
        // Up and down, a zero loses its sign by the sum.
        assert!(of(30.0, -0.0, 40.0)[1].is_sign_positive() && of(3.0, -0.0, 0.0)[1].is_sign_negative());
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
