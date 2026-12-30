// SPDX-License-Identifier: GPL-3.0-or-later
//! What a shader finds in a material's textures, texel by texel: to hold the upload to the files. No frame draws it.

use std::fmt::Write;

use crate::library;
use crate::shared::SharedStruct;
use crate::surface::{self, Slot, SurfaceRow};

pub const VERTEX: &str = "corner";
pub const PIXEL: &str = "texel";
/// The override with the slot's number.
pub const SLOT: &str = "SLOT";
/// How many texels one draw shows along each side.
pub const SIDE: u32 = 256;

/// A square of a mip, as the number of an instance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Square {
    /// Under 16.
    pub mip: u32,
    /// In squares, each under 256.
    pub at: [u32; 2],
}

impl Square {
    pub fn instance(self) -> u32 {
        self.mip | self.at[0] << 4 | self.at[1] << 12
    }
}

/// The module. Its group is the material's of [`surface::groups`].
pub fn source() -> String {
    let mut text = String::new();
    SurfaceRow::STRUCT.declare(&mut text);
    surface::Mask::CHOICE.declare(&mut text);
    let [.., material] = surface::groups();
    material.declare(&mut text);
    _ = writeln!(
        text,
        "override {SLOT}: u32;\nconst TEXELS_SIDE: u32 = {SIDE}u;"
    );
    _ = writeln!(
        text,
        "fn texel_of_slot(at: vec2u, mip: u32) -> vec4f {{\n    switch {SLOT} {{"
    );
    for (number, slot) in Slot::ALL.iter().enumerate() {
        let name = slot.name();
        _ = writeln!(
            text,
            "        case {number}u: {{ return textureLoad({name}, at, mip); }}"
        );
    }
    _ = writeln!(
        text,
        "        default: {{ return vec4f(-1.0); }}\n    }}\n}}\n"
    );
    text + &library() + include_str!("../wgsl/texels.wgsl")
}
