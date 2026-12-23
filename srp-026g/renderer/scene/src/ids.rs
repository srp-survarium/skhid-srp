// SPDX-License-Identifier: GPL-3.0-or-later
//! Things as indices of tables, and tables as columns by them.

use std::marker::PhantomData;
use std::ops::Index;

use crate::TooMany;

/// The row of a thing in one table of one map. It means nothing in another map.
pub trait Id: Copy {
    /// The table's name, for the error of a map that does not fit.
    const TABLE: &'static str;

    fn new(row: u16) -> Self;

    fn row(self) -> usize;
}

macro_rules! ids {
    ($($(#[$doc:meta])* $name:ident: $table:literal;)*) => {$(
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        #[repr(transparent)]
        pub struct $name(u16);

        impl Id for $name {
            const TABLE: &'static str = $table;

            fn new(row: u16) -> Self {
                Self(row)
            }

            fn row(self) -> usize {
                self.0.into()
            }
        }
    )*};
}

// Of all maps' the most are 2,271 placed models, 500 models, 2,054 meshes and 671 textures (scene.md, 2).
ids! {
    /// A placed model, by its place in the project's `render_visuals`. The baked shade and the breakable lamps name it
    /// by the same number.
    StillId: "placed models";
    /// A model with one of its sets of materials.
    ModelId: "models";
    /// The triangles of a surface. Surfaces with the same bytes have one.
    MeshId: "meshes";
    MaterialId: "materials";
    /// Files with the same bytes have one.
    TextureId: "textures";
    ClassId: "classes of textures";
}

/// What is known of each thing of a table, by its id.
///
/// It has at most 65,536 rows, so every row has an id.
#[derive(Clone, Debug, PartialEq)]
pub struct Column<I, T> {
    rows: Vec<T>,
    by: PhantomData<fn(I) -> I>,
}

impl<I, T> Default for Column<I, T> {
    fn default() -> Self {
        Self {
            rows: Vec::new(),
            by: PhantomData,
        }
    }
}

impl<I: Id, T> Column<I, T> {
    pub const MOST: usize = 1 << u16::BITS;

    pub(crate) fn push(&mut self, row: T) -> Result<I, TooMany> {
        let id = u16::try_from(self.rows.len()).map_err(|_| TooMany {
            what: I::TABLE,
            most: Self::MOST,
        })?;
        self.rows.push(row);
        Ok(I::new(id))
    }

    pub(crate) fn map<U>(&self, of: impl Fn(&T) -> U) -> Column<I, U> {
        Column {
            rows: self.rows.iter().map(of).collect(),
            by: PhantomData,
        }
    }

    pub fn rows(&self) -> &[T] {
        &self.rows
    }

    pub fn iter(&self) -> impl ExactSizeIterator<Item = (I, &T)> {
        (self.rows.iter().enumerate()).map(|(row, value)| {
            let row = u16::try_from(row).expect("a column has at most 65,536 rows");
            (I::new(row), value)
        })
    }
}

impl<I: Id, T> Index<I> for Column<I, T> {
    type Output = T;

    fn index(&self, id: I) -> &T {
        &self.rows[id.row()]
    }
}

#[cfg(test)]
mod tests {
    use super::{Column, Id, StillId};

    #[test]
    fn the_last_row_that_has_an_id_is_the_last_row() {
        let mut column = Column::<StillId, ()>::default();
        for row in 0..=usize::from(u16::MAX) {
            assert_eq!(column.push(()).expect("a free row").row(), row);
        }
        let full = column.push(()).expect_err("65,536 rows are there");
        assert_eq!((full.what, full.most), ("placed models", 65_536));
        assert_eq!(column.rows().len(), 65_536);
    }
}
