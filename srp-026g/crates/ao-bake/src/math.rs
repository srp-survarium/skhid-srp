//! Points and placements in the map frame (left-handed, y up, metres; row vectors).

use std::ops::{Add, Mul, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    pub const fn from_array([x, y, z]: [f32; 3]) -> Self {
        Self { x, y, z }
    }

    pub const fn array(self) -> [f32; 3] {
        [self.x, self.y, self.z]
    }

    pub fn dot(self, other: Self) -> f32 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    pub fn cross(self, other: Self) -> Self {
        Self::new(
            self.y * other.z - self.z * other.y,
            self.z * other.x - self.x * other.z,
            self.x * other.y - self.y * other.x,
        )
    }

    pub fn min(self, other: Self) -> Self {
        Self::new(self.x.min(other.x), self.y.min(other.y), self.z.min(other.z))
    }

    pub fn max(self, other: Self) -> Self {
        Self::new(self.x.max(other.x), self.y.max(other.y), self.z.max(other.z))
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }
}

impl Add for Vec3 {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y, self.z + other.z)
    }
}

impl Sub for Vec3 {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        Self::new(self.x - other.x, self.y - other.y, self.z - other.z)
    }
}

impl Mul<f32> for Vec3 {
    type Output = Self;
    fn mul(self, scale: f32) -> Self {
        Self::new(self.x * scale, self.y * scale, self.z * scale)
    }
}

/// A render visual's placement: `world = (local * scale) * R + position`, with the engine's
/// `math::create_rotation(angles)` = Rx · Ry · Rz for row vectors (the same the collision is placed by,
/// `mapdata::math::Rotation::from_angles`, checked there against the game's own world).
#[derive(Clone, Copy, Debug)]
pub struct Placement {
    rows: [Vec3; 3],
    position: Vec3,
    /// Whether it mirrors (an odd number of negative scales): its triangles' winding turns.
    pub mirrors: bool,
}

impl Placement {
    pub fn new(position: Vec3, angles: Vec3, scale: Vec3) -> Self {
        let (xs, xc) = angles.x.sin_cos();
        let (ys, yc) = angles.y.sin_cos();
        let (zs, zc) = angles.z.sin_cos();
        let rows = [
            Vec3::new(yc * zc, -yc * zs, ys) * scale.x,
            Vec3::new(ys * xs * zc + xc * zs, -xs * ys * zs + xc * zc, -xs * yc) * scale.y,
            Vec3::new(-xc * ys * zc + xs * zs, xc * ys * zs + xs * zc, xc * yc) * scale.z,
        ];
        Self { rows, position, mirrors: scale.x * scale.y * scale.z < 0.0 }
    }

    pub fn apply(&self, local: Vec3) -> Vec3 {
        self.rows[0] * local.x + self.rows[1] * local.y + self.rows[2] * local.z + self.position
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turn_about_y_takes_z_to_x() {
        // Rx · Ry · Rz for row vectors: with only y turned, local +z goes to (-sin, 0, cos)... the row k.
        let placed = Placement::new(Vec3::new(10.0, 0.0, 0.0), Vec3::new(0.0, std::f32::consts::FRAC_PI_2, 0.0), Vec3::new(1.0, 1.0, 2.0));
        let point = placed.apply(Vec3::new(0.0, 0.0, 1.0));
        assert!((point.x - 8.0).abs() < 1e-5 && point.y.abs() < 1e-5 && point.z.abs() < 1e-5, "{point:?}");
        assert!(!placed.mirrors);
        assert!(Placement::new(Vec3::default(), Vec3::default(), Vec3::new(-1.0, 1.0, 1.0)).mirrors);
    }
}
