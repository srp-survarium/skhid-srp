// SPDX-License-Identifier: GPL-3.0-or-later
//! What a still map is, in memory, the way a frame reads it.
//!
//! [`build`] makes a [`Map`] of a project's files in one pass, with every model, mesh, material and texture taken once.
//! A thing is an index of its table ([`ids`]), what is known of it lies in columns by that index, and what is drawn is
//! one sorted list ([`draws`]). A map is written once and then only read. What stands in the project and is not in the
//! map is in [`Undrawn`] beside it, by kind and number.
//!
//! What a match changes of it, such as a broken lamp, is in [`Changing`]: which things are shown and lit now.

mod build;
mod changing;
pub mod draws;
mod error;
pub mod geometry;
pub mod ids;
pub mod lamps;
mod map;
pub mod material;
pub mod space;
pub mod texture;
mod undrawn;

pub use build::{Built, build};
pub use changing::{Changing, Condition, Event, Placed, StillWhole};
pub use error::{MapError, Slot, TooMany};
pub use map::{Map, ModelName, Names, Stills};
pub use undrawn::{Effect, NoFile, Object, Part, Undrawn, Unseen};
