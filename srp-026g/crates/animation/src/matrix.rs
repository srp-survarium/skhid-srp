//! The engine's `float4x4`: rows of a row vector's matrix, the fourth its place, in the executable's order of operations.

use engine_math::Vec3;
use engine_math::trig::sine_cosine;

use crate::lanes::Lanes;
use crate::quaternion::Quaternion;
use crate::sqrt;

#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(transparent)]
pub struct Matrix(pub [[f32; 4]; 4]);

impl Matrix {
    pub const IDENTITY: Self = Self::at(Vec3::ZERO);

    /// Only a place (`create_translation` 0x573C0).
    pub const fn at(place: Vec3) -> Self {
        Self([[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [place.x, place.y, place.z, 1.0]])
    }

    /// Only a turn (0x3B25BA).
    pub fn turned(turn: Quaternion) -> Self {
        let Quaternion { x, y, z, w } = turn;
        let (xx, yy, zz) = (x * x, y * y, z * z);
        let (xy, xz, yz) = (y * x, z * x, z * y);
        let (wx, wy, wz) = (w * x, w * y, w * z);
        Self([
            [1.0 - (zz + yy) * 2.0, (xy - wz) * 2.0, (wy + xz) * 2.0, 0.0],
            [(wz + xy) * 2.0, 1.0 - (zz + xx) * 2.0, (yz - wx) * 2.0, 0.0],
            [(xz - wy) * 2.0, (wx + yz) * 2.0, 1.0 - (yy + xx) * 2.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ])
    }

    /// Turned about x, y and z by angles in radians (`create_rotation` 0x725E0). One product has the third cosine before
    /// it is rounded, as the executable's.
    pub fn angled(angles: Vec3) -> Self {
        let [(sx, cx), (sy, cy), (sz, wide)] = [angles.x, angles.y, angles.z].map(sine_cosine);
        let [sx, cx, sy, cy, sz, cz] = [sx, cx, sy, cy, sz, wide].map(|wave| wave as f32);
        Self([
            [(f64::from(cy) * wide) as f32, -(cy * sz), sy, 0.0],
            [sz * cx + sy * (cz * sx), cz * cx - sy * sz * sx, -(cy * sx), 0.0],
            [sz * sx - sy * cz * cx, sy * sz * cx + cz * sx, cx * cy, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ])
    }

    /// This and then `next` (`multiply_affine` 0xEE700). The last column is nought but its one, and is still summed: the
    /// sign of a nought is the executable's too, which takes the third row's from the fourth row's x.
    #[optimize(speed)]
    pub fn then(&self, next: &Self) -> Self {
        let (a, b) = (&self.0, &next.0);
        let [first, second, third, place] = b.map(Lanes::from_array);
        let turned = |row: &[f32; 4]| Lanes::splat(row[0]) * first + Lanes::splat(row[1]) * second + Lanes::splat(row[2]) * third;
        let mut rows = [turned(&a[0]), turned(&a[1]), turned(&a[2]), turned(&a[3]) + place].map(Lanes::to_array);
        let odd = a[3][0] * b[0][3];
        rows[2][3] = a[2][1] * b[1][3] + a[2][2] * b[2][3] + odd;
        rows[3][3] = a[3][1] * b[1][3] + a[3][2] * b[2][3] + b[3][3] + odd;
        Self(rows)
    }

    /// The same turn, its rows as long as `scale` says (`set_scale` 0x727B0).
    pub fn scaled(&self, scale: Vec3) -> Self {
        let Self([mut first, mut second, mut third, place]) = *self;
        let stretch = |row: &mut [f32; 4], squared: f32, to: f32| {
            let by = to / sqrt(squared);
            for value in &mut row[..3] {
                *value *= by;
            }
        };
        let [x, y, z, _] = first;
        stretch(&mut first, x * x + y * y + z * z, scale.x);
        let [x, y, z, _] = second;
        stretch(&mut second, x * x + y * y + z * z, scale.y);
        let [x, y, z, _] = third;
        stretch(&mut third, y * y + z * z + x * x, scale.z);
        Self([first, second, third, place])
    }
}
