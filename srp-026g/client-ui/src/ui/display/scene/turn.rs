//! A node's turn around its own origin.
use super::*;

impl Scene<'_> {
    /// Clockwise, in place of the turn it had.
    pub fn turn(&self, node: impl Into<Item>, degrees: f64) -> Reply<()> {
        self.0.update(node.into().0, |d| d.pose.rotate(degrees))
    }
}
