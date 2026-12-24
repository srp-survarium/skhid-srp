// SPDX-License-Identifier: GPL-3.0-or-later
use std::collections::BTreeMap;

use game_files::Path;

use crate::ids::{Column, MaterialId};

/// What one sees of the project in the game and [`Map`](crate::Map) does not have. Nothing else is left out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Undrawn {
    counts: BTreeMap<Unseen, u32>,
    pub(crate) parts: Column<MaterialId, Box<[Part]>>,
    no_file: Vec<NoFile>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Unseen {
    /// Counted by object of the project.
    Object(Object),
    /// Counted by surface of a placed model, whatever its level. One whose material has no stage `g_stage` is not in the
    /// map at all; one that has it is there without this effect.
    Effect(Effect),
    /// Counted like an effect. The surface is in the map without it.
    Part(Part),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Object {
    AmbientLight,
    AmbientVolume,
    /// Its box ends where the game's begins, or before that. The game divides by 0 and paints all that is behind it.
    DecalWithoutBox,
    /// Meant for things that move or for terrain alone.
    DecalNotForStills,
    /// Its material has no stage `decals`. The game draws nothing then (0x14DECC).
    DecalWithoutPaint,
    /// Sky, sun, fog and weather.
    Environment,
    Fog,
    Grass,
    Lamp,
    LightBlocker,
    /// A model that plays an animation where it stands.
    Moving,
    Particles,
    Person,
    Probe,
    SkyOcclusion,
    Wires,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Effect {
    Terrain,
    Decal,
    Glass,
    Smoke,
    Unlit,
    Fire,
    Sprite,
    ByAngle,
    Cone,
    Ball,
    Water,
    SkyDome,
    Sky,
    FalseTranslucency,
    OntoSphere,
    Distortion,
}

/// Parts of a solid surface's material that `shaders` has no program for yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Part {
    Tint,
    /// `use_olta`: holes by a pattern.
    Pattern,
    DetailColour,
    Rim,
    /// Textures that move.
    Drift,
    Relief,
    /// A second pair of textures laid over by the alpha of the vertex's colour.
    BlendedOver,
    Waves,
    Sequence,
    Displacement,
    /// The surface stands still instead.
    Wind,
    /// Light that goes through skin, a pass of its own.
    Skin,
}

/// A material names a texture that no archive has. What it is used for is off in the map.
#[derive(Clone, Debug, PartialEq)]
pub struct NoFile {
    pub material: Path,
    pub part: Part,
    pub texture: Path,
}

impl Undrawn {
    pub(crate) fn add(&mut self, unseen: Unseen) {
        *self.counts.entry(unseen).or_default() += 1;
    }

    pub(crate) fn lacks(&mut self, file: NoFile) {
        self.no_file.push(file);
    }

    /// Each kind that is there, and how many.
    pub fn counts(&self) -> impl Iterator<Item = (Unseen, u32)> {
        self.counts.iter().map(|(unseen, count)| (*unseen, *count))
    }

    /// What each material of the map asks for and is drawn without.
    pub fn parts(&self) -> &Column<MaterialId, Box<[Part]>> {
        &self.parts
    }

    pub fn no_file(&self) -> &[NoFile] {
        &self.no_file
    }
}
