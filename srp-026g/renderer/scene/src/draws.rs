// SPDX-License-Identifier: GPL-3.0-or-later
//! What is drawn, in the order it is drawn in.

use std::ops::Range;

use game_files::material::Casts;
use shaders::surface::SurfaceKey;

use crate::TooMany;
use crate::geometry::Colours;
use crate::ids::{MaterialId, MeshId, StillId};
use crate::space::Facing;

/// A level of detail. 0 has the most.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum Level {
    Zero = 0,
    One = 1,
    Two = 2,
}

impl Level {
    pub const ALL: [Self; 3] = [Self::Zero, Self::One, Self::Two];
}

/// The levels of its model at which a surface is drawn: one bit each, and at least one.
///
/// Many surfaces are in two: a level names some again, and a level without any is drawn as the one before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Levels(u8);

impl Levels {
    pub fn only(level: Level) -> Self {
        Self(1 << level as u8)
    }

    pub(crate) fn and(self, level: Level) -> Self {
        Self(self.0 | Self::only(level).0)
    }

    pub fn has(self, level: Level) -> bool {
        self.0 & Self::only(level).0 != 0
    }
}

/// What the rows of one instanced draw have in common. The order is the order of drawing: what costs most to change
/// comes first, a program and the state beside it, then a material's textures, then the mesh.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Kind {
    /// The material's.
    pub key: SurfaceKey,
    pub facing: Facing,
    pub material: MaterialId,
    pub mesh: MeshId,
    pub levels: Levels,
}

/// One instanced draw: the placed models that show one mesh in one material at the same levels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Group {
    first: u32,
    count: u32,
    pub mesh: MeshId,
    pub material: MaterialId,
    pub levels: Levels,
    pub facing: Facing,
    /// Of the mesh.
    pub colours: Colours,
    /// The material's: whether passes for shadows draw it.
    pub casts: Casts,
}

const _: () = assert!(size_of::<Group>() == 16);

/// Every placed solid surface of every level once.
///
/// - The groups' [`Kind`]s rise strictly, so no two are the same.
/// - The groups' rows are [`Self::rows`] cut into pieces, in the same order. None is empty.
/// - Within a group the placed models rise. One stands there twice only if its model has two surfaces with the same
///   bytes and the same material.
///
/// A view gives each placed model that it sees a level, goes through the groups, and draws the rows of a group whose
/// model has one of the group's levels.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Draws {
    groups: Vec<Group>,
    rows: Vec<StillId>,
}

impl Draws {
    /// `of` says what a group has besides its kind.
    pub(crate) fn sort(
        mut rows: Vec<(Kind, StillId)>,
        of: impl Fn(&Kind) -> (Colours, Casts),
    ) -> Result<Self, TooMany> {
        rows.sort_unstable();
        if u32::try_from(rows.len()).is_err() {
            return Err(TooMany {
                what: "placed surfaces",
                most: u32::MAX as usize,
            });
        }
        let mut groups = Vec::new();
        let mut first = 0;
        for alike in rows.chunk_by(|(one, _), (next, _)| one == next) {
            let kind = alike[0].0;
            let (colours, casts) = of(&kind);
            let count = alike.len() as u32;
            groups.push(Group {
                first,
                count,
                mesh: kind.mesh,
                material: kind.material,
                levels: kind.levels,
                facing: kind.facing,
                colours,
                casts,
            });
            first += count;
        }
        Ok(Self {
            groups,
            rows: rows.into_iter().map(|(_, still)| still).collect(),
        })
    }

    pub fn groups(&self) -> &[Group] {
        &self.groups
    }

    /// Of all groups. A card's instance `i` is the placed model `rows()[i]`.
    pub fn rows(&self) -> &[StillId] {
        &self.rows
    }

    /// The placed models of one of the groups.
    pub fn rows_of(&self, group: &Group) -> &[StillId] {
        let Range { start, end } = group.range();
        &self.rows[start as usize..end as usize]
    }
}

impl Group {
    /// Its part of [`Draws::rows`].
    pub fn range(&self) -> Range<u32> {
        self.first..self.first + self.count
    }
}
