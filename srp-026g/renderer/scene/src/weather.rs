// SPDX-License-Identifier: GPL-3.0-or-later
//! A map's weather as the shaders read it: its sky, its fog, and how its last picture is made.

use game_files::project::Look as Whose;
use game_files::space::{Degrees, Metres};
use game_files::weather::{Blend, Clouds, Layer, V011, Weather as Settings};
use shaders::finish::FinishRow;
use shaders::present::PresentRow;
use shaders::sky::BySlot;
use shaders::surface::LinearRgb;
use shaders::weather::{AIR_ROWS, AirRow, LayerRow, Lit, Look, Normals, Over, WeatherRow};

use crate::air;
use crate::finish::{self, Adapted, Cube};
use crate::ids::TextureId;
use crate::material::{NoLight, light, light_of};

#[derive(Clone, Debug, PartialEq)]
pub struct Weather {
    pub row: WeatherRow,
    pub air: Box<[AirRow]>,
    /// What a layer that is there has.
    pub textures: BySlot<Option<TextureId>>,
    pub finish: FinishRow,
    pub cube: Cube,
    /// 1 where the map has no sharpening.
    pub sharpen: f32,
}

impl Weather {
    /// How the last picture gets onto a screen. `gamma` is the player's, 1 for the game's.
    pub fn present(&self, gamma: f32) -> PresentRow {
        PresentRow {
            sharpen: self.sharpen,
            power: 1.0 / gamma,
            toe: self.finish.toe,
            unused: Default::default(),
        }
    }
}

/// The dust of a map with a mark in the place of its height is as dense everywhere: higher than any map, in metres.
const EVERYWHERE: f32 = 100_000.0;

/// Why a weather has no numbers here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Unread {
    NoLight(NoLight),
    /// The sky, the fog and the last picture of 0.21d have programs of their own.
    V021d,
    /// 0.11e's sky has the lower clouds alone.
    TwoLayers,
}

impl From<NoLight> for Unread {
    fn from(colour: NoLight) -> Self {
        Self::NoLight(colour)
    }
}

/// The numbers of a weather, for the look of its project.
pub fn numbers(
    whose: &Whose,
    settings: &Settings<'_>,
) -> Result<(WeatherRow, Box<[AirRow]>, FinishRow), Unread> {
    let (look, last) = match whose {
        Whose::V026g => (
            Look::V026g,
            finish::v026g(&settings.finish, Adapted::OUTDOORS).ok_or(Unread::V021d)?,
        ),
        Whose::V011(own) => (
            Look::V011,
            finish::v011(&settings.finish, &own.curve, Adapted::OUTDOORS),
        ),
        Whose::V021d => return Err(Unread::V021d),
    };
    let to_sun = to_sun(settings);
    let sends = match look {
        // The game sends the sun's intensity in the place of the number that is meant for it (0x1A446A).
        Look::V026g => settings.sun.intensity,
        Look::V011 => settings.air.air_sends,
    };
    let air = air::table(&air::Settings {
        look,
        air_sends: sends,
        haze_sends: settings.air.haze_sends,
        air_takes: settings.air.air_takes,
        haze_takes: settings.air.haze_takes,
        sun_up: to_sun[1],
    });
    let row = match whose {
        Whose::V011(own) => v011(settings, own, to_sun)?,
        _ => v026g(settings, to_sun, &air)?,
    };
    Ok((row, air, last))
}

/// Of length 1 (0x34E1E0).
pub(crate) fn to_sun(settings: &Settings<'_>) -> [f32; 3] {
    let [around, above] = [settings.sun.around, settings.sun.above]
        .map(|Degrees(angle)| f64::from(angle).to_radians());
    [
        -around.cos() * above.cos(),
        above.sin(),
        -around.sin() * above.cos(),
    ]
    .map(|part| part as f32)
}

fn times(colour: LinearRgb, by: f32) -> Result<LinearRgb, NoLight> {
    light(colour.shares().map(|share| share * by))
}

fn v026g(settings: &Settings<'_>, to_sun: [f32; 3], air: &[AirRow]) -> Result<WeatherRow, NoLight> {
    let Settings {
        sun, clouds, fog, ..
    } = settings;
    let sunlight = times(light_of(sun.colour)?, sun.intensity)?;
    let colour = times(light_of(clouds.colour)?, clouds.sunlight)?;
    // What comes from the middle of the table (`atmosphere_clouds.ps`).
    let (skylight, lit) = match clouds.lit {
        Some(skylight) => (
            light(air[AIR_ROWS / 2].air.map(|share| share * skylight.0))?,
            Lit::BySun,
        ),
        None => (LinearRgb::BLACK, Lit::No),
    };
    Ok(WeatherRow {
        sun: sunlight,
        glow_power: sun.glow_power,
        dust: light_of(fog.dust_colour)?,
        dust_density: fog.dust.density,
        dust_sunlit: times(sunlight, fog.sunlit)?,
        // 0x149F2E
        sunlit_power: fog.sunlit_power.max(0.001),
        air_near: fog.air.near.0,
        air_far: fog.air.far.0,
        air_density: fog.air.density,
        dust_near: fog.dust.near.0,
        dust_far: fog.dust.far.0,
        dust_base: fog.base.map_or(EVERYWHERE, |Metres(height)| height),
        dust_falloff: fog.falloff.0,
        clouds_below: light_of(clouds.below)?,
        clouds_distance: clouds.distance.0,
        skylight,
        clouds_lit: lit,
        stratosphere: match &clouds.stratosphere {
            // Its normals are never read (0x1A4BA8).
            Some(layer) => LayerRow {
                colour: times(colour, layer.intensity)?,
                normals: Normals::None,
                ..placed(clouds, layer)
            },
            None => NO_LAYER,
        },
        clouds: match &clouds.low {
            Some(layer) => LayerRow {
                colour,
                ..placed(clouds, layer)
            },
            None => NO_LAYER,
        },
        ..nothing(Look::V026g, to_sun)
    })
}

fn v011(settings: &Settings<'_>, own: &V011, to_sun: [f32; 3]) -> Result<WeatherRow, Unread> {
    if settings.clouds.stratosphere.is_some() {
        return Err(Unread::TwoLayers);
    }
    let glow = if settings.air.glows {
        settings.sun.intensity.clamp(0.0, 2.0)
    } else {
        0.0
    };
    let clouds = match &settings.clouds.low {
        Some(layer) => LayerRow {
            colour: light(own.clouds_colour)?,
            tile: own.clouds_tile,
            fade: own.clouds_fade,
            fade_power: own.clouds_fade_power,
            ..placed(&settings.clouds, layer)
        },
        None => NO_LAYER,
    };
    Ok(WeatherRow {
        sun: light([glow; 3])?,
        inscatter: own.inscatter.0,
        clouds,
        ..nothing(Look::V011, to_sun)
    })
}

fn placed(clouds: &Clouds<'_>, layer: &Layer<'_>) -> LayerRow {
    let (sine, cosine) = f64::from(layer.turned.0).to_radians().sin_cos();
    LayerRow {
        over: match clouds.blend {
            Blend::Multiplies => Over::Multiplies,
            Blend::Over => Over::Covers,
        },
        turn_cosine: cosine as f32,
        turn_sine: sine as f32,
        // `atmosphere_clouds.vs`
        drift: layer.speed * 0.01,
        tile: 1.0,
        normals: match clouds.normals {
            Some(_) => Normals::Map,
            None => Normals::None,
        },
        ..NO_LAYER
    }
}

const NO_LAYER: LayerRow = LayerRow {
    colour: LinearRgb::BLACK,
    over: Over::Nothing,
    turn_cosine: 1.0,
    turn_sine: 0.0,
    drift: 0.0,
    tile: 1.0,
    fade: 0.0,
    fade_power: 0.0,
    normals: Normals::None,
    unused: shaders::shared::UNUSED,
};

/// Air without a colour or a fog.
fn nothing(look: Look, to_sun: [f32; 3]) -> WeatherRow {
    WeatherRow {
        to_sun,
        look,
        sun: LinearRgb::BLACK,
        glow_power: 0.0,
        dust: LinearRgb::BLACK,
        dust_density: 0.0,
        dust_sunlit: LinearRgb::BLACK,
        sunlit_power: 0.0,
        air_near: 0.0,
        air_far: 0.0,
        air_density: 0.0,
        dust_near: 0.0,
        dust_far: 0.0,
        dust_base: 0.0,
        dust_falloff: 0.0,
        inscatter: 0.0,
        clouds_below: LinearRgb::BLACK,
        clouds_distance: 0.0,
        skylight: LinearRgb::BLACK,
        clouds_lit: Lit::No,
        stratosphere: NO_LAYER,
        clouds: NO_LAYER,
    }
}
