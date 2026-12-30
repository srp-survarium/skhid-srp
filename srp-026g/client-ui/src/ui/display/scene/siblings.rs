//! What is around a node under its parent.
use super::*;

impl Scene<'_> {
    /// The box of all its siblings in their parent, for a caption that
    /// stands beside them. Empty without one.
    pub fn area_beside(&self, node: impl Into<Item>) -> Reply<Area> {
        let node = node.into().0;
        let parent = self.0.parent(node).ok_or(Fault::Target)?;
        let area = self
            .0
            .children(parent)
            .into_iter()
            .filter(|&child| child != node)
            .map(|child| self.0.control_bounds(child, Some(parent)))
            .fold(Rect::default(), Rect::union_area);
        Ok(area.into())
    }
}
