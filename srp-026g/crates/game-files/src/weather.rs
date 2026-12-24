// SPDX-License-Identifier: GPL-3.0-or-later
//! `environment`: a map's sun, air, sky and fog, and how its last picture is made (`load_environment_properties_impl`,
//! 0x34E1E0). What a file leaves out is as the game's constructor has it (0x34D9A0).

use crate::TextureName;
use crate::config::{Fields, Value};
use crate::fault::{Fault, Parsed, Wrong};
use crate::space::{Authored, Degrees, Metres};

#[derive(Clone, Debug, PartialEq)]
pub struct Weather<'bytes> {
    pub sun: Sun,
    pub ambient: Ambient,
    pub air: Air,
    pub clouds: Clouds<'bytes>,
    pub fog: Fog,
    pub finish: Finish<'bytes>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sun {
    /// Which way its light goes, around the upright axis from x towards z.
    pub around: Degrees,
    /// How high it stands over the ground (0x34E1E0).
    pub above: Degrees,
    pub colour: Authored,
    pub intensity: f32,
    /// `sun_size`: the power its glow in the sky falls off by, so a higher one is a smaller sun (0x1A45F2).
    pub glow_power: f32,
    pub shadows: bool,
}

/// What the whole map does to its probes and to the light that comes from all sides.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ambient {
    /// Times the probes' own.
    pub diffuse: f32,
    pub mirrored: f32,
    pub by_height: Option<ByHeight>,
}

/// `use_height_based_ambient`: the diffuse part is dimmed from `high` down to `low` (`apply_ssao_and_hba.ps`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ByHeight {
    pub low: Metres,
    pub high: Metres,
    pub power: f32,
    pub low_colour: Authored,
    pub high_colour: Authored,
}

/// Four numbers of the tables the sky's colours come from: how much of the sun's light air and haze send on, and how
/// much of it they take on its way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Air {
    /// 0.26g sends the sun's intensity in its place (0x1A446A); 0.11e's own programs take it.
    pub air_sends: f32,
    pub haze_sends: f32,
    pub air_takes: f32,
    pub haze_takes: f32,
    /// `atmosphere_use_sun_illumination`, which only 0.11e's program asks for: whether the sky has the sun's glow.
    pub glows: bool,
}

/// Two layers around the map with one look, the stratosphere's drawn before the clouds' (0x1A4BA8, 0x1A4DE6).
#[derive(Clone, Debug, PartialEq)]
pub struct Clouds<'bytes> {
    pub stratosphere: Option<Layer<'bytes>>,
    pub low: Option<Layer<'bytes>>,
    /// Of the low layer; without them the program's normal is 0.
    pub normals: Option<TextureName<'bytes>>,
    pub blend: Blend,
    pub colour: Authored,
    pub sunlight: f32,
    /// How much of the air's colour the layers get, where the sun lights them.
    pub lit: Option<Skylight>,
    /// What the layers are below their edge.
    pub below: Authored,
    /// How far they count as in the fog.
    pub distance: Metres,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Layer<'bytes> {
    pub texture: TextureName<'bytes>,
    pub turned: Degrees,
    /// Hundredths of the way around in a second (`atmosphere_clouds.vs`).
    pub speed: f32,
    pub intensity: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Skylight(pub f32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blend {
    /// The sky times the layer.
    Multiplies,
    Over,
}

/// What a distance adds and takes: first the air, then the dust.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fog {
    pub air: Spread,
    pub dust: Spread,
    pub dust_colour: Authored,
    /// `mie_fog_bias`: towards the sun the dust has the sun's own colour, this many times.
    pub sunlit: f32,
    /// `mie_fog_sun_color_falloff`: the power by which it goes there.
    pub sunlit_power: f32,
    /// Above it the dust is thinner. `None` where a map writes a [`Mark`] in its place, which is higher than any map.
    pub base: Option<Metres>,
    /// How far up the dust falls to 1/e.
    pub falloff: Metres,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spread {
    pub near: Metres,
    pub far: Metres,
    pub density: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Finish<'bytes> {
    pub mark: Option<Mark>,
    /// The cube of colours that the picture's colours are looked up in.
    pub grading: Option<TextureName<'bytes>>,
    /// How fast the blue of the dark goes away with more light.
    pub blueshift: f32,
    pub vignette: f32,
    pub sharpen: Option<f32>,
}

/// Whose tone curve a map from another build is seen through. Our packs write the number as `mie_fog_base_height`, and
/// our own programs compare with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// 0.21d, by the number of the scene there. Such a map has its own sky and fog too.
    V021d(i32),
    /// London of 0.32a: by day, in rain and in the evening the same one.
    London,
    /// 0.69d's Rudnya.
    Rudnya,
    /// 0.69d's shooting range.
    ShootingRange,
}

/// By whose programs a map's probes and ambient lights are drawn, where 0.26g's own stand in one program with those that
/// our packs added.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LitAs {
    V026g,
    /// The London of 0.32.
    V032,
    V069d,
}

impl LitAs {
    pub(crate) fn of(mark: Option<Mark>) -> Self {
        match mark {
            None | Some(Mark::V021d(_)) => Self::V026g,
            Some(Mark::London) => Self::V032,
            Some(Mark::Rudnya | Mark::ShootingRange) => Self::V069d,
        }
    }
}

/// No map is this high, so a height beyond it is a mark.
const MARKED: f32 = 32_000.0;

impl Mark {
    fn parse(number: f32) -> Parsed<Self> {
        match number {
            32_909.0 | 32_919.0 | 32_929.0 => Ok(Self::London),
            33_001.0 => Ok(Self::Rudnya),
            33_021.0 => Ok(Self::ShootingRange),
            -33_000.0..=-32_000.0 => Ok(Self::V021d(-number as i32)),
            _ => Err(Fault::UnknownNumber {
                what: "mark",
                number: number as i64,
            }
            .into()),
        }
    }
}

/// Settings that the renderer has no step for yet: bloom, rays and lenses, the image's own faults, the eye's way to the
/// light, rain, the clouds' shadows and wind.
const LATER: &[&str] = &[
    "aberration_amount",
    "aberration_blue",
    "aberration_red",
    "ao_radius",
    "ao_saturation",
    "bloom_color",
    "bloom_intensity",
    "bloom_ratio",
    "blur_kernel",
    "bokeh_density",
    "bokeh_radius",
    "channel_blur_amount",
    "channel_blur_power",
    "dof_blur_kernel",
    "dof_far_blurness_amount",
    "dof_focus_distance",
    "dof_focus_region",
    "dof_near_blurness_amount",
    "eye_adaptation_speed",
    "god_rays_attenuation",
    "god_rays_color_1",
    "god_rays_color_2",
    "god_rays_color_blend_power",
    "god_rays_intensity",
    "image_grain_intensity",
    "image_grain_update_frequency",
    "lens_flares_mask_texture",
    "lens_flares_multiplier",
    "radial_blur_amount",
    "radial_blur_intensity",
    "radial_blur_power",
    "rain_color",
    "rain_density",
    "rain_radius_scale",
    "rain_random_base_offset",
    "rain_speed",
    "rain_surface_intensity",
    "rain_u_scale",
    "rain_v_scale",
    "sky_shadows_moving_x",
    "sky_shadows_moving_y",
    "sky_shadows_texture",
    "sky_shadows_tiling",
    "sun_shadow_filter_radius",
    "sun_shadow_penumbra",
    "sun_shadow_rain",
    "use_aberration",
    "use_ambient_occlusion",
    "use_bokeh_dof",
    "use_bokeh_template_image",
    "use_channel_blur",
    "use_dynamic_lens_flare",
    "use_image_grain",
    "use_radial_blur",
    "use_rain",
    "use_sky_shadows",
    "wind_direction",
    "wind_strength",
];

/// Settings that change nothing: 0x34E1E0 asks for none of 0.21d's five; the clouds' fading to the horizon goes into a
/// constant that no program reads (`sky_clouds_parameters1`); and no map has the sun's picture that two are for.
const OF_NO_USE: &[&str] = &[
    "mie_fog_falloff",
    "mie_fog_height_falloff",
    "rayleigh_fog_color",
    "sky_clouds_color_multiplier",
    "sky_clouds_fog_power",
    "sky_clouds_fog_up_limit",
    "sky_color_multiplier",
    "sun_moon_billboard_color_intensity",
    "sun_moon_billboard_scale",
];

impl<'bytes> Weather<'bytes> {
    /// The number in the place of a height, where it is no height.
    pub(crate) fn mark(fields: &mut Fields<'_>) -> Parsed<Option<Mark>> {
        const KEY: &str = "mie_fog_base_height";
        let height = fields.number_if_there(KEY)?.unwrap_or(0.0);
        (height.abs() > MARKED)
            .then(|| Mark::parse(height).map_err(|wrong| wrong.under(KEY)))
            .transpose()
    }

    pub(crate) fn parse(fields: &mut Fields<'bytes>) -> Parsed<Self> {
        fields.unused(LATER);
        fields.unused(OF_NO_USE);
        // No map is without its sun, and none has a picture of it: the only file such a map would name is missing.
        for (key, its) in [("use_sun", true), ("use_sun_moon_texture", false)] {
            if fields.has(key) {
                fields.always(
                    key,
                    |flag| matches!(flag, Value::Flag(flag) if *flag == its),
                )?;
            }
        }
        let height = fields
            .number_if_there("mie_fog_base_height")?
            .unwrap_or(0.0);
        let mark = Self::mark(fields)?;
        Ok(Self {
            sun: Sun::parse(fields)?,
            ambient: Ambient::parse(fields)?,
            air: Air {
                air_sends: fields.number("atmosphere_rayleighSun_multiplier")?,
                haze_sends: fields.number("atmosphere_mieSun_multiplier")?,
                air_takes: fields.number("atmosphere_rayleighPi_multiplier")?,
                haze_takes: fields.number("atmosphere_miePi_multiplier")?,
                glows: (fields.flag_if_there("atmosphere_use_sun_illumination")?).unwrap_or(true),
            },
            clouds: Clouds::parse(fields)?,
            fog: Fog {
                air: Spread::parse(
                    fields,
                    [
                        "rayleigh_fog_near_distance",
                        "rayleigh_fog_far_distance",
                        "rayleigh_fog_density",
                    ],
                )?,
                dust: Spread::parse(
                    fields,
                    [
                        "mie_fog_near_distance",
                        "mie_fog_far_distance",
                        "mie_fog_density",
                    ],
                )?,
                dust_colour: Authored(fields.four("mie_fog_color")?),
                sunlit: fields.number("mie_fog_bias")?,
                sunlit_power: (fields.number_if_there("mie_fog_sun_color_falloff")?).unwrap_or(1.0),
                base: mark.is_none().then_some(Metres(height)),
                falloff: Metres((fields.number_if_there("mie_fog_falloff_height")?).unwrap_or(1.0)),
            },
            finish: Finish {
                mark,
                grading: named_where(fields, "use_color_grading_texture", "color_grading_texture")?,
                blueshift: fields.number("blueshift")?,
                vignette: fields.number("vignette_effect_power")?,
                sharpen: {
                    let amount = fields.number("sharpen_amount")?;
                    fields.flag("use_sharpen")?.then_some(amount)
                },
            },
        })
    }
}

impl Sun {
    fn parse(fields: &mut Fields<'_>) -> Parsed<Self> {
        Ok(Self {
            around: Degrees(fields.number("sun_position_azimut")?),
            above: Degrees(fields.number("sun_angle")?),
            colour: Authored(fields.four("sun_color")?),
            intensity: fields.number("sun_intensity")?,
            glow_power: fields.number_if_there("sun_size")?.unwrap_or(0.7),
            shadows: fields.flag_if_there("use_sun_shadows")?.unwrap_or(true),
        })
    }
}

impl Ambient {
    fn parse(fields: &mut Fields<'_>) -> Parsed<Self> {
        let mut or = |key, its| Ok::<_, Wrong>(fields.number_if_there(key)?.unwrap_or(its));
        let diffuse = or("environment_probes_diffuse_intensity_multiplier", 1.0)?;
        let mirrored = or("environment_probes_specular_intensity_multiplier", 1.0)?;
        let low = Metres(or("height_based_ambient_low_limit", -5.0)?);
        let high = Metres(or("height_based_ambient_high_limit", 20.0)?);
        let power = or("height_based_ambient_power", 1.0)?;
        let mut colour = |key, its| {
            let colour = fields.four_if_there(key)?;
            Ok::<_, Wrong>(Authored(colour.unwrap_or([its, its, its, 1.0])))
        };
        let by_height = ByHeight {
            low,
            high,
            power,
            low_colour: colour("height_based_ambient_low_color", 0.0)?,
            high_colour: colour("height_based_ambient_high_color", 1.0)?,
        };
        let is_used = fields.flag_if_there("use_height_based_ambient")?;
        Ok(Self {
            diffuse,
            mirrored,
            by_height: is_used.unwrap_or(false).then_some(by_height),
        })
    }
}

impl Spread {
    fn parse(fields: &mut Fields<'_>, [near, far, density]: [&str; 3]) -> Parsed<Self> {
        Ok(Self {
            near: Metres(fields.number(near)?),
            far: Metres(fields.number(far)?),
            density: fields.number(density)?,
        })
    }
}

impl<'bytes> Clouds<'bytes> {
    fn parse(fields: &mut Fields<'bytes>) -> Parsed<Self> {
        let skylight = (fields.number_if_there("sky_clouds_skylight")?).unwrap_or(1.0);
        let lit = fields.flag("use_sky_clouds_lighting")?;
        Ok(Self {
            stratosphere: Layer::parse(
                fields,
                ["use_stratosphere", "stratosphere_texture"],
                ["stratosphere_rotation", "stratosphere_rotation_speed"],
                Some("stratosphere_intensity_multiplier"),
            )?,
            low: Layer::parse(
                fields,
                ["use_sky_clouds", "sky_clouds_texture"],
                ["sky_clouds_rotation", "sky_clouds_rotation_speed"],
                None,
            )?,
            normals: (fields.text_if_there("sky_clouds_normal_texture")?)
                .map(|name| texture("sky_clouds_normal_texture", name))
                .transpose()?
                .flatten(),
            blend: match fields.whole("sky_clouds_blend_mode")? {
                0 => Blend::Multiplies,
                1 => Blend::Over,
                number => {
                    let (what, number) = ("way to blend", number.into());
                    return Err(Wrong::from(Fault::UnknownNumber { what, number })
                        .under("sky_clouds_blend_mode"));
                }
            },
            colour: Authored(fields.four("sky_clouds_color")?),
            sunlight: (fields.number_if_there("sky_clouds_sunlight")?).unwrap_or(1.0),
            lit: lit.then_some(Skylight(skylight)),
            below: Authored((fields.four_if_there("sky_clouds_fog_color")?).unwrap_or([1.0; 4])),
            distance: Metres(fields.number_if_there("cloud_distance")?.unwrap_or(1000.0)),
        })
    }
}

impl<'bytes> Layer<'bytes> {
    fn parse(
        fields: &mut Fields<'bytes>,
        [on, named]: [&str; 2],
        [turned, speed]: [&str; 2],
        intensity: Option<&str>,
    ) -> Parsed<Option<Self>> {
        let texture = named_where(fields, on, named)?;
        let (turned, speed) = (Degrees(fields.number(turned)?), fields.number(speed)?);
        let intensity = match intensity {
            Some(key) => fields.number_if_there(key)?.unwrap_or(1.0),
            None => 1.0,
        };
        Ok(texture.map(|texture| Self {
            texture,
            turned,
            speed,
            intensity,
        }))
    }
}

/// The texture `named` where the switch `on` is on. The game draws nothing for an empty name (0x1A4BC8).
fn named_where<'bytes>(
    fields: &mut Fields<'bytes>,
    on: &str,
    named: &str,
) -> Parsed<Option<TextureName<'bytes>>> {
    let name = fields.text(named)?;
    if fields.flag(on)? {
        texture(named, name)
    } else {
        Ok(None)
    }
}

fn texture<'bytes>(key: &str, name: crate::Text<'bytes>) -> Parsed<Option<TextureName<'bytes>>> {
    if name.is_empty() {
        return Ok(None);
    }
    (TextureName::new(name).map(Some)).map_err(|error| Wrong::from(Fault::Name(error)).under(key))
}

/// `srp_renderer_v011w`: the numbers of 0.11e's own programs, which draw the sky, the fog and the last picture of the
/// maps from it. Colours are light already.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct V011 {
    pub clouds_colour: [f32; 3],
    /// How often the clouds' texture goes around.
    pub clouds_tile: f32,
    /// The clouds thin out over this share of the way up from the horizon, by this power.
    pub clouds_fade: f32,
    pub clouds_fade_power: f32,
    /// How far the fog grows.
    pub inscatter: Metres,
    pub skylight: V011Skylight,
    pub curve: V011Curve,
}

/// What the sky gives where no probe counts (`skylight.ps`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct V011Skylight {
    pub colour: [f32; 3],
    /// It grows from nothing at `lower` to all of it at `upper`, by the power.
    pub lower: Metres,
    pub upper: Metres,
    pub power: f32,
    /// By the way a surface faces: along x and against it, up, down, along z and against it.
    pub sides: [[f32; 3]; 6],
    /// Of the sun's light, what comes to a surface that faces it.
    pub sun: [f32; 3],
}

/// The tone curve that John Hable drew for Uncharted 2, by its own names.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct V011Curve {
    pub shoulder_strength: f32,
    pub linear_strength: f32,
    pub linear_angle: f32,
    pub toe_strength: f32,
    pub toe_numerator: f32,
    pub toe_denominator: f32,
    pub linear_white: f32,
    /// Up to this much light the dark turns blue.
    pub dark_desaturation_limit: f32,
}

impl V011 {
    pub(crate) fn parse(fields: &mut Fields<'_>) -> Parsed<Self> {
        Ok(Self {
            clouds_colour: fields.three("clouds_color")?,
            clouds_tile: fields.number("clouds_u_tile")?,
            clouds_fade: fields.number("clouds_fog_up_limit")?,
            clouds_fade_power: fields.number("clouds_fog_power")?,
            inscatter: Metres(fields.number("inscatter_distance")?),
            skylight: V011Skylight {
                colour: fields.three("skylight_light")?,
                lower: Metres(fields.number("skylight_lower")?),
                upper: Metres(fields.number("skylight_upper")?),
                power: fields.number("skylight_power")?,
                sides: [
                    fields.three("environment_skycolor_x")?,
                    fields.three("environment_skycolor_minus_x")?,
                    fields.three("environment_skycolor_up")?,
                    fields.three("environment_skycolor_down")?,
                    fields.three("environment_skycolor_z")?,
                    fields.three("environment_skycolor_minus_z")?,
                ],
                sun: fields.three("sun_tint")?,
            },
            curve: V011Curve {
                shoulder_strength: fields.number("shoulder_strength")?,
                linear_strength: fields.number("linear_strength")?,
                linear_angle: fields.number("linear_angle")?,
                toe_strength: fields.number("toe_strength")?,
                toe_numerator: fields.number("toe_numerator")?,
                toe_denominator: fields.number("toe_denominator")?,
                linear_white: fields.number("linear_white")?,
                dark_desaturation_limit: fields.number("dark_desaturation_limit")?,
            },
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::{LitAs, Mark, Weather};
    use crate::build::{B, ConfigValue, F, I, bytes, path, t, table, with};
    use crate::config::parse;
    use crate::fault::{Fault, ParseError};
    use crate::project::tests::placed;
    use crate::space::{Authored, Metres};

    /// Every setting that all files have.
    fn least() -> ConfigValue {
        let numbers = [
            "sun_position_azimut",
            "sun_angle",
            "sun_intensity",
            "atmosphere_rayleighSun_multiplier",
            "atmosphere_mieSun_multiplier",
            "atmosphere_rayleighPi_multiplier",
            "atmosphere_miePi_multiplier",
            "rayleigh_fog_near_distance",
            "rayleigh_fog_far_distance",
            "rayleigh_fog_density",
            "mie_fog_near_distance",
            "mie_fog_far_distance",
            "mie_fog_density",
            "mie_fog_bias",
            "blueshift",
            "vignette_effect_power",
            "sharpen_amount",
            "stratosphere_rotation",
            "stratosphere_rotation_speed",
            "sky_clouds_rotation",
            "sky_clouds_rotation_speed",
        ];
        let colours = ["sun_color", "mie_fog_color", "sky_clouds_color"];
        let off = [
            "use_color_grading_texture",
            "use_sharpen",
            "use_stratosphere",
            "use_sky_clouds",
            "use_sky_clouds_lighting",
        ];
        let named = [
            "color_grading_texture",
            "stratosphere_texture",
            "sky_clouds_texture",
        ];
        let entries: Vec<_> = (numbers.iter().map(|&key| (key, F(1.5))))
            .chain(colours.map(|key| (key, ConfigValue::Float4([0.5; 4]))))
            .chain(off.map(|key| (key, B(false))))
            .chain(named.map(|key| (key, t("sky/a"))))
            .chain([("sky_clouds_blend_mode", I(1))])
            .collect();
        table(&entries)
    }

    /// The object that says by whose programs a map is lit.
    pub(crate) fn environment(lit: LitAs) -> ConfigValue {
        let height = match lit {
            LitAs::V026g => 0,
            LitAs::V032 => 32_909,
            LitAs::V069d => 33_001,
        };
        placed(&[
            ("game_object_type", t("environment")),
            ("full_name", t("the weather")),
            (
                "properties",
                with(&least(), &["mie_fog_base_height"], Some(I(height))),
            ),
        ])
    }

    fn read<T>(file: &ConfigValue, of: impl Fn(Weather<'_>) -> T) -> Result<T, ParseError> {
        parse(&path(), &bytes(file), Weather::parse).map(of)
    }

    #[test]
    fn a_layer_is_there_where_it_is_switched_on_and_what_a_file_leaves_out_is_the_games() {
        let on = with(&least(), &["use_sky_clouds"], Some(B(true)));
        let clouds = |weather: Weather<'_>| {
            let names = [&weather.clouds.stratosphere, &weather.clouds.low].map(|layer| {
                layer
                    .as_ref()
                    .map(|layer| layer.texture.as_str().to_owned())
            });
            (names, weather.clouds.below, weather.clouds.distance)
        };
        let white = Authored([1.0; 4]);
        let expected = ([None, Some("sky/a".to_owned())], white, Metres(1000.0));
        assert_eq!(read(&on, clouds), Ok(expected));
    }

    #[test]
    fn a_height_above_every_map_is_a_mark_and_a_new_one_is_an_error() {
        let at = |height| with(&least(), &["mie_fog_base_height"], Some(height));
        let of = |weather: Weather<'_>| (weather.fog.base, weather.finish.mark);
        assert_eq!(read(&at(I(60)), of), Ok((Some(Metres(60.0)), None)));
        assert_eq!(read(&at(I(32_919)), of), Ok((None, Some(Mark::London))));
        let error = read(&at(I(33_002)), of).expect_err("no map has it");
        let (what, number) = ("mark", 33_002);
        assert_eq!(
            (error.at.as_str(), error.fault),
            ("mie_fog_base_height", Fault::UnknownNumber { what, number })
        );
    }
}
