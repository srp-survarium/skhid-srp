// SPDX-License-Identifier: GPL-3.0-or-later
//! One property of the picture's surfaces at a time, as a picture for people, over the game's own.

use std::fmt::Write;

use crate::bind::{Binding, Bound, Group, Reads, Stages};
use crate::shared::Shared;
use crate::target::Target;
use crate::{choice, library};

choice! {
    /// What is shown. It is the override `SHOW`. Where nothing is drawn, each has the same loud colour.
    pub enum Show: SHOW {
        /// The front or the back of a still model.
        Kind = KIND,
        Still = STILL,
        Model = MODEL,
        /// Of detail.
        Level = LEVEL,
        Depth = DEPTH,
        /// As it is stored: encoded.
        Albedo = ALBEDO,
        /// The world's axes x, y and z as red, green and blue, 0.5 for 0.
        Normal = NORMAL,
        Roughness = ROUGHNESS,
        /// Encoded, as the shares of light that it and the next two are.
        Fresnel = FRESNEL,
        Specular = SPECULAR,
        /// What the finish has to work with: more than 1 is white here.
        Light = LIGHT,
        Translucency = TRANSLUCENCY,
        /// What light comes to a surface from all sides, whatever its colour and without what it mirrors. More than 1 is
        /// white here too. The pass `ambient` gives it in the place of what it adds.
        Ambient = AMBIENT,
    }
}

impl Show {
    pub const ALL: [Self; 13] = [
        Self::Kind,
        Self::Still,
        Self::Model,
        Self::Level,
        Self::Depth,
        Self::Albedo,
        Self::Normal,
        Self::Roughness,
        Self::Fresnel,
        Self::Specular,
        Self::Light,
        Self::Translucency,
        Self::Ambient,
    ];
}

pub const VERTEX: &str = "whole";
pub const PIXEL: &str = "show";

pub const TARGET: Target = Target::Picture;

/// The groups by their index: the picture's, the pass's. `reads` is what the pass declares to read.
pub fn groups(reads: &[Reads]) -> [Group; 2] {
    // Of each still model, for those views that colour by it. Red is the lowest byte.
    let colours = Binding {
        name: "colours",
        seen_by: Stages::Pixel,
        bound: Bound::Rows {
            wgsl: u32::WGSL,
            size: size_of::<u32>(),
        },
    };
    [
        Group {
            index: 0,
            bindings: vec![colours],
        },
        Group::of_reads(1, reads),
    ]
}

/// The module. It is no WGSL where `reads` lacks a target that a program reads.
pub fn source(reads: &[Reads]) -> String {
    let mut text = String::new();
    Show::CHOICE.declare(&mut text);
    _ = writeln!(text, "override {}: u32;", Show::CHOICE.list);
    for group in groups(reads) {
        group.declare(&mut text);
    }
    text + &library() + include_str!("../wgsl/show.wgsl")
}
