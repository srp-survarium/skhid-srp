// SPDX-License-Identifier: GPL-3.0-or-later
//! What a pipeline is given and gives back, each as one list. The same list declares it in WGSL and tells the crate
//! `gpu` how to lay it out. No type of wgpu is here.

use std::fmt::Write;

use crate::shared::{Shared, Struct};
use crate::target::Target;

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
    Both,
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
    /// The same with a depth.
    Volume,
    /// Any number of cubes of one size.
    Cubes,
    Written(Reads),
    Sampler(Filter),
}

impl Bound {
    pub(crate) fn rows<T: Shared>() -> Self {
        Self::Rows {
            wgsl: T::WGSL,
            size: size_of::<T>(),
        }
    }
}

/// What another pass has written.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Reads {
    /// At the pixel's own place and nowhere else, by `own_<name>(pixel)`.
    Own(Target),
    /// At any place, by `whole_<name>(pixel)`. It is 0 past the picture's edges.
    Whole(Target),
}

impl Reads {
    pub fn target(self) -> Target {
        match self {
            Self::Own(target) | Self::Whole(target) => target,
        }
    }

    /// Seen by the pixel program, by the target's name.
    fn binding(self) -> Binding {
        Binding {
            name: self.target().name(),
            seen_by: Stages::Pixel,
            bound: Bound::Written(self),
        }
    }
}

/// All blend between a texture's mips and add nothing to the mip that the card chooses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Filter {
    /// The game's `s_anisotropic` (`register_samplers`, 0x157730): up to 8 reads along the longer side of a pixel's place
    /// in the texture, which repeats.
    Anisotropic,
    /// `s_base` and `s_linear`. The texture repeats.
    Linear,
    /// For a texture that is one whole picture: past its edges there is more of the edge.
    AnisotropicToEdge,
    LinearToEdge,
    /// For a picture that goes around the map: its left edge goes on at the right one, and past its upper and lower edges
    /// there is more of them.
    AnisotropicAround,
    LinearAround,
}

impl Filter {
    /// The name of a sampler in every group that has one.
    pub fn name(self) -> &'static str {
        match self {
            Self::Anisotropic => "anisotropic",
            Self::Linear => "linear",
            Self::AnisotropicToEdge => "anisotropic_to_edge",
            Self::LinearToEdge => "linear_to_edge",
            Self::AnisotropicAround => "anisotropic_around",
            Self::LinearAround => "linear_around",
        }
    }
}

impl Group {
    /// What a pass reads.
    pub(crate) fn of_reads(index: u32, reads: &[Reads]) -> Self {
        Self {
            index,
            bindings: reads.iter().map(|read| read.binding()).collect(),
        }
    }

    pub(crate) fn declare(&self, into: &mut String) {
        for (number, Binding { name, bound, .. }) in self.bindings.iter().enumerate() {
            _ = write!(into, "@group({}) @binding({number}) ", self.index);
            _ = match bound {
                Bound::Value(of) => writeln!(into, "var<uniform> {name}: {};", of.name),
                Bound::Rows { wgsl, .. } => {
                    writeln!(into, "var<storage, read> {name}: array<{wgsl}>;")
                }
                Bound::Texture => writeln!(into, "var {name}: texture_2d<f32>;"),
                Bound::Volume => writeln!(into, "var {name}: texture_3d<f32>;"),
                Bound::Cubes => writeln!(into, "var {name}: texture_cube_array<f32>;"),
                Bound::Sampler(_) => writeln!(into, "var {name}: sampler;"),
                Bound::Written(Reads::Own(target)) => target.declare_own(name, into),
                Bound::Written(Reads::Whole(target)) => target.declare_whole(name, into),
            };
        }
        into.push('\n');
    }
}

/// A vertex buffer. Its attributes lie one after another and it has nothing else.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stream {
    Positions,
    /// The three directions are bytes in the order z, y, x and one unused, as in the files.
    Directions,
    /// White for a mesh without colours: its alpha is the weight of a surface's first layer and dims what it emits.
    Colours,
    /// Which still model an instance is: its row in `stills`. Under 2^28.
    Stills,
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

const fn attribute(name: &'static str, format: VertexFormat) -> Attribute {
    Attribute { name, format }
}

impl Stream {
    pub fn steps(self) -> Steps {
        match self {
            Self::Positions | Self::Directions | Self::Colours => Steps::ByVertex,
            Self::Stills => Steps::ByInstance,
        }
    }

    pub const fn attributes(self) -> &'static [Attribute] {
        const POSITIONS: &[Attribute] = &[attribute("position", VertexFormat::Float32x3)];
        const DIRECTIONS: &[Attribute] = &[
            attribute("normal", VertexFormat::Unorm8x4),
            attribute("tangent", VertexFormat::Unorm8x4),
            attribute("binormal", VertexFormat::Unorm8x4),
            attribute("uv", VertexFormat::Float16x2),
        ];
        const COLOURS: &[Attribute] = &[attribute("colour", VertexFormat::Unorm8x4)];
        const STILLS: &[Attribute] = &[attribute("still", VertexFormat::Uint32)];
        match self {
            Self::Positions => POSITIONS,
            Self::Directions => DIRECTIONS,
            Self::Colours => COLOURS,
            Self::Stills => STILLS,
        }
    }

    /// In bytes.
    pub fn stride(self) -> usize {
        (self.attributes().iter()).map(|a| a.format.bytes()).sum()
    }
}

/// Declares the vertices of `streams`. An attribute's location is its place in all of them.
pub(crate) fn declare_vertex(name: &str, streams: &[Stream], into: &mut String) {
    let attributes = streams.iter().flat_map(|stream| stream.attributes());
    let members = attributes.map(|a| (a.name, a.format.wgsl()));
    declare_places(name, members, into);
}

pub(crate) fn declare_targets(name: &str, targets: &[Target], into: &mut String) {
    let members = targets.iter().map(|t| (t.name(), t.format().wgsl()));
    declare_places(name, members, into);
}

/// Of a program whose colours are blended over what is there, by their fourth numbers.
pub(crate) fn declare_blended_targets(name: &str, targets: &[Target], into: &mut String) {
    let members = targets.iter().map(|t| (t.name(), "vec4f"));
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
