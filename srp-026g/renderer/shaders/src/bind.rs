// SPDX-License-Identifier: GPL-3.0-or-later
//! What a pipeline is given and gives back, each as one list. The same list declares it in WGSL and tells the crate
//! `gpu` how to lay it out. No type of wgpu is here.

use std::fmt::Write;

use crate::shared::Struct;

/// A bind group's layout. A binding's number is its place in the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub index: u32,
    pub bindings: Vec<Binding>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Binding {
    pub name: &'static str,
    pub seen_by: Stages,
    pub bound: Bound,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stages {
    Vertex,
    Pixel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bound {
    /// One value in a uniform buffer.
    Value(&'static Struct),
    /// As many as there are in a storage buffer that is only read. `size` is of one, in bytes.
    Rows {
        wgsl: &'static str,
        size: usize,
    },
    /// Flat, of floats, read through a filter.
    Texture,
    Sampler(Filter),
}

/// The game's samplers (`register_samplers`, 0x157730). Both repeat the texture, blend between its mips and add nothing
/// to the mip that the card chooses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Filter {
    /// `s_anisotropic`: up to 8 reads along the longer side of a pixel's place in the texture.
    Anisotropic,
    /// `s_base` and `s_linear`.
    Linear,
}

impl Filter {
    /// The name of a sampler in every group that has one.
    pub fn name(self) -> &'static str {
        match self {
            Self::Anisotropic => "anisotropic",
            Self::Linear => "linear",
        }
    }
}

impl Group {
    pub(crate) fn declare(&self, into: &mut String) {
        for (number, Binding { name, bound, .. }) in self.bindings.iter().enumerate() {
            _ = write!(into, "@group({}) @binding({number}) ", self.index);
            _ = match bound {
                Bound::Value(of) => writeln!(into, "var<uniform> {name}: {};", of.name),
                Bound::Rows { wgsl, .. } => {
                    writeln!(into, "var<storage, read> {name}: array<{wgsl}>;")
                }
                Bound::Texture => writeln!(into, "var {name}: texture_2d<f32>;"),
                Bound::Sampler(_) => writeln!(into, "var {name}: sampler;"),
            };
        }
        into.push('\n');
    }
}

/// A vertex buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stream {
    pub steps: Steps,
    /// Each begins where the one before ends, and the stream has nothing else.
    pub attributes: &'static [Attribute],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Steps {
    ByVertex,
    ByInstance,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Attribute {
    pub name: &'static str,
    pub format: VertexFormat,
}

/// By WebGPU's names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VertexFormat {
    Float32x3,
    Float16x2,
    Unorm8x4,
    Uint32,
}

impl VertexFormat {
    pub const fn bytes(self) -> usize {
        match self {
            Self::Float32x3 => 12,
            Self::Float16x2 | Self::Unorm8x4 | Self::Uint32 => 4,
        }
    }

    fn wgsl(self) -> &'static str {
        match self {
            Self::Float32x3 => "vec3f",
            Self::Float16x2 => "vec2f",
            Self::Unorm8x4 => "vec4f",
            Self::Uint32 => "u32",
        }
    }
}

impl Stream {
    pub fn stride(&self) -> usize {
        (self.attributes.iter()).map(|a| a.format.bytes()).sum()
    }
}

/// Declares the vertices of `streams`. An attribute's location is its place in all of them.
pub(crate) fn declare_vertex(name: &str, streams: &[Stream], into: &mut String) {
    let attributes = streams.iter().flat_map(|stream| stream.attributes);
    let members = attributes.map(|a| (a.name, a.format.wgsl()));
    declare_places(name, members, into);
}

/// A picture that a pixel program writes. Its location is its place in the pass's list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub name: &'static str,
    pub format: TargetFormat,
}

/// By WebGPU's names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetFormat {
    R32Uint,
    R32Float,
    Rg8Unorm,
    Rg16Float,
    Rgba8Unorm,
    Rgba16Float,
}

impl TargetFormat {
    fn wgsl(self) -> &'static str {
        match self {
            Self::R32Uint => "u32",
            Self::R32Float => "f32",
            Self::Rg8Unorm | Self::Rg16Float => "vec2f",
            Self::Rgba8Unorm | Self::Rgba16Float => "vec4f",
        }
    }
}

pub(crate) fn declare_targets(name: &str, targets: &[Target], into: &mut String) {
    let members = targets.iter().map(|t| (t.name, t.format.wgsl()));
    declare_places(name, members, into);
}

fn declare_places(
    name: &str,
    members: impl Iterator<Item = (&'static str, &'static str)>,
    into: &mut String,
) {
    _ = writeln!(into, "struct {name} {{");
    for (location, (name, wgsl)) in members.enumerate() {
        _ = writeln!(into, "    @location({location}) {name}: {wgsl},");
    }
    _ = writeln!(into, "}}\n");
}
