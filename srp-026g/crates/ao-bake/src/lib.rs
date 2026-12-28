//! Bakes a map's ambient occlusion grid (`ao-grid`) from the static geometry of its project in the game's
//! `resources.db` (docs/notes/baked-ao.md).
// One module, `card`, allows it.
#![deny(unsafe_code)]

pub mod bake;
pub mod bc6h;
pub mod blocks;
pub mod bvh;
pub mod card;
pub mod charts;
pub mod check;
pub mod dds;
pub mod eyes;
pub mod games;
pub mod join;
pub mod kept;
pub mod lights;
pub mod look;
pub mod math;
pub mod movers;
pub mod packing;
pub mod paint;
pub mod picture;
pub mod probes;
pub mod scene;
pub mod shine;
pub mod sky;
pub mod slots;
pub mod surface;
pub mod texels;
pub mod threads;
pub mod verify;
pub mod volume;

/// What this program's bakes are: the SHA-256 of its sources (`build.rs`), in hexadecimal.
pub const RULE: &str = env!("AO_BAKE_RULE");
