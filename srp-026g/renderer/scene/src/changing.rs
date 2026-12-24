// SPDX-License-Identifier: GPL-3.0-or-later
//! What of a map is shown and lit. It changes on an event, and the [`Map`] never does.

use thiserror::Error;

use crate::Map;
use crate::ids::{
    AmbientLightId, Bits, Column, Id, LampId, LightId, ParticlesId, PieceId, ProbeId, StillId,
};
use crate::lamps::Lamp;
use crate::space::{WorldBox, WorldFromOwn};

/// All that a frame has to know of what happened before it.
///
/// It is of one map, and goes with no other. All its lists are of that map's things, so an event allocates nothing.
#[derive(Clone, Debug, PartialEq)]
pub struct Changing {
    broken: Bits<LampId>,
    stills: Bits<StillId>,
    lights: Bits<LightId>,
    ambient_lights: Bits<AmbientLightId>,
    particles: Bits<ParticlesId>,
    probes: Bits<ProbeId>,
    /// A piece of a whole lamp is where it flies off from.
    pieces: Column<PieceId, Placed>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Condition {
    Whole,
    Broken,
}

/// Something happened in the match.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// A shot or a blast broke it, or the game went on from a world in which it is the other way: a match goes back over
    /// its last moments when a message comes late, and then what broke in them is whole again.
    Lamp(LampId, Condition),
    /// A piece's flight took it there.
    Piece(PieceId, WorldFromOwn),
}

/// Where a thing that does not stand still is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub world: WorldFromOwn,
    /// Holds every vertex of its model, as the box of a still does.
    pub holds: WorldBox,
}

/// An event that cannot have happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[error("piece {} flies, and its lamp {} is whole", piece.row(), lamp.row())]
pub struct StillWhole {
    pub piece: PieceId,
    pub lamp: LampId,
}

impl Changing {
    /// As a match begins: every lamp is whole.
    pub fn at_first(map: &Map) -> Self {
        let objects = map.objects();
        let mut changing = Self {
            broken: Bits::none(&map.lamps().lamps),
            stills: Bits::all(&map.stills().models),
            lights: Bits::all(&objects.lights),
            ambient_lights: Bits::all(&objects.ambient_lights),
            particles: Bits::all(&objects.particles),
            probes: Bits::all(&objects.probes),
            pieces: (map.lamps().pieces).map(|piece| Placed::at_first(map, piece.still)),
        };
        for (_, lamp) in map.lamps().lamps.iter() {
            changing.show(lamp, Condition::Whole);
        }
        for piece in map.lamps().pieces.rows() {
            changing.stills.put(piece.still, false);
        }
        changing
    }

    /// Takes in one event. `map` is the one that this was made for.
    ///
    /// A lamp that is as the event says stays as it is, and so do its pieces in the air.
    pub fn apply(&mut self, map: &Map, event: Event) -> Result<(), StillWhole> {
        match event {
            Event::Lamp(id, condition) => {
                if self.condition(id) != condition {
                    let lamp = &map.lamps().lamps[id];
                    self.broken.put(id, condition == Condition::Broken);
                    self.show(lamp, condition);
                    for piece in &lamp.broken.pieces {
                        let still = map.lamps().pieces[*piece].still;
                        self.pieces.set(*piece, Placed::at_first(map, still));
                    }
                }
                Ok(())
            }
            Event::Piece(id, world) => {
                let piece = &map.lamps().pieces[id];
                match self.condition(piece.lamp) {
                    Condition::Whole => Err(StillWhole {
                        piece: id,
                        lamp: piece.lamp,
                    }),
                    Condition::Broken => {
                        let holds = world.enclose(&piece.extent);
                        self.pieces.set(id, Placed { world, holds });
                        Ok(())
                    }
                }
            }
        }
    }

    fn show(&mut self, lamp: &Lamp, condition: Condition) {
        let whole = condition == Condition::Whole;
        let Lamp {
            whole: before,
            broken: after,
        } = lamp;
        for still in &before.stills {
            self.stills.put(*still, whole);
        }
        for light in &before.lights {
            self.lights.put(*light, whole);
        }
        for light in &before.ambient_lights {
            self.ambient_lights.put(*light, whole);
        }
        for particles in &before.particles {
            self.particles.put(*particles, whole);
        }
        for probe in &before.probes {
            self.probes.put(*probe, whole);
        }
        for still in &after.stills {
            self.stills.put(*still, !whole);
        }
        for probe in &after.probes {
            self.probes.put(*probe, !whole);
        }
    }

    pub fn condition(&self, lamp: LampId) -> Condition {
        if self.broken.has(lamp) {
            Condition::Broken
        } else {
            Condition::Whole
        }
    }

    /// The placed models that are seen where the map has them. A lamp's pieces never are.
    pub fn stills(&self) -> &Bits<StillId> {
        &self.stills
    }

    pub fn lights(&self) -> &Bits<LightId> {
        &self.lights
    }

    pub fn ambient_lights(&self) -> &Bits<AmbientLightId> {
        &self.ambient_lights
    }

    pub fn particles(&self) -> &Bits<ParticlesId> {
        &self.particles
    }

    pub fn probes(&self) -> &Bits<ProbeId> {
        &self.probes
    }

    /// The pieces of broken lamps, where they are now.
    pub fn loose(&self, map: &Map) -> impl Iterator<Item = (PieceId, &Placed)> {
        (self.pieces.iter()).filter(|(id, _)| self.broken.has(map.lamps().pieces[*id].lamp))
    }
}

impl Placed {
    fn at_first(map: &Map, still: StillId) -> Self {
        Self {
            world: map.stills().world[still],
            holds: map.stills().boxes.of(still),
        }
    }
}
