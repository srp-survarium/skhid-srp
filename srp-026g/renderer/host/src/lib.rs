// SPDX-License-Identifier: GPL-3.0-or-later
//! What the renderer's tools share. Only hosts may use it: no other crate opens a file or asks the environment.

mod files;
pub mod processor;

pub use files::GameFiles;
