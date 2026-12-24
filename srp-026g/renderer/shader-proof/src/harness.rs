// SPDX-License-Identifier: GPL-3.0-or-later
//! `surface.wgsl` made ready for a compute program: its bindings become variables of the module, and a texture answers
//! from a list and writes down what it was asked.

use anyhow::{Result, ensure};
use shaders::bind::Filter;
use shaders::shared::Struct;
use shaders::surface::{self, Slot};

/// A place in the source's text and what stands there instead.
pub type Change = (&'static str, &'static str);

const ANSWERS: &str = "
var<private> moment: Moment;
var<private> view: View;
var<private> row: SurfaceRow;
var<private> stills: array<mat3x4f, 1>;
var<private> texels: array<vec4f, SLOTS>;
// Coordinates, the filter's number, how many times.
var<private> asked: array<vec4f, SLOTS>;

fn answer(slot: u32, filter_number: u32, uv: vec2f) -> vec4f {
    asked[slot] = vec4f(uv, f32(filter_number), asked[slot].w + 1.0);
    return texels[slot];
}

";

/// The source with `changes`, the struct that `main` is given, and `main`.
pub fn compute(changes: &[Change], given: Struct, main: &str) -> Result<String> {
    let mut source = surface::source();
    for (from, to) in changes {
        ensure!(source.contains(from), "the source has no longer {from:?}");
        source = source.replace(from, to);
    }
    let mut source: String = (source.lines())
        .filter(|line| !line.starts_with("@group("))
        .flat_map(|line| [line, "\n"])
        .collect();
    source = source.replace("textureSample(", "answer(");
    for (number, slot) in Slot::ALL.iter().enumerate() {
        source += &format!("const {}: u32 = {number}u;\n", slot.name());
    }
    for filter in [Filter::Anisotropic, Filter::Linear] {
        source += &format!("const {}: u32 = {}u;\n", filter.name(), filter as u32);
    }
    source += &format!("const SLOTS: u32 = {}u;\n", Slot::ALL.len());
    source += ANSWERS;
    given.declare(&mut source);
    Ok(source + main)
}
