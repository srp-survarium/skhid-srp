// SPDX-License-Identifier: GPL-3.0-or-later
//! What of a map a broken lamp changes.
//!
//! A lamp is anything that a shot or a blast breaks once: a lamp, a bottle, a pane, a skeleton's cap. The project's table
//! `srp_lamps` says which, [`Changing`](crate::Changing) which of them are broken.

use crate::ids::{Column, LampId, PieceId, StillId};
use crate::space::OwnBox;
use crate::things::Thing;

/// Nothing is in two lamps, or in one twice, and nothing of a lamp is of a battery station.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lamps {
    pub lamps: Column<LampId, Lamp>,
    /// Those of one lamp are next to each other.
    pub pieces: Column<PieceId, Piece>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Lamp {
    /// What is there only while it is whole. Its probes are its room's, with the light of the lamp in them.
    pub whole: Box<[Thing]>,
    /// What is there only once it is broken. Its probes are in the place of the others, without the light.
    pub broken: Box<[Thing]>,
    pub pieces: Box<[PieceId]>,
}

/// A placed model that is never drawn as one that stands still: broken off, it is where its flight has taken it.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    /// Its model, and the place that it flies off from.
    pub still: StillId,
    pub lamp: LampId,
    /// Of its model.
    pub(crate) extent: OwnBox,
}
