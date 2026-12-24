// SPDX-License-Identifier: GPL-3.0-or-later
//! The renderer's shaders, and what they share with the processor.
//!
//! The WGSL under `wgsl/` has the programs and nothing else: every `struct` of a buffer, every binding, every vertex
//! attribute and target, every switch and every list of numbers is declared from its Rust definition here, so there is
//! one of each. A module's `source()` is the whole text. naga reads all of them in a test, and the tool `shader-proof`
//! holds them to the programs that the game shipped.
//!
//! No graphics card and no file is touched here.

#![forbid(unsafe_code)]

pub mod ambient;
pub mod bind;
pub mod cells;
pub mod decal;
pub mod finish;
pub mod fresnel_069d;
pub mod present;
pub mod seen;
pub mod shared;
pub mod show;
pub mod sky;
pub mod slots;
pub mod surface;
pub mod target;
pub mod texels;
pub mod view;
pub mod weather;

/// What every module begins with, but for the types that it shares.
fn library() -> String {
    let mut text = String::new();
    seen::declare(&mut text);
    view::Depth::declare(&mut text);
    text + concat!(
        include_str!("../wgsl/lib/number.wgsl"),
        "\n",
        include_str!("../wgsl/lib/space.wgsl"),
        "\n",
        include_str!("../wgsl/lib/seen.wgsl"),
        "\n",
    )
}

/// The way from a pixel back into the map, for a module that has a [`view::View`] by the name `view`.
fn library_of_places() -> &'static str {
    concat!(include_str!("../wgsl/lib/place.wgsl"), "\n")
}
