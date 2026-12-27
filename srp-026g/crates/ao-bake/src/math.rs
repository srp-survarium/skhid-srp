//! Points and placements in the map frame (left-handed, y up, metres; row vectors).

use std::ops::{Add, Mul, Sub};

use bytemuck::{Pod, Zeroable};

#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
#[repr(C)]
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

    /// Each part by the other's.
    pub fn times(self, other: Self) -> Self {
        Self::new(self.x * other.x, self.y * other.y, self.z * other.z)
    }

    pub fn min(self, other: Self) -> Self {
        Self::new(
            self.x.min(other.x),
            self.y.min(other.y),
            self.z.min(other.z),
        )
    }

    pub fn max(self, other: Self) -> Self {
        Self::new(
            self.x.max(other.x),
            self.y.max(other.y),
            self.z.max(other.z),
        )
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
        Self {
            rows,
            position,
            mirrors: scale.x * scale.y * scale.z < 0.0,
        }
    }

    pub fn apply(&self, local: Vec3) -> Vec3 {
        self.rows[0] * local.x + self.rows[1] * local.y + self.rows[2] * local.z + self.position
    }

    /// A local normal in the map frame, unit: by the inverse transpose of the rows, which for rows `r` is the
    /// cofactors `r1 × r2`, `r2 × r0`, `r0 × r1` over the determinant (its sign alone matters here).
    pub fn apply_normal(&self, local: Vec3) -> Vec3 {
        let [r0, r1, r2] = self.rows;
        let turned = r1.cross(r2) * local.x + r2.cross(r0) * local.y + r0.cross(r1) * local.z;
        let turned = if self.mirrors { turned * -1.0 } else { turned };
        let length = turned.dot(turned).sqrt();
        if length > 0.0 {
            turned * (1.0 / length)
        } else {
            turned
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turn_about_y_takes_z_to_x() {
        // Rx · Ry · Rz for row vectors: with only y turned, local +z goes to (-sin, 0, cos)... the row k.
        let placed = Placement::new(
            Vec3::new(10.0, 0.0, 0.0),
            Vec3::new(0.0, std::f32::consts::FRAC_PI_2, 0.0),
            Vec3::new(1.0, 1.0, 2.0),
        );
        let point = placed.apply(Vec3::new(0.0, 0.0, 1.0));
        assert!(
            (point.x - 8.0).abs() < 1e-5 && point.y.abs() < 1e-5 && point.z.abs() < 1e-5,
            "{point:?}"
        );
        assert!(!placed.mirrors);
        // The stretch along local z (to map -x) leans a normal away from it; a mirror keeps a normal on its axis.
        let normal = placed.apply_normal(Vec3::new(0.0, 1.0, 1.0));
        assert!(
            (normal.y - 2.0 / 5f32.sqrt()).abs() < 1e-5
                && (normal.x + 1.0 / 5f32.sqrt()).abs() < 1e-5,
            "{normal:?}"
        );
        let mirrored = Placement::new(Vec3::default(), Vec3::default(), Vec3::new(-1.0, 1.0, 1.0))
            .apply_normal(Vec3::new(1.0, 0.0, 0.0));
        assert!((mirrored.x + 1.0).abs() < 1e-6, "{mirrored:?}");
        assert!(
            Placement::new(Vec3::default(), Vec3::default(), Vec3::new(-1.0, 1.0, 1.0)).mirrors
        );
    }
}
