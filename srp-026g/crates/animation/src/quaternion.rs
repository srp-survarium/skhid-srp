//! Turns (`vostok::math::quaternion`), and turns mixed by weight (`quaternion_mix`), in the executable's order of
//! operations. The sines and angles are rounded once from doubles (the plan's Differences: about one in a million has
//! another last bit than the x87's).

use engine_math::{Vec3, trig};

use crate::matrix::Matrix;
use crate::sqrt;

/// Turns nearer than this, by the cosine between them, are mixed in a straight line.
pub(crate) const NEAR_IN_A_LINE: f32 = 0.999_99;
/// A turn of less weight is left out of a mix.
pub(crate) const LEAST: f32 = 1.0e-5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quaternion {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}

/// The sine and the cosine of half an angle.
fn half_wave(angle: f32) -> (f32, f32) {
    let (sine, cosine) = trig::sine_cosine(angle * 0.5);
    (sine as f32, cosine as f32)
}

impl Quaternion {
    pub const IDENTITY: Self = Self { x: 0.0, y: 0.0, z: 0.0, w: 1.0 };

    /// The turn of the angles a clip keeps (0xED2E0).
    pub fn from_angles(angles: Vec3) -> Self {
        let ((sx, cx), (sy, cy), (sz, cz)) = (half_wave(angles.x), half_wave(angles.y), half_wave(angles.z));
        let (cs, cc, ss, sc) = (cy * sx, cx * cy, sy * sx, sy * cx);
        Self {
            x: -(cz * cs) - sz * sc,
            y: sz * cs - cz * sc,
            z: -(sz * cc) - cz * ss,
            w: sz * ss - cz * cc,
        }
    }

    /// A turn about an axis (0x74290).
    pub fn about(axis: Vec3, angle: f32) -> Self {
        let (sine, w) = half_wave(angle);
        Self { x: axis.x * sine, y: axis.y * sine, z: axis.z * sine, w }
    }

    /// The turn of a matrix that only turns and moves (its rows as [`Matrix::turned`] has them).
    pub fn of(&Matrix([i, j, k, _]): &Matrix) -> Self {
        // four times the square of each, less one: the largest is taken, and the others from what they are with it
        let squares = [i[0] - j[1] - k[2], j[1] - i[0] - k[2], k[2] - i[0] - j[1], i[0] + j[1] + k[2]];
        let largest = (1..4).fold(0, |best, at| if squares[at] > squares[best] { at } else { best });
        let twice = sqrt((squares[largest] + 1.0).max(0.0));
        let by = 0.5 / twice;
        let (xy, xz, yz) = (i[1] + j[0], i[2] + k[0], j[2] + k[1]);
        let (wx, wy, wz) = (k[1] - j[2], i[2] - k[0], j[0] - i[1]);
        let [x, y, z, w] = match largest {
            0 => [twice * 0.5, xy * by, xz * by, wx * by],
            1 => [xy * by, twice * 0.5, yz * by, wy * by],
            2 => [xz * by, yz * by, twice * 0.5, wz * by],
            _ => [wx * by, wy * by, wz * by, twice * 0.5],
        };
        Self { x, y, z, w }
    }

    /// `part` of this turn, the shorter way round (0x3B1D56). This turn and the same with its four signs changed go to one
    /// place by the two ways; their axes and angles (`get_axis_and_angle` 0x74300) are of one length and one quotient.
    fn part(self, part: f32) -> Self {
        let length = sqrt(self.x * self.x + self.y * self.y + self.z * self.z);
        if length > 1.0e-7 {
            let by = 1.0 / length;
            let axis = Vec3::new(self.x * by, self.y * by, self.z * by);
            let (half, other_half) = trig::arctangents(length, self.w);
            let (half, other_half) = (half as f32, other_half as f32);
            let (angle, other_angle) = (half + half, other_half + other_half);
            if other_angle.abs() > angle.abs() {
                Self::about(axis, angle * part)
            } else {
                Self::about(-axis, other_angle * part)
            }
        } else {
            // a turn of nothing is nought about z
            Self::about(Vec3::new(0.0, 0.0, 1.0), 0.0 * part)
        }
    }

    /// From this turn to another, `part` of the way round (0x404B30).
    pub fn towards(self, to: Self, part: f32) -> Self {
        let dot = to.y * self.y + to.z * self.z + to.w * self.w + to.x * self.x;
        let (cosine, side) = if 0.0 > dot { (-dot, -1.0) } else { (dot, 1.0) };
        let (from_part, to_part) = if NEAR_IN_A_LINE > cosine {
            let sine = |angle: f32| trig::sine(angle) as f32;
            let angle = trig::angle::acos(f64::from(cosine)) as f32;
            let by = 1.0 / sine(angle);
            let far = angle * part;
            (sine(angle - far) * by, sine(far) * by)
        } else {
            (1.0 - part, part)
        };
        let to_part = to_part * side;
        Self {
            x: self.x * from_part + to.x * to_part,
            y: self.y * from_part + to.y * to_part,
            z: self.z * from_part + to.z * to_part,
            w: self.w * from_part + to.w * to_part,
        }
    }

    /// The turn of a layer upon this one (0x3B2492).
    pub fn joined(self, layer: Self) -> Self {
        let (a, l) = (self, layer);
        Self {
            x: a.w * l.x + a.y * l.z + a.x * l.w - a.z * l.y,
            y: a.w * l.y - a.x * l.z + a.z * l.x + a.y * l.w,
            z: a.w * l.z + a.x * l.y - a.y * l.x + a.z * l.w,
            w: a.w * l.w - a.x * l.x - a.y * l.y - a.z * l.z,
        }
    }
}

/// Whether a layer's weights are shares of one whole, or how much of itself each clip lays on the layers below.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weights {
    Shares,
    Amounts,
}

/// Turns summed by weight, one after another (`mix_rotations` 0x3B1C10).
#[derive(Clone, Copy, Debug)]
pub enum Sum {
    Nothing,
    One(Quaternion, f32),
    Two(Quaternion, f32),
    /// From the third on nobody asks how much they weigh together but the next one's share.
    More(Quaternion, f32),
}

impl Sum {
    pub fn with(self, turn: Quaternion, weight: f32) -> Self {
        if LEAST > weight.abs() {
            return self;
        }
        let next = |mix: Quaternion, before: f32| {
            let all = before + weight;
            (mix.towards(turn, weight / all), all)
        };
        match self {
            Self::Nothing => Self::One(turn, weight),
            Self::One(mix, before) => {
                let (mix, all) = next(mix, before);
                Self::Two(mix, all)
            }
            Self::Two(mix, before) | Self::More(mix, before) => {
                let (mix, all) = next(mix, before);
                Self::More(mix, all)
            }
        }
    }

    /// The turn they make. One or two of a layer of amounts turn by their weight; three and more do not (the original's
    /// way, kept).
    pub fn turn(self, weights: Weights) -> Quaternion {
        match (self, weights) {
            (Self::Nothing, _) => Quaternion::IDENTITY,
            (Self::One(turn, amount) | Self::Two(turn, amount), Weights::Amounts) => turn.part(amount),
            (Self::One(turn, _) | Self::Two(turn, _), Weights::Shares) | (Self::More(turn, _), _) => turn,
        }
    }
}
