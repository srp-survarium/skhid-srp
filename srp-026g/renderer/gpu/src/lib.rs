// SPDX-License-Identifier: GPL-3.0-or-later
//! The only crate that calls wgpu. [`Renderer::prepare`] puts a map on a card with everything that a picture of it can
//! need, or says by name what does not fit; [`Renderer::draw`] then draws a [`Frame`](frame::Frame) and makes nothing.
//!
//! It opens no file, window or clock: a host reads the files and makes the window.

#![forbid(unsafe_code)]

mod budget;
mod card;
mod decals;
mod full_screen;
mod layout;
mod limits;
mod pipelines;
mod renderer;
mod screen;
mod still;
mod texels;
mod uploads;
mod window;

pub use budget::{Budget, Kind};
pub use card::{Card, CardError, Choice};
pub use limits::OverLimit;
pub use renderer::{Host, PrepareError, Renderer};
pub use screen::Read;
pub use texels::Texels;
pub use window::{Shown, Window, WindowError};
