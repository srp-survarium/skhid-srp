//! Conservative axis-aligned bounds for clipped mask writes (one pixel)
//! and damage comparisons (a square tile). All ends are exclusive.
#![forbid(unsafe_code)]

use tiny_skia as sk;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Bounds<const STEP: usize> {
    pub left: usize,
    pub top: usize,
    pub right: usize,
    pub bottom: usize,
}

impl<const STEP: usize> Bounds<STEP> {
    pub fn screen((w, h): (u32, u32)) -> Self {
        Self {
            right: (w as usize).div_ceil(STEP),
            bottom: (h as usize).div_ceil(STEP),
            ..Self::default()
        }
    }

    pub fn empty(self) -> bool {
        self.left >= self.right || self.top >= self.bottom
    }

    pub fn union(self, other: Self) -> Self {
        if self.empty() {
            return other;
        }
        if other.empty() {
            return self;
        }
        Self {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }

    pub fn within(self, clip: Self) -> Self {
        Self {
            left: self.left.max(clip.left),
            top: self.top.max(clip.top),
            right: self.right.min(clip.right),
            bottom: self.bottom.min(clip.bottom),
        }
    }

    // All four corners are needed for shear, rotation and reflection.
    // Include a guard for antialiasing and floating point edge rounding.
    pub fn rect(self, matrix: sk::Transform, rect: sk::Rect) -> Self {
        let mut points = [
            sk::Point::from_xy(rect.left(), rect.top()),
            sk::Point::from_xy(rect.left(), rect.bottom()),
            sk::Point::from_xy(rect.right(), rect.top()),
            sk::Point::from_xy(rect.right(), rect.bottom()),
        ];
        matrix.map_points(&mut points);
        let Some(bounds) = sk::Rect::from_points(&points) else {
            return self;
        };
        let lower = |v: f32| (v - 2.).floor() as usize / STEP;
        let upper = |v: f32| ((v + 2.).ceil() as usize).div_ceil(STEP);
        Self {
            left: lower(bounds.left()),
            top: lower(bounds.top()),
            right: upper(bounds.right()),
            bottom: upper(bounds.bottom()),
        }
        .within(self)
    }
}
