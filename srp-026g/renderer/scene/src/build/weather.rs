// SPDX-License-Identifier: GPL-3.0-or-later
use game_files::project::{Kind, Look, Project};
use game_files::texture::{Format, Shape};
use game_files::weather::Weather as Settings;
use game_files::{Files, Path, Texture, TextureName};
use shaders::finish::CUBE_SIDE;
use shaders::sky::{BySlot, Slot};

use super::materials::Textures;
use crate::MapError;
use crate::finish::Cube;
use crate::weather::{self, Unread, Weather};

/// Those of the map's one `environment`.
pub fn settings<'project, 'bytes>(
    path: &Path,
    project: &'project Project<'bytes>,
) -> Result<&'project Settings<'bytes>, MapError> {
    let mut all = (project.objects.iter()).filter_map(|object| match &object.kind {
        Kind::Environment(weather) => Some(&**weather),
        _ => None,
    });
    let (Some(settings), None) = (all.next(), all.next()) else {
        let project = path.clone();
        return Err(MapError::NotOneWeather { project });
    };
    Ok(settings)
}

pub fn weather(
    files: &mut impl Files,
    path: &Path,
    (look, settings): (&Look, &Settings<'_>),
    textures: &mut Textures,
) -> Result<Weather, MapError> {
    let (row, air, finish) = weather::numbers(look, settings).map_err(|unread| {
        let project = path.clone();
        match unread {
            Unread::NoLight(colour) => MapError::NoLight {
                by: project,
                colour,
            },
            Unread::V021d => MapError::SkyOf021d { project },
            Unread::TwoLayers => MapError::TwoLayersOf011 { project },
        }
    })?;

    let clouds = &settings.clouds;
    let mut of_slots = BySlot::new(|_| None);
    for (slot, name) in [
        (
            Slot::Stratosphere,
            clouds.stratosphere.as_ref().map(|layer| &layer.texture),
        ),
        (
            Slot::Clouds,
            clouds.low.as_ref().map(|layer| &layer.texture),
        ),
        (Slot::CloudNormals, clouds.normals.as_ref()),
    ] {
        of_slots[slot] = textures.of(files, path, slot.name(), name)?;
    }
    let cube = match &settings.finish.grading {
        Some(name) => cube(files, path, name)?,
        None => Cube::neutral(),
    };
    Ok(Weather {
        row,
        air,
        textures: of_slots,
        finish,
        cube,
        sharpen: settings.finish.sharpen.unwrap_or(1.0),
    })
}

fn cube(files: &mut impl Files, by: &Path, name: &TextureName<'_>) -> Result<Cube, MapError> {
    let file = name.path();
    if files.stamp(&file).is_none() {
        let by = by.clone();
        return Err(MapError::NoFile { by, file });
    }
    let mut bytes = Vec::new();
    let texture = Texture::parse(&file, files.read(&file, &mut bytes)?)?;
    let cube = match texture.shape() {
        Shape::Volume { depth } => {
            let sides = [texture.width(), texture.height(), depth.get()];
            sides == [CUBE_SIDE; 3] && texture.format() == Format::Bgra8
        }
        Shape::Flat | Shape::Cube => false,
    };
    let colours = (texture.mip(0, 0).filter(|_| cube)).map(|mip| mip.texels.as_chunks().0.into());
    colours.map(Cube).ok_or(MapError::NoCube { file })
}
