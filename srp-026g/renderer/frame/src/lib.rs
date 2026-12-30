// SPDX-License-Identifier: GPL-3.0-or-later
//! What a frame is, without a graphics card: which passes there are and what each reads and writes ([`pass`]), what
//! follows from that ([`plan`]), from where the picture is taken ([`camera`]), and what of the map is in it, at which
//! level of detail ([`Frame`]).

#![forbid(unsafe_code)]

pub mod camera;
mod colours;
mod frame;
pub mod level;
pub mod pass;
pub mod plan;

pub use camera::{Camera, Eye, Lens, Size};
pub use frame::{Frame, Paint, Shot, Stripes};
pub use level::Detail;
pub use pass::{Pass, PassId, Read, Write, passes};
pub use plan::{Plan, PlanError};
