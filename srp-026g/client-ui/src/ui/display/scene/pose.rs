//! How a node lies in its parent now, and its turn.
use super::*;

impl Scene<'_> {
    /// The place `place` sets.
    pub fn position(&self, node: impl Into<Item>) -> Reply<(f64, f64)> {
        let fonts = &self.0.art.fonts;
        self.0
            .visual(node.into().0, |d| d.origin(fonts))
            .ok_or(Fault::Target)
    }

    /// The scale across and down.
    pub fn scale_now(&self, node: impl Into<Item>) -> Reply<(f64, f64)> {
        self.0
            .visual(node.into().0, |d| d.pose.scale())
            .ok_or(Fault::Target)
    }

    /// Turned clockwise about its own origin.
    pub fn turn(&self, node: impl Into<Item>, degrees: f64) -> Reply<()> {
        self.0.update(node.into().0, |d| d.pose.rotate(degrees))
    }
}
