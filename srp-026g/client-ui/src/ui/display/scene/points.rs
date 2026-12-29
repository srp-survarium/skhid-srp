//! A place in one node seen from another.
use super::*;

impl Scene<'_> {
    /// By way of the window: as rounded as the scale of what lies between.
    pub fn point_in(
        &self,
        node: impl Into<Item>,
        (x, y): (f64, f64),
        space: impl Into<Item>,
    ) -> (f64, f64) {
        let (x, y) = project(self.0.world(node.into().0), x, y);
        self.0.local_point(space.into().0, x, y)
    }
}
