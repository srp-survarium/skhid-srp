// SPDX-License-Identifier: GPL-3.0-or-later
//! The weathers of a game folder's projects: ours as `scene` has them, and the constants that the game gives its
//! programs, written down apart from ours.

use std::path::Path;

use anyhow::{Result, ensure};
use game_files::project::{Kind, Look as Whose, Project};
use game_files::space::{Degrees, Metres};
use game_files::weather::{Blend, Finish, Mark, V011, Weather as Settings};
use game_files::{Files, Path as GamePath};
use host::GameFiles;
use programs::{Constants, Program};
use scene::air;
use scene::finish::{Adapted, v011, v026g};
use scene::weather::numbers;
use shaders::finish::FinishRow;
use shaders::weather::{AirRow, WeatherRow};

use crate::shipped::{light, set};

pub struct Weather {
    pub project: String,
    pub row: WeatherRow,
    pub air: Box<[AirRow]>,
    /// What the shipped programs are given, by the names that they have for it.
    pub constants: Vec<(&'static str, Vec<f32>)>,
    /// `make_mie_rayleigh_texture.ps`: what ours are made from.
    pub air_settings: air::Settings,
    pub stratosphere: Option<Layer>,
    pub clouds: Option<Layer>,
    pub normals: bool,
    pub lit: bool,
    pub blend: Blend,
    /// Ours at each of [`LIGHTS`].
    pub finish: Vec<FinishRow>,
    pub sharpen: Option<f32>,
}

/// What one layer has different from the other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layer {
    pub turned: f32,
    pub speed: f32,
    pub intensity: f32,
}

/// That an eye may be used to: past both ends of every curve's range, between them, and [`Adapted::OUTDOORS`].
pub const LIGHTS: [f32; 9] = [
    0.0002,
    0.002,
    0.03,
    0.05,
    0.1,
    Adapted::OUTDOORS.0,
    0.6,
    2.5,
    30.0,
];

/// What the program does not read, or what this proof does not know.
const NOTHING: f32 = f32::NAN;

/// All that are read, and how many are not (0.21d's). Projects with the same numbers are one.
pub fn weathers(game: &Path) -> Result<(Vec<Weather>, usize)> {
    let mut files = GameFiles::open(game, None)?;
    let (mut all, mut unread) = (Vec::<Weather>::new(), 0);
    for name in files.paths("projects/", "/client_project") {
        let path = GamePath::new(name.as_str())?;
        let mut bytes = Vec::new();
        let project = Project::parse(&path, files.read(&path, &mut bytes)?)?;
        for object in &project.objects {
            let Kind::Environment(settings) = &object.kind else {
                continue;
            };
            match weather(name.clone(), &project.look, settings)? {
                Some(new) if all.iter().any(|old| old.is_as(&new)) => {}
                Some(new) => all.push(new),
                None => unread += 1,
            }
        }
    }
    Ok((all, unread))
}

fn weather(project: String, whose: &Whose, settings: &Settings<'_>) -> Result<Option<Weather>> {
    let own = match whose {
        Whose::V026g => None,
        Whose::V011(own) => Some(own),
        Whose::V021d => return Ok(None),
    };
    let Ok((row, air, _)) = numbers(whose, settings) else {
        return Ok(None);
    };
    let finish = LIGHTS.map(|light| match own {
        None => v026g(&settings.finish, Adapted(light)),
        Some(own) => Some(v011(&settings.finish, &own.curve, Adapted(light))),
    });
    let layer = |layer: &game_files::weather::Layer<'_>| Layer {
        turned: layer.turned.0,
        speed: layer.speed,
        intensity: layer.intensity,
    };
    let apart = to_sun(settings).into_iter().zip(row.to_sun);
    let apart = apart.map(|(theirs, ours)| (theirs - ours).abs());
    ensure!(
        apart.fold(0.0, f32::max) <= 1e-6,
        "{project}: ours has the sun at {:?}",
        row.to_sun
    );
    // Both programs are given the same, as the glow at the sun's very place changes a lot with it.
    let to_sun = row.to_sun;
    let sends = match own {
        None => settings.sun.intensity,
        Some(_) => settings.air.air_sends,
    };
    Ok(Some(Weather {
        project,
        constants: constants(settings, own, to_sun, sends),
        air_settings: air::Settings {
            look: row.look,
            air_sends: sends,
            haze_sends: settings.air.haze_sends,
            air_takes: settings.air.air_takes,
            haze_takes: settings.air.haze_takes,
            sun_up: to_sun[1],
        },
        row,
        air,
        stratosphere: settings.clouds.stratosphere.as_ref().map(layer),
        clouds: settings.clouds.low.as_ref().map(layer),
        normals: settings.clouds.normals.is_some(),
        lit: settings.clouds.lit.is_some(),
        blend: settings.clouds.blend,
        finish: finish.into_iter().flatten().collect(),
        sharpen: settings.finish.sharpen,
    }))
}

/// 0x34E1E0: the way the light comes from, by its angle around from x towards z and its height, both in degrees.
pub fn to_sun(settings: &Settings<'_>) -> [f32; 3] {
    let Degrees(around) = settings.sun.around;
    let Degrees(above) = settings.sun.above;
    let (sine, cosine) = around.to_radians().sin_cos();
    let (up, flat) = above.to_radians().sin_cos();
    [-cosine * flat, up, -sine * flat]
}

/// The number that a file has as the height of its dust.
pub fn base(settings: &Settings<'_>) -> f32 {
    match (settings.fog.base, settings.finish.mark) {
        (Some(Metres(base)), _) => base,
        (None, Some(Mark::London)) => 32_909.0,
        (None, Some(Mark::Rudnya)) => 33_001.0,
        (None, Some(Mark::ShootingRange)) => 33_021.0,
        (None, Some(Mark::V021d(_)) | None) => NOTHING,
    }
}

fn constants(
    settings: &Settings<'_>,
    own: Option<&V011>,
    to_sun: [f32; 3],
    sends: f32,
) -> Vec<(&'static str, Vec<f32>)> {
    let Settings {
        sun,
        air,
        clouds,
        fog,
        finish,
        // `ambient.rs` has these.
        ambient: _,
    } = settings;
    let times = |colour: [f32; 3], by: f32| colour.map(|x| x * by);
    let four = |[x, y, z]: [f32; 3], w: f32| vec![x, y, z, w];
    let glow = if air.glows { sun.intensity } else { 0.0 };
    let clouds_colour = match own {
        None => four(times(light(clouds.colour), clouds.sunlight), NOTHING),
        Some(own) => four(own.clouds_colour, own.clouds_tile),
    };
    let fade = own.map_or([NOTHING; 2], |own| [own.clouds_fade_power, own.clouds_fade]);
    let skylight = clouds.lit.map_or(NOTHING, |skylight| skylight.0);
    let mut all = vec![
        ("to_sun_direction", to_sun.to_vec()),
        ("to_sun_direction_parameter", four(to_sun, glow)),
        (
            "atmosphere_rayleigh_mie_parameters",
            vec![sends, air.haze_sends, air.air_takes, air.haze_takes],
        ),
        (
            "sun_color",
            times(light(sun.colour), sun.intensity).to_vec(),
        ),
        (
            "atmosphere_cloud_parameters",
            vec![sun.glow_power, NOTHING, NOTHING, NOTHING],
        ),
        (
            "atmosphere_parameters0",
            four([NOTHING; 3], fog.air.density),
        ),
        (
            "atmosphere_parameters1",
            vec![
                fog.air.near.0,
                fog.air.far.0,
                fog.sunlit,
                fog.sunlit_power.max(0.001),
            ],
        ),
        (
            "atmosphere_parameters2",
            four(light(fog.dust_colour), fog.dust.density),
        ),
        (
            "atmosphere_parameters3",
            vec![
                fog.dust.near.0,
                fog.dust.far.0,
                1.0 / fog.falloff.0,
                base(settings),
            ],
        ),
        ("sky_clouds_parameters0", clouds_colour),
        (
            "sky_clouds_parameters1",
            vec![fade[0], fade[1], NOTHING, NOTHING],
        ),
        ("sky_clouds_parameters3", four(light(clouds.below), NOTHING)),
        (
            "sky_clouds_parameters4",
            vec![skylight, clouds.distance.0, NOTHING, NOTHING],
        ),
    ];
    if let Some(own) = own {
        let Metres(far) = own.inscatter;
        all.push(("inscatter_parameters", vec![far, NOTHING, NOTHING, NOTHING]));
    }
    all.extend(of_finish(finish, own));
    all
}

fn of_finish(finish: &Finish<'_>, own: Option<&V011>) -> Vec<(&'static str, Vec<f32>)> {
    let mut all = vec![
        ("blueshift", vec![finish.blueshift]),
        // The grain is no part of this.
        (
            "image_grain_parameters",
            vec![NOTHING, NOTHING, 0.0, finish.vignette],
        ),
    ];
    if let Some(V011 { curve, .. }) = own {
        all.push((
            "filmic_tonemap_packed_parameters_0",
            vec![
                curve.shoulder_strength,
                curve.linear_strength,
                curve.linear_angle,
                curve.toe_strength,
            ],
        ));
        all.push((
            "filmic_tonemap_packed_parameters_1",
            vec![
                curve.toe_numerator,
                curve.toe_denominator,
                curve.linear_white,
                curve.dark_desaturation_limit,
            ],
        ));
    }
    all
}

impl Weather {
    fn is_as(&self, other: &Self) -> bool {
        let numbers = |of: &Self| {
            let bits = |numbers: &Vec<f32>| numbers.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
            let all = of.constants.iter().map(|(_, numbers)| bits(numbers));
            all.collect::<Vec<_>>()
        };
        let layers = |of: &Self| (of.stratosphere, of.clouds, of.normals, of.lit, of.blend);
        (self.row.look, self.sharpen, layers(self))
            == (other.row.look, other.sharpen, layers(other))
            && numbers(self) == numbers(other)
    }

    /// For one of the shipped programs, which has some of them.
    pub fn constants<'p>(&self, program: &'p Program) -> Result<Constants<'p>> {
        let mut constants = Constants::of(program);
        for (name, values) in &self.constants {
            set(&mut constants, program, name, values)?;
        }
        Ok(constants)
    }
}
