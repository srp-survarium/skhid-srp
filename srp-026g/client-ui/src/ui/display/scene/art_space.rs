//! The size of the art's own unit on the screen.
use super::*;

impl Scene<'_> {
    /// The node whose scale is that size. The borders of a stretched skin
    /// keep it. It is the movie's root until a screen says otherwise.
    pub fn measure_art_in(&self, node: impl Into<Item>) {
        self.0.art_space.set(node.into().0);
    }
}
