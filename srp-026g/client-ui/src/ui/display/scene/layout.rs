//! Places and sizes: the window's, and a node's along each axis.
#![allow(dead_code, reason = "the screens in work take their pieces from here")]
use super::*;

impl Scene<'_> {
    /// Above the movie's root and its scale: a unit is a pixel.
    pub fn window(&self) -> Item {
        Item(self.0.stage)
    }

    /// The window's width and height in pixels. A screen lays itself out
    /// from it when it opens and each time `Screen::resize` says so.
    pub fn window_size(&self) -> (u32, u32) {
        self.0.viewport.get().dimensions()
    }

    /// The top left of a node in its parent. A text field's is its box's.
    pub fn position(&self, node: impl Into<Item>) -> Reply<Point> {
        let fonts = &self.0.art.fonts;
        let (x, y) = self
            .0
            .visual(node.into().0, |d| d.position(fonts))
            .ok_or(Fault::Target)?;
        Ok(Point { x, y })
    }

    /// The middle of the window in the node's own units.
    pub fn window_centre(&self, node: impl Into<Item>) -> Point {
        let (width, height) = self.window_size();
        let middle = (f64::from(width) / 2., f64::from(height) / 2.);
        let (x, y) = self.0.local_point(node.into().0, middle.0, middle.1);
        Point { x, y }
    }

    /// A place in one node seen from another. It goes by way of the window,
    /// and is as rounded as the scale of what lies between.
    pub fn point_in(&self, node: impl Into<Item>, at: Point, space: impl Into<Item>) -> Point {
        let (x, y) = project(self.0.world(node.into().0), at.x, at.y);
        let (x, y) = self.0.local_point(space.into().0, x, y);
        Point { x, y }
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

    /// Makes a node this wide: art in its parent, by its scale, and a text
    /// in its own scale, by the box it has for its letters.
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
