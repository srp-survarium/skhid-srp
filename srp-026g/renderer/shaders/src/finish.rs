// SPDX-License-Identifier: GPL-3.0-or-later
//! From light to the picture: the tone curve, the grading and the darker edges.

use crate::bind::{Binding, Bound, Filter, Group, Reads, Stages};
use crate::shared::{SharedStruct, Unused};
use crate::target::Target;
use crate::weather::Look;
use crate::{library, shared};

shared! {
    /// How a map's last picture is made. The exposure is in it: the number of the light that the eye is used to goes into
    /// [`Self::scale`] alone.
    pub struct FinishRow: 64 {
        pub look: Look,
        /// Of 0.26g: its curve is `1 - 2^(-scale c^1.2)`. Of 0.11e: times the light, before its curve.
        pub scale: f32,
        /// How fast the blue of the dark goes away with more light.
        pub blueshift: f32,
        /// How much darker the picture gets away from its middle: a power, of numbers that are encoded for a screen.
        pub vignette: f32,
        /// A light `x` is encoded as `(1 + toe) x^power - toe`.
        pub toe: f32,
        /// How much less light gets in away from the middle, before the curve: one map of 0.69d has it.
        pub lens: f32,

        /// John Hable's curve for Uncharted 2 by his names, of 0.11e.
        pub shoulder_strength: f32,
        pub linear_strength: f32,
        pub linear_angle: f32,
        pub toe_strength: f32,
        pub toe_numerator: f32,
        pub toe_denominator: f32,
        pub unused: Unused,
        pub unused_too: Unused,
        pub unused_as_well: Unused,
        pub unused_and_last: Unused,
    }
}

pub const TARGET: Target = Target::Picture;
pub const VERTEX: &str = "whole";
pub const PIXEL: &str = "finish";
pub const FILTER: Filter = Filter::LinearToEdge;
/// Along each side of the cube of colours that the picture's are looked up in.
pub const CUBE_SIDE: u32 = 16;

/// The groups by their index: the map's, the pass's. `reads` is what the pass declares to read.
pub fn groups(reads: &[Reads]) -> [Group; 2] {
    let pixel = |name, bound| Binding {
        name,
        seen_by: Stages::Pixel,
        bound,
    };
    [
        Group {
            index: 0,
            bindings: vec![
                pixel("last", Bound::Value(&FinishRow::STRUCT)),
                pixel(FILTER.name(), Bound::Sampler(FILTER)),
                pixel("t_grading", Bound::Volume),
            ],
        },
        Group::of_reads(1, reads),
    ]
}

/// The module. It is no WGSL where `reads` lacks a target that the program reads.
pub fn source(reads: &[Reads]) -> String {
    let mut text = format!("const CUBE_SIDE: f32 = {CUBE_SIDE}.0;\n");
    Look::CHOICE.declare(&mut text);
    FinishRow::STRUCT.declare(&mut text);
    for group in groups(reads) {
        group.declare(&mut text);
    }
    text + &library() + include_str!("../wgsl/finish.wgsl")
}
