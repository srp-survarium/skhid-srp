//! A node stretched to a size of its own. `Scene::size` reads it back.
use super::*;

impl Scene<'_> {
    pub fn set_width(&self, node: impl Into<Item>, width: f64) -> Reply<()> {
        self.0.set_extent(node.into().0, true, width)
    }

    pub fn set_height(&self, node: impl Into<Item>, height: f64) -> Reply<()> {
        self.0.set_extent(node.into().0, false, height)
    }
}
