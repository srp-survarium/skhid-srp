// SPDX-License-Identifier: GPL-3.0-or-later
//! What the air of a map does to light: its sky, its clouds and its fog, one for the whole map.
//!
//! The crate `scene` makes the numbers from the map's weather. `wgsl/lib/fog.wgsl` is the only place that turns them into
//! fog, for every pass that has any.

use crate::bind::{Binding, Bound, Stages};
use crate::shared::{Shared, SharedStruct, Unused};
use crate::surface::LinearRgb;
use crate::{choice, shared};

choice! {
    /// Whose formulas the sky, the fog and the last picture have.
    pub enum Look: LOOK {
        V026g = V026G,
        /// 0.11e's, for the maps of our packs that were made with them.
        V011 = V011,
    }
}

shared! {
    /// Numbers that only one [`Look`] has are 0 in the other, and not read.
    pub struct WeatherRow: 224 {
        /// Where its light comes from. Of length 1.
        pub to_sun: [f32; 3],
        pub look: Look,
        /// The sun's light on the clouds and in its glow. 0.11e's glow has no colour of its own.
        pub sun: LinearRgb,
        /// Of 0.26g's glow: the higher, the smaller.
        pub glow_power: f32,

        /// The fog of 0.26g: air, and dust that gets thinner above [`Self::dust_base`].
        pub dust: LinearRgb,
        pub dust_density: f32,
        /// What the dust has towards the sun in place of its own colour.
        pub dust_sunlit: LinearRgb,
        pub sunlit_power: f32,
        pub air_near: f32,
        pub air_far: f32,
        pub air_density: f32,
        pub dust_near: f32,
        pub dust_far: f32,
        pub dust_base: f32,
        /// How far up the dust falls to 1/e.
        pub dust_falloff: f32,

        /// Of 0.11e: how far the fog grows.
        pub inscatter: f32,

        /// Of 0.26g: what both layers of clouds are below their edge.
        pub clouds_below: LinearRgb,
        /// How far they count as in the fog.
        pub clouds_distance: f32,
        /// What the air gives them where the sun lights them.
        pub skylight: LinearRgb,
        pub clouds_lit: Lit,

        pub stratosphere: LayerRow,
        pub clouds: LayerRow,
    }
}

shared! {
    /// One layer of clouds: a picture around the map, turned about the upright axis.
    pub struct LayerRow: 48 {
        /// Times the texture.
        pub colour: LinearRgb,
        pub over: Over,
        pub turn_cosine: f32,
        pub turn_sine: f32,
        /// Turns in a second.
        pub drift: f32,
        /// How often the picture goes around.
        pub tile: f32,
        /// Of 0.11e: the clouds thin out over this share of the way up from the horizon, by this power.
        pub fade: f32,
        pub fade_power: f32,
        pub normals: Normals,
        pub unused: Unused,
    }
}

choice! {
    /// What a layer does with the sky behind it.
    pub enum Over: OVER {
        /// There is no such layer.
        Nothing = NOTHING,
        Multiplies = MULTIPLIES,
        Covers = COVERS,
    }
}

choice! {
    pub enum Lit: LIT {
        /// The layers have the light of their pictures.
        No = NO,
        BySun = BY_SUN,
    }
}

choice! {
    pub enum Normals: NORMALS {
        /// The program then has a normal of length 0: half of the sun, 0.7 of the air.
        None = NONE,
        Map = MAP,
    }
}

shared! {
    /// The colours of air and haze along one direction, each angle down from straight up a row
    /// (`make_mie_rayleigh_texture.ps`).
    pub struct AirRow: 32 {
        pub air: [f32; 3],
        pub unused: Unused,
        pub haze: [f32; 3],
        pub unused_too: Unused,
    }
}

/// Of the table.
pub const AIR_ROWS: usize = 256;

pub(crate) fn declare(into: &mut String) {
    for choice in [Look::CHOICE, Over::CHOICE, Lit::CHOICE, Normals::CHOICE] {
        choice.declare(into);
    }
    for of in [LayerRow::STRUCT, WeatherRow::STRUCT, AirRow::STRUCT] {
        of.declare(into);
    }
}

/// What every program with fog in it has, by the names that `fog.wgsl` reads.
pub(crate) fn bindings() -> [Binding; 2] {
    let pixel = |name, bound| Binding {
        name,
        seen_by: Stages::Pixel,
        bound,
    };
    let rows = Bound::Rows {
        wgsl: AirRow::WGSL,
        size: AIR_ROWS * size_of::<AirRow>(),
    };
    [
        pixel("weather", Bound::Value(&WeatherRow::STRUCT)),
        pixel("air", rows),
    ]
}

/// The WGSL that reads [`bindings`].
pub(crate) fn library_of_fog() -> &'static str {
    concat!(include_str!("../wgsl/lib/fog.wgsl"), "\n")
}
