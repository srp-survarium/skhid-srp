// SPDX-License-Identifier: GPL-3.0-or-later
use std::collections::HashMap;

use game_files::mesh::{Layout, Mesh, MeshProperties};
use game_files::model::{Extent, LevelRule, Model, ModelProperties};
use game_files::{Asked, Files, Path, ReadError, Stamp, StillName, Text};
use shaders::surface::SurfaceKey;

use super::materials::Materials;
use crate::ambient::Ambient;
use crate::decals::{Decals, Looks};
use crate::draws::{Draws, Kind, Level, Levels};
use crate::geometry::{Meshes, Taken};
use crate::ids::{Column, LampId, LookId, MaterialId, MeshId, ModelId, StationId, StillId};
use crate::lamps::Lamps;
use crate::space::OwnBox;
use crate::things::{Objects, Thing};
use crate::weather::Weather;
use crate::{Map, MapError, ModelName, Names, Stills, TooMany, Undrawn, Unseen};

/// The models taken so far, and all they are made of.
#[derive(Default)]
pub struct Models {
    by_name: HashMap<Asked<StillName<'static>>, ModelId>,
    models: Column<ModelId, Placeable>,
    names: Column<ModelId, ModelName>,
    by_bytes: HashMap<(Stamp, Layout), Taken>,
    meshes: Meshes,
    mesh_names: Column<MeshId, Path>,
    pub materials: Materials,
    /// Holds a mesh file while it is taken in.
    file: Vec<u8>,
}

/// What placing a model needs of it.
pub struct Placeable {
    rule: LevelRule,
    /// Holds every vertex of [`Self::surfaces`].
    pub extent: OwnBox,
    pub surfaces: Vec<Surface>,
    /// What its surfaces have besides.
    pub unseen: Vec<Unseen>,
}

/// A solid surface, once for all levels at which it is drawn.
pub struct Surface {
    pub mesh: MeshId,
    pub material: MaterialId,
    pub levels: Levels,
}

impl Models {
    pub fn get(&self, model: ModelId) -> &Placeable {
        &self.models[model]
    }

    pub fn key(&self, material: MaterialId) -> SurfaceKey {
        self.materials.columns.keys[material]
    }

    /// The model as a project asks for it, read when it is asked for first.
    pub fn take(
        &mut self,
        files: &mut impl Files,
        asked: &Asked<StillName<'_>>,
        undrawn: &mut Undrawn,
    ) -> Result<ModelId, MapError> {
        let asked = Asked {
            model: asked.model.clone().into_owned(),
            variant: asked.variant,
        };
        if let Some(model) = self.by_name.get(&asked) {
            return Ok(*model);
        }
        let row = self.read(files, &asked, undrawn)?;
        let model = self.models.push(row)?;
        self.names.push(ModelName {
            path: asked.model.path(),
            variant: asked.variant,
        })?;
        self.by_name.insert(asked, model);
        Ok(model)
    }

    fn read(
        &mut self,
        files: &mut impl Files,
        asked: &Asked<StillName<'_>>,
        undrawn: &mut Undrawn,
    ) -> Result<Placeable, MapError> {
        let name = &asked.model;
        let mut settings = Vec::new();
        let path = name.path();
        let model = Model::parse(&path, files.read(&path, &mut settings)?)?;
        let mut small = Vec::new();
        let path = name.properties();
        let properties = ModelProperties::parse(&path, files.read(&path, &mut small)?)?;

        let mut placeable = Placeable {
            rule: model.rule,
            // The game joins its surfaces' boxes to the model's (0x158630), and so do we, that a level changes where it
            // did. The files round them to a millimetre or worse, so the vertices are joined too.
            extent: match properties.extent {
                Extent::Measured(corners) => OwnBox::of(&corners),
                Extent::TenthOfAMetre => OwnBox {
                    least: [-0.1; 3],
                    most: [0.1; 3],
                },
            },
            surfaces: Vec::new(),
            unseen: Vec::new(),
        };
        for (surface, levels) in drawn(model.levels()) {
            let material =
                (model.material(surface, asked.variant)).ok_or_else(|| MapError::NoMaterial {
                    model: name.path(),
                    variant: asked.variant,
                    surface: surface.to_owned(),
                })?;
            let path = name.mesh_properties(surface)?;
            let of_mesh = MeshProperties::parse(&path, files.read(&path, &mut small)?)?;
            placeable.extent.join(&OwnBox::of(&of_mesh.corners));

            let look = (self.materials).take(files, material, &name.path(), undrawn)?;
            placeable.unseen.extend(&look.unseen);
            if let Some(material) = look.solid {
                let taken = self.mesh(files, &name.mesh(surface)?, of_mesh.layout)?;
                if let Some(filled) = &taken.filled {
                    placeable.extent.join(filled);
                }
                placeable.surfaces.push(Surface {
                    mesh: taken.mesh,
                    material,
                    levels,
                });
            }
        }
        Ok(placeable)
    }

    fn mesh(
        &mut self,
        files: &mut impl Files,
        path: &Path,
        layout: Layout,
    ) -> Result<Taken, MapError> {
        let stamp = (files.stamp(path)).ok_or_else(|| ReadError::NoSuchFile(path.clone()))?;
        if let Some(taken) = self.by_bytes.get(&(stamp, layout)) {
            return Ok(*taken);
        }
        let mesh = Mesh::parse(path, layout, files.read(path, &mut self.file)?)?;
        let taken = self.meshes.push(path, &mesh)?;
        self.mesh_names.push(path.clone())?;
        self.by_bytes.insert((stamp, layout), taken);
        Ok(taken)
    }

    pub fn finish(
        self,
        stills: Stills,
        rows: Vec<(Kind, StillId)>,
        (lamps, names_of_lamps): (Lamps, Column<LampId, String>),
        (stations, objects, ambient): (Column<StationId, Box<[Thing]>>, Objects, Ambient),
        (decals, looks, names_of_looks): (Decals, Looks, Column<LookId, Path>),
        weather: Weather,
    ) -> Result<Map, TooMany> {
        let geometry = self.meshes.finish()?;
        let materials = self.materials;
        let draws = Draws::sort(rows, |kind| {
            let casts = materials.columns.casts[kind.material];
            (geometry.colours_of(kind.mesh), casts)
        })?;
        Ok(Map {
            stills,
            rules: self.models.map(|_, model| model.rule),
            lamps,
            stations,
            objects,
            draws,
            decals,
            looks,
            geometry,
            materials: materials.columns,
            textures: materials.textures.rows,
            classes: materials.textures.classes,
            names: Names {
                models: self.names,
                meshes: self.mesh_names,
                materials: materials.names,
                looks: names_of_looks,
                textures: materials.textures.names,
                lamps: names_of_lamps,
            },
            weather,
            ambient,
        })
    }
}

/// Each surface that a level names, and the levels it is drawn at. The game draws a level without surfaces as the one
/// before it (0x16F3E6..0x16F40D).
fn drawn<'model>(levels: &'model [Vec<Text<'_>>; 3]) -> Vec<(&'model str, Levels)> {
    let mut surfaces = Vec::<(&str, Levels)>::new();
    let mut shown = &levels[0];
    for (level, own) in Level::ALL.into_iter().zip(levels) {
        if !own.is_empty() {
            shown = own;
        }
        for surface in shown {
            match surfaces.iter_mut().find(|(named, _)| named == surface) {
                Some((_, levels)) => *levels = levels.and(level),
                None => surfaces.push((surface, Levels::only(level))),
            }
        }
    }
    surfaces
}
