//! Bakes a map's ambient occlusion grid (`ao-grid`) from the static geometry of its project in the game's
//! `resources.db` (docs/notes/baked-ao.md).
// One call, `beam::eight_wide`'s, allows it.
#![deny(unsafe_code)]
#![feature(portable_simd)]

pub mod bake;
pub mod beam;
pub mod blocks;
pub mod bvh;
pub mod charts;
pub mod dds;
pub mod eyes;
pub mod math;
pub mod movers;
pub mod picture;
pub mod reuse;
pub mod scene;
pub mod slots;
pub mod surface;
pub mod texels;
pub mod verify;
pub mod volume;
