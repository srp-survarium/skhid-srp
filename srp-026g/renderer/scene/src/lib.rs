// SPDX-License-Identifier: GPL-3.0-or-later
//! What a still map is, in memory, the way a frame reads it.
//!
//! [`build`] makes a [`Map`] of a project's files in one pass, with every model, mesh, material and texture taken once.
//! A thing is an index of its table ([`ids`]), what is known of it lies in columns by that index, and what is drawn is
//! one sorted list ([`draws`]). A map is written once and then only read. What stands in the project and is not in the
//! map is in [`Undrawn`] beside it, by kind and number.
//!
//! What a match changes of it is in [`Changing`]: which things are shown and lit now, after which lamps are broken and
//! which battery stations are in play.

pub mod air;
pub mod ambient;
mod build;
pub mod cells;
mod changing;
pub mod decals;
pub mod draws;
mod error;
pub mod finish;
pub mod geometry;
pub mod ids;
pub mod lamps;
mod map;
pub mod material;
pub mod space;
pub mod texture;
pub mod things;
mod undrawn;
pub mod weather;

pub use build::{Built, build};
pub use changing::{Changing, Condition, Event, Placed, Station, StillWhole, There};
pub use error::{MapError, TooMany};
pub use map::{Map, ModelName, Names, Stills};
pub use undrawn::{Effect, NoFile, Object, Part, Undrawn, Unseen};
