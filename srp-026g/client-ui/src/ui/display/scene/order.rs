//! Which node is drawn over which.
use super::*;

impl Scene<'_> {
    /// Over all its siblings.
    pub fn raise(&self, node: impl Into<Item>) -> Reply<()> {
        let node = node.into().0;
        let parent = self.0.parent(node).ok_or(Fault::Target)?;
        let last = self.0.children(parent).len();
        self.0.attach(parent, node, last)?;
        Ok(())
    }
}
