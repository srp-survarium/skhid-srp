// SPDX-License-Identifier: GPL-3.0-or-later
//! What of a map is there at one moment of a match and not at another.

use game_files::project::ObjectId;

use crate::ids::{
    AmbientLightId, Column, LightId, MovingId, ParticlesId, ProbeId, StillId, WiresId,
};

/// One of what an event puts there or takes away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Thing {
    Still(StillId),
    Light(LightId),
    AmbientLight(AmbientLightId),
    Moving(MovingId),
    Particles(ParticlesId),
    Probe(ProbeId),
    Wires(WiresId),
}

/// The project's objects of the kinds that an event can switch: each one's place in `client_objects`, in that order.
///
/// What no moment of a match has is not among them: an ambient light that the project switches off, and what waits for a
/// station that no station names.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Objects {
    pub lights: Column<LightId, ObjectId>,
    pub ambient_lights: Column<AmbientLightId, ObjectId>,
    pub moving: Column<MovingId, ObjectId>,
    pub particles: Column<ParticlesId, ObjectId>,
    pub probes: Column<ProbeId, ObjectId>,
    pub wires: Column<WiresId, ObjectId>,
}
