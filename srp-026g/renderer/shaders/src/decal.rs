// SPDX-License-Identifier: GPL-3.0-or-later
//! Decals: boxes of the map that paint a material onto the surfaces in them, before anything is lit.
//!
//! A decal is a [`DecalRow`], where it is, and a [`LookRow`], what it paints with, together with a texture or none for each
//! [`Slot`]. The crate `scene` makes them from the game's files.

use crate::bind::{self, Binding, Bound, Filter, Group, Reads, Stages};
use crate::shared::{Shared, SharedStruct, Unused};
use crate::surface::LinearRgb;
use crate::target::Target;
use crate::view::View;
use crate::{choice, library, library_of_places, shared};

shared! {
    /// A box of the map: a picture `width` wide and `height` high, and what is ahead of it.
    pub struct DecalRow: 64 {
        /// Along the picture's lower edge. Of length 1, like `up`, and square to it.
        pub right: [f32; 3],
        pub width: f32,
        pub up: [f32; 3],
        pub height: f32,
        /// The middle of the picture.
        pub at: [f32; 3],
        /// How far ahead of `at` the box ends. It begins [`DecalRow::BEGINS`] ahead, which is less.
        pub depth: f32,
        /// A surface is painted where the cosine between its normal and the way out of the box is more than this.
        pub clip: f32,
        /// And as strongly as the cosine is more than this.
        pub fade: f32,
        pub unused: Unused,
        pub unused_too: Unused,
    }
}

impl DecalRow {
    /// In metres (0xA2D774, the near side of the game's projection).
    pub const BEGINS: f32 = 0.01;
}

shared! {
    /// What a decal paints with. Each number is times its texture, and 1 beside a texture alone.
    pub struct LookRow: 64 {
        pub base: LinearRgb,
        /// How much covers what was there: times the base texture's alpha.
        pub alpha: f32,
        /// Of the normal map, before the normal is made as long as 1.
        pub normal_scale: [f32; 3],
        /// Times [`Self::alpha`], for the colour alone.
        pub colour_alpha: f32,
        pub fresnel: f32,
        /// The files call it smoothness. Like the solid surfaces' roughness it is 1 less what lands in the target.
        pub roughness: f32,
        /// Times [`Self::alpha`], for the two numbers above.
        pub params_alpha: f32,
        pub lies: Lies,
        pub normal_by: NormalBy,
        pub unused: Unused,
        pub unused_too: Unused,
        pub unused_as_well: Unused,
    }
}

choice! {
    /// What a decal's normal map is laid over.
    pub enum Lies: LIES {
        /// As flat as its box.
        Flat = FLAT,
        /// The bumps of what is under it.
        OnTheSurface = ON_THE_SURFACE,
    }
}

choice! {
    /// What says how much of the normal a decal covers.
    pub enum NormalBy: NORMAL_BY {
        Alpha = ALPHA,
        /// The alpha of a texture of its own.
        Mask = MASK,
    }
}

crate::slots::slots! {
    /// A place for a texture in the group of a decal's look.
    enum Slot {
        Base = "t_base", White;
        // x and y are 0 and z is 1.
        Normal = "t_normal", Half;
        NormalMask = "t_normal_mask", White;
        // The red of the next two, the alpha of the last.
        Roughness = "t_roughness", White;
        Fresnel = "t_fresnel", White;
        ParamsMask = "t_params_mask", White;
    }
    /// One thing for each slot.
    struct BySlot;
}

/// What it paints over, by location. The fourth number of each says how much covers what was there.
pub const TARGETS: [Target; 3] = [Target::Albedo, Target::Normal, Target::ParamsA];
pub const VERTEX: &str = "side";
pub const PIXEL: &str = "paint";
/// Of one box. An instance's number is that of its decal's row.
pub const CORNERS: u32 = 36;
pub const FILTERS: [Filter; 2] = [Filter::AnisotropicToEdge, Filter::LinearToEdge];

/// The groups by their index: the frame's, the pass's, the look's. `reads` is what the pass declares to read.
pub fn groups(reads: &[Reads]) -> [Group; 3] {
    let binding = |name, seen_by, bound| Binding {
        name,
        seen_by,
        bound,
    };
    let pixel = |name, bound| binding(name, Stages::Pixel, bound);
    let mut look = vec![pixel("look", Bound::Value(&LookRow::STRUCT))];
    look.extend(FILTERS.map(|filter| pixel(filter.name(), Bound::Sampler(filter))));
    look.extend(Slot::ALL.map(|slot| pixel(slot.name(), Bound::Texture)));
    let decals = Bound::Rows {
        wgsl: DecalRow::WGSL,
        size: size_of::<DecalRow>(),
    };
    [
        Group {
            index: 0,
            bindings: vec![
                binding("view", Stages::Both, Bound::Value(&View::STRUCT)),
                binding("decals", Stages::Both, decals),
            ],
        },
        Group {
            index: 1,
            bindings: reads.iter().map(|read| read.binding()).collect(),
        },
        Group {
            index: 2,
            bindings: look,
        },
    ]
}

/// The module. It is no WGSL where `reads` lacks a target that the program reads.
pub fn source(reads: &[Reads]) -> String {
    let mut text = String::new();
    for of in [View::STRUCT, DecalRow::STRUCT, LookRow::STRUCT] {
        of.declare(&mut text);
    }
    for choice in [Lies::CHOICE, NormalBy::CHOICE] {
        choice.declare(&mut text);
    }
    text += &format!("const DECAL_BEGINS: f32 = {:?};\n", DecalRow::BEGINS);
    for group in groups(reads) {
        group.declare(&mut text);
    }
    bind::declare_blended_targets("Paint", &TARGETS, &mut text);
    text + &library() + library_of_places() + include_str!("../wgsl/decal.wgsl")
}
