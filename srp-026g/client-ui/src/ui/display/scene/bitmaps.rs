//! The art's bitmaps: their size, the part of one that shows something,
//! and one drawn with its own hard pixels.
use super::*;

impl Scene<'_> {
    /// A bitmap symbol whose pixels keep their edges when scaled or turned.
    pub fn hard_picture(&self, parent: impl Into<Item>, symbol: Symbol, name: &str) -> Reply<Item> {
        self.bitmap(parent.into(), symbol, name, false)
    }

    /// The same, its corner on a whole pixel of the screen.
    pub fn snapped_picture(
        &self,
        parent: impl Into<Item>,
        symbol: Symbol,
        name: &str,
    ) -> Reply<Item> {
        let image = self.0.linked_image(symbol.0)?;
        self.adopt_image(parent.into(), image, name, "always", false)
    }

    pub(super) fn bitmap(
        &self,
        parent: Item,
        symbol: Symbol,
        name: &str,
        smooth: bool,
    ) -> Reply<Item> {
        let image = self.0.linked_image(symbol.0)?;
        self.adopt_image(parent, image, name, "auto", smooth)
    }

    /// Pixels as a node: how they are snapped to the screen's, and whether
    /// they are blended.
    pub(super) fn adopt_image(
        &self,
        parent: Item,
        image: V,
        name: &str,
        snapping: &str,
        smooth: bool,
    ) -> Reply<Item> {
        let bitmap = self
            .0
            .new_visual("Bitmap", &[image, self.0.text(snapping), Flag(smooth)])?;
        self.adopt(parent, bitmap, name)
    }

    /// The width and height of a bitmap symbol in its own pixels.
    pub fn picture_size(&self, symbol: Symbol) -> Reply<(f64, f64)> {
        let area = self.0.art.bounds(symbol.0, 0).ok_or(Fault::Artwork)?;
        Ok((area.width, area.height))
    }

    /// The box of a bitmap's pixels that are not black, or all of a black
    /// one. It reads every pixel: ask once a picture.
    pub fn lit_area(&self, symbol: Symbol) -> Reply<Area> {
        let handle = self.0.art.bitmap(symbol.0).map_err(|_| Fault::Artwork)?;
        let lit = self.0.color_area(&handle, 0xFF_FFFF, 0, false)?;
        if lit.width > 0. {
            return Ok(lit.into());
        }
        let (width, height) = self.picture_size(symbol)?;
        Ok(Rect::size(width, height).into())
    }
}
