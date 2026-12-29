//! A picture cut from a sheet of them. The cell alone is copied: the sheet
//! stays the art's one, decoded when the first of its cells is drawn.
use super::*;

/// A bitmap symbol that holds many pictures.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Sheet {
    symbol: Symbol,
    /// Its size in its own pixels.
    pub width: u32,
    pub height: u32,
}

/// A part of a sheet, in the sheet's pixels.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Cell {
    pub sheet: Sheet,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl Scene<'_> {
    pub fn sheet(&self, linkage: &str) -> Reply<Sheet> {
        let symbol = self.symbol(linkage)?;
        let area = self.0.art.bounds(symbol.0, 0).ok_or(Fault::Artwork)?;
        Ok(Sheet {
            symbol,
            width: area.width as u32,
            height: area.height as u32,
        })
    }

    /// The cell as a picture of its own, smoothed when scaled, on whole
    /// pixels of the screen.
    pub fn lay_cell(&self, parent: impl Into<Item>, cell: Cell, name: &str) -> Reply<Item> {
        let at = (cell.x, cell.y);
        let picture = self.cut(cell.sheet.symbol, at, (cell.width, cell.height))?;
        self.lay(parent, &picture, Grain::Smooth, name)
    }
}
