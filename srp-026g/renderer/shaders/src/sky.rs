// SPDX-License-Identifier: GPL-3.0-or-later
//! The sky where nothing is drawn, and the fog over everything else: one triangle over the light of the picture.

use crate::bind::{Binding, Bound, Filter, Group, Reads, Stages};
use crate::shared::SharedStruct;
use crate::target::Target;
use crate::view::{Moment, View};
use crate::{library, library_of_places, weather};

crate::slots::slots! {
    /// A place for a texture of the clouds.
    enum Slot {
        Stratosphere = "t_stratosphere", White;
        Clouds = "t_clouds", White;
        CloudNormals = "t_cloud_normals", Half;
    }
    /// One thing for each slot.
    struct BySlot;
}

/// It gives what it adds, and in the fourth number the share that it takes of what was there.
pub const TARGET: Target = Target::Light;
pub const VERTEX: &str = "whole";
pub const PIXEL: &str = "sky";
pub const FILTERS: [Filter; 2] = [Filter::AnisotropicAround, Filter::LinearAround];

/// The groups by their index: the map's, the pass's. `reads` is what the pass declares to read.
pub fn groups(reads: &[Reads]) -> [Group; 2] {
    let pixel = |name, bound| Binding {
        name,
        seen_by: Stages::Pixel,
        bound,
    };
    let mut of_map = vec![
        pixel("view", Bound::Value(&View::STRUCT)),
        pixel("moment", Bound::Value(&Moment::STRUCT)),
    ];
    of_map.extend(weather::bindings());
    of_map.extend(FILTERS.map(|filter| pixel(filter.name(), Bound::Sampler(filter))));
    of_map.extend(Slot::ALL.map(|slot| pixel(slot.name(), Bound::Texture)));
    [
        Group {
            index: 0,
            bindings: of_map,
        },
        Group::of_reads(1, reads),
    ]
}

/// The module. It is no WGSL where `reads` lacks a target that the program reads.
pub fn source(reads: &[Reads]) -> String {
    let mut text = String::new();
    for of in [View::STRUCT, Moment::STRUCT] {
        of.declare(&mut text);
    }
    weather::declare(&mut text);
    for group in groups(reads) {
        group.declare(&mut text);
    }
    text + &library()
        + library_of_places()
        + weather::library_of_fog()
        + include_str!("../wgsl/sky.wgsl")
}
