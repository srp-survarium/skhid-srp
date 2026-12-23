//! A point or a direction in space, in the order of operations the engine's own code has.

use core::ops::{Add, Mul, Neg, Sub};

/// Three floats: x, y (up) and z. Whose frame they are in is the holder's to say.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    /// Whether `other` is this point bit for bit (-0.0 is not 0.0).
    pub fn same_bits(&self, other: &Self) -> bool {
        let Vec3 { x, y, z } = self;
        x.to_bits() == other.x.to_bits() && y.to_bits() == other.y.to_bits() && z.to_bits() == other.z.to_bits()
    }
}

impl Vec3 {
    pub const ZERO: Self = Self::new(0.0, 0.0, 0.0);
    pub const ONE: Self = Self::new(1.0, 1.0, 1.0);
    pub const Y: Self = Self::new(0.0, 1.0, 0.0);

    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    pub const fn from_array([x, y, z]: [f32; 3]) -> Self {
        Self { x, y, z }
    }

    pub const fn to_array(self) -> [f32; 3] {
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

    pub fn length(self) -> f32 {
        core::f32::math::sqrt(self.dot(self))
    }

    /// The distance on the ground plane (x, z).
    ///
    /// The same value as `(self.x - other.x).hypot(self.z - other.z)` on glibc 2.35 and later, whose `hypotf` is
    /// this formula (the squares of two floats are exact in a double, the sum and the root are one rounding each,
    /// the result one more); done here so the search's heuristic (a call for every floor it pushes) is not a call
    /// into the libm, and so the result is the same whichever libm the build runs on.
    pub fn distance_xz(self, other: Self) -> f32 {
        let dx = f64::from(self.x - other.x);
        let dz = f64::from(self.z - other.z);
        core::f64::math::sqrt(dx * dx + dz * dz) as f32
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

    /// Component by axis: 0 x, 1 y, 2 z.
    pub fn axis(self, axis: usize) -> f32 {
        match axis {
            0 => self.x,
            1 => self.y,
            _ => self.z,
        }
    }

    /// Per-component product.
    pub fn scaled(self, scale: Self) -> Self {
        Self::new(self.x * scale.x, self.y * scale.y, self.z * scale.z)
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
    fn mul(self, k: f32) -> Self {
        Self::new(self.x * k, self.y * k, self.z * k)
    }
}

impl Neg for Vec3 {
    type Output = Self;
    fn neg(self) -> Self {
        Self::new(-self.x, -self.y, -self.z)
    }
}
