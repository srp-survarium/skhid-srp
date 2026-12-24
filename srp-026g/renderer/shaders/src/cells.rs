// SPDX-License-Identifier: GPL-3.0-or-later
//! Which lights a place of the map has: the world in cells, each with a list of all that reach into it.
//!
//! The crate `scene` makes the lists at loading. `wgsl/lib/cells.wgsl` reads them, for every pass that lights anything.

use crate::bind::{Binding, Bound, Stages};
use crate::shared;
use crate::shared::{Shared, SharedStruct};

shared! {
    pub struct GridRow: 32 {
        /// The corner of the first cell. The next ones follow along x, then y, then z.
        pub least: [f32; 3],
        pub cells_per_metre: f32,
        pub count: [u32; 3],
        /// The cell of all places that are in no other. It is the last one.
        pub outside: u32,
    }
}

/// A light of the lists. Those of one kind stand together in a cell, the kinds in this order, and each kind in the order
/// that its pass wants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LightKind {
    /// The one drawn last is first.
    Probe,
    /// The one drawn first is first.
    AmbientLight,
}

impl LightKind {
    /// Four have room in [`CellRow`].
    pub const ALL: [Self; 2] = [Self::Probe, Self::AmbientLight];
}

/// A cell: where its list begins among the entries of all, and how long it is of each [`LightKind`], eight bits each from
/// the lowest. An entry is the number of a light's row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CellRow {
    pub first: u32,
    pub counts: u32,
}

impl CellRow {
    /// Of one kind in one cell.
    pub const MOST: usize = u8::MAX as usize;
}

impl Shared for CellRow {
    const WGSL: &'static str = "vec2u";
    const ALIGN: usize = 8;

    fn put(&self, words: &mut [u32]) {
        words.copy_from_slice(&[self.first, self.counts]);
    }
}

pub(crate) fn declare(into: &mut String) {
    GridRow::STRUCT.declare(into);
}

/// By the names that `cells.wgsl` reads.
pub(crate) fn bindings() -> [Binding; 3] {
    let pixel = |name, bound| Binding {
        name,
        seen_by: Stages::Pixel,
        bound,
    };
    [
        pixel("grid", Bound::Value(&GridRow::STRUCT)),
        pixel("cells", Bound::rows::<CellRow>()),
        pixel("entries", Bound::rows::<u32>()),
    ]
}

/// The WGSL that reads [`bindings`].
pub(crate) fn library() -> &'static str {
    concat!(include_str!("../wgsl/lib/cells.wgsl"), "\n")
}
