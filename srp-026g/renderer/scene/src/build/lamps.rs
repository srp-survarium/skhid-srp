// SPDX-License-Identifier: GPL-3.0-or-later
use game_files::lamps as file;
use game_files::project::{self, Kind, Object, ObjectId};

use crate::ids::{Column, Id, LampId, StillId};
use crate::lamps::{Broken, Lamp, Lamps, Objects, Piece, Whole};
use crate::space::OwnBox;
use crate::{Stills, TooMany};

pub fn objects(of: &[Object<'_>]) -> Result<Objects, TooMany> {
    let mut objects = Objects::default();
    for (id, object) in (0..).map(ObjectId).zip(of) {
        match object.kind {
            Kind::Light => {
                objects.lights.push(id)?;
            }
            Kind::AmbientLight => {
                objects.ambient_lights.push(id)?;
            }
            Kind::Particle => {
                objects.particles.push(id)?;
            }
            Kind::EnvironmentProbe => {
                objects.probes.push(id)?;
            }
            _ => {}
        }
    }
    Ok(objects)
}

/// The project's lamps with the numbers of this map, and their names.
///
/// `extent` is of a placed model's model.
pub fn lamps(
    of: &file::Lamps<'_>,
    stills: &Stills,
    objects: &Objects,
    extent: impl Fn(StillId) -> OwnBox,
) -> Result<(Lamps, Column<LampId, String>), TooMany> {
    let still = |project::StillId(number): &project::StillId| {
        // `game-files` found it among the project's, and this map has all of those.
        (stills.models.id(*number as usize)).expect("a placed model of the project")
    };
    let (mut lamps, mut names) = (Lamps::default(), Column::default());
    for lamp in &of.lamps {
        let id = names.push(lamp.name.to_string())?;
        let pieces = (lamp.broken.pieces.iter())
            .map(|piece| {
                let still = still(&piece.still);
                lamps.pieces.push(Piece {
                    still,
                    lamp: id,
                    extent: extent(still),
                })
            })
            .collect::<Result<_, _>>()?;
        lamps.lamps.push(Lamp {
            whole: Whole {
                stills: lamp.whole.stills.iter().map(still).collect(),
                lights: ids(&objects.lights, &lamp.whole.lights),
                ambient_lights: ids(&objects.ambient_lights, &lamp.whole.ambient_lights),
                particles: ids(&objects.particles, &lamp.whole.particles),
                probes: ids(&objects.probes, &lamp.whole.probes),
            },
            broken: Broken {
                stills: lamp.broken.stills.iter().map(still).collect(),
                pieces,
                probes: ids(&objects.probes, &lamp.broken.probes),
            },
        })?;
    }
    Ok((lamps, names))
}

fn ids<I: Id>(table: &Column<I, ObjectId>, of: &[ObjectId]) -> Box<[I]> {
    (of.iter())
        .map(|object| {
            // `game-files` says that each is of the table's kind, and `objects` took all of a kind as they come.
            let row = table.rows().binary_search(object);
            let row = row.expect("an object of this kind");
            table.id(row).expect("a row of the table")
        })
        .collect()
}
