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

    /// The box of what the art places there, in the clip. Empty without any.
    pub fn pieces_area(&self, clip: Clip) -> Area {
        self.pieces(clip)
            .into_iter()
            .map(|Item(piece)| self.0.control_bounds(piece, Some(clip.0.0)))
            .fold(Rect::default(), Rect::union_area)
            .into()
    }
}
