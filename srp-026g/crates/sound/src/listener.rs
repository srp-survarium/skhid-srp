//! Who hears a scene.

use engine_math::Vec3;

/// Where they are, and how their head is turned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Listener {
    pub at: Vec3,
    left: Vec3,
    top: Vec3,
    front: Vec3,
}

/// A way to go as their head has it: x to the left, y up, z ahead. As long as 1, or 0 for what is where they are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bearing(Vec3);

impl Listener {
    /// `front` and `top` of any length, but not along one line.
    pub fn new(at: Vec3, front: Vec3, top: Vec3) -> Self {
        let (front, top) = (unit(front), unit(top));
        Self { at, left: unit(front.cross(top)), top, front }
    }

    /// Which way `along` is.
    pub fn bearing(&self, along: Vec3) -> Bearing {
        Bearing(unit(Vec3::new(along.dot(self.left), along.dot(self.top), along.dot(self.front))))
    }
}

impl Bearing {
    pub fn left(self) -> f32 {
        self.0.x
    }

    pub fn ahead(self) -> f32 {
        self.0.z
    }

    pub fn back(self) -> Self {
        Self(-self.0)
    }

    /// The cosine of the angle between two.
    pub fn cosine(self, other: Self) -> f32 {
        self.0.dot(other.0)
    }
}

fn unit(v: Vec3) -> Vec3 {
    let length = v.length();
    if length > 0.0 { v * (1.0 / length) } else { Vec3::ZERO }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bearing_is_as_the_head_is_turned() {
        let north = Listener::new(Vec3::ZERO, Vec3::new(0.0, 0.0, 2.0), Vec3::Y);
        assert_eq!((north.bearing(Vec3::new(0.0, 0.0, 9.0)).ahead(), north.bearing(Vec3::new(-3.0, 0.0, 0.0)).left()), (1.0, 1.0));
        let east = Listener::new(Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), Vec3::Y);
        assert_eq!(east.bearing(Vec3::new(0.0, 0.0, 9.0)).left(), 1.0);
        assert_eq!(east.bearing(Vec3::ZERO), Bearing(Vec3::ZERO));
    }
}
