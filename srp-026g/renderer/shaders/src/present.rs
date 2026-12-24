// SPDX-License-Identifier: GPL-3.0-or-later
//! The way of the finished picture to a screen: sharper, and with the player's gamma. It goes into a window, whose format
//! is the window's, or into [`Target::Shown`].

use crate::bind::{Binding, Bound, Group, Reads, Stages};
use crate::shared::{SharedStruct, Unused};
use crate::target::Target;
use crate::{library, shared};

shared! {
    pub struct PresentRow: 16 {
        /// How far each pixel is from the mean around it, in times of what it was. 1 leaves the picture as it is.
        pub sharpen: f32,
        /// 1 over the player's gamma.
        pub power: f32,
        /// As in [`FinishRow`](crate::finish::FinishRow).
        pub toe: f32,
        pub unused: Unused,
    }
}

impl PresentRow {
    /// Changes nothing.
    pub fn as_it_is() -> Self {
        Self {
            sharpen: 1.0,
            power: 1.0,
            toe: 0.0,
            unused: Unused::default(),
        }
    }
}

pub const TARGET: Target = Target::Shown;
/// What it reads of the screen, wherever it goes.
pub const READS: [Reads; 1] = [Reads::Whole(Target::Picture)];
pub const VERTEX: &str = "whole";
pub const PIXEL: &str = "present";

/// The groups by their index: the picture's numbers, the pass's.
pub fn groups(reads: &[Reads]) -> [Group; 2] {
    [
        Group {
            index: 0,
            bindings: vec![Binding {
                name: "way",
                seen_by: Stages::Pixel,
                bound: Bound::Value(&PresentRow::STRUCT),
            }],
        },
        Group::of_reads(1, reads),
    ]
}

/// The module. It is no WGSL where `reads` lacks a target that the program reads.
pub fn source(reads: &[Reads]) -> String {
    let mut text = String::new();
    PresentRow::STRUCT.declare(&mut text);
    for group in groups(reads) {
        group.declare(&mut text);
    }
    text + &library() + include_str!("../wgsl/present.wgsl")
}
