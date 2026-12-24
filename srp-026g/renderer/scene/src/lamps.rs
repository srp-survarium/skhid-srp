// SPDX-License-Identifier: GPL-3.0-or-later
//! What of a map a broken lamp changes.
//!
//! A lamp is anything that a shot or a blast breaks once: a lamp, a bottle, a pane, a skeleton's cap. The project's table
//! `srp_lamps` says which, [`Changing`](crate::Changing) which of them are broken.

use game_files::project::ObjectId;

use crate::ids::{AmbientLightId, Column, LampId, LightId, ParticlesId, PieceId, ProbeId, StillId};
use crate::space::OwnBox;

/// Nothing is in two lamps, or in one twice.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lamps {
    pub lamps: Column<LampId, Lamp>,
    /// Those of one lamp are next to each other.
    pub pieces: Column<PieceId, Piece>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Lamp {
    pub whole: Whole,
    pub broken: Broken,
}

/// What is there only while the lamp is whole.
#[derive(Clone, Debug, PartialEq)]
pub struct Whole {
    pub stills: Box<[StillId]>,
    pub lights: Box<[LightId]>,
    pub ambient_lights: Box<[AmbientLightId]>,
    pub particles: Box<[ParticlesId]>,
    /// Of its room, with the light of the lamp in them.
    pub probes: Box<[ProbeId]>,
}

/// What is there only once it is broken.
#[derive(Clone, Debug, PartialEq)]
pub struct Broken {
    pub stills: Box<[StillId]>,
    pub pieces: Box<[PieceId]>,
    /// In the place of [`Whole::probes`], without the light.
    pub probes: Box<[ProbeId]>,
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

/// The objects of a project that an event switches: each one's place in `client_objects`, in that order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Objects {
    pub lights: Column<LightId, ObjectId>,
    pub ambient_lights: Column<AmbientLightId, ObjectId>,
    pub particles: Column<ParticlesId, ObjectId>,
    pub probes: Column<ProbeId, ObjectId>,
}
