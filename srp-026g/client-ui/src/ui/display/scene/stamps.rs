//! Small pictures laid pixel on pixel: the art's own, and one whose pixels
//! are in the code because the art has none of it.
use super::*;
use graphics::Image;

/// Pixels of the screen's own. Laid any number of times, they stay one copy.
#[derive(Clone)]
pub(crate) struct Stamp(Image);

impl Scene<'_> {
    /// Rows of pixels from the top, each alpha, red, green and blue.
    pub fn stamp<const W: usize, const H: usize>(&self, rows: &[[u32; W]; H]) -> Reply<Stamp> {
        self.0
            .painted_image((W as u32, H as u32), rows.as_flattened())
            .map(Stamp)
    }

    pub fn lay_stamp(&self, parent: impl Into<Item>, stamp: &Stamp, name: &str) -> Reply<Item> {
        let image = self.0.image_node(stamp.0.clone());
        self.adopt_image(parent.into(), image, name, "auto", false)
    }

    /// A bitmap symbol whose corner falls on a whole pixel of the screen.
    pub fn snapped_picture(
        &self,
        parent: impl Into<Item>,
        symbol: Symbol,
        name: &str,
    ) -> Reply<Item> {
        let image = self.0.linked_image(symbol.0)?;
        self.adopt_image(parent.into(), image, name, "always", false)
    }
}
