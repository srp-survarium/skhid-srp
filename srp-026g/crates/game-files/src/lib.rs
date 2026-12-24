// SPDX-License-Identifier: GPL-3.0-or-later
//! The one definition of 0.26g's file formats.
//!
//! A host reads a file ([`Files`]) and hands its bytes to the parser of its format. What comes back is a whole value
//! that borrows from the bytes, or a [`ParseError`] with the file and the field. Every key of a file is a field here or
//! is named as unused; one that is neither is an error, as is an object, an effect or a number of a closed set that
//! nobody has seen.
//!
//! Numbers are the file's own bits in the file's own frame ([`space`]). A default is the game's, with the address where
//! it was read; a missing value without one is an error.

#![forbid(unsafe_code)]

pub mod ambient_lights;
#[cfg(test)]
mod build;
pub mod chunk;
mod config;
pub mod decals;
mod fault;
mod files;
pub mod lamps;
pub mod material;
pub mod mesh;
pub mod model;
mod names;
pub mod probes;
pub mod project;
pub mod skeleton;
pub mod space;
pub mod stations;
pub mod texture;
pub mod weather;

pub use ambient_lights::AmbientLight;
pub use config::Text;
pub use fault::{Fault, ParseError};
pub use files::{Files, Path, PathError, ReadError, Stamp};
pub use lamps::Lamps;
pub use material::Material;
pub use mesh::{Mesh, MeshProperties};
pub use model::{Model, ModelProperties};
pub use names::{Asked, MaterialName, SkeletonName, SkinnedName, StillName, TextureName, Variant};
pub use probes::Probe;
pub use project::Project;
pub use skeleton::{BindPose, Skeleton};
pub use texture::Texture;
pub use weather::Weather;
