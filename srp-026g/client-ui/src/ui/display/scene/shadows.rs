//! A node's shadows and glows, kept to be put back.
use super::*;

/// What is drawn around a node, in its order.
#[derive(Clone)]
pub(crate) struct Shadows(Vec<Filter>);

impl Shadows {
    /// These, and around all of it a glow drawn twice as soft.
    pub fn and_glow(&self, glow: Glow) -> Self {
        let mut all = self.0.clone();
        all.push(glow.filter(2));
        Self(all)
    }
}

impl Scene<'_> {
    pub fn shadows(&self, node: impl Into<Item>) -> Reply<Shadows> {
        self.0
            .visual(node.into().0, |d| Shadows(d.filters.clone()))
            .ok_or(Fault::Target)
    }

    /// In place of every one the node had.
    pub fn set_shadows(&self, node: impl Into<Item>, shadows: &Shadows) -> Reply<()> {
        self.0
            .update(node.into().0, |d| d.filters.clone_from(&shadows.0))
    }
}
