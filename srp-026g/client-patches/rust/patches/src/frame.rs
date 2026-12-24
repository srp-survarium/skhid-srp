//! The game's space and the physics world's: Bullet's z is the game's, negated. A zero that comes out of the change is
//! never negative, as the game writes it (0x74470, 0x74620 and every query of bullet_physics_world).

#![forbid(unsafe_code)]

use physics::pair_detector::{Transform, Vec3};

/// The game's matrix of a place: a row for each axis, then the place, each with a fourth float.
pub type GameMatrix = [f32; 16];

/// A point or a direction, from either space into the other.
pub fn flip(at: Vec3) -> Vec3 {
    [plain(at[0]), plain(at[1]), plain(-at[2])]
}

/// A place in the game's space, in the physics world's.
pub fn to_physics(m: &GameMatrix) -> Transform {
    let axis = |r: usize| flip([m[4 * r], m[4 * r + 1], m[4 * r + 2]]);
    let [x, y, z] = [axis(0), axis(1), axis(2).map(|part| plain(-part))];
    Transform { basis: core::array::from_fn(|row| [x[row], y[row], z[row]]), origin: axis(3) }
}

/// A place in the physics world's space, in the game's.
pub fn to_game(place: &Transform) -> GameMatrix {
    let axis = |of: usize| flip(core::array::from_fn(|row| place.basis[row][of]));
    let [x, y, z] = [axis(0), axis(1), axis(2).map(|part| plain(-part))];
    let at = flip(place.origin);
    let mut m = [0.0; 16];
    for (row, [a, b, c]) in [x, y, z, at].into_iter().enumerate() {
        m[4 * row..4 * row + 3].copy_from_slice(&[a, b, c]);
    }
    m[15] = 1.0;
    m
}

/// A point of a thing that stands at `place`, both in the game's space, as the game's matrices are multiplied (0xEE700).
pub fn placed(place: &GameMatrix, [x, y, z]: Vec3) -> Vec3 {
    core::array::from_fn(|of| x * place[of] + y * place[4 + of] + z * place[8 + of] + place[12 + of])
}

fn plain(value: f32) -> f32 {
    if value == 0.0 { 0.0 } else { value }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zero_is_never_negative() {
        assert_eq!(flip([1.0, -0.0, 2.0]).map(f32::to_bits), [1.0f32, 0.0, -2.0].map(f32::to_bits));
        assert_eq!(flip([0.0; 3]).map(f32::to_bits), [0; 3]);
        assert!(flip([f32::NAN, 0.0, 0.0])[0].is_nan());
    }

    #[test]
    fn a_place_goes_there_and_back() {
        // turned a quarter about the height, 3 m along the game's z
        let m = [0.0, 0.0, -1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 2.0, 3.0, 1.0];
        let place = to_physics(&m);
        assert_eq!(place.origin, [1.0, 2.0, -3.0]);
        assert_eq!(place.basis, [[0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]]);
        assert_eq!(to_game(&place), m);
    }
}
