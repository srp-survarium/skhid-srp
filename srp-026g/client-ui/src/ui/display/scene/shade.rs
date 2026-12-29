//! A node drawn darker, or in some of its colours only.
use super::*;

impl Scene<'_> {
    /// How much of the node's red, green and blue shows, 0 to 1.
    pub fn shade(&self, node: impl Into<Item>, [r, g, b]: [f64; 3]) -> Reply<()> {
        self.0.update(node.into().0, |d| {
            d.color = ColorTransform {
                r_multiply: Fixed8::from_f64(r),
                g_multiply: Fixed8::from_f64(g),
                b_multiply: Fixed8::from_f64(b),
                ..ColorTransform::IDENTITY
            };
        })
    }
}
