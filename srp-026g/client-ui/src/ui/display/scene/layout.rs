//! Places and sizes, for a screen that arranges the art itself.
use super::*;

impl Scene<'_> {
    /// Above the movie's root and its scale: a unit is a pixel.
    pub fn window(&self) -> Item {
        Item(self.0.stage)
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

    pub fn scales(&self, node: impl Into<Item>) -> Reply<(f64, f64)> {
        self.0
            .visual(node.into().0, |d| d.pose.scale())
            .ok_or(Fault::Target)
    }

    /// Scales a node until it covers this width in its parent.
    pub fn widen(&self, node: impl Into<Item>, width: f64) -> Reply<()> {
        self.0.resize_node(node.into().0, true, width)
    }

    pub fn heighten(&self, node: impl Into<Item>, height: f64) -> Reply<()> {
        self.0.resize_node(node.into().0, false, height)
    }
}
