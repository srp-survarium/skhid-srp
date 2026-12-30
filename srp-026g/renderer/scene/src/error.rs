// SPDX-License-Identifier: GPL-3.0-or-later
use game_files::{ParseError, Path, PathError, ReadError, Variant};
use thiserror::Error;

use crate::material::NoLight;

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
    #[error("{by}: {texture} for {slot} is no flat picture")]
    NotFlat {
        by: Path,
        slot: &'static str,
        texture: Path,
    },
    #[error("{by}: {colour}")]
    NoLight { by: Path, colour: NoLight },
    #[error("{project}: it does not have one `environment`")]
    NotOneWeather { project: Path },
    #[error("{project}: its sky, fog and last picture are 0.21d's, which nothing here reads yet")]
    SkyOf021d { project: Path },
    /// The programs of 0.11e know the lower clouds alone.
    #[error("{project}: 0.11e's sky with a stratosphere")]
    TwoLayersOf011 { project: Path },
    #[error("{file} grades colours, and is no cube of 16 with 8 bits a colour")]
    NoCube { file: Path },
    #[error(
        "{file} is of a probe, and is no cube of 32 to 512 with mips down to 4, or for its light from all sides of 16"
    )]
    NoProbeCube { file: Path },
    #[error("{project}: client_objects[{number}] is a light in a box, and its scale has a 0")]
    FlatLight { project: Path, number: u32 },
    /// Such a model has no thickness, and its normals no direction.
    #[error("{project}: {list}[{number}], {model}, has a scale of 0")]
    Flat {
        project: Path,
        list: &'static str,
        number: usize,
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
