//! Bakes a map's ambient occlusion grid (`ao-grid`) from the static geometry of its project in the game's
//! `resources.db` (docs/notes/baked-ao.md).
#![forbid(unsafe_code)]

pub mod bake;
pub mod blocks;
pub mod bvh;
pub mod charts;
pub mod dds;
pub mod math;
pub mod movers;
pub mod picture;
pub mod scene;
pub mod surface;
pub mod texels;
pub mod verify;
pub mod volume;
