// SPDX-License-Identifier: GPL-3.0-or-later
use game_files::{ParseError, Path, PathError, ReadError, Variant};
use thiserror::Error;

/// Why a project is no [`Map`](crate::Map).
#[derive(Debug, Error)]
pub enum MapError {
    #[error(transparent)]
    Read(#[from] ReadError),
    #[error(transparent)]
    Parse(#[from] ParseError),
    #[error(transparent)]
    TooMany(#[from] TooMany),
    #[error("{by} names {file}, and no archive has it")]
    NoFile { by: Path, file: Path },
    /// A surface's name that no folder can have.
    #[error(transparent)]
    Surface(#[from] PathError),
    #[error("{model}: its materials {} have none for the surface `{surface}`", variant.number())]
    NoMaterial {
        model: Path,
        variant: Variant,
        surface: String,
    },
    #[error("{mesh}: its vertices hang from bones, and the model stands still")]
    Skinned { mesh: Path },
    #[error("{mesh}: vertex {vertex} is at no finite place")]
    NoPlace { mesh: Path, vertex: usize },
    #[error("{material}: {texture} for {slot:?} is no flat picture")]
    NotFlat {
        material: Path,
        slot: Slot,
        texture: Path,
    },
    /// The game would make a light of it that is no number.
    #[error("{material}: the colour {colour:?} is less than black")]
    NoColour { material: Path, colour: [f32; 3] },
    /// Such a model has no thickness, and its normals no direction.
    #[error("{project}: render_visuals[{still}], {model}, has a scale of 0")]
    Flat {
        project: Path,
        still: usize,
        model: Path,
    },
}

/// The map has more of something than its tables are made for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[error("more than {most} {what}")]
pub struct TooMany {
    pub what: &'static str,
    pub most: usize,
}

/// What a material uses a texture for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Slot {
    Base,
    TintMask,
    Holes,
    SecondBase,
    SecondNormal,
    WeightMask,
    Roughness,
    Fresnel,
    Specular,
    Normal,
    DetailNormal,
    DetailColour,
    Translucency,
    Emission,
    Relief,
    BlendedNormal,
    BlendedBase,
    Waves,
}
