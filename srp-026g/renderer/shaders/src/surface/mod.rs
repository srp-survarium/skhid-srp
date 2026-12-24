// SPDX-License-Identifier: GPL-3.0-or-later
//! Solid surfaces: what a material's stage `g_stage` with the effect `g_stage_default` is drawn with (shaders.md, 2
//! and 3).
//!
//! A surface is three things: a [`SurfaceKey`], what needs a pipeline of its own; a [`SurfaceRow`], its numbers; and a
//! texture or none for each [`Slot`]. The crate `scene` makes them from the game's material.

mod row;
mod textures;

use std::fmt::Write;

use crate::bind::{self, Binding, Bound, Filter, Group, Stages, Stream};
use crate::shared::{Rows3, Shared, SharedStruct};
use crate::target::Target;
use crate::view::{Moment, View};
use crate::{choice, library};

pub use row::{FromRange, LinearRgb, Mask, Radians, SurfaceRow, Turned};
pub use textures::{BySlot, Neutral, Slot};

/// What of a surface needs a pipeline of its own. Every other thing it has is a number or a texture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SurfaceKey {
    pub form: Form,
    pub sides: Sides,
}

/// From where a surface is seen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Sides {
    /// From the front of its triangles.
    One,
    Two,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pass {
    /// Depth and what each pixel shows (frame.md, 4.1). Its picture is never shifted by a part of a pixel.
    Thin,
    /// What decals and light need of each surface.
    Materials,
    /// Loud stripes over a surface whose material has something that no program draws yet, so that nobody takes the
    /// picture for the truth there.
    Lacking,
}

impl Pass {
    /// What its programs give back, by location. A frame need not keep all of it.
    pub const fn targets(self) -> &'static [Target] {
        match self {
            Self::Thin => &[Target::Surface, Target::Motion, Target::WasDepth],
            Self::Materials => &[
                Target::Light,
                Target::Albedo,
                Target::Normal,
                Target::ParamsA,
                Target::ParamsB,
                Target::SampleSurface,
            ],
            Self::Lacking => &[Target::Picture],
        }
    }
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
            // The thin pass has cut the holes.
            (Pass::Lacking, _) => ("thin_vertex", "lacking", STILL_PLACE),
        };
        Self {
            vertex,
            pixel,
            overrides: [
                (Layers::CHOICE.list, f64::from(layers as u32)),
                (Holes::CHOICE.list, f64::from(holes as u32)),
            ],
            streams,
            targets: pass.targets(),
        }
    }
}

const STILL_PLACE: &[Stream] = &[Stream::Positions, Stream::Stills];
const STILL_VERTEX: &[Stream] = &[
    Stream::Positions,
    Stream::Directions,
    Stream::Colours,
    Stream::Stills,
];

/// The groups of all passes, by their index: the frame's, the pass's, the material's.
///
/// The material's is the same for all surfaces. A thin pass without holes and stripes read none of it.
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
    for group in groups() {
        group.declare(&mut text);
    }
    bind::declare_vertex("StillPlace", STILL_PLACE, &mut text);
    bind::declare_vertex("StillVertex", STILL_VERTEX, &mut text);
    bind::declare_targets("ThinTargets", Pass::Thin.targets(), &mut text);
    bind::declare_targets("MaterialsTargets", Pass::Materials.targets(), &mut text);
    text + &library() + include_str!("../../wgsl/surface.wgsl")
}
