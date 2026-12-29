//! The view's size, and a node's size and place along each axis.
#![allow(dead_code, reason = "the screens in work take their pieces from here")]
use super::*;

impl Scene<'_> {
    /// The window's width and height in pixels.
    pub fn window_size(&self) -> (u32, u32) {
        self.0.viewport.get().dimensions()
    }

    /// Where a node is in its parent. A text field's place is its box's.
    pub fn position(&self, node: impl Into<Item>) -> Reply<(f64, f64)> {
        let fonts = &self.0.art.fonts;
        self.0
            .visual(node.into().0, |d| d.position(fonts))
            .ok_or(Fault::Target)
    }

    /// What a node covers in its parent, hidden parts included.
    pub fn size(&self, node: impl Into<Item>) -> (f64, f64) {
        let id = node.into().0;
        let r = self.0.in_space(id, self.0.parent(id));
        (r.width, r.height)
    }

    /// The place along one axis. The other is not written again: a place
    /// read and written back can lose a twentieth of a pixel.
    pub fn place_x(&self, node: impl Into<Item>, x: f64) -> Reply<()> {
        let fonts = &self.0.art.fonts;
        self.0.update(node.into().0, |d| d.set_x(x, fonts))
    }

    pub fn place_y(&self, node: impl Into<Item>, y: f64) -> Reply<()> {
        let fonts = &self.0.art.fonts;
        self.0.update(node.into().0, |d| d.set_y(y, fonts))
    }

    /// Makes a node this wide in its parent: art by its scale, a text by
    /// its box.
    pub fn widen(&self, node: impl Into<Item>, width: f64) -> Reply<()> {
        self.0.resize_node(node.into().0, true, width)
    }

    pub fn heighten(&self, node: impl Into<Item>, height: f64) -> Reply<()> {
        self.0.resize_node(node.into().0, false, height)
    }

    pub fn scales(&self, node: impl Into<Item>) -> Reply<(f64, f64)> {
        self.0
            .visual(node.into().0, |d| d.pose.scale())
            .ok_or(Fault::Target)
    }

    /// A scale of its own for each axis.
    pub fn stretch(&self, node: impl Into<Item>, (x, y): (f64, f64)) -> Reply<()> {
        self.0.update(node.into().0, |d| {
            d.pose.rescale(true, x);
            d.pose.rescale(false, y);
        })
    }
}
