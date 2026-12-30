// SPDX-License-Identifier: GPL-3.0-or-later
use game_files::model::LevelRule;
use game_files::{Path, Variant};

use crate::ambient::Ambient;
use crate::decals::{Decals, Looks};
use crate::draws::Draws;
use crate::geometry::Geometry;
use crate::ids::{
    ClassId, Column, LampId, LookId, MaterialId, MeshId, ModelId, StationId, StillId, TextureId,
};
use crate::lamps::Lamps;
use crate::material::Materials;
use crate::space::{WorldBoxes, WorldFromOwn};
use crate::texture::{Class, Texture};
use crate::things::{Objects, Thing};
use crate::weather::Weather;

/// The solid surfaces of the models that stand on a map, what is painted on them, and its weather.
///
/// Only [`build`](crate::build) makes one and nothing changes it, so every id in it is of a row that is there.
#[derive(Clone, Debug, PartialEq)]
pub struct Map {
    pub(crate) stills: Stills,
    pub(crate) rules: Column<ModelId, LevelRule>,
    pub(crate) lamps: Lamps,
    pub(crate) stations: Column<StationId, Box<[Thing]>>,
    pub(crate) objects: Objects,
    pub(crate) draws: Draws,
    pub(crate) decals: Decals,
    pub(crate) looks: Looks,
    pub(crate) geometry: Geometry,
    pub(crate) materials: Materials,
    pub(crate) textures: Column<TextureId, Texture>,
    pub(crate) classes: Column<ClassId, Class>,
    pub(crate) names: Names,
    pub(crate) weather: Weather,
    pub(crate) ambient: Ambient,
}

/// The placed models: all of the project's `render_visuals`, and what its stations show. All columns are of the same
/// ones.
///
/// Not all are seen at one time: a lamp stands here whole, broken and in pieces. [`Changing`](crate::Changing) says which
/// are.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stills {
    /// Each holds every vertex of its model as [`WorldFromOwn::place`] puts it. The wind is not in it.
    pub boxes: WorldBoxes<StillId>,
    pub models: Column<StillId, ModelId>,
    pub world: Column<StillId, WorldFromOwn>,
}

/// The files that things came from, for errors and for people. No pass reads them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Names {
    pub models: Column<ModelId, ModelName>,
    /// The first of the files with these bytes, as for textures.
    pub meshes: Column<MeshId, Path>,
    pub materials: Column<MaterialId, Path>,
    pub looks: Column<LookId, Path>,
    pub textures: Column<TextureId, Path>,
    /// Their keys in `srp_lamps`.
    pub lamps: Column<LampId, String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ModelName {
    pub path: Path,
    pub variant: Variant,
}

impl Map {
    pub fn stills(&self) -> &Stills {
        &self.stills
    }

    /// When a model goes over to its next level, by the middle or the outline of its placed box.
    pub fn rules(&self) -> &Column<ModelId, LevelRule> {
        &self.rules
    }

    pub fn lamps(&self) -> &Lamps {
        &self.lamps
    }

    /// What is there only while the station is in play. It can be nothing; no thing is of two.
    pub fn stations(&self) -> &Column<StationId, Box<[Thing]>> {
        &self.stations
    }

    pub fn objects(&self) -> &Objects {
        &self.objects
    }

    /// Of all placed models, seen now or not.
    pub fn draws(&self) -> &Draws {
        &self.draws
    }

    pub fn decals(&self) -> &Decals {
        &self.decals
    }

    pub fn looks(&self) -> &Looks {
        &self.looks
    }

    pub fn geometry(&self) -> &Geometry {
        &self.geometry
    }

    pub fn materials(&self) -> &Materials {
        &self.materials
    }

    pub fn textures(&self) -> &Column<TextureId, Texture> {
        &self.textures
    }

    pub fn classes(&self) -> &Column<ClassId, Class> {
        &self.classes
    }

    pub fn names(&self) -> &Names {
        &self.names
    }

    pub fn weather(&self) -> &Weather {
        &self.weather
    }

    /// Its columns are of the same things as those of [`Self::objects`].
    pub fn ambient(&self) -> &Ambient {
        &self.ambient
    }
}
