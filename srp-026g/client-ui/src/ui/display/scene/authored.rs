//! What the art gave a node, back again.
use super::*;

impl Scene<'_> {
    /// The colour the art placed the node with, in place of a tint.
    /// `Tint::Authored` is the art's own pixels, without that colour.
    pub fn untint(&self, node: impl Into<Item>) -> Reply<()> {
        self.0.update(node.into().0, |d| {
            d.color = d
                .placed
                .as_ref()
                .map_or(ColorTransform::IDENTITY, |placed| placed.color);
        })
    }
}
