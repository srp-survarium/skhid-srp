//! What a layout reads and writes: the window, a node's own size, and one
//! side of its place at a time.
use super::*;

impl Scene<'_> {
    /// The window's width and height in pixels. A screen lays itself out
    /// from it when it opens and each time `Screen::resize` says so.
    pub fn window_size(&self) -> (u32, u32) {
        self.0.viewport.get().dimensions()
    }

    /// What a node covers in its parent, hidden parts included.
    pub fn size(&self, node: impl Into<Item>) -> (f64, f64) {
        let node = node.into().0;
        let area = self.0.in_space(node, self.0.parent(node));
        (area.width, area.height)
    }

    /// The place along one axis. The other is not written again.
    pub fn place_x(&self, node: impl Into<Item>, x: f64) -> Reply<()> {
        let fonts = &self.0.art.fonts;
        self.0.update(node.into().0, |d| d.set_x(x, fonts))
    }

    pub fn place_y(&self, node: impl Into<Item>, y: f64) -> Reply<()> {
        let fonts = &self.0.art.fonts;
        self.0.update(node.into().0, |d| d.set_y(y, fonts))
    }

    /// A scale of its own for each axis.
    pub fn stretch(&self, node: impl Into<Item>, (x, y): (f64, f64)) -> Reply<()> {
        self.0.update(node.into().0, |d| {
            d.pose.rescale(true, x);
            d.pose.rescale(false, y);
        })
    }
}
