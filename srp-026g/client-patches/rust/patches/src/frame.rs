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

/// A thing's place that is `first` in something that is at `second` itself (multiply_affine 0xEE700).
pub fn then(first: &GameMatrix, second: &GameMatrix) -> GameMatrix {
    let [f00, f01, f02, _, f10, f11, f12, _, f20, f21, f22, _, f30, f31, f32, _] = *first;
    let [s00, s01, s02, _, s10, s11, s12, _, s20, s21, s22, _, s30, s31, s32, _] = *second;
    // A row of the first turned by the second: its three products summed from the left, as the loop over them did.
    let turned = |x: f32, y: f32, z: f32| [x * s00 + y * s10 + z * s20, x * s01 + y * s11 + z * s21, x * s02 + y * s12 + z * s22];
    let [[a, b, c], [d, e, f], [g, h, i], [x, y, z]] =
        [turned(f00, f01, f02), turned(f10, f11, f12), turned(f20, f21, f22), turned(f30, f31, f32)];
    [a, b, c, 0.0, d, e, f, 0.0, g, h, i, 0.0, x + s30, y + s31, z + s32, 1.0]
}

/// The same with the fourth float of each row as the game's product leaves it (0xEE700): it sums `second`'s fourth floats
/// too, each times a number of `first`'s row, and for the third row and the place takes the place's first number where
/// the row's own would be (0xEE919). Of places whose fourth floats are 0, 0, 0 and 1 these are zeros with a sign, and 1.
pub fn then_whole(first: &GameMatrix, second: &GameMatrix) -> GameMatrix {
    let (a, b) = (first, second);
    let mut out = then(a, b);
    let stray = a[12] * b[3];
    out[3] = a[0] * b[3] + a[1] * b[7] + a[2] * b[11];
    out[7] = a[4] * b[3] + a[5] * b[7] + a[6] * b[11];
    out[11] = a[9] * b[7] + a[10] * b[11] + stray;
    out[15] = a[13] * b[7] + a[14] * b[11] + b[15] + stray;
    out
}

/// Not turned, so far away.
pub fn moved([x, y, z]: Vec3) -> GameMatrix {
    [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, x, y, z, 1.0]
}

/// Turned about x, by an angle of this sine and cosine (0x1BE3A0).
pub fn turned_about_x([sine, cosine]: [f32; 2]) -> GameMatrix {
    [1.0, 0.0, 0.0, 0.0, 0.0, cosine, -sine, 0.0, 0.0, sine, cosine, 0.0, 0.0, 0.0, 0.0, 1.0]
}

/// And about y (0x15AE50).
pub fn turned_about_y([sine, cosine]: [f32; 2]) -> GameMatrix {
    [cosine, 0.0, sine, 0.0, 0.0, 1.0, 0.0, 0.0, -sine, 0.0, cosine, 0.0, 0.0, 0.0, 0.0, 1.0]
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
    fn a_product_has_the_fourth_floats_the_game_sums() {
        let mut first: GameMatrix = core::array::from_fn(|at| -1.0 - at as f32);
        let second = moved([5.0, 6.0, 7.0]);
        // Three negative numbers times nought are a nought below it; the third row has one that is the place's.
        let fourth = |m: &GameMatrix| [m[3], m[7], m[11], m[15]].map(f32::to_bits);
        assert_eq!(fourth(&then_whole(&first, &second)), [-0.0f32, -0.0, -0.0, 1.0].map(f32::to_bits));
        first[0] = 1.0;
        first[12] = 1.0;
        assert_eq!(fourth(&then_whole(&first, &second)), [0.0f32, -0.0, 0.0, 1.0].map(f32::to_bits));
        assert_eq!(then_whole(&first, &second)[..3], then(&first, &second)[..3]);
    }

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
