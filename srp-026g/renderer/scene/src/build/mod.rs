// SPDX-License-Identifier: GPL-3.0-or-later
//! From the game's files to a [`Map`].

mod ambient;
mod decals;
mod lamps;
mod materials;
mod models;
mod things;
mod weather;

use game_files::project::{Kind, Stands};
use game_files::{Files, Path, Project};

use crate::draws;
use crate::space::WorldFromOwn;
use crate::undrawn::Object;
use crate::{Map, MapError, Stills, Undrawn, Unseen};

use models::Models;

/// A project's map, and what of the project is not in it.
#[derive(Clone, Debug, PartialEq)]
pub struct Built {
    pub map: Map,
    pub undrawn: Undrawn,
}

/// Builds the map of the project file `project`, or says what is wrong with which file.
pub fn build(files: &mut impl Files, project: &Path) -> Result<Built, MapError> {
    let mut bytes = Vec::new();
    let parsed = Project::parse(project, files.read(project, &mut bytes)?)?;
    let mut undrawn = Undrawn::default();
    let (objects, things) = things::objects(&parsed)?;
    for (object, thing) in parsed.objects.iter().zip(&things) {
        let ever = object.stands == Stands::Always || thing.is_some();
        if let Some(object) = seen(&object.kind).filter(|_| ever) {
            undrawn.add(Unseen::Object(object));
        }
    }

    let mut models = Models::default();
    let mut stills = Stills::default();
    let mut rows = Vec::new();
    for placed in things::placed(&parsed) {
        let id = models.take(files, placed.model, &mut undrawn)?;
        let model = models.get(id);
        let world = WorldFromOwn::of(placed.place).ok_or_else(|| MapError::Flat {
            project: project.clone(),
            list: placed.list,
            number: placed.number,
            model: placed.model.model.path(),
        })?;
        let still = stills.models.push(id)?;
        stills.world.push(world)?;
        stills.boxes.push(&world.enclose(&model.extent))?;
        let facing = world.facing();
        rows.extend(model.surfaces.iter().map(|surface| {
            let kind = draws::Kind {
                key: models.key(surface.material),
                facing,
                material: surface.material,
                mesh: surface.mesh,
                levels: surface.levels,
            };
            (kind, still)
        }));
        for unseen in &model.unseen {
            undrawn.add(*unseen);
        }
    }
    let extent = |still| models.get(stills.models[still]).extent;
    let lamps = lamps::lamps(&parsed.lamps, &stills, &things, extent)?;
    let stations = things::stations(&parsed, &stills, &things)?;
    let textures = &mut models.materials.textures;
    let decals = decals::decals(files, project, &parsed.objects, textures, &mut undrawn)?;
    let settings = weather::settings(project, &parsed)?;
    let weather = weather::weather(files, project, (&parsed.look, settings), textures)?;
    let drawn = stills.boxes.around();
    let of_map = (&parsed, settings);
    let ambient = ambient::ambient(files, project, of_map, &objects, drawn, textures)?;
    let of_objects = (stations, objects, ambient);
    Ok(Built {
        map: models.finish(stills, rows, lamps, of_objects, decals, weather)?,
        undrawn,
    })
}

/// What one sees of an object.
fn seen(kind: &Kind<'_>) -> Option<Object> {
    Some(match kind {
        Kind::AmbientVolume => Object::AmbientVolume,
        Kind::HumanNpc => Object::Person,
        Kind::Light => Object::Lamp,
        Kind::LpvOccluder => Object::LightBlocker,
        Kind::Moving(_) => Object::Moving,
        Kind::Particle => Object::Particles,
        Kind::SkyAmbientOcclusion => Object::SkyOcclusion,
        Kind::Vegetation => Object::Grass,
        Kind::VolumeFog => Object::Fog,
        Kind::WireSet => Object::Wires,
        // `decals` says which of them are not in the map.
        Kind::Decal(_)
        | Kind::Environment(_)
        | Kind::AmbientLight { .. }
        | Kind::EnvironmentProbe(_) => return None,
        // Rules, spaces, sounds and paths. What one sees of an anomaly or a resupply box is objects of its own.
        Kind::Anomaly(_)
        | Kind::ArtefactContainer(_)
        | Kind::Damage(_)
        | Kind::Ladder
        | Kind::ObjectSound
        | Kind::Protection(_)
        | Kind::Resupply(_)
        | Kind::Space(_)
        | Kind::SpawnBox(_)
        | Kind::Track
        | Kind::VolumetricSound => return None,
    })
}
