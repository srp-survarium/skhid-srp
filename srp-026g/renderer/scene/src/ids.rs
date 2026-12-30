// SPDX-License-Identifier: GPL-3.0-or-later
//! Things as indices of tables, and tables as columns by them.

use std::marker::PhantomData;
use std::ops::Index;

use crate::TooMany;

/// The row of a thing in one table of one map. It means nothing in another map.
///
/// Only a [`Column`] gives one, and only of a row that it has.
pub trait Id: Copy {
    /// The table's name, for the error of a map that does not fit.
    const TABLE: &'static str;

    fn new(row: Row) -> Self;

    fn row(self) -> usize;
}

/// A row that is there.
#[derive(Clone, Copy, Debug)]
pub struct Row(u16);

macro_rules! ids {
    ($($(#[$doc:meta])* $name:ident: $table:literal;)*) => {$(
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        #[repr(transparent)]
        pub struct $name(u16);

        impl Id for $name {
            const TABLE: &'static str = $table;

            fn new(row: Row) -> Self {
                Self(row.0)
            }

            fn row(self) -> usize {
                self.0.into()
            }
        }
    )*};
}

// Of all maps' the most are 2,271 placed models, 500 models, 2,054 meshes, 671 textures (scene.md, 2) and 180 lamps with
// 378 pieces.
ids! {
    /// A placed model, by its place in the project's `render_visuals`: the baked shade and the breakable lamps name it by
    /// the same number. After all of those come the models of the battery stations.
    StillId: "placed models";
    /// A model with one of its sets of materials.
    ModelId: "models";
    /// The triangles of a surface. Surfaces with the same bytes have one.
    MeshId: "meshes";
    MaterialId: "materials";
    /// Files with the same bytes have one.
    TextureId: "textures";
    ClassId: "classes of textures";
    /// A thing that breaks, whether it gives light or not. A match's worlds name it by the same number.
    LampId: "lamps";
    /// What flies off a broken lamp.
    PieceId: "pieces of lamps";
    /// A battery station. The game's table of those that are in play has it at the same number.
    StationId: "stations";
    LightId: "lights";
    AmbientLightId: "ambient lights";
    /// A model that plays an animation where it stands.
    MovingId: "moving things";
    ParticlesId: "particles";
    ProbeId: "probes";
    /// What probes saw. Files with the same bytes have one.
    CubeId: "cubes of probes";
    WiresId: "sets of wires";
    /// By the order in which they are painted.
    DecalId: "decals";
    /// What a decal paints with.
    LookId: "materials of decals";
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
        Ok(I::new(Row(id)))
    }

    /// The id of the thing with this number, if there is one.
    pub fn id(&self, number: usize) -> Option<I> {
        let row = u16::try_from(number).ok();
        row.filter(|_| number < self.rows.len())
            .map(|row| I::new(Row(row)))
    }

    pub(crate) fn set(&mut self, id: I, row: T) {
        self.rows[id.row()] = row;
    }

    /// Something else of each of the same things.
    pub fn map<U>(&self, mut of: impl FnMut(I, &T) -> U) -> Column<I, U> {
        Column {
            rows: self.iter().map(|(id, row)| of(id, row)).collect(),
            by: PhantomData,
        }
    }

    /// [`Self::map`] to the first error.
    pub fn try_map<U, E>(
        &self,
        mut of: impl FnMut(I, &T) -> Result<U, E>,
    ) -> Result<Column<I, U>, E> {
        Ok(Column {
            rows: (self.iter().map(|(id, row)| of(id, row))).collect::<Result<_, E>>()?,
            by: PhantomData,
        })
    }

    pub fn rows(&self) -> &[T] {
        &self.rows
    }

    pub fn iter(&self) -> impl ExactSizeIterator<Item = (I, &T)> {
        (self.rows.iter().enumerate()).map(|(row, value)| {
            let row = u16::try_from(row).expect("a column has at most 65,536 rows");
            (I::new(Row(row)), value)
        })
    }
}

impl<I: Id, T> Index<I> for Column<I, T> {
    type Output = T;

    fn index(&self, id: I) -> &T {
        &self.rows[id.row()]
    }
}

/// Which things of a table something is true of: a bit each.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bits<I> {
    /// Thing `i` is bit `i % 64` of word `i / 64`. The bits past the last thing are 0.
    words: Vec<u64>,
    by: PhantomData<fn(I) -> I>,
}

impl<I: Id> Bits<I> {
    /// True of everything in `table`.
    pub(crate) fn all<T>(table: &Column<I, T>) -> Self {
        let count = table.rows.len();
        let word = |word: usize| match count - word * 64 {
            64.. => u64::MAX,
            rest => (1 << rest) - 1,
        };
        Self {
            words: (0..count.div_ceil(64)).map(word).collect(),
            by: PhantomData,
        }
    }

    /// True of nothing in `table`.
    pub(crate) fn none<T>(table: &Column<I, T>) -> Self {
        Self {
            words: vec![0; table.rows.len().div_ceil(64)],
            by: PhantomData,
        }
    }

    pub fn has(&self, id: I) -> bool {
        self.words[id.row() / 64] >> (id.row() % 64) & 1 != 0
    }

    pub(crate) fn put(&mut self, id: I, on: bool) {
        let (word, bit) = (&mut self.words[id.row() / 64], 1 << (id.row() % 64));
        if on {
            *word |= bit;
        } else {
            *word &= !bit;
        }
    }

    /// For a pass that takes 64 things in a step.
    pub fn words(&self) -> &[u64] {
        &self.words
    }

    pub fn count(&self) -> usize {
        self.words
            .iter()
            .map(|word| word.count_ones() as usize)
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::{Bits, Column, Id, StillId};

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

    #[test]
    fn a_bit_is_of_one_thing_in_every_word() {
        for count in [0, 1, 64, 130] {
            let mut table = Column::<StillId, ()>::default();
            for _ in 0..count {
                table.push(()).expect("a free row");
            }
            assert_eq!(Bits::all(&table).count(), count);
            let mut thirds = Bits::none(&table);
            for (id, ()) in table.iter().filter(|(id, ())| id.row() % 3 == 0) {
                thirds.put(id, true);
            }
            assert!((table.iter()).all(|(id, ())| thirds.has(id) == (id.row() % 3 == 0)));
            let mut rest = Bits::all(&table);
            for (id, ()) in table.iter().filter(|(id, ())| thirds.has(*id)) {
                rest.put(id, false);
            }
            assert_eq!(rest.count() + thirds.count(), count);
        }
    }
}
