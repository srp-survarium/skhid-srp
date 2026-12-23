//! The sky as 0.26g draws it, with its own programs or 0.11e's: the light that comes along a direction, for a ray that
//! leaves the map (docs/notes/baked-light.md).
//!
//! Units are [`lights`](crate::lights)'s: the sky goes into the same target as the lit surfaces, so a surface with
//! nothing around it gets the mean of [`Sky::at`] over its half sphere, by the cosine. Addresses are the 0.26g exe's,
//! `.ps` and `.vs` files `shaders/stock/sm_4_0`'s, those of 0.11e `shaders/v011w`'s.
//!
//! The clouds turn while a match runs; they are as at its first moment (`scene_time` 0), as in the probes' pictures.

use std::array::from_fn;
use std::f32::consts::PI;

use binary_config_parser::ConfigValue;

use crate::dds;
use crate::lights::{
    MARKED, Rgb, colour, environment, linear, mixed, number, or, scaled, sun_direction, switch,
    text,
};
use crate::math::Vec3;
use crate::scene::{Error, Resources};

/// The sky of one project.
#[derive(Clone, Debug, PartialEq)]
pub struct Sky {
    air: Air,
    /// Toward the sun, unit.
    to_sun: Vec3,
    glow: Glow,
    dome: Dome<[f32; 2]>,
    clouds: Option<Clouds>,
}

/// The glow around the sun, by the program that draws the dome.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Glow {
    /// `atmosphere.ps`: of the sun's colour times its intensity (`sun_color`, 0x14A08C), as sharp as the project's
    /// `sun_size` (0x1A45F2).
    V026g { sun: Rgb, power: f32 },
    /// 0.11e's: of the haze's colour, times the sun's intensity up to 2.
    V011w { sun: f32 },
}

/// What a project leaves out is as `environment_properties`' constructor (0x34D9A0) has it.
struct Settings {
    to_sun: Vec3,
    recipe: &'static Recipe,
    /// `atmosphere_rayleigh_mie_parameters`: what the sun gives the air and the haze, how much each takes on the way.
    air: [f32; 4],
    glow: Glow,
    clouds: Option<CloudSettings>,
}

struct CloudSettings {
    texture: String,
    /// The sine and the cosine of its turn.
    turn: (f32, f32),
    blend: Blend,
    look: LookSettings,
}

enum LookSettings {
    /// The constants of `atmosphere_clouds.ps` (0x1A4200).
    V026g {
        colour: Rgb,
        lit: Option<LitSettings>,
        /// What the layer's lower half is filled with.
        below: Rgb,
        haze: Haze,
    },
    V011w(Faded),
}

struct LitSettings {
    normals: Option<String>,
    sun: Rgb,
    skylight: f32,
}

/// How the clouds go over the sky: `sky_clouds_blend_mode`, 0 multiplies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Blend {
    Over,
    Multiplies,
}

/// 0.11e's clouds (`atmosphere_clouds_alpha_blend.ps`, `atmosphere_clouds_modulate.ps`): they thin out to the horizon.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Faded {
    colour: Rgb,
    /// How often the texture goes around.
    tile: f32,
    power: f32,
    band: f32,
}

/// The haze between the eye and the clouds (`calculate_fog`, `fog_common.h`), of air and of dust.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Haze {
    /// How far the clouds count as.
    distance: f32,
    air: Layer,
    dust: Layer,
    colour: Rgb,
    /// The dust's colour toward the sun, and how sharply it goes there.
    sunlit: Rgb,
    glow: f32,
    /// Over this height the dust thins, by e every `falloff` metres.
    base: f32,
    falloff: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Layer {
    near: f32,
    far: f32,
    density: f32,
}

/// What sets the two builds' `make_mie_rayleigh_texture.ps` apart.
struct Recipe {
    /// From the eye to the air's end.
    steps: usize,
    /// From each of them to the sun, and back to the eye.
    ways: usize,
    /// By a km up, as powers of 2: the air's and the haze's density.
    falloff: [f32; 2],
    /// What the air takes of each colour, and what it sends on.
    out: Rgb,
    blue: Rgb,
}

const V026G: Recipe = Recipe {
    steps: 10,
    ways: 16,
    falloff: [-0.302_606_3, -1.513_031_6],
    out: [-0.858_635_6, -1.847_331_5, -3.085_641_4],
    blue: [0.820_018_6, 1.764_248, 2.946_865],
};

const V011W: Recipe = Recipe {
    steps: 20,
    ways: 50,
    falloff: [-0.151_303_16, -1.513_031_6],
    out: [-0.858_635_6, -1.488_06, -3.085_641_4],
    blue: [0.820_018_6, 1.421_134_7, 2.946_865],
};

/// The two textures the sky's colours come from.
#[derive(Clone, Debug, PartialEq)]
struct Air {
    rayleigh: Image<3>,
    mie: Image<3>,
}

/// Rows from the top.
#[derive(Clone, Debug, PartialEq)]
struct Image<const N: usize> {
    width: usize,
    texels: Vec<[f32; N]>,
}

/// A layer around the eye, as wide as endless.
#[derive(Clone, Debug, PartialEq)]
struct Dome<T> {
    facets: Vec<Facet>,
    corners: Vec<T>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Facet {
    corners: [usize; 3],
    /// A direction's products with them go as its place's shares of the corners.
    shares: [Vec3; 3],
}

#[derive(Clone, Debug, PartialEq)]
struct Clouds {
    dome: Dome<([f32; 2], Frame)>,
    /// The three largest levels: the program takes their mean.
    levels: [Image<4>; 3],
    turn: (f32, f32),
    blend: Blend,
    look: Look,
}

#[derive(Clone, Debug, PartialEq)]
enum Look {
    V026g {
        colour: Rgb,
        lit: Option<Lit>,
        below: Rgb,
        haze: Haze,
        /// The air's colour that far.
        air: Rgb,
    },
    V011w(Faded),
}

#[derive(Clone, Debug, PartialEq)]
struct Lit {
    /// Without them the normal is 0 in the program: half of the sun, 0.7 of the skylight.
    normals: Option<Image<4>>,
    sun: Rgb,
    /// The air's colour from above.
    ambient: Rgb,
}

/// The tangent, the binormal and the normal a cloud's normal is given in.
type Frame = [Vec3; 3];

impl Sky {
    /// The sky of `projects/{project}/client_project`. A sky this does not read is an error that names what it has.
    pub fn load(resources: &mut Resources, project: &str) -> Result<Self, Error> {
        let path = format!("projects/{project}/client_project");
        let config = resources
            .config(&path)?
            .ok_or_else(|| Error(format!("{path} is not in the files")))?;
        Settings::of(&config)
            .and_then(|settings| {
                let air = Air::new(settings.recipe, settings.air, settings.to_sun);
                Self::new(&settings, air, |texture| {
                    let file = format!("textures/{texture}.dds");
                    resources
                        .read(&file)?
                        .ok_or_else(|| Error(format!("{file} is not in the files")))
                })
            })
            .map_err(|Error(what)| Error(format!("{path}: {what}")))
    }

    fn new(
        settings: &Settings,
        air: Air,
        mut read: impl FnMut(&str) -> Result<Vec<u8>, Error>,
    ) -> Result<Self, Error> {
        let clouds = settings
            .clouds
            .as_ref()
            .map(|of| Clouds::new(of, &air, &mut read))
            .transpose()?;
        Ok(Self {
            air,
            to_sun: settings.to_sun,
            glow: settings.glow,
            dome: sky_dome(),
            clouds,
        })
    }

    /// The light that comes along a ray that leaves the map to a point at `height`: `direction`, unit, points away from
    /// it. The height only thins the dust before the clouds, and only over the project's `mie_fog_base_height`. Black
    /// where nothing is drawn, under the edge of the sky 10 degrees below the horizon.
    pub fn at(&self, direction: Vec3, height: f32) -> Rgb {
        let clear = self.clear(direction);
        match &self.clouds {
            Some(clouds) => clouds.over(clear, direction, self.to_sun, height),
            None => clear,
        }
    }

    /// Up to this height [`at`](Self::at) says the same for every point.
    pub fn same_up_to(&self) -> f32 {
        match &self.clouds {
            Some(Clouds {
                look: Look::V026g { haze, .. },
                ..
            }) if haze.dust.density > 0.0 => haze.base,
            _ => f32::INFINITY,
        }
    }

    /// `atmosphere.ps`.
    fn clear(&self, direction: Vec3) -> Rgb {
        let Some((corners, shares)) = self.dome.at(direction) else {
            return [0.0; 3];
        };
        let [u, v] = blend(corners.map(|&place| place), shares);
        let mie = self.air.mie.at(u, v);
        let cosine = -direction.dot(self.to_sun);
        // Away from the sun the light goes by this, and the glow by the power of the second.
        let phase = |cosine: f32| (cosine * cosine + 1.0, 1.990_025 + 1.99 * cosine);
        match self.glow {
            Glow::V026g { sun, power } => {
                let (common, sharp) = phase(cosine.max(-0.9999));
                let glow = common * GLOW / sharp.powf(power);
                let rayleigh = self.air.rayleigh.at(u.clamp(0.0, 0.87), v);
                let left = 1.0 - mie[0].clamp(0.0, 1.0);
                from_fn(|i| {
                    let air = common * 0.75 * rayleigh[i].abs().powf(1.4);
                    ((glow * sun[i] + air + mie[i]) * left).clamp(0.0, 10.0)
                })
            }
            Glow::V011w { sun } => {
                let (common, sharp) = phase(cosine);
                let glow = common * GLOW / sharp.abs().powf(1.5);
                let rayleigh = self.air.rayleigh.at(u, v);
                from_fn(|i| {
                    let air = common * 0.750_007_5 * rayleigh[i];
                    (sun * (glow * mie[i]).clamp(0.0, 10.0) + air + mie[i]).min(10_000.0)
                })
            }
        }
    }
}

const GLOW: f32 = 0.005_004_138_7;

/// 0.11e's values of a project's look: exe patch 350 draws with its programs what the table names
/// (`v011w_render.rs`, Profile::parse).
fn v011w<'a>(config: &'a ConfigValue, key: &str) -> Option<&'a ConfigValue> {
    config
        .get("srp_renderer_v011w")
        .filter(|table| table.get(key).is_some())
}

impl Settings {
    fn of(config: &ConfigValue) -> Result<Self, Error> {
        let unread = |what: &str| Err(Error(format!("a sky with {what} is not read")));
        let environment = environment(config)?;
        if or(environment, "mie_fog_base_height", 0.0, number)?.abs() > MARKED {
            return unread("another build's look (mie_fog_base_height)");
        }
        // The sun's disc is drawn with the sun when its texture is there (0x1A46AA).
        if !or(environment, "sun_moon_texture", "", text)?.is_empty()
            && or(environment, "use_sun", true, switch)?
        {
            return unread("sun_moon_texture");
        }
        if or(environment, "use_stratosphere", false, switch)? {
            return unread("use_stratosphere");
        }
        let intensity = or(environment, "sun_intensity", 1.0, number)?;
        let sun = scaled(
            linear(or(environment, "sun_color", [1.0; 3], colour)?),
            intensity,
        );
        let multiplier = |of: &str| {
            let key = format!("atmosphere_{of}_multiplier");
            or(environment, &key, 1.0, number)
        };
        let (recipe, of_air, glow) = if v011w(config, "inscatter_distance").is_some() {
            let shines = or(environment, "atmosphere_use_sun_illumination", true, switch)?;
            let sun = if shines {
                intensity.clamp(0.0, 2.0)
            } else {
                0.0
            };
            (&V011W, multiplier("rayleighSun")?, Glow::V011w { sun })
        } else {
            let power = or(environment, "sun_size", 0.7, number)?;
            // 0x1A446A sends the sun's intensity, not `atmosphere_rayleighSun_multiplier`.
            (&V026G, intensity, Glow::V026g { sun, power })
        };
        Ok(Self {
            to_sun: sun_direction(environment)? * -1.0,
            recipe,
            air: [
                of_air,
                multiplier("mieSun")?,
                multiplier("rayleighPi")?,
                multiplier("miePi")?,
            ],
            glow,
            clouds: if or(environment, "use_sky_clouds", false, switch)? {
                CloudSettings::of(config, environment, sun)?
            } else {
                None
            },
        })
    }
}

impl CloudSettings {
    fn of(
        config: &ConfigValue,
        environment: &ConfigValue,
        sun: Rgb,
    ) -> Result<Option<Self>, Error> {
        // The layer is drawn only when its texture loaded (0x1A4DE6), and nothing stands in for a missing one (0x3E1672).
        let texture = or(environment, "sky_clouds_texture", "", text)?;
        if texture.is_empty() {
            return Ok(None);
        }
        let of = |key, missing| or(environment, key, missing, number);
        let look = match v011w(config, "clouds_color") {
            Some(table) => LookSettings::V011w(Faded {
                colour: colour(table, "clouds_color")?,
                tile: number(table, "clouds_u_tile")?,
                power: number(table, "clouds_fog_power")?,
                band: number(table, "clouds_fog_up_limit")?,
            }),
            None => LookSettings::of(environment, sun)?,
        };
        Ok(Some(Self {
            texture: texture.to_owned(),
            turn: of("sky_clouds_rotation", 0.0)?.to_radians().sin_cos(),
            blend: if of("sky_clouds_blend_mode", 0.0)? == 0.0 {
                Blend::Multiplies
            } else {
                Blend::Over
            },
            look,
        }))
    }
}

impl LookSettings {
    fn of(environment: &ConfigValue, sun: Rgb) -> Result<Self, Error> {
        let of = |key, missing| or(environment, key, missing, number);
        let lit = if or(environment, "use_sky_clouds_lighting", false, switch)? {
            let normals = or(environment, "sky_clouds_normal_texture", "", text)?;
            Some(LitSettings {
                normals: (!normals.is_empty()).then(|| normals.to_owned()),
                sun,
                skylight: of("sky_clouds_skylight", 1.0)?,
            })
        } else {
            None
        };
        Ok(Self::V026g {
            colour: scaled(
                linear(or(environment, "sky_clouds_color", [1.0; 3], colour)?),
                of("sky_clouds_sunlight", 1.0)?,
            ),
            lit,
            below: linear(or(environment, "sky_clouds_fog_color", [1.0; 3], colour)?),
            haze: Haze {
                distance: of("cloud_distance", 1000.0)?,
                air: Layer {
                    near: of("rayleigh_fog_near_distance", 0.0)?,
                    far: of("rayleigh_fog_far_distance", 800.0)?,
                    density: of("rayleigh_fog_density", 0.8)?,
                },
                dust: Layer {
                    near: of("mie_fog_near_distance", 0.0)?,
                    far: of("mie_fog_far_distance", 800.0)?,
                    density: of("mie_fog_density", 0.75)?,
                },
                // The constructor's colour is linear already.
                colour: match environment.get("mie_fog_color") {
                    Some(_) => linear(colour(environment, "mie_fog_color")?),
                    None => [0.76, 0.67, 0.46],
                },
                sunlit: scaled(sun, of("mie_fog_bias", 0.6)?),
                // 0x149F2E
                glow: of("mie_fog_sun_color_falloff", 1.0)?.max(0.001),
                base: of("mie_fog_base_height", 0.0)?,
                falloff: of("mie_fog_falloff_height", 1.0)?,
            },
        })
    }
}

/// The ground's radius and the eye's distance from the middle, km.
const GROUND: f32 = 6_356.752_4;
const EYE: Vec3 = Vec3::new(0.0, 6_356.753_4, 0.0);
/// The air's outer radius, squared.
const TOP: f32 = 40_659_220.0;

fn long(v: Vec3) -> f32 {
    v.dot(v).sqrt()
}

impl Recipe {
    /// The densities' sums are in the unit of `out` and `blue`.
    const UNIT: f32 = 0.010_487_536;

    /// How much air and haze there is at a place.
    fn densities(&self, place: Vec3) -> [f32; 2] {
        let height = long(place) - GROUND;
        self.falloff.map(|falloff| (height * falloff).exp2())
    }

    /// How much there is on a way `length` long.
    fn depth(&self, from: Vec3, way: Vec3, length: f32) -> [f32; 2] {
        let step = length / self.ways as f32;
        let mut place = way * step * 0.5 + from;
        let mut sum = [0.0; 2];
        for _ in 0..self.ways {
            let here = self.densities(place);
            sum = from_fn(|i| sum[i] + here[i]);
            place = way * step + place;
        }
        sum.map(|sum| sum * step * Self::UNIT)
    }

    /// The tables' texel: steps from the eye to the air's end, the sun's light dimmed on its way to each and from there
    /// to the eye.
    fn texel(
        &self,
        [sun, haze, air_out, haze_out]: [f32; 4],
        to_sun: Vec3,
        [column, row]: [usize; 2],
    ) -> (Rgb, Rgb) {
        let (around, down) = (row as f32 * 0.024_736_95, column as f32 * 0.006_844_428_4);
        let direction = Vec3::new(
            down.sin() * around.cos(),
            down.cos(),
            down.sin() * around.sin(),
        );
        let direction = direction * (1.0 / long(direction));
        let along = -EYE.y * direction.y;
        let length = along + (TOP - (40_408_312.0 - along * along)).sqrt();
        let step = length / self.steps as f32;
        let out = self.out.map(|out| out * air_out);
        let haze_out = haze_out * 0.125_663_71;

        let (mut rayleigh, mut mie) = ([0.0; 3], [0.0; 3]);
        let mut place = direction * step * 0.5 + EYE;
        for _ in 0..self.steps {
            let [air, dust] = self
                .densities(place)
                .map(|density| density * step * Self::UNIT);
            let back = EYE - place;
            let distance = long(back);
            let to_eye = self.depth(place, back * (1.0 / distance), distance);
            let under = -place.dot(to_sun);
            let outer = under + (TOP - (place.dot(place) - under * under)).sqrt();
            let from_sun = self.depth(place, to_sun, outer);
            let through: Rgb = from_fn(|i| {
                (out[i] * (from_sun[0] + to_eye[0]) - haze_out * (from_sun[1] + to_eye[1])).exp()
            });
            rayleigh = from_fn(|i| rayleigh[i] + air * through[i]);
            mie = from_fn(|i| mie[i] + dust * through[i]);
            place = direction * step + place;
        }
        let white = [0.028_719_89, 0.032_069_717, 0.037_377_253];
        (
            from_fn(|i| sun * rayleigh[i] * self.blue[i]),
            from_fn(|i| haze * mie[i] * white[i]),
        )
    }
}

impl Air {
    const WIDTH: usize = 256;
    const HEIGHT: usize = 128;

    fn new(recipe: &Recipe, settings: [f32; 4], to_sun: Vec3) -> Self {
        let (rayleigh, mie) = (0..Self::WIDTH * Self::HEIGHT)
            .map(|at| recipe.texel(settings, to_sun, [at % Self::WIDTH, at / Self::WIDTH]))
            .unzip();
        let image = |texels| Image {
            width: Self::WIDTH,
            texels,
        };
        Self {
            rayleigh: image(rayleigh),
            mie: image(mie),
        }
    }
}

impl<const N: usize> Image<N> {
    /// The mix of the four texels around a place; the picture goes on past its edges as at the other side.
    fn at(&self, u: f32, v: f32) -> [f32; N] {
        let taps = |along: f32, side: usize| {
            let at = along * side as f32 - 0.5;
            let share = at - at.floor();
            let first = at.floor().rem_euclid(side as f32) as usize % side;
            ([first, (first + 1) % side], [1.0 - share, share])
        };
        let (columns, across) = taps(u, self.width);
        let (rows, down) = taps(v, self.texels.len() / self.width);
        let row = |row| blend(columns.map(|x| self.texels[row * self.width + x]), across);
        blend(rows.map(row), down)
    }
}

fn blend<const N: usize, const M: usize>(values: [[f32; N]; M], shares: [f32; M]) -> [f32; N] {
    from_fn(|i| {
        values
            .iter()
            .zip(shares)
            .map(|(value, share)| value[i] * share)
            .sum()
    })
}

impl<T> Dome<T> {
    /// `places` are the corners' places around the eye.
    fn new(places: &[Vec3], corners: Vec<T>, triangles: impl Iterator<Item = [usize; 3]>) -> Self {
        let facets = triangles.filter_map(|corners| {
            let [a, b, c] = corners.map(|corner| places[corner]);
            let volume = a.dot(b.cross(c));
            // At the poles two corners meet.
            (volume.abs() > 1e-6).then(|| Facet {
                corners,
                shares: [b.cross(c), c.cross(a), a.cross(b)].map(|share| share * (1.0 / volume)),
            })
        });
        Self {
            facets: facets.collect(),
            corners,
        }
    }

    /// The corners of the facet a direction meets, and their shares.
    fn at(&self, direction: Vec3) -> Option<([&T; 3], [f32; 3])> {
        // Between two facets rounding can leave a direction just outside both.
        const SLACK: f32 = -1e-5;
        self.facets.iter().find_map(|facet| {
            let shares = facet.shares.map(|share| direction.dot(share));
            shares.iter().all(|share| *share >= SLACK).then(|| {
                let shares = shares.map(|share| share.max(0.0));
                let sum: f32 = shares.iter().sum();
                (
                    facet.corners.map(|corner| &self.corners[corner]),
                    shares.map(|share| share / sum),
                )
            })
        })
    }
}

/// The dome of 0x1D1C60: two halves of 16 rings of 8 corners, from straight up to 100 degrees off.
fn sky_dome() -> Dome<[f32; 2]> {
    const RINGS: usize = 16;
    const ACROSS: usize = 8;
    let (mut places, mut corners) = (Vec::new(), Vec::new());
    for half in [1.0, -1.0] {
        for ring in 0..RINGS {
            for across in 0..ACROSS {
                let (down, flat) = (ring as f32 / 15.0 * 100.0).to_radians().sin_cos();
                let (z, x) = (half * PI * across as f32 / 7.0).sin_cos();
                places.push(Vec3::new(down * x, flat, down * z));
                corners.push([
                    ring as f32 / 16.0 + 1.0 / 32.0,
                    across as f32 / 8.0 + 1.0 / 16.0,
                ]);
            }
        }
    }
    let fields = (0..2 * RINGS * ACROSS)
        .filter(|at| at / ACROSS % RINGS < RINGS - 1 && at % ACROSS < ACROSS - 1);
    let triangles = fields.flat_map(|at| {
        let below = at + ACROSS;
        [[at, below, below + 1], [below + 1, at + 1, at]]
    });
    Dome::new(&places, corners, triangles)
}

/// The clouds' dome, a whole ball of 16 by 16 fields (0x1D0810).
fn cloud_dome() -> Dome<([f32; 2], Frame)> {
    const SIDE: usize = 17;
    let at = |i: usize| ((i / SIDE) as f32 / 16.0, (i % SIDE) as f32 / 16.0);
    let coordinates: Vec<_> = (0..SIDE * SIDE).map(at).collect();
    let places: Vec<_> = coordinates
        .iter()
        .map(|&(u, v)| {
            let ((z, x), (flat, up)) = ((2.0 * PI * u).sin_cos(), (PI * v).sin_cos());
            Vec3::new(flat * x, up, flat * z)
        })
        .collect();
    let triangles: Vec<_> = (0..SIDE * (SIDE - 1))
        .filter(|at| at % SIDE < SIDE - 1)
        .flat_map(|at| {
            let next = at + SIDE;
            [[at, at + 1, next], [next, at + 1, next + 1]]
        })
        .collect();
    let unit = |v: Vec3| {
        let length = long(v);
        if length > 1e-6 {
            v * (1.0 / length)
        } else {
            Vec3::default()
        }
    };
    // Each corner has the mean of its triangles' frames; then every two corners at one place take their mean, in turn.
    let mut frames = vec![Frame::default(); places.len()];
    for triangle in &triangles {
        let [a, b, c] = triangle.map(|corner| places[corner]);
        let [(u, v), (bu, bv), (cu, cv)] = triangle.map(|corner| coordinates[corner]);
        let (b, c) = (b - a, c - a);
        let (bu, bv, cu, cv) = (bu - u, bv - v, cu - u, cv - v);
        let over = 1.0 / (bu * cv - cu * bv);
        let own = [
            (b * cv - c * bv) * over,
            (c * bu - b * cu) * over,
            b.cross(c),
        ]
        .map(unit);
        for corner in *triangle {
            frames[corner] = from_fn(|i| frames[corner][i] + own[i]);
        }
    }
    for frame in &mut frames {
        *frame = frame.map(unit);
    }
    for a in 0..places.len() {
        for b in 0..places.len() {
            let apart = (places[a] - places[b]).array();
            if a != b && apart.iter().all(|apart| apart.abs() < 1e-5) {
                let mean = from_fn(|i| (frames[a][i] + frames[b][i]) * 0.5);
                (frames[a], frames[b]) = (mean, mean);
            }
        }
    }
    let corners = coordinates.iter().map(|&(u, v)| [u, v]).zip(frames);
    Dome::new(&places, corners.collect(), triangles.iter().copied())
}

impl Layer {
    fn taken(&self, distance: f32) -> f32 {
        1.0 - (-(distance - self.near).max(0.001) / self.far).exp()
    }
}

/// `saturate` of HLSL, which makes 0 of what is not a number.
fn saturate(x: f32) -> f32 {
    if x.is_nan() { 0.0 } else { x.clamp(0.0, 1.0) }
}

impl Haze {
    /// Its light, and the share of what lies behind that it takes.
    fn at(&self, air: Rgb, direction: Vec3, to_sun: Vec3, height: f32) -> (Rgb, f32) {
        let scattered = self.air.density * self.air.taken(self.distance).abs().powf(1.5);
        let thins = 1.0 / self.falloff;
        let low = ((height - self.base) * -thins).exp().min(1.0);
        let mut dust = saturate(self.dust.taken(self.distance) * self.dust.density * low);
        if direction.y.abs() > 0.00001 {
            let climbs = direction.y * thins;
            dust *= saturate((1.0 - (-climbs * self.distance).exp()) / climbs);
        }
        let facing = direction.dot(to_sun).max(0.0).powf(self.glow);
        let own = mixed(self.colour, self.sunlit, facing);
        let share = dust + scattered;
        let light = from_fn(|i| (air[i] * scattered + own[i] * dust) / share.max(0.00001));
        (light, saturate(share))
    }
}

impl Look {
    fn new(
        settings: &LookSettings,
        air: &Air,
        image: &mut impl FnMut(&str, u32) -> Result<Image<4>, Error>,
    ) -> Result<Self, Error> {
        let (colour, lit, below, haze) = match settings {
            LookSettings::V026g {
                colour,
                lit,
                below,
                haze,
            } => (*colour, lit, *below, haze),
            LookSettings::V011w(faded) => return Ok(Self::V011w(*faded)),
        };
        let lit = lit.as_ref().map(|lit| {
            let middle = air.rayleigh.texels[Air::WIDTH * Air::HEIGHT / 2 + Air::WIDTH / 2];
            Ok::<_, Error>(Lit {
                normals: lit
                    .normals
                    .as_ref()
                    .map(|name| image(name, 0))
                    .transpose()?,
                sun: lit.sun,
                ambient: scaled(middle, lit.skylight),
            })
        });
        let at = (haze.distance / 1300.0).min(0.8);
        Ok(Self::V026g {
            colour,
            lit: lit.transpose()?,
            below,
            haze: *haze,
            air: air.rayleigh.at(at, at),
        })
    }
}

impl Clouds {
    fn new(
        settings: &CloudSettings,
        air: &Air,
        read: &mut impl FnMut(&str) -> Result<Vec<u8>, Error>,
    ) -> Result<Self, Error> {
        let mut image = |texture: &str, halved: u32| {
            dds::linear(&read(texture)?, halved)
                .map(|(width, texels)| Image { width, texels })
                .map_err(|what| Error(format!("{texture}: {what}")))
        };
        Ok(Self {
            dome: cloud_dome(),
            levels: [
                image(&settings.texture, 0)?,
                image(&settings.texture, 1)?,
                image(&settings.texture, 2)?,
            ],
            turn: settings.turn,
            blend: settings.blend,
            look: Look::new(&settings.look, air, &mut image)?,
        })
    }

    /// The sky with the clouds on it.
    fn over(&self, clear: Rgb, direction: Vec3, to_sun: Vec3, height: f32) -> Rgb {
        match (self.at(direction, to_sun, height), self.blend) {
            (Some((light, share)), Blend::Over) => mixed(clear, light, share),
            (Some((light, _)), Blend::Multiplies) => from_fn(|i| clear[i] * light[i]),
            (None, _) => clear,
        }
    }

    /// What the layer's program writes, its colour and its alpha; `None` where it is not drawn.
    fn at(&self, direction: Vec3, to_sun: Vec3, height: f32) -> Option<(Rgb, f32)> {
        // The layer is turned about the upright axis.
        let (sine, cosine) = self.turn;
        let Vec3 { x, y, z } = direction;
        let on = Vec3::new(cosine * x - sine * z, y, sine * x + cosine * z);
        let (corners, shares) = self.dome.at(on)?;
        let [u, v] = blend(corners.map(|corner| corner.0), shares);
        let texel = |u, v| blend(self.levels.each_ref().map(|l| l.at(u, v)), [1.0 / 3.0; 3]);
        match &self.look {
            Look::V026g {
                colour,
                lit,
                below,
                haze,
                air,
            } => {
                let v = v * 0.96;
                if v >= 0.520_833_3 {
                    return Some((*below, 1.0));
                }
                let v = v * 2.0;
                let [r, g, b, alpha] = texel(u, v);
                let mut light: Rgb = from_fn(|i| [r, g, b][i] * colour[i]);
                if let Some(lit) = lit {
                    let frame = from_fn(|i| {
                        let [a, b, c] = corners.map(|corner| corner.1[i]);
                        a * shares[0] + b * shares[1] + c * shares[2]
                    });
                    // Turned back with the layer.
                    let Vec3 { x, y, z } = lit.normal(u, v, frame);
                    let normal = Vec3::new(cosine * x + sine * z, y, cosine * z - sine * x);
                    let through = direction.dot(to_sun).clamp(0.0, 1.0) * (1.0 - alpha);
                    light = lit.of(light, normal, to_sun, through);
                }
                let (before, share) = haze.at(*air, direction, to_sun, height);
                Some((mixed(light, scaled(before, 2.0), share), alpha))
            }
            Look::V011w(faded) => (v < 0.5).then(|| {
                let v = v * 2.0;
                let [r, g, b, alpha] = texel(u * faded.tile, v);
                let near = 1.0 - ((1.0 - v) / faded.band).clamp(0.0, 1.0);
                let alpha = alpha * (1.0 - near.powf(faded.power).min(1.0));
                let light = from_fn(|i| {
                    let tinted = [r, g, b][i] * faded.colour[i];
                    (1.0 - alpha) * (1.0 - tinted) + tinted
                });
                (light, alpha)
            }),
        }
    }
}

impl Lit {
    fn normal(&self, u: f32, v: f32, [tangent, binormal, normal]: Frame) -> Vec3 {
        let Some(normals) = &self.normals else {
            return Vec3::new(0.0, 0.0, 0.0);
        };
        let [_, up, _, across] = normals.at(u, v);
        let (across, up) = (across * 2.0 - 1.0, up * 2.0 - 1.0);
        let out = (1.0 - (across * across + up * up)).clamp(0.0, 1.0).sqrt();
        let normal = tangent * across - binormal * up + normal * out;
        normal * (1.0 / long(normal))
    }

    fn of(&self, colour: Rgb, normal: Vec3, to_sun: Vec3, through: f32) -> Rgb {
        let diffuse = normal.dot(to_sun) * 0.5 + 0.5;
        let ambient = (normal.y * 0.3 + 0.7).clamp(0.0, 1.0);
        from_fn(|i| {
            (diffuse * colour[i] + through.powi(4) * 6.0) * self.sun[i] + self.ambient[i] * ambient
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lights::tests::{string, table};

    fn project(more: &[(&str, ConfigValue)]) -> ConfigValue {
        let float = ConfigValue::Float;
        let mut sky = vec![
            ("sun_angle", float(40.0)),
            ("sun_position_azimut", float(70.0)),
            ("sun_intensity", ConfigValue::Integer(3)),
            ("sun_color", ConfigValue::Float3([1.0, 0.9, 0.7])),
            ("sun_size", float(0.6)),
            ("atmosphere_mieSun_multiplier", float(1.5)),
            ("atmosphere_rayleighPi_multiplier", float(1.2)),
            ("atmosphere_miePi_multiplier", float(30.0)),
            // Not what the live game goes by.
            ("atmosphere_rayleighSun_multiplier", float(5.0)),
            ("mie_fog_density", float(0.0)),
            ("rayleigh_fog_density", float(0.7)),
            ("rayleigh_fog_near_distance", float(20.0)),
            ("rayleigh_fog_far_distance", float(600.0)),
            ("use_sky_clouds", ConfigValue::Boolean(true)),
            ("use_sky_clouds_lighting", ConfigValue::Boolean(true)),
            ("sky_clouds_blend_mode", ConfigValue::Integer(1)),
            ("sky_clouds_texture", string("clouds")),
            ("sky_clouds_normal_texture", string("normals")),
            ("sky_clouds_rotation", float(300.0)),
            ("sky_clouds_color", ConfigValue::Float3([1.2, 1.1, 1.0])),
            ("sky_clouds_sunlight", float(0.9)),
            ("sky_clouds_skylight", float(1.4)),
            ("sky_clouds_fog_color", ConfigValue::Float3([0.5, 0.6, 0.7])),
            ("cloud_distance", float(400.0)),
        ];
        sky.retain(|(key, _)| more.iter().all(|(other, _)| other != key));
        sky.extend_from_slice(more);
        let environment = table(&[
            ("game_object_type", string("environment")),
            ("properties", table(&sky)),
        ]);
        table(&[("client_objects", table(&[("environment", environment)]))])
    }

    /// The same with 0.11e's look.
    fn project_v011w(more: &[(&str, ConfigValue)]) -> ConfigValue {
        let look = table(&[
            ("inscatter_distance", ConfigValue::Integer(200)),
            ("clouds_color", ConfigValue::Float3([1.5, 1.2, 0.9])),
            ("clouds_u_tile", ConfigValue::Integer(2)),
            ("clouds_fog_power", ConfigValue::Integer(3)),
            ("clouds_fog_up_limit", ConfigValue::Float(0.4)),
        ]);
        let mut sky = vec![("sun_intensity", ConfigValue::Float(0.8))];
        sky.extend_from_slice(more);
        let ConfigValue::Named(mut entries) = project(&sky) else {
            unreachable!("a table");
        };
        entries.push(("srp_renderer_v011w".to_owned(), look));
        ConfigValue::Named(entries)
    }

    /// 8 by 4 texels and two smaller levels, each block of one colour (565) and one alpha.
    fn texture(srgb: u8, blocks: [(u16, u8); 4]) -> Vec<u8> {
        let mut file = vec![0; 128];
        file[..4].copy_from_slice(b"DDS ");
        for (at, value) in [(12, 4_u32), (16, 8), (28, 3), (80, 4)] {
            file[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        file[84..88].copy_from_slice(b"DXT5");
        for (colour, alpha) in blocks {
            file.extend([alpha, alpha, 0, 0, 0, 0, 0, 0]);
            file.extend(colour.to_le_bytes());
            file.extend([0; 6]);
        }
        file.push(srgb);
        file
    }

    fn sky(config: &ConfigValue, air: Option<Air>) -> Result<Sky, Error> {
        let settings = Settings::of(config)?;
        let air = air.unwrap_or_else(|| Air::new(settings.recipe, settings.air, settings.to_sun));
        Sky::new(&settings, air, |name| {
            Ok(match name {
                "clouds" => {
                    let small = (0xA514, 128);
                    texture(1, [(0xC618, 64), (0x8410, 192), small, small])
                }
                _ => {
                    let small = (0x0400, 128);
                    texture(0, [(0x0500, 160), (0x0300, 96), small, small])
                }
            })
        })
    }

    /// The same air every way.
    fn even() -> Air {
        let image = |texel| Image {
            width: Air::WIDTH,
            texels: vec![texel; Air::WIDTH * Air::HEIGHT],
        };
        Air {
            rayleigh: image([0.1, 0.2, 0.3]),
            mie: image([0.04, 0.05, 0.06]),
        }
    }

    fn gives(sky: &Sky, expected: &[([f32; 3], Rgb)]) {
        for (direction, expected) in expected {
            let direction = Vec3::from_array(*direction);
            let light = sky.at(direction * (1.0 / long(direction)), 0.0);
            near(light, *expected);
        }
    }

    fn near(light: Rgb, expected: Rgb) {
        for (value, of) in light.into_iter().zip(expected) {
            assert!(
                (value / of - 1.0).abs() < 1e-3,
                "{light:?}, not {expected:?}"
            );
        }
    }

    // The numbers of the next tests are what the games' own programs write for these inputs, their code run step by
    // step on the processor.

    #[test]
    fn the_sky_is_as_its_programs_draw_it() {
        let sky = sky(&project(&[]), None).unwrap();
        // Overhead, near the sun, off it, under the clouds' edge, low.
        let expected = [
            ([0.3, 0.8, -0.2], [0.313_586, 0.354_795, 0.406_396]),
            ([0.25, 0.65, 0.7], [0.487_112, 0.465_018, 0.470_303]),
            ([-0.6, 0.25, 0.3], [0.502_578, 0.544_793, 0.611_118]),
            ([0.9, -0.15, 0.1], [0.217_638, 0.325_037, 0.456_263]),
            ([-0.7, 0.1, -0.8], [0.688_037, 0.985_443, 1.159_39]),
        ];
        gives(&sky, &expected);
    }

    #[test]
    fn the_older_tables_are_as_their_program_makes_them() {
        // The Radar's evening.
        let sun = table(&[
            ("sun_angle", ConfigValue::Float(17.516_516)),
            ("sun_position_azimut", ConfigValue::Float(253.2528)),
        ]);
        let to_sun = sun_direction(&sun).unwrap() * -1.0;
        for (at, rayleigh, mie) in [
            (
                [40, 20],
                [0.104_851, 0.152_84, 0.206_866],
                [0.004_033_84, 0.003_509_41, 0.002_173_71],
            ),
            (
                [228, 100],
                [0.733_443, 0.585_485, 0.289_252],
                [0.136_404, 0.089_485_2, 0.031_448_4],
            ),
        ] {
            let texel = V011W.texel([1.8, 20.0, 1.5, 2.0], to_sun, at);
            near(texel.0, rayleigh);
            near(texel.1, mie);
        }
    }

    #[test]
    fn the_older_sky_is_as_its_programs_draw_it() {
        let over = |config: &ConfigValue| sky(config, Some(even())).unwrap();
        // Overhead, near the sun, where the clouds thin out, under them.
        let blended = [
            ([0.3, 0.8, -0.2], [0.463_584, 0.493_469, 0.530_993]),
            ([0.25, 0.65, 0.7], [0.426_338, 0.450_485, 0.481_062]),
            ([-0.6, 0.2, 0.3], [0.418_671, 0.441_887, 0.471_071]),
            ([0.9, -0.1, 0.1], [0.127_55, 0.225_07, 0.322_589]),
        ];
        gives(&over(&project_v011w(&[])), &blended);
        let multiplied = [
            ([0.3, 0.8, -0.2], [0.119_045, 0.196_468, 0.264_688]),
            ([-0.6, 0.2, 0.3], [0.092_408, 0.149_731, 0.201_464]),
            ([0.9, -0.1, 0.1], [0.127_55, 0.225_07, 0.322_589]),
        ];
        let mode = ("sky_clouds_blend_mode", ConfigValue::Integer(0));
        gives(&over(&project_v011w(&[mode])), &multiplied);
    }

    #[test]
    fn the_dust_before_the_clouds_thins_with_the_height() {
        let float = ConfigValue::Float;
        let sky = sky(
            &project(&[
                ("use_sky_clouds_lighting", ConfigValue::Boolean(false)),
                ("mie_fog_color", ConfigValue::Float3([0.7, 0.75, 0.9])),
                ("mie_fog_density", float(0.5)),
                ("mie_fog_near_distance", float(10.0)),
                ("mie_fog_far_distance", float(700.0)),
                ("mie_fog_bias", float(0.3)),
                ("mie_fog_sun_color_falloff", float(2.0)),
                ("mie_fog_falloff_height", float(40.0)),
                ("mie_fog_base_height", float(75.0)),
            ]),
            Some(even()),
        )
        .unwrap();
        for (direction, height, expected) in [
            ([0.3, 0.8, -0.2], 0.0, [0.376_655, 0.393_738, 0.440_308]),
            ([0.25, 0.65, 0.7], 0.0, [0.293_829, 0.330_574, 0.420_256]),
            ([0.25, 0.65, 0.7], 130.0, [0.267_066, 0.284_623, 0.330_624]),
            ([-0.6, 0.02, 0.3], 0.0, [0.282_497, 0.318_649, 0.404_317]),
            ([-0.6, 0.02, 0.3], 130.0, [0.260_724, 0.278_943, 0.324_641]),
            ([0.9, -0.05, 0.1], 130.0, [0.273_211, 0.292_222, 0.341_594]),
            // Level: the height's share is not taken.
            ([-0.6, 0.0, 0.3], 130.0, [0.260_733, 0.279_042, 0.324_855]),
        ] {
            let direction = Vec3::from_array(direction);
            near(
                sky.at(direction * (1.0 / long(direction)), height),
                expected,
            );
        }
    }

    #[test]
    fn the_domes_have_no_gaps() {
        let (sky, clouds) = (sky_dome(), cloud_dome());
        for direction in crate::texels::hemisphere(4000) {
            let up = Vec3::new(direction.x, direction.z, direction.y);
            assert!(sky.at(up).is_some(), "{up:?}");
            assert!(clouds.at(direction).is_some(), "{direction:?}");
            assert!(clouds.at(direction * -1.0).is_some(), "{direction:?}");
        }
        assert!(sky.at(Vec3::new(0.0, -1.0, 0.0)).is_none());
    }

    #[test]
    fn clouds_lit_without_normals_are_as_their_program_draws_them() {
        let bare = project(&[("sky_clouds_normal_texture", string(""))]);
        let expected = [
            ([0.3, 0.8, -0.2], [0.458_5, 0.439_958, 0.432_686]),
            ([0.25, 0.65, 0.7], [0.390_97, 0.368_689, 0.363_891]),
            ([-0.6, 0.02, 0.3], [0.380_172, 0.357_781, 0.352_823]),
        ];
        gives(&sky(&bare, Some(even())).unwrap(), &expected);
    }

    #[test]
    fn clouds_without_a_texture_are_not_drawn() {
        let bare = sky(
            &project(&[("sky_clouds_texture", string(""))]),
            Some(even()),
        )
        .unwrap();
        assert!(bare.clouds.is_none());
    }

    #[test]
    fn a_sky_not_read_fails_by_name() {
        for (key, value) in [
            ("use_stratosphere", ConfigValue::Boolean(true)),
            ("sun_moon_texture", string("sky/moon")),
            ("mie_fog_base_height", ConfigValue::Float(-40_000.0)),
        ] {
            let error = sky(&project(&[(key, value)]), None).unwrap_err();
            assert!(error.0.contains(key), "{key}: {}", error.0);
        }
    }
}
