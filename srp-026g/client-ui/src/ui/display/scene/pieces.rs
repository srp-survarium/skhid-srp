//! The unnamed parts of a drawing.
use super::*;

impl Scene<'_> {
    /// What the art places on the clip's current frame, bottom to top.
    /// Nodes the screen added are left out.
    pub fn pieces(&self, clip: Clip) -> Vec<Item> {
        self.0
            .children(clip.0.0)
            .into_iter()
            .filter(|&child| self.0.visual(child, |d| d.placed.is_some()) == Some(true))
            .map(Item)
            .collect()
    }
}
