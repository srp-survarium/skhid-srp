// SPDX-License-Identifier: GPL-3.0-or-later
//! Solid surfaces: what a material's stage `g_stage` with the effect `g_stage_default` is drawn with (shaders.md, 2
//! and 3).
//!
//! Three total functions make everything from the parsed [`Surface`]: [`SurfaceKey::of`] what needs a pipeline of its
//! own, [`SurfaceRow::of`] the numbers, [`textures`] the textures. [`undrawn`] names what the material asks for and no
//! program here does yet; a surface with such a thing is drawn without it, and the host has to say so.

mod row;
mod textures;

use std::fmt::Write;

use game_files::material::{Layers as FileLayers, Sides, Surface, Wind};

use crate::bind::{
    self, Attribute, Binding, Bound, Filter, Group, Stages, Steps, Stream, Target, TargetFormat,
    VertexFormat,
};
use crate::shared::{Rows3, Shared, SharedStruct};
use crate::view::{Moment, View};
use crate::{LIBRARY, choice, seen};

pub use row::{FromRange, LinearRgb, Mask, SinCos, SurfaceRow};
pub use textures::{Neutral, Reads, Slot, textures};

/// What of a surface needs a pipeline of its own. Every other thing it has is a number or a texture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SurfaceKey {
    pub form: Form,
    pub sides: Sides,
}

/// How many layers a surface has, and what cuts holes into it.
///
/// Surfaces without holes come first: a pass that writes only depth needs none of their textures.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Form {
    Whole,
    TwoLayers,
    /// Where the texture's alpha is small.
    Cut,
    /// Where the weight of the one layer is small.
    Torn,
    /// Where alpha times weight is small.
    TornAndCut,
    /// The first layer's alpha cuts both.
    TwoLayersCut,
    /// The first layer's alpha cuts as far as that layer covers the second.
    TwoLayersCutByWeight,
}

choice! {
    /// The override `LAYERS`.
    enum Layers: LAYERS {
        One = ONE,
        Two = TWO,
    }
}

choice! {
    /// The override `HOLES`: what is compared with a threshold.
    enum Holes: HOLES {
        None = NONE,
        Alpha = ALPHA,
        AlphaOfBoth = ALPHA_OF_BOTH,
        Weight = WEIGHT,
        WeightedAlpha = WEIGHTED_ALPHA,
    }
}

impl Form {
    pub const ALL: [Self; 7] = [
        Self::Whole,
        Self::TwoLayers,
        Self::Cut,
        Self::Torn,
        Self::TornAndCut,
        Self::TwoLayersCut,
        Self::TwoLayersCutByWeight,
    ];

    fn overrides(self) -> (Layers, Holes) {
        match self {
            Self::Whole => (Layers::One, Holes::None),
            Self::TwoLayers => (Layers::Two, Holes::None),
            Self::Cut => (Layers::One, Holes::Alpha),
            Self::Torn => (Layers::One, Holes::Weight),
            Self::TornAndCut => (Layers::One, Holes::WeightedAlpha),
            Self::TwoLayersCut => (Layers::Two, Holes::Alpha),
            Self::TwoLayersCutByWeight => (Layers::Two, Holes::AlphaOfBoth),
        }
    }
}

impl SurfaceKey {
    pub fn of(surface: &Surface<'_>) -> Self {
        let form = match (&surface.layers, surface.cut.below) {
            (FileLayers::One, None) => Form::Whole,
            (FileLayers::One, Some(_)) => Form::Cut,
            (FileLayers::Two(_), None) => Form::TwoLayers,
            (FileLayers::Two(_), Some(below)) if below.of_both_layers => Form::TwoLayersCutByWeight,
            (FileLayers::Two(_), Some(_)) => Form::TwoLayersCut,
            (FileLayers::Torn(_), None) => Form::Torn,
            (FileLayers::Torn(_), Some(_)) => Form::TornAndCut,
        };
        Self {
            form,
            sides: surface.sides,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pass {
    /// Depth and what each pixel shows (frame.md, 4.1). Its picture is never shifted by a part of a pixel.
    Thin,
    Materials,
}

/// Everything about a pipeline but the state that has no part in the source: the cull side, which the key has, the
/// front side, which the placement has, and the depth test, which the pass has.
#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    pub vertex: &'static str,
    pub pixel: &'static str,
    /// Every override of the source.
    pub overrides: [(&'static str, f64); 2],
    pub streams: &'static [Stream],
    pub targets: &'static [Target],
}

impl Program {
    pub fn of(pass: Pass, form: Form) -> Self {
        let (layers, holes) = form.overrides();
        let (vertex, pixel, streams) = match (pass, holes) {
            (Pass::Thin, Holes::None) => ("thin_vertex", "thin", STILL_PLACE),
            (Pass::Thin, _) => ("thin_vertex_with_holes", "thin_with_holes", STILL_VERTEX),
            (Pass::Materials, Holes::None) => ("materials_vertex", "materials", STILL_VERTEX),
            (Pass::Materials, _) => ("materials_vertex", "materials_with_holes", STILL_VERTEX),
        };
        Self {
            vertex,
            pixel,
            overrides: [
                (Layers::CHOICE.list, f64::from(layers as u32)),
                (Holes::CHOICE.list, f64::from(holes as u32)),
            ],
            streams,
            targets: match pass {
                Pass::Thin => THIN_TARGETS,
                Pass::Materials => MATERIALS_TARGETS,
            },
        }
    }
}

const fn attribute(name: &'static str, format: VertexFormat) -> Attribute {
    Attribute { name, format }
}

const POSITIONS: Stream = Stream {
    steps: Steps::ByVertex,
    attributes: &[attribute("position", VertexFormat::Float32x3)],
};

/// The three directions are bytes in the order z, y, x and one unused, as in the files.
const DIRECTIONS: Stream = Stream {
    steps: Steps::ByVertex,
    attributes: &[
        attribute("normal", VertexFormat::Unorm8x4),
        attribute("tangent", VertexFormat::Unorm8x4),
        attribute("binormal", VertexFormat::Unorm8x4),
        attribute("uv", VertexFormat::Float16x2),
    ],
};

/// White for a mesh without colours: its alpha is the weight of a surface's first layer and dims what it emits.
const COLOURS: Stream = Stream {
    steps: Steps::ByVertex,
    attributes: &[attribute("colour", VertexFormat::Unorm8x4)],
};

/// Which still model an instance is: its row in `stills`. Under 2^28.
const STILLS: Stream = Stream {
    steps: Steps::ByInstance,
    attributes: &[attribute("still", VertexFormat::Uint32)],
};

const STILL_PLACE: &[Stream] = &[POSITIONS, STILLS];
const STILL_VERTEX: &[Stream] = &[POSITIONS, DIRECTIONS, COLOURS, STILLS];

const fn target(name: &'static str, format: TargetFormat) -> Target {
    Target { name, format }
}

const THIN_TARGETS: &[Target] = &[
    target("surface", TargetFormat::R32Uint),
    // Where this point was in the last picture less where it is, in parts of the picture, y down.
    target("motion", TargetFormat::Rg16Float),
    // The depth ahead of the eye that it had there, in metres. Not above 0: it was not in the picture.
    target("was_depth", TargetFormat::R32Float),
];

const MATERIALS_TARGETS: &[Target] = &[
    // Starts with what the surface emits.
    target("light", TargetFormat::Rgba16Float),
    // Encoded for a screen.
    target("albedo", TargetFormat::Rgba8Unorm),
    // In the world, on the octahedron.
    target("normal", TargetFormat::Rg16Float),
    // Reflectance straight on, smoothness.
    target("params_a", TargetFormat::Rg8Unorm),
    // Translucency, scale of the specular light.
    target("params_b", TargetFormat::Rg8Unorm),
    target("surface", TargetFormat::R32Uint),
];

/// The groups of both passes, by their index: the frame's, the pass's, the material's.
///
/// The material's is the same for all surfaces. A thin pass without holes reads none of it.
pub fn groups() -> [Group; 3] {
    let binding = |name, seen_by, bound| Binding {
        name,
        seen_by,
        bound,
    };
    let sampler = |filter: Filter| binding(filter.name(), Stages::Pixel, Bound::Sampler(filter));
    let mut material = vec![binding(
        "row",
        Stages::Pixel,
        Bound::Value(&SurfaceRow::STRUCT),
    )];
    material.extend([Filter::Anisotropic, Filter::Linear].map(sampler));
    material.extend(Slot::ALL.map(|slot| binding(slot.name(), Stages::Pixel, Bound::Texture)));
    let stills = Bound::Rows {
        wgsl: Rows3::WGSL,
        size: size_of::<Rows3>(),
    };
    [
        Group {
            index: 0,
            bindings: vec![
                binding("moment", Stages::Pixel, Bound::Value(&Moment::STRUCT)),
                // The world from a still model's own space, by its number. Each a turn after a scale that is not 0.
                binding("stills", Stages::Vertex, stills),
            ],
        },
        Group {
            index: 1,
            bindings: vec![binding("view", Stages::Vertex, Bound::Value(&View::STRUCT))],
        },
        Group {
            index: 2,
            bindings: material,
        },
    ]
}

/// The WGSL module of all programs of [`Program::of`].
pub fn source() -> String {
    let mut text = String::new();
    for of in [Moment::STRUCT, View::STRUCT, SurfaceRow::STRUCT] {
        of.declare(&mut text);
    }
    for choice in [Layers::CHOICE, Holes::CHOICE, Mask::CHOICE] {
        choice.declare(&mut text);
    }
    for list in [Layers::CHOICE.list, Holes::CHOICE.list] {
        _ = writeln!(text, "override {list}: u32;");
    }
    seen::declare(&mut text);
    for group in groups() {
        group.declare(&mut text);
    }
    bind::declare_vertex("StillPlace", STILL_PLACE, &mut text);
    bind::declare_vertex("StillVertex", STILL_VERTEX, &mut text);
    bind::declare_targets("ThinTargets", THIN_TARGETS, &mut text);
    bind::declare_targets("MaterialsTargets", MATERIALS_TARGETS, &mut text);
    text + LIBRARY + include_str!("../../wgsl/surface.wgsl")
}

/// What a surface asks for and [`source`] has no program for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Undrawn {
    Tint,
    /// `use_olta`: holes by a pattern.
    Pattern,
    DetailColour,
    Rim,
    /// Textures that move.
    Drift,
    Relief,
    BlendedOver,
    Waves,
    Sequence,
    Displacement,
    /// The surface stands still instead.
    Wind,
    /// Light that goes through skin, a pass of its own.
    Skin,
}

pub fn undrawn(surface: &Surface<'_>) -> Vec<Undrawn> {
    // Without `..`, so that a new thing of a material cannot be forgotten here.
    let Surface {
        sides: _,
        base: _,
        tint,
        cut,
        layers: _,
        roughness: _,
        fresnel: _,
        specular: _,
        specular_map: _,
        normal: _,
        detail_normal: _,
        detail_colour,
        translucency: _,
        emission: _,
        rim,
        drift,
        relief,
        wind,
        skin,
        blended_over,
        waves,
        sequence,
        displacement,
    } = surface;
    [
        (tint.is_some(), Undrawn::Tint),
        (cut.pattern.is_some(), Undrawn::Pattern),
        (detail_colour.is_some(), Undrawn::DetailColour),
        (rim.is_some(), Undrawn::Rim),
        (drift.is_some(), Undrawn::Drift),
        (relief.is_some(), Undrawn::Relief),
        (blended_over.is_some(), Undrawn::BlendedOver),
        (waves.is_some(), Undrawn::Waves),
        (sequence.is_some(), Undrawn::Sequence),
        (displacement.is_some(), Undrawn::Displacement),
        (*wind != Wind::Still, Undrawn::Wind),
        (skin.is_some(), Undrawn::Skin),
    ]
    .into_iter()
    .filter_map(|(asked, what)| asked.then_some(what))
    .collect()
}
