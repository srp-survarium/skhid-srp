//! A query's planes, and the test of a box against one.

use core::simd::f32x4;

/// A box as a query tests it: its least x, y and z, then its greatest.
pub type Corners = [f32; 6];

/// Which end of a box on one axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Min,
    Max,
}

/// A row of a box's floats: an end of it on an axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum Row {
    MinX,
    MinY,
    MinZ,
    MaxX,
    MaxY,
    MaxZ,
}

impl Row {
    fn of(axis: usize, side: Side) -> Row {
        match (axis, side) {
            (0, Side::Min) => Row::MinX,
            (1, Side::Min) => Row::MinY,
            (_, Side::Min) => Row::MinZ,
            (0, Side::Max) => Row::MaxX,
            (1, Side::Max) => Row::MaxY,
            (_, Side::Max) => Row::MaxZ,
        }
    }
}

/// The planes a query has.
pub const PLANES: usize = 6;

/// A plane `normal . p + d = 0`. A point is outside where that sum is below 0.
///
/// A box is outside the plane when its corner farthest along the normal is:
/// the corner of its greatest coordinate on each axis where the normal points
/// up that axis, of its least where it points down. Every [`Plane`] names
/// that corner, so a box inside another never has it farther out, and one
/// test of a box around many decides for all of them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plane {
    normal: [f32; 3],
    d: f32,
    /// The rows of a box's floats that make the corner farthest along the normal.
    far: [Row; 3],
    /// And the corner farthest against it.
    near: [Row; 3],
}

impl Plane {
    /// The plane with the far corner the caller names (the game stores one
    /// with each of its planes); None when that corner is not the one
    /// farthest along the normal. On an axis the normal does not lean along
    /// (0, or not a number) either side is that corner.
    pub fn with_far(normal: [f32; 3], d: f32, far: [Side; 3]) -> Option<Plane> {
        let fits = |axis: usize| match far[axis] {
            Side::Min => normal[axis].partial_cmp(&0.0) != Some(core::cmp::Ordering::Greater),
            Side::Max => normal[axis].partial_cmp(&0.0) != Some(core::cmp::Ordering::Less),
        };
        if !(fits(0) && fits(1) && fits(2)) {
            return None;
        }
        let other = |side: Side| if side == Side::Max { Side::Min } else { Side::Max };
        Some(Plane {
            normal,
            d,
            far: [Row::of(0, far[0]), Row::of(1, far[1]), Row::of(2, far[2])],
            near: [Row::of(0, other(far[0])), Row::of(1, other(far[1])), Row::of(2, other(far[2]))],
        })
    }

    /// The plane, its far corner taken from the normal's signs.
    pub fn facing(normal: [f32; 3], d: f32) -> Plane {
        let side = |axis: usize| if normal[axis] > 0.0 { Side::Max } else { Side::Min };
        Plane::with_far(normal, d, [side(0), side(1), side(2)]).expect("the corner the signs name is the far one")
    }

    /// The rows of boxes' floats their far corners are made of.
    #[inline(always)]
    pub(crate) fn far_rows(&self) -> [Row; 3] {
        self.far
    }

    /// And their near corners.
    #[inline(always)]
    pub(crate) fn near_rows(&self) -> [Row; 3] {
        self.near
    }

    /// The sum for four points at once: each lane is [`Plane::sum`] of its
    /// point, the same operations in the same order, so it rounds the same.
    #[inline(always)]
    pub(crate) fn sums(&self, x: f32x4, y: f32x4, z: f32x4) -> f32x4 {
        let [nx, ny, nz] = self.normal.map(f32x4::splat);
        ((nx * x + nz * z) + ny * y) + f32x4::splat(self.d)
    }

    /// The sum for a point, in the game's order (aabb_plane::test):
    /// ((nx x + nz z) + ny y) + d.
    #[inline(always)]
    pub(crate) fn sum(&self, x: f32, y: f32, z: f32) -> f32 {
        ((self.normal[0] * x + self.normal[2] * z) + self.normal[1] * y) + self.d
    }

    /// How far inside the plane the box's far corner is (below 0: the box is outside).
    pub fn far_distance(&self, corners: &Corners) -> f32 {
        let [x, y, z] = self.far.map(|row| corners[row as usize]);
        self.sum(x, y, z)
    }

    /// How far inside the plane the box's near corner is (0 or more: all of the box is inside).
    pub fn near_distance(&self, corners: &Corners) -> f32 {
        let [x, y, z] = self.near.map(|row| corners[row as usize]);
        self.sum(x, y, z)
    }
}

/// The six planes of a query. A box is found when none has it outside.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frustum {
    pub(crate) planes: [Plane; PLANES],
}

impl Frustum {
    pub fn new(planes: [Plane; PLANES]) -> Frustum {
        Frustum { planes }
    }

    pub fn planes(&self) -> &[Plane; PLANES] {
        &self.planes
    }

    /// Whether the box is found: the one definition every faster path of the
    /// index must agree with.
    pub fn takes(&self, corners: &Corners) -> bool {
        // not `>= 0.0`: a sum that is not a number is not outside
        self.planes.iter().all(|plane| plane.far_distance(corners).partial_cmp(&0.0) != Some(core::cmp::Ordering::Less))
    }

    /// How far inside the box is by the plane that decides it (below 0: outside).
    pub fn margin(&self, corners: &Corners) -> f32 {
        self.planes.iter().map(|plane| plane.far_distance(corners)).fold(f32::INFINITY, f32::min)
    }
}
