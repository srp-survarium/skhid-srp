//! The window seen from a node.
use super::*;

impl Scene<'_> {
    /// The middle of the window in the node's own units.
    pub fn window_centre(&self, node: impl Into<Item>) -> (f64, f64) {
        let (width, height) = self.window_size();
        self.0
            .local_point(node.into().0, f64::from(width) / 2., f64::from(height) / 2.)
    }
}
