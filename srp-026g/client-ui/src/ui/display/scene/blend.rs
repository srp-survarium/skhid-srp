//! How a node goes over what is under it, where it does not just cover it.
use super::*;

impl Scene<'_> {
    /// The node darkens what is under it by its own colours, and its white
    /// leaves it as it is.
    ///
    /// Under everything else of the HUD that is the game's own picture: the
    /// painter hands such nodes, the first of the stage, to the host as
    /// planes of the scene (`render/effects.rs`, `Frame::effects`), and so
    /// it does with those the art itself multiplies or adds.
    pub fn multiply(&self, node: impl Into<Item>) -> Reply<()> {
        self.0
            .update(node.into().0, |d| d.blend = BlendMode::Multiply)
    }
}
