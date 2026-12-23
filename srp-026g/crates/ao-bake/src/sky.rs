//! The sky as 0.26g draws it: the light that comes along a direction, for a ray that leaves the map
//! (docs/notes/baked-light.md).
//!
//! Units are [`lights`](crate::lights)'s: the sky goes into the same target as the lit surfaces, so a surface with
//! nothing around it gets the mean of [`Sky::at`] over its half sphere, by the cosine. Addresses are the 0.26g exe's,
//! `.ps` and `.vs` files `shaders/stock/sm_4_0`'s.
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
    /// `sun_color`: the colour times the intensity (0x14A08C).
    sun: Rgb,
    /// How sharp the glow around the sun is: the project's `sun_size` (0x1A45F2).
    glow: f32,
    dome: Dome<[f32; 2]>,
    clouds: Option<Clouds>,
}

/// What a project leaves out is as `environment_properties`' constructor (0x34D9A0) has it.
struct Settings {
    to_sun: Vec3,
    /// `atmosphere_rayleigh_mie_parameters` (0x1A446A): the first is the sun's intensity.
    air: [f32; 4],
    sun: Rgb,
    glow: f32,
    clouds: Option<CloudSettings>,
}

/// `atmosphere_clouds.ps`' and `.vs`' constants (0x1A4200).
struct CloudSettings {
    texture: String,
    /// With lighting: the texture of its normals.
    lit: Option<String>,
    colour: Rgb,
    /// What the layer's lower half is filled with.
    below: Rgb,
    /// The sine and the cosine of its turn.
    turn: (f32, f32),
    skylight: f32,
    haze: Haze,
}

/// The haze before the clouds (`fog_common.h`): the air's colour alone.
struct Haze {
    /// How far the clouds count as.
    distance: f32,
    near: f32,
    far: f32,
    density: f32,
}

/// The two textures the sky's colours come from (`make_mie_rayleigh_texture.ps`).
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
    lit: Option<Lit>,
    colour: Rgb,
    below: Rgb,
    turn: (f32, f32),
    haze: Rgb,
    haze_share: f32,
}

#[derive(Clone, Debug, PartialEq)]
struct Lit {
    normals: Image<4>,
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
                Self::new(&settings, |texture| {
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
        mut read: impl FnMut(&str) -> Result<Vec<u8>, Error>,
    ) -> Result<Self, Error> {
        let air = Air::new(settings.air, settings.to_sun);
        let clouds = settings
            .clouds
            .as_ref()
            .map(|of| Clouds::new(of, &air, &mut read))
            .transpose()?;
        Ok(Self {
            air,
            to_sun: settings.to_sun,
            sun: settings.sun,
            glow: settings.glow,
            dome: sky_dome(),
            clouds,
        })
    }

    /// The light that comes to the map along a ray that leaves it: `direction`, unit, points away from the eye. Black
    /// where nothing is drawn, under the edge of the sky 10 degrees below the horizon.
    pub fn at(&self, direction: Vec3) -> Rgb {
        let clear = self.clear(direction);
        match &self.clouds {
            Some(clouds) => {
                let (light, share) = clouds.at(direction, self.to_sun, self.sun);
                mixed(clear, light, share)
            }
            None => clear,
        }
    }

    /// `atmosphere.ps`.
    fn clear(&self, direction: Vec3) -> Rgb {
        let Some((corners, shares)) = self.dome.at(direction) else {
            return [0.0; 3];
        };
        let [u, v] = blend(corners.map(|&place| place), shares);
        let cosine = (-direction.dot(self.to_sun)).max(-0.9999);
        let common = cosine * cosine + 1.0;
        let glow = common * 0.005_004_138_7 / (1.990_025 + 1.99 * cosine).powf(self.glow);
        let rayleigh = self.air.rayleigh.at(u.clamp(0.0, 0.87), v);
        let mie = self.air.mie.at(u, v);
        let left = 1.0 - mie[0].clamp(0.0, 1.0);
        from_fn(|i| {
            let light = glow * self.sun[i] + common * 0.75 * rayleigh[i].abs().powf(1.4) + mie[i];
            (light * left).clamp(0.0, 10.0)
        })
    }
}

impl Settings {
    fn of(config: &ConfigValue) -> Result<Self, Error> {
        let unread = |what: &str| Err(Error(format!("a sky with {what} is not read")));
        let environment = environment(config)?;
        let base_height = or(environment, "mie_fog_base_height", 0.0, number)?;
        // `v011w_render.rs`, Profile::parse
        if config.get("srp_renderer_v011w").is_some() {
            return unread("0.11e's programs (srp_renderer_v011w)");
        }
        if base_height.abs() > MARKED {
            return unread("another build's look (mie_fog_base_height)");
        }
        for layer in ["use_sun_moon_texture", "use_stratosphere"] {
            if or(environment, layer, false, switch)? {
                return unread(layer);
            }
        }
        let intensity = or(environment, "sun_intensity", 1.0, number)?;
        let clouds = or(environment, "use_sky_clouds", false, switch)?
            .then(|| CloudSettings::of(environment))
            .transpose()?;
        Ok(Self {
            to_sun: sun_direction(environment)? * -1.0,
            air: [
                intensity,
                or(environment, "atmosphere_mieSun_multiplier", 1.0, number)?,
                or(environment, "atmosphere_rayleighPi_multiplier", 1.0, number)?,
                or(environment, "atmosphere_miePi_multiplier", 1.0, number)?,
            ],
            sun: scaled(
                linear(or(environment, "sun_color", [1.0; 3], colour)?),
                intensity,
            ),
            glow: or(environment, "sun_size", 0.7, number)?,
            clouds,
        })
    }
}

impl CloudSettings {
    fn of(environment: &ConfigValue) -> Result<Self, Error> {
        let unread = |what: &str| Err(Error(format!("a sky with {what} is not read")));
        // 0 multiplies the sky by the layer instead.
        if or(environment, "sky_clouds_blend_mode", 0.0, number)? == 0.0 {
            return unread("clouds of sky_clouds_blend_mode 0");
        }
        // It goes by the eye's height.
        if or(environment, "mie_fog_density", 0.75, number)? != 0.0 {
            return unread("mie_fog_density before the clouds");
        }
        let lit = if or(environment, "use_sky_clouds_lighting", false, switch)? {
            match environment.get("sky_clouds_normal_texture") {
                Some(_) => Some(text(environment, "sky_clouds_normal_texture")?.to_owned()),
                None => return unread("lit clouds that have no normals"),
            }
        } else {
            None
        };
        let of = |key, missing| or(environment, key, missing, number);
        Ok(Self {
            texture: text(environment, "sky_clouds_texture")?.to_owned(),
            lit,
            colour: scaled(
                linear(or(environment, "sky_clouds_color", [1.0; 3], colour)?),
                of("sky_clouds_sunlight", 1.0)?,
            ),
            below: linear(or(environment, "sky_clouds_fog_color", [1.0; 3], colour)?),
            turn: of("sky_clouds_rotation", 0.0)?.to_radians().sin_cos(),
            skylight: of("sky_clouds_skylight", 1.0)?,
            haze: Haze {
                distance: of("cloud_distance", 1000.0)?,
                near: of("rayleigh_fog_near_distance", 0.0)?,
                far: of("rayleigh_fog_far_distance", 800.0)?,
                density: of("rayleigh_fog_density", 0.8)?,
            },
        })
    }
}

/// `exp2` of a height's two densities: the air's and the haze's.
fn densities(height: f32) -> [f32; 2] {
    [-0.302_606_3, -1.513_031_6].map(|falloff| (height * falloff).exp2())
}

/// The ground's radius and the eye's distance from the middle, km.
const GROUND: f32 = 6_356.752_4;
const EYE: Vec3 = Vec3::new(0.0, 6_356.753_4, 0.0);
/// The air's outer radius, squared.
const TOP: f32 = 40_659_220.0;

fn long(v: Vec3) -> f32 {
    v.dot(v).sqrt()
}

/// The sums of the densities over 16 steps of a way `length` long.
fn depth(from: Vec3, way: Vec3, length: f32) -> [f32; 2] {
    let step = length * 0.0625;
    let mut place = way * step * 0.5 + from;
    let mut sum = [0.0; 2];
    for _ in 0..16 {
        let here = densities(long(place) - GROUND);
        sum = from_fn(|i| sum[i] + here[i]);
        place = way * step + place;
    }
    sum.map(|sum| sum * (length * 0.000_655_471))
}

impl Air {
    const WIDTH: usize = 256;
    const HEIGHT: usize = 128;

    fn new(settings: [f32; 4], to_sun: Vec3) -> Self {
        let (rayleigh, mie) = (0..Self::WIDTH * Self::HEIGHT)
            .map(|at| {
                let (column, row) = (at % Self::WIDTH, at / Self::WIDTH);
                Self::texel(settings, to_sun, column as f32, row as f32)
            })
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

    /// `make_mie_rayleigh_texture.ps`: ten steps from the eye to the air's end, the sun's light dimmed on its way to
    /// each and from there to the eye.
    fn texel(
        [sun, haze, air_out, haze_out]: [f32; 4],
        to_sun: Vec3,
        column: f32,
        row: f32,
    ) -> (Rgb, Rgb) {
        let (around, down) = (row * 0.024_736_95, column * 0.006_844_428_4);
        let direction = Vec3::new(
            down.sin() * around.cos(),
            down.cos(),
            down.sin() * around.sin(),
        );
        let direction = direction * (1.0 / long(direction));
        let along = -EYE.y * direction.y;
        let length = along + (TOP - (40_408_312.0 - along * along)).sqrt();
        let step = length * 0.1;
        let out = [-0.858_635_6, -1.847_331_5, -3.085_641_4].map(|out| out * air_out);
        let haze_out = haze_out * 0.125_663_71;

        let (mut rayleigh, mut mie) = ([0.0; 3], [0.0; 3]);
        let mut place = direction * step * 0.5 + EYE;
        for _ in 0..10 {
            let [air, dust] =
                densities(long(place) - GROUND).map(|density| density * length * 0.001_048_753_6);
            let back = EYE - place;
            let distance = long(back);
            let to_eye = depth(place, back * (1.0 / distance), distance);
            let under = -place.dot(to_sun);
            let outer = under + (TOP - (place.dot(place) - under * under)).sqrt();
            let from_sun = depth(place, to_sun, outer);
            let through: Rgb = from_fn(|i| {
                (out[i] * (from_sun[0] + to_eye[0]) - haze_out * (from_sun[1] + to_eye[1])).exp()
            });
            rayleigh = from_fn(|i| rayleigh[i] + air * through[i]);
            mie = from_fn(|i| mie[i] + dust * through[i]);
            place = direction * step + place;
        }
        let blue = [0.820_018_6, 1.764_248, 2.946_865];
        let white = [0.028_719_89, 0.032_069_717, 0.037_377_253];
        (
            from_fn(|i| sun * rayleigh[i] * blue[i]),
            from_fn(|i| haze * mie[i] * white[i]),
        )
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

impl Clouds {
    fn new(
        settings: &CloudSettings,
        air: &Air,
        read: &mut impl FnMut(&str) -> Result<Vec<u8>, Error>,
    ) -> Result<Self, Error> {
        let mut image = |texture: &str, levels: std::ops::Range<u32>| {
            let file = read(texture)?;
            levels
                .map(|halved| dds::linear(&file, halved))
                .map(|level| level.map(|(width, texels)| Image { width, texels }))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|what| Error(format!("{texture}: {what}")))
        };
        let levels = image(&settings.texture, 0..3)?;
        let lit = match &settings.lit {
            Some(texture) => image(texture, 0..1)?.pop().map(|normals| Lit {
                normals,
                ambient: scaled(
                    air.rayleigh.texels[Air::WIDTH * Air::HEIGHT / 2 + Air::WIDTH / 2],
                    settings.skylight,
                ),
            }),
            None => None,
        };
        let Haze {
            distance,
            near,
            far,
            density,
        } = settings.haze;
        let scattering = density
            * (1.0 - (-(distance - near).max(0.001) / far).exp())
                .abs()
                .powf(1.5);
        let at = (distance / 1300.0).min(0.8);
        Ok(Self {
            dome: cloud_dome(),
            levels: levels
                .try_into()
                .map_err(|_| Error(format!("{}: too few levels", settings.texture)))?,
            lit,
            colour: settings.colour,
            below: settings.below,
            turn: settings.turn,
            haze: scaled(
                air.rayleigh.at(at, at),
                2.0 * scattering / scattering.max(1e-5),
            ),
            haze_share: scattering.clamp(0.0, 1.0),
        })
    }

    /// `atmosphere_clouds.ps`: the clouds' light, and the share of the sky they take.
    fn at(&self, direction: Vec3, to_sun: Vec3, sun: Rgb) -> (Rgb, f32) {
        // The layer is turned about the upright axis.
        let (sine, cosine) = self.turn;
        let Vec3 { x, y, z } = direction;
        let on = Vec3::new(cosine * x - sine * z, y, sine * x + cosine * z);
        let Some((corners, shares)) = self.dome.at(on) else {
            return ([0.0; 3], 0.0);
        };
        let [u, v] = blend(corners.map(|corner| corner.0), shares);
        let v = v * 0.96;
        if v >= 0.520_833_3 {
            return (self.below, 1.0);
        }
        let v = v * 2.0;
        let [r, g, b, alpha] = blend(self.levels.each_ref().map(|l| l.at(u, v)), [1.0 / 3.0; 3]);
        let mut light: Rgb = from_fn(|i| [r, g, b][i] * self.colour[i]);
        if let Some(lit) = &self.lit {
            let [_, up, _, across] = lit.normals.at(u, v);
            let (across, up) = (across * 2.0 - 1.0, up * 2.0 - 1.0);
            let out = (1.0 - (across * across + up * up)).clamp(0.0, 1.0).sqrt();
            let [tangent, binormal, normal] = from_fn(|i| {
                let [a, b, c] = corners.map(|corner| corner.1[i]);
                a * shares[0] + b * shares[1] + c * shares[2]
            });
            let normal = tangent * across - binormal * up + normal * out;
            let normal = normal * (1.0 / long(normal));
            // Turned back with the layer.
            let Vec3 { x, y, z } = normal;
            let normal = Vec3::new(cosine * x + sine * z, y, cosine * z - sine * x);
            let diffuse = normal.dot(to_sun) * 0.5 + 0.5;
            let through = direction.dot(to_sun).clamp(0.0, 1.0) * (1.0 - alpha);
            let ambient = (normal.y * 0.3 + 0.7).clamp(0.0, 1.0);
            light = from_fn(|i| {
                (diffuse * light[i] + through.powi(4) * 6.0) * sun[i] + lit.ambient[i] * ambient
            });
        }
        (mixed(light, self.haze, self.haze_share), alpha)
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

    fn sky(config: &ConfigValue) -> Result<Sky, Error> {
        Sky::new(&Settings::of(config)?, |name| {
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

    #[test]
    fn the_sky_is_as_the_games_programs_draw_it() {
        let sky = sky(&project(&[])).unwrap();
        // What `make_mie_rayleigh_texture`, `atmosphere` and `atmosphere_clouds` write, their code run step by step on
        // the processor: overhead, near the sun, off it, under the clouds' edge, low.
        for (direction, expected) in [
            ([0.3, 0.8, -0.2], [0.313_586, 0.354_795, 0.406_396]),
            ([0.25, 0.65, 0.7], [0.487_112, 0.465_018, 0.470_303]),
            ([-0.6, 0.25, 0.3], [0.502_578, 0.544_793, 0.611_118]),
            ([0.9, -0.15, 0.1], [0.217_638, 0.325_037, 0.456_263]),
            ([-0.7, 0.1, -0.8], [0.688_037, 0.985_443, 1.159_39]),
        ] {
            let direction = Vec3::from_array(direction);
            let light = sky.at(direction * (1.0 / long(direction)));
            for (value, expected) in light.into_iter().zip(expected) {
                assert!(
                    (value / expected - 1.0).abs() < 1e-3,
                    "{light:?}, not {expected}"
                );
            }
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
    fn a_sky_not_read_fails_by_name() {
        for (key, value) in [
            ("use_stratosphere", ConfigValue::Boolean(true)),
            ("use_sun_moon_texture", ConfigValue::Boolean(true)),
            ("sky_clouds_blend_mode", ConfigValue::Integer(0)),
            ("mie_fog_density", ConfigValue::Float(0.2)),
            ("mie_fog_base_height", ConfigValue::Float(-40_000.0)),
        ] {
            let error = sky(&project(&[(key, value)])).unwrap_err();
            assert!(error.0.contains(key), "{key}: {}", error.0);
        }
    }
}
