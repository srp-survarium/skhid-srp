// SPDX-License-Identifier: GPL-3.0-or-later
use std::collections::HashSet;

use game_files::project::{Kind, ObjectId, Stands};
use game_files::space::{Map as InMap, Placement};
use game_files::stations::Shows;
use game_files::{Asked, Project, StillName};

use crate::ids::{Column, StationId};
use crate::things::{Objects, Thing};
use crate::{Stills, TooMany};

/// A placed model and the project's list that has it.
pub struct Placed<'project> {
    pub list: &'static str,
    pub number: usize,
    pub model: &'project Asked<StillName<'project>>,
    pub place: &'project Placement<InMap>,
}

/// Every placed model that a match can have: what stands on the map, and then what each station shows.
pub fn placed<'project>(
    project: &'project Project<'project>,
) -> impl Iterator<Item = Placed<'project>> {
    let standing = (project.stills.iter().enumerate()).map(|(number, still)| Placed {
        list: "render_visuals",
        number,
        model: &still.model,
        place: &still.place,
    });
    let of_stations = shows(project).flat_map(|shows| &shows.stills).map(|id| {
        let number = id.0 as usize;
        let still = &project.mode_stills[number];
        Placed {
            list: "temporary_render_visuals",
            number,
            model: &still.model,
            place: &still.place,
        }
    });
    standing.chain(of_stations)
}

fn shows<'project>(project: &'project Project<'project>) -> impl Iterator<Item = &'project Shows> {
    (project.rules.stations.iter()).filter_map(|station| station.shows.as_ref())
}

/// The objects of the kinds that an event can switch, and by [`ObjectId`] which of them an object is.
pub fn objects(project: &Project<'_>) -> Result<(Objects, Vec<Option<Thing>>), TooMany> {
    let of_stations: HashSet<_> = shows(project).flat_map(|shows| &shows.objects).collect();
    let mut objects = Objects::default();
    let things = (0..).map(ObjectId).zip(&project.objects);
    let things = things.map(|(id, object)| {
        if object.stands == Stands::WithItsStation && !of_stations.contains(&id) {
            return Ok(None);
        }
        Ok(Some(match object.kind {
            Kind::Light => Thing::Light(objects.lights.push(id)?),
            Kind::AmbientLight { on: true, .. } => {
                Thing::AmbientLight(objects.ambient_lights.push(id)?)
            }
            Kind::Moving(_) => Thing::Moving(objects.moving.push(id)?),
            Kind::Particle => Thing::Particles(objects.particles.push(id)?),
            Kind::EnvironmentProbe(_) => Thing::Probe(objects.probes.push(id)?),
            Kind::WireSet => Thing::Wires(objects.wires.push(id)?),
            _ => return Ok(None),
        }))
    });
    let things = things.collect::<Result<_, TooMany>>()?;
    Ok((objects, things))
}

/// What each station shows. `stills` are of all that [`placed`] gives, in its order.
pub fn stations(
    project: &Project<'_>,
    stills: &Stills,
    things: &[Option<Thing>],
) -> Result<Column<StationId, Box<[Thing]>>, TooMany> {
    let mut rows = project.stills.len()..;
    let mut stations = Column::default();
    for station in &project.rules.stations {
        let mut of_station = Vec::new();
        if let Some(shows) = &station.shows {
            for (_, row) in shows.stills.iter().zip(&mut rows) {
                let still = stills.models.id(row).expect("a placed model of a station");
                of_station.push(Thing::Still(still));
            }
            // A sound is no thing.
            let objects = shows.objects.iter();
            of_station.extend(objects.filter_map(|id| things[id.0 as usize]));
        }
        stations.push(of_station.into())?;
    }
    Ok(stations)
}
