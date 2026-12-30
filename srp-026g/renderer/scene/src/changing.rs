// SPDX-License-Identifier: GPL-3.0-or-later
//! What of a map is shown and lit. It changes on an event, and the [`Map`] never does.

use thiserror::Error;

use crate::Map;
use crate::ids::{
    AmbientLightId, Bits, Column, Id, LampId, LightId, MovingId, ParticlesId, PieceId, ProbeId,
    StationId, StillId, WiresId,
};
use crate::space::{WorldBox, WorldFromOwn};
use crate::things::Thing;

/// All that a frame has to know of what happened before it.
///
/// It is of one map, and goes with no other. All its lists are of that map's things, so an event allocates nothing.
#[derive(Clone, Debug, PartialEq)]
pub struct Changing {
    broken: Bits<LampId>,
    there: There,
    /// A piece of a whole lamp is where it flies off from.
    pieces: Column<PieceId, Placed>,
}

/// Which things are there: seen, or lit.
#[derive(Clone, Debug, PartialEq)]
pub struct There {
    /// Where the map has them. A lamp's pieces never are.
    pub stills: Bits<StillId>,
    pub lights: Bits<LightId>,
    pub ambient_lights: Bits<AmbientLightId>,
    pub moving: Bits<MovingId>,
    pub particles: Bits<ParticlesId>,
    pub probes: Bits<ProbeId>,
    pub wires: Bits<WiresId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Condition {
    Whole,
    Broken,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Station {
    InPlay,
    Away,
}

/// Something happened in the match.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// A shot or a blast broke it, or the game went on from a world in which it is the other way: a match goes back over
    /// its last moments when a message comes late, and then what broke in them is whole again.
    Lamp(LampId, Condition),
    /// A piece's flight took it there.
    Piece(PieceId, WorldFromOwn),
    /// The match that begins has drawn the station, or the one that had it is over.
    Station(StationId, Station),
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
    /// As a map is loaded: every lamp is whole, and no station is in play. Which ones are is the match's to say.
    pub fn at_first(map: &Map) -> Self {
        let mut there = There::all(map);
        for (_, lamp) in map.lamps().lamps.iter() {
            there.put(&lamp.broken, false);
        }
        for piece in map.lamps().pieces.rows() {
            there.stills.put(piece.still, false);
        }
        for (_, things) in map.stations().iter() {
            there.put(things, false);
        }
        Self {
            broken: Bits::none(&map.lamps().lamps),
            there,
            pieces: (map.lamps().pieces).map(|_, piece| Placed::at_first(map, piece.still)),
        }
    }

    /// Takes in one event. `map` is the one that this was made for.
    ///
    /// A lamp that is as the event says stays as it is, and so do its pieces in the air.
    pub fn apply(&mut self, map: &Map, event: Event) -> Result<(), StillWhole> {
        match event {
            Event::Lamp(id, condition) => {
                if self.condition(id) != condition {
                    let lamp = &map.lamps().lamps[id];
                    let broken = condition == Condition::Broken;
                    self.broken.put(id, broken);
                    self.there.put(&lamp.whole, !broken);
                    self.there.put(&lamp.broken, broken);
                    for piece in &lamp.pieces {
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
            Event::Station(id, station) => {
                self.there
                    .put(&map.stations()[id], station == Station::InPlay);
                Ok(())
            }
        }
    }

    pub fn condition(&self, lamp: LampId) -> Condition {
        if self.broken.has(lamp) {
            Condition::Broken
        } else {
            Condition::Whole
        }
    }

    pub fn there(&self) -> &There {
        &self.there
    }

    /// The pieces of broken lamps, where they are now.
    pub fn loose(&self, map: &Map) -> impl Iterator<Item = (PieceId, &Placed)> {
        (self.pieces.iter()).filter(|(id, _)| self.broken.has(map.lamps().pieces[*id].lamp))
    }
}

impl There {
    fn all(map: &Map) -> Self {
        let objects = map.objects();
        Self {
            stills: Bits::all(&map.stills().models),
            lights: Bits::all(&objects.lights),
            ambient_lights: Bits::all(&objects.ambient_lights),
            moving: Bits::all(&objects.moving),
            particles: Bits::all(&objects.particles),
            probes: Bits::all(&objects.probes),
            wires: Bits::all(&objects.wires),
        }
    }

    fn put(&mut self, things: &[Thing], there: bool) {
        for thing in things {
            match *thing {
                Thing::Still(id) => self.stills.put(id, there),
                Thing::Light(id) => self.lights.put(id, there),
                Thing::AmbientLight(id) => self.ambient_lights.put(id, there),
                Thing::Moving(id) => self.moving.put(id, there),
                Thing::Particles(id) => self.particles.put(id, there),
                Thing::Probe(id) => self.probes.put(id, there),
                Thing::Wires(id) => self.wires.put(id, there),
            }
        }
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
