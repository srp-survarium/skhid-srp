//! Sizes and places, for a screen that arranges the art itself.
use super::*;

impl Scene<'_> {
    /// Above the movie's root and its scale: a unit is a pixel.
    pub fn window(&self) -> Item {
        Item(self.0.stage)
    }

    /// The window's width and height in pixels.
    pub fn window_size(&self) -> (u32, u32) {
        self.0.viewport.get().dimensions()
    }

    /// The top left of a node in its parent. A text field's is its box's.
    pub fn position(&self, node: impl Into<Item>) -> Reply<Point> {
        let fonts = &self.0.art.fonts;
        self.0
            .visual(node.into().0, |d| {
                let (x, y) = d.field_origin(fonts);
                let m = d.pose.matrix();
                Point {
                    x: (m.tx + x).to_pixels(),
                    y: (m.ty + y).to_pixels(),
                }
            })
            .ok_or(Fault::Target)
    }

    /// What a node covers in its parent, hidden parts included.
    pub fn size(&self, node: impl Into<Item>) -> (f64, f64) {
        let id = node.into().0;
        let r = self.0.in_space(id, self.0.parent(id));
        (r.width, r.height)
    }

    pub fn scales(&self, node: impl Into<Item>) -> Reply<(f64, f64)> {
        self.0
            .visual(node.into().0, |d| d.pose.scale())
            .ok_or(Fault::Target)
    }

    /// Moves a node across, its height in its parent untouched.
    pub fn move_x(&self, node: impl Into<Item>, x: f64) -> Reply<()> {
        let fonts = &self.0.art.fonts;
        self.0.update(node.into().0, |d| d.set_x(x, fonts))
    }

    pub fn move_y(&self, node: impl Into<Item>, y: f64) -> Reply<()> {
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

    /// Scales a node until it covers this width in its parent.
    pub fn widen(&self, node: impl Into<Item>, width: f64) -> Reply<()> {
        self.0.resize_node(node.into().0, true, width)
    }

    pub fn heighten(&self, node: impl Into<Item>, height: f64) -> Reply<()> {
        self.0.resize_node(node.into().0, false, height)
    }

    /// Puts a node over its parent's other children.
    pub fn raise(&self, node: impl Into<Item>) -> Reply<()> {
        let id = node.into().0;
        let parent = self.0.parent(id).ok_or(Fault::Target)?;
        self.0.attach(parent, id, usize::MAX)?;
        Ok(())
    }
}
