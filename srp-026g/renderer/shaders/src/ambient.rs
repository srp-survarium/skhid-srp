// SPDX-License-Identifier: GPL-3.0-or-later
//! The light that comes from all sides: what the map's probes saw around them, and what its authors put there by hand.
//!
//! The crate `scene` makes the rows from the map's objects. `wgsl/lib/ambient.wgsl` is the only place that turns them
//! into light, for every pass that has any.

use crate::bind::{Binding, Bound, Filter, Group, Reads, Stages};
use crate::fresnel_069d::Fresnel069d;
use crate::shared::{SharedStruct, Unused};
use crate::surface::LinearRgb;
use crate::target::Target;
use crate::view::View;
use crate::weather::Look;
use crate::{cells, choice, library, library_of_places, shared};

shared! {
    /// What holds for the whole map.
    pub struct AmbientRow: 160 {
        /// What the diffuse part is multiplied by at the height `low` and below it, and at the other end of the way up.
        pub low_colour: LinearRgb,
        pub low: f32,
        pub high_colour: LinearRgb,
        pub per_metre: f32,

        /// Of 0.11e: the sky's light where no probe hides it, by the way a surface faces along each axis of the sky. It
        /// grows from [`Self::sky_low`] up.
        pub sky_x: LinearRgb,
        pub sky_low: f32,
        pub sky_minus_x: LinearRgb,
        pub sky_per_metre: f32,
        pub sky_up: LinearRgb,
        pub sky_power: f32,
        pub sky_down: LinearRgb,
        /// The sky's axes are the map's, turned about the upright one.
        pub sky_cosine: f32,
        pub sky_z: LinearRgb,
        pub sky_sine: f32,
        pub sky_minus_z: LinearRgb,
        /// Of the way up from `low`.
        pub power: f32,
        /// What a surface gets that faces the sun, on top of it.
        pub sky_sun: LinearRgb,
        pub look: Look,
        pub to_sun: [f32; 3],
        /// The word of `lit` that the ambient lights begin at.
        pub ambient_lights_from: u32,
    }
}

shared! {
    /// A picture of what is seen around a place, and where it counts.
    pub struct ProbeRow: 128 {
        /// The axes of its box, of length 1.
        pub x: [f32; 3],
        pub reach: ProbeReach,
        pub y: [f32; 3],
        pub light: ProbeLight,
        pub z: [f32; 3],
        pub gives: Gives,
        /// Its middle, which its cube was seen from.
        pub at: [f32; 3],
        pub mixed: Mixed,
        /// How far it reaches along each axis, in metres. A ball has it in x.
        pub outer: [f32; 3],
        /// Its cube's number in both arrays.
        pub cube: u32,
        /// Up to here all of it counts, and from here on less by `per_metre`.
        pub inner: [f32; 3],
        /// The mip of the array that is the cube's largest.
        pub first_mip: f32,
        pub per_metre: [f32; 3],
        /// How many mips below the largest the roughest surface looks. A cube can have fewer: its last one counts then.
        pub mips: f32,
        /// Times what its cube has.
        pub diffuse: f32,
        pub mirrored: f32,
        /// Of the share, for those that are mixed.
        pub power: f32,
        pub falls: Falls,
    }
}

choice! {
    pub enum ProbeReach: PROBE {
        Ball = BALL,
        Box = BOX,
        /// The surface's normal has a part in it.
        BoxByNormal = BOX_BY_NORMAL,
        /// 0.69d's, whose shares fall evenly. All three end at the box.
        EvenBox = EVEN_BOX,
        /// Around y, as wide as the box along x.
        EvenCylinder = EVEN_CYLINDER,
        EvenBall = EVEN_BALL,
    }
}

choice! {
    /// By whose formulas a probe's cube becomes light.
    pub enum ProbeLight: PROBE_LIGHT {
        V026g = V026G,
        /// The same, and what is mirrored is looked up where its ray leaves the box.
        V026gInBox = V026G_IN_BOX,
        V011 = V011,
        V069d = V069D,
    }
}

choice! {
    pub enum Gives: GIVES {
        Both = BOTH,
        /// It leaves the diffuse light as it is.
        MirroredAlone = MIRRORED_ALONE,
    }
}

choice! {
    /// Whether a probe hides its share of those before it alone, or together with the ones of its tier.
    pub enum Mixed: MIXED {
        Alone = ALONE,
        WithLocal = WITH_LOCAL,
        WithDetail = WITH_DETAIL,
    }
}

choice! {
    /// Whether a share falls from the lower face to the upper one too.
    pub enum Falls: FALLS {
        AtTheEdge = AT_THE_EDGE,
        Upwards = UPWARDS,
    }
}

shared! {
    /// Light, or shade, that an author put into a part of a map.
    pub struct AmbientLightRow: 128 {
        /// The axes of its box, of length 1.
        pub x: [f32; 3],
        pub reach: AmbientReach,
        pub y: [f32; 3],
        pub does: Does,
        pub z: [f32; 3],
        pub falls: Falls,
        pub at: [f32; 3],
        /// Of the share.
        pub power: f32,
        /// How far it reaches along each axis, in metres. A ball has it in x.
        pub outer: [f32; 3],
        /// Of 0.69d's part for the way to its middle.
        pub towards_power: f32,
        /// Up to here all of it counts, and from here on less by `per_metre`. No ball has them.
        pub inner: [f32; 3],
        pub towards_cutoff: f32,
        pub per_metre: [f32; 3],
        pub unused: Unused,
        pub colour: LinearRgb,
        pub unused_too: Unused,
    }
}

choice! {
    pub enum AmbientReach: AMBIENT {
        Ball = BALL,
        /// By the cosine to its middle.
        BallCosine = BALL_COSINE,
        BallHalf = BALL_HALF,
        /// 0.69d's in place of the cosine.
        BallTowards = BALL_TOWARDS,
        Box = BOX,
        /// The surface's normal has a part in it.
        BoxByNormal = BOX_BY_NORMAL,
        /// 0.69d's box, whose share falls evenly.
        BoxTowards = BOX_TOWARDS,
        CylinderTowards = CYLINDER_TOWARDS,
    }
}

choice! {
    pub enum Does: DOES {
        Adds = ADDS,
        /// It turns the diffuse light to its colour.
        Turns = TURNS,
        TurnsMirroredToo = TURNS_MIRRORED_TOO,
    }
}

/// What a share of 0 at once is written as: from the edge on, it falls by all of it in a millionth of a millimetre.
pub const AT_ONCE: f32 = 1e9;

/// The program gives what is added there, and as the fourth number the share that it takes of what was there.
pub const TARGET: Target = Target::Light;
pub const VERTEX: &str = "whole";
pub const PIXEL: &str = "ambient_light";
/// The override that is 1 for [`Show::Ambient`](crate::show::Show::Ambient) and else 0.
pub const ALONE: &str = "ALONE";
pub const FILTER: Filter = Filter::LinearToEdge;

/// Along each side of a face of the cubes with the light from all sides.
pub const DIFFUSE_SIDE: u32 = 16;
pub const DIFFUSE_MIPS: u32 = 3;

pub(crate) fn declare(into: &mut String) {
    for choice in [
        ProbeReach::CHOICE,
        ProbeLight::CHOICE,
        Gives::CHOICE,
        Mixed::CHOICE,
        Falls::CHOICE,
        AmbientReach::CHOICE,
        Does::CHOICE,
    ] {
        choice.declare(into);
    }
    for of in [
        AmbientRow::STRUCT,
        ProbeRow::STRUCT,
        AmbientLightRow::STRUCT,
        Fresnel069d::STRUCT,
    ] {
        of.declare(into);
    }
    cells::declare(into);
}

/// What every program that has light from all sides is given, by the names that `ambient.wgsl` and `cells.wgsl` read.
pub(crate) fn bindings() -> Vec<Binding> {
    let pixel = |name, bound| Binding {
        name,
        seen_by: Stages::Pixel,
        bound,
    };
    let mut all = vec![
        pixel("around", Bound::Value(&AmbientRow::STRUCT)),
        pixel("fresnel_069d", Bound::Value(&Fresnel069d::STRUCT)),
        pixel("probes", Bound::rows::<ProbeRow>()),
        pixel("ambient_lights", Bound::rows::<AmbientLightRow>()),
        // A bit for each light, 32 in a word: the probes, and from the next whole word on the ambient lights.
        pixel("lit", Bound::rows::<u32>()),
        pixel(FILTER.name(), Bound::Sampler(FILTER)),
        pixel("t_probes", Bound::Cubes),
        pixel("t_probes_diffuse", Bound::Cubes),
        pixel("t_fresnel", Bound::Texture),
    ];
    all.extend(cells::bindings());
    all
}

/// The WGSL that reads [`bindings`].
pub(crate) fn library_of_ambient() -> String {
    cells::library().to_owned() + include_str!("../wgsl/lib/ambient.wgsl") + "\n"
}

/// The groups by their index: the map's, the pass's. `reads` is what the pass declares to read.
pub fn groups(reads: &[Reads]) -> [Group; 2] {
    let view = Binding {
        name: "view",
        seen_by: Stages::Pixel,
        bound: Bound::Value(&View::STRUCT),
    };
    let of_map = [view].into_iter().chain(bindings()).collect();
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
    View::STRUCT.declare(&mut text);
    Look::CHOICE.declare(&mut text);
    declare(&mut text);
    for group in groups(reads) {
        group.declare(&mut text);
    }
    text + &library()
        + library_of_places()
        + &library_of_ambient()
        + include_str!("../wgsl/ambient.wgsl")
}
