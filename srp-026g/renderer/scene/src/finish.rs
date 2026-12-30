// SPDX-License-Identifier: GPL-3.0-or-later
//! How a map's last picture is made: its exposure and curve as one number, and its cube of colours.

use game_files::weather::{Finish, Mark, V011Curve};
use shaders::finish::{CUBE_SIDE, FinishRow};
use shaders::weather::Look;

/// The light that the eye is used to, as the game measures it: the middle of what the picture has (`t_frame_luminance`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Adapted(pub f32);

impl Adapted {
    /// Of a place outdoors by day, until the renderer has a meter. In the game it is 0.13 to 0.18 there, and 0.05 in a
    /// lobby (v011-weather.md).
    pub const OUTDOORS: Self = Self(0.18);
}

/// Red goes with x, green with y and blue with z, from the first texel to the last.
#[derive(Clone, PartialEq, Eq)]
pub struct Cube(pub(crate) Box<[[u8; 4]]>);

impl std::fmt::Debug for Cube {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Cube of {} colours", self.0.len())
    }
}

impl Cube {
    pub(crate) const TEXELS: usize = (CUBE_SIDE * CUBE_SIDE * CUBE_SIDE) as usize;

    /// Each colour stays what it is. The game's own for a map without grading has 16 for each step where 17 is right, so
    /// all of its colours are 0.94 times as bright (0x1AF3B0).
    pub fn neutral() -> Self {
        let last = CUBE_SIDE - 1;
        let step = u8::MAX / last as u8;
        let of = |at: usize| {
            let at = at as u32;
            let axes = [at / (CUBE_SIDE * CUBE_SIDE), at / CUBE_SIDE, at].map(|along| along & last);
            let [blue, green, red] = axes.map(|along| along as u8 * step);
            [blue, green, red, u8::MAX]
        };
        Self((0..Self::TEXELS).map(of).collect())
    }

    /// Blue, green, red and one unused, in rows of x, then y, then z.
    pub fn texels(&self) -> &[u8] {
        self.0.as_flattened()
    }
}

/// `1 - 2^(-scale c^1.2)`, whose scale falls as the eye gets used to more light (`tone_mapped_color`).
struct Curve {
    /// Between which lights the eye gets used to one.
    least: f32,
    most: f32,
    key: f32,
    beside: f32,
    power: f32,
    /// Whether the exposure stops at those two as well.
    exposure: Exposure,
    lens: f32,
}

enum Exposure {
    Goes,
    Stops,
}

const V026G: Curve = Curve {
    least: 0.05,
    most: 2.0,
    key: 4.5,
    beside: 1.000_001,
    power: 0.2,
    exposure: Exposure::Goes,
    lens: 0.0,
};

const V069D: Curve = Curve {
    least: 0.001_151,
    most: 0.104_167,
    key: 0.368_409_3,
    beside: 0.0,
    power: 1.0 / 6.0,
    exposure: Exposure::Stops,
    lens: 0.0,
};

/// Of a [`Mark`], as our packs' program has them. `None`: 0.21d's are not read.
fn curve(mark: Option<Mark>) -> Option<Curve> {
    Some(match mark {
        None => V026G,
        Some(Mark::London) => Curve { key: 6.0, ..V026G },
        Some(Mark::Rudnya) => V069D,
        Some(Mark::ShootingRange) => Curve {
            least: 0.000_234,
            key: 0.654_670_3,
            lens: 1.5,
            ..V069D
        },
        Some(Mark::V021d(_)) => return None,
    })
}

/// The middle of the picture that a light is to have.
fn middle(adapted: f32) -> f32 {
    1.03 - 2.0 / ((2.0 + (adapted + 1.0).log10()) * 20.0)
}

impl Curve {
    fn scale(&self, Adapted(light): Adapted) -> f32 {
        let within = light.clamp(self.least, self.most);
        let light = light.max(0.001);
        let over = match self.exposure {
            Exposure::Goes => light,
            Exposure::Stops => within,
        };
        let exposure = (middle(light) / over).max(0.0001).powf(self.power);
        exposure.powf(1.2) * self.key / (within * 10.0 + self.beside)
    }
}

const NOTHING: FinishRow = FinishRow {
    look: Look::V026g,
    scale: 0.0,
    blueshift: 0.0,
    vignette: 0.0,
    toe: 0.0,
    lens: 0.0,
    shoulder_strength: 0.0,
    linear_strength: 0.0,
    linear_angle: 0.0,
    toe_strength: 0.0,
    toe_numerator: 0.0,
    toe_denominator: 0.0,
    unused: shaders::shared::UNUSED,
    unused_too: shaders::shared::UNUSED,
    unused_as_well: shaders::shared::UNUSED,
    unused_and_last: shaders::shared::UNUSED,
};

/// `None`: the map has a [`Mark`] whose curve is not read.
pub fn v026g(finish: &Finish<'_>, adapted: Adapted) -> Option<FinishRow> {
    let curve = curve(finish.mark)?;
    Some(FinishRow {
        look: Look::V026g,
        scale: curve.scale(adapted),
        blueshift: finish.blueshift,
        vignette: vignette(finish, |power| power + 1.0) / 2.4,
        toe: 0.055,
        lens: curve.lens,
        ..NOTHING
    })
}

pub fn v011(finish: &Finish<'_>, curve: &V011Curve, Adapted(light): Adapted) -> FinishRow {
    let light = light.clamp(0.09, 0.4);
    FinishRow {
        look: Look::V011,
        scale: (middle(light) / light).powf(0.2),
        blueshift: curve.dark_desaturation_limit,
        vignette: vignette(finish, |power| (power + 1.0) * 0.1) / 2.2,
        shoulder_strength: curve.shoulder_strength,
        linear_strength: curve.linear_strength,
        linear_angle: curve.linear_angle,
        toe_strength: curve.toe_strength,
        toe_numerator: curve.toe_numerator,
        toe_denominator: curve.toe_denominator,
        ..NOTHING
    }
}

/// Of light, as both programs have it: a small one is none.
fn vignette(finish: &Finish<'_>, power: impl Fn(f32) -> f32) -> f32 {
    if finish.vignette > 0.1 {
        power(finish.vignette)
    } else {
        0.0
    }
}
