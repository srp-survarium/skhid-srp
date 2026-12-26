//! Where a camera is and how it is turned.

use ragdoll::math::Vec3;

/// A camera: its place, where it looks and which way is up in its picture (both unit vectors, at right angles).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub eye: Vec3,
    pub forward: Vec3,
    pub up: Vec3,
}

impl View {
    /// A camera at `eye` that looks along `forward` with the horizon level.
    pub fn level(eye: Vec3, forward: Vec3) -> View {
        View::new(eye, forward, Vec3::Y)
    }

    /// A camera at `eye` that looks along `forward`, its up as near to `up` as right angles allow.
    fn new(eye: Vec3, forward: Vec3, up: Vec3) -> View {
        let forward = forward.direction_or(Vec3::Z);
        let up = up.reject(forward).direction_or(forward.any_perpendicular());
        View { eye, forward, up }
    }

    /// The view of the game's transform of a camera: the rows right, up, forward and the place.
    pub fn from_matrix(m: &[f32; 16]) -> View {
        View::new(Vec3::new(m[12], m[13], m[14]), Vec3::new(m[8], m[9], m[10]), Vec3::new(m[4], m[5], m[6]))
    }

    pub fn matrix(&self) -> [f32; 16] {
        let (f, u) = (self.forward, self.up);
        let r = u.cross(f);
        [
            r.x, r.y, r.z, 0.0, //
            u.x, u.y, u.z, 0.0, //
            f.x, f.y, f.z, 0.0, //
            self.eye.x, self.eye.y, self.eye.z, 1.0,
        ]
    }

    /// The camera at `eye` turned `share` of the way from this one's turn to `to`'s.
    pub(crate) fn turned(&self, to: &View, share: f32, eye: Vec3) -> View {
        let forward = self.forward.lerp(to.forward, share).direction_or(to.forward);
        View::new(eye, forward, self.up.lerp(to.up, share))
    }

    pub(crate) fn is_finite(&self) -> bool {
        self.eye.is_finite() && self.forward.is_finite() && self.up.is_finite()
    }
}
