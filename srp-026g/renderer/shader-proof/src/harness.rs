// SPDX-License-Identifier: GPL-3.0-or-later
//! One of the renderer's sources made ready for a compute program: its bindings become variables of the module, and a
//! texture answers from a list and writes down what it was asked.

use anyhow::{Result, ensure};
use shaders::bind::Filter;
use shaders::shared::Struct;

/// A place in the source's text and what stands there instead.
pub type Change = (&'static str, &'static str);

/// What is proven of one source.
pub struct Proof {
    pub source: String,
    /// How a line of a binding begins that becomes a variable. The proof uses no others.
    pub bindings: &'static str,
    /// Those variables.
    pub variables: &'static str,
    /// The textures by their numbers.
    pub slots: Vec<&'static str>,
    /// What a program is given for each time that it runs.
    pub given: Struct,
    /// What asks our functions: a program `prove`.
    pub main: &'static str,
}

const ANSWERS: &str = "
var<private> texels: array<vec4f, SLOTS>;
// Coordinates, the filter's number, how many times.
var<private> asked: array<vec4f, SLOTS>;

fn answer(slot: u32, filter_number: u32, uv: vec2f) -> vec4f {
    asked[slot] = vec4f(uv, f32(filter_number), asked[slot].w + 1.0);
    return texels[slot];
}

// The filters of these repeat the texture's edge past it.
fn answer_in_the_picture(slot: u32, filter_number: u32, uv: vec2f, to_the_right: vec2f, down: vec2f) -> vec4f {
    return answer(slot, filter_number, saturate(uv));
}

";

impl Proof {
    /// The program with `changes` in the renderer's part of it.
    pub fn program(self, changes: &[Change]) -> Result<String> {
        let mut source = self.source;
        for (from, to) in changes {
            ensure!(source.contains(from), "the source has no longer {from:?}");
            source = source.replace(from, to);
        }
        let mut source: String = (source.lines())
            .filter(|line| !line.starts_with(self.bindings))
            .flat_map(|line| [line, "\n"])
            .collect();
        source = source.replace("textureSample(", "answer(");
        source = source.replace("textureSampleGrad(", "answer_in_the_picture(");
        for (number, slot) in self.slots.iter().enumerate() {
            source += &format!("const {slot}: u32 = {number}u;\n");
        }
        for filter in [
            Filter::Anisotropic,
            Filter::Linear,
            Filter::AnisotropicToEdge,
            Filter::LinearToEdge,
        ] {
            source += &format!("const {}: u32 = {}u;\n", filter.name(), filter as u32);
        }
        source += &format!("const SLOTS: u32 = {}u;\n", self.slots.len());
        source += ANSWERS;
        source += self.variables;
        self.given.declare(&mut source);
        Ok(source + self.main)
    }
}

/// `surface.wgsl` with `changes`.
pub fn surface(changes: &[Change], given: Struct, main: &'static str) -> Result<String> {
    let slots = shaders::surface::Slot::ALL;
    let proof = Proof {
        source: shaders::surface::source(),
        bindings: "@group(",
        variables: "
var<private> moment: Moment;
var<private> view: View;
var<private> row: SurfaceRow;
var<private> stills: array<mat3x4f, 1>;
",
        slots: slots.map(|slot| slot.name()).to_vec(),
        given,
        main,
    };
    proof.program(changes)
}
