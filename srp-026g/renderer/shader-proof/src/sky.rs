// SPDX-License-Identifier: GPL-3.0-or-later
//! `sky.wgsl` and `scene`'s table of the air against the programs that draw the sky, the clouds and the fog: 0.26g's,
//! and 0.11e's as our packs have them. The clouds go through the shipped vertex program too, whose vertices are here as
//! the game makes them, one for each direction in place of its ball of 16 by 16 fields.

use std::f64::consts::{FRAC_PI_2, PI, TAU};

use anyhow::{Context, Result, ensure};
use game_files::weather::Blend;
use programs::number::Number;
use programs::textures::{Level, Load, Measure, Sample, Size, TextureFault, Textures};
use programs::{Attributes, Constants, Fate, Lane, PixelProgram, Program};
use shaders::bind::{Filter, Reads};
use shaders::shared;
use shaders::shared::{SharedStruct, words};
use shaders::sky::{Slot, source as ours};
use shaders::target::Target;
use shaders::weather::{AIR_ROWS, AirRow, Look};

use crate::card::Card;
use crate::harness::{Change, Proof};
use crate::limits::{Tallies, formula};
use crate::random::{Random, cross, dot, transposed, turned};
use crate::shipped::{Library, set};
use crate::weathers::{Layer, Weather};

pub const PROGRAMS: [&str; 11] = [
    AIR,
    AIR_V011,
    CLEAR,
    CLEAR_V011,
    CLOUDS,
    CLOUDS_OVER_V011,
    CLOUDS_MULTIPLY_V011,
    CLOUDS_VERTICES,
    FOG,
    FOG_ADDS_V011,
    FOG_LEAVES_V011,
];
const AIR: &str = "make_mie_rayleigh_texture.ps";
const AIR_V011: &str = "make_mie_rayleigh_texture_v011w.ps";
const CLEAR: &str = "atmosphere.ps";
const CLEAR_V011: &str = "atmosphere_v011w.ps";
const CLOUDS: &str = "atmosphere_clouds.ps";
const CLOUDS_OVER_V011: &str = "atmosphere_clouds_alpha_blend_v011w.ps";
const CLOUDS_MULTIPLY_V011: &str = "atmosphere_clouds_modulate_v011w.ps";
const CLOUDS_VERTICES: &str = "atmosphere_clouds.vs";
const FOG: &str = "atmospheric_scattering_on_geometry_temporary.ps";
const FOG_ADDS_V011: &str = "atmospheric_scattering_on_geometry_add.ps";
const FOG_LEAVES_V011: &str = "atmospheric_scattering_on_geometry_mul.ps";

/// Mips of a cloud texture that are asked for by their numbers.
const MIPS: usize = 3;
const SLOTS: usize = Slot::ALL.len() * MIPS;
/// Floats of one `Result` of sky.wgsl.
const RESULT: usize = 4 * (4 + SLOTS);
/// Rays by fours for each weather.
const FOURS: usize = 32;

/// Faults that the proof has to find.
pub const PLANTED: [(&str, Change); 9] = [
    (
        "the clouds turned by a quarter",
        ("atan2(on.z, on.x) / TURN", "atan2(-on.x, on.z) / TURN"),
    ),
    (
        "the sky upside down",
        (
            "atan2(length(direction.xz), direction.y)",
            "atan2(length(direction.xz), -direction.y)",
        ),
    ),
    (
        "the glow opposite the sun",
        (
            "from_sun = -dot(direction, weather.to_sun)",
            "from_sun = dot(direction, weather.to_sun)",
        ),
    ),
    (
        "fog in kilometres",
        (
            "let away = length(from_eye);",
            "let away = 0.001 * length(from_eye);",
        ),
    ),
    (
        "dust as dense above as below",
        ("at_eye = exp(", "at_eye = 1.0 + 0.0 * exp("),
    ),
    (
        "the clouds behind the stratosphere",
        (
            "return behind(sky, weather.clouds, clouds_v026g(",
            "return behind(clear, weather.clouds, clouds_v026g(",
        ),
    ),
    (
        "the other table",
        ("air[at.row].haze, air", "air[at.row].air, air"),
    ),
    (
        "a row of the table farther",
        ("place * (last + 1.0) - 0.5", "place * (last + 1.0) + 0.5"),
    ),
    (
        "a seam across the clouds' normals",
        ("across.x - round(across.x)", "across.x"),
    ),
];

shared! {
    struct GivenRay: 80 {
        direction: [f32; 3],
        eye_height: f32,
        to_the_right: [f32; 3],
        time: f32,
        down: [f32; 3],
        unused: f32,
        /// To the place whose fog is asked for.
        from_eye: [f32; 3],
        unused_too: f32,
        unused_as_well: [f32; 4],
    }
}

pub fn source(changes: &[Change]) -> Result<String> {
    let source = ours(&[Reads::Own(Target::Depth)]);
    // A texture is a number here, and what the normals' is asked with is written down.
    let source = source.replace("layer_texture: texture_2d<f32>", "layer_texture: u32");
    let source = source.replace("textureSampleGrad(", "answer_with_steps(");
    let proof = Proof {
        source,
        bindings: "@group(0)",
        variables: "
var<private> view: View;
var<private> moment: Moment;
var<private> weather: WeatherRow;
var<private> asked_to_the_right: vec2f;
var<private> asked_down: vec2f;

fn answer_with_steps(slot: u32, filter_number: u32, uv: vec2f, to_the_right: vec2f, down: vec2f) -> vec4f {
    asked_to_the_right = to_the_right;
    asked_down = down;
    return answer(slot, filter_number, uv);
}
",
        slots: Slot::ALL.map(|slot| slot.name()).to_vec(),
        mips: MIPS,
        given: GivenRay::STRUCT,
        main: include_str!("../wgsl/sky.wgsl"),
    };
    proof.program(changes)
}

/// What it showed besides its numbers.
#[derive(Default)]
pub struct Found {
    pub tallies: Tallies,
    pub rays: usize,
    /// How far the game's own table is from ours at other angles from the sun, as shares of the brightest colour of its
    /// row, of 0.26g and of 0.11e.
    pub around: [Vec<f32>; 2],
}

// ----------------------------------------------------------------------------------------------- the table of the air

/// Both programs add up places near 6357 km from the middle of the ground, where a float has steps of 0.5 m. Ten to
/// twenty of them, one after another, put a place off by 4 m at the most, and with it the density of the haze by 0.4 %:
/// once in what is sent and once in what is taken. Ours has 64 bits.
const HEIGHTS: f64 = 0.01;

pub fn prove_air(library: &Library, weathers: &[Weather], found: &mut Found) -> Result<()> {
    let mut done = Vec::new();
    for weather in weathers {
        if done.contains(&weather.air_settings) {
            continue;
        }
        done.push(weather.air_settings);
        let (family, number) = match weather.row.look {
            Look::V026g => (AIR, 0),
            Look::V011 => (AIR_V011, 1),
        };
        let shipped = library.pixel(family, &library.key(family, |_| None)?)?;
        let mut random = Random::of(&weather.project);
        let [x, _, z] = weather.row.to_sun;
        let beside = (f64::from(z).atan2(f64::from(x)) + FRAC_PI_2).rem_euclid(TAU);
        for _ in 0..FOURS {
            let rows: [usize; 4] = std::array::from_fn(|_| random.below(AIR_ROWS));
            let [at_right_angles, anywhere] = [beside, random.between(0.0, TAU)]
                .map(|around| air_rows(&shipped, weather, rows, around));
            let (at_right_angles, anywhere) = (at_right_angles?, anywhere?);
            for (i, row) in rows.into_iter().enumerate() {
                let at = || format!("{}, row {row}", weather.project);
                let ours = &weather.air[row];
                for (what, ours, theirs, elsewhere) in [
                    (
                        "air: its colours",
                        ours.air,
                        at_right_angles[i][0],
                        anywhere[i][0],
                    ),
                    (
                        "air: the haze's",
                        ours.haze,
                        at_right_angles[i][1],
                        anywhere[i][1],
                    ),
                ] {
                    for (ours, theirs) in ours.into_iter().zip(theirs) {
                        let limit = formula(theirs.nominal())
                            .max(HEIGHTS * f64::from(theirs.nominal().abs()));
                        found.tallies.of(what).take(ours, theirs, limit, &at);
                    }
                    let most = ours.into_iter().fold(1e-6, f32::max);
                    let apart = ours.into_iter().zip(elsewhere);
                    let apart = apart.map(|(ours, theirs)| (ours - theirs.nominal()).abs());
                    found.around[number].push(apart.fold(0.0, f32::max) / most);
                }
            }
        }
    }
    Ok(())
}

/// Air and haze of each of four rows, as a pixel of the game's pictures has them. `around` is an angle from x towards z.
fn air_rows(
    shipped: &PixelProgram,
    weather: &Weather,
    rows: [usize; 4],
    around: f64,
) -> Result<[[[Number; 3]; 2]; 4]> {
    let constants = weather.constants(shipped.program())?;
    let mut attributes = Attributes::<4>::of(shipped.program());
    attributes.fill(|_| {
        rows.map(|row| {
            // The angle down goes with x, the one around with y, a pixel of 256 in 0.0247 radians.
            [
                row as f32 + 0.5,
                (around / 0.024_736_95) as f32 + 0.5,
                0.5,
                1.0,
            ]
            .map(f32::to_bits)
        })
    });
    let run = shipped.run(&attributes, &constants, &mut Nothing)?;
    let of = |index| -> Result<[[Number; 3]; 4]> {
        let written = run.output("SV_Target", index).context("two targets")?;
        let mut all = [[Number::exact(0.0); 3]; 4];
        for (into, lanes) in all.iter_mut().zip(written) {
            *into = numbers(&lanes)?;
        }
        Ok(all)
    };
    let (air, haze) = (of(0)?, of(1)?);
    Ok(std::array::from_fn(|i| [air[i], haze[i]]))
}

fn numbers<const COUNT: usize>(lanes: &[Option<Lane>]) -> Result<[Number; COUNT]> {
    let mut all = [Number::exact(0.0); COUNT];
    for (into, lane) in all.iter_mut().zip(lanes) {
        *into = lane.context("written")?.number();
    }
    Ok(all)
}

struct Nothing;

impl Textures for Nothing {
    fn sample(&mut self, ask: &Sample<'_>) -> Result<[Number; 4], TextureFault> {
        Err(TextureFault::NoTexture(ask.texture.name.clone()))
    }

    fn load(&mut self, ask: &Load<'_>) -> Result<[Lane; 4], TextureFault> {
        Err(TextureFault::NoTexture(ask.texture.name.clone()))
    }

    fn size(&mut self, ask: &Measure<'_>) -> Result<Size, TextureFault> {
        Err(TextureFault::NoTexture(ask.texture.name.clone()))
    }
}

// -------------------------------------------------------------------------------------------------- the sky and the fog

#[derive(Clone, Copy)]
struct Ray {
    /// From the eye into the sky, no farther down than the game's dome goes.
    direction: [f64; 3],
    /// Those of the next pixels.
    to_the_right: [f64; 3],
    down: [f64; 3],
    eye_height: f32,
    time: f32,
    texels: [[f32; 4]; SLOTS],
    /// Where the fog's place is: in the view, whose eye is at 0, and how the view is turned.
    place_view: [f64; 3],
    view_from_world: [[f64; 3]; 3],
}

impl Ray {
    fn new(weather: &Weather, random: &mut Random) -> Self {
        let to_sun = weather.row.to_sun.map(f64::from);
        let clouds = &weather.row.clouds;
        let [turn_sine, turn_cosine] = [clouds.turn_sine, clouds.turn_cosine].map(f64::from);
        let direction = loop {
            let by = [0.03, 0.4, 3.0][random.below(3)];
            let anywhere: [f64; 3] = std::array::from_fn(|_| random.between(-1.0, 1.0));
            let near = match random.below(5) {
                0 => to_sun.map(|x| x / by),
                // The horizon.
                1 => [anywhere[2] / by, 0.0, anywhere[0] / by],
                // Where the clouds' picture begins and ends, a pixel or two away.
                2 => [-turn_cosine, anywhere[1], turn_sine].map(|x| x * 1000.0),
                _ => [0.0; 3],
            };
            let direction = unit(std::array::from_fn(|i| near[i] + anywhere[i]));
            if direction[1] > 100.0_f64.to_radians().cos() {
                break direction;
            }
        };
        let mut beside = || {
            let step: [f64; 3] = std::array::from_fn(|_| random.between(-1e-3, 1e-3));
            unit(std::array::from_fn(|i| direction[i] + step[i]))
        };
        let (to_the_right, down) = (beside(), beside());
        let ahead = 10.0_f64.powf(random.between(-0.5, 3.5));
        let mut across = || random.between(-0.99, 0.99) * ahead;
        // 0.11e's two passes take the depth ahead for the way in some places and ours always the way, so theirs are
        // asked straight ahead, where both are one.
        let (place_view, view_from_world) = match weather.row.look {
            Look::V026g => ([across(), across(), ahead], random.quarter_turn()),
            Look::V011 => ([0.0, 0.0, ahead], random.turn()),
        };
        Self {
            direction,
            to_the_right,
            down,
            eye_height: random.between(-20.0, 90.0) as f32,
            time: random.between(0.0, 900.0) as f32,
            texels: std::array::from_fn(|_| std::array::from_fn(|_| random.byte())),
            place_view,
            view_from_world,
        }
    }

    fn eye(&self) -> [f32; 3] {
        [0.0, self.eye_height, 0.0]
    }

    fn way(&self) -> [f64; 3] {
        turned(&transposed(&self.view_from_world), self.place_view)
    }

    fn given(&self) -> GivenRay {
        let f32s = |v: [f64; 3]| v.map(|x| x as f32);
        GivenRay {
            direction: f32s(self.direction),
            eye_height: self.eye_height,
            to_the_right: f32s(self.to_the_right),
            time: self.time,
            down: f32s(self.down),
            unused: 0.0,
            from_eye: f32s(self.way()),
            unused_too: 0.0,
            unused_as_well: [0.0; 4],
        }
    }
}

fn unit(v: [f64; 3]) -> [f64; 3] {
    let length = dot(v, v).sqrt();
    v.map(|x| x / length)
}

/// The programs that a weather is drawn with.
struct Programs {
    clear: PixelProgram,
    /// Of the stratosphere and of the clouds.
    layers: [Option<PixelProgram>; 2],
    vertices: programs::VertexProgram,
    fog: Vec<PixelProgram>,
}

impl Programs {
    fn of(library: &Library, weather: &Weather, random: &mut Random) -> Result<Self> {
        let only = |family| -> Result<PixelProgram> {
            library.pixel(family, &library.key(family, |_| None)?)
        };
        let mut layer = |layer: Option<Layer>, normals: bool| -> Result<Option<PixelProgram>> {
            if layer.is_none() {
                return Ok(None);
            }
            let family = match (weather.row.look, weather.blend) {
                (Look::V026g, _) => CLOUDS,
                (Look::V011, Blend::Over) => CLOUDS_OVER_V011,
                (Look::V011, Blend::Multiplies) => CLOUDS_MULTIPLY_V011,
            };
            // The third switch changes nothing in this program.
            let either = random.below(2) as u32;
            let key = library.key(family, |name| match name {
                "TNORMAL" => Some(normals.into()),
                "LOD_INDEX" => Some(weather.lit.into()),
                "SEQUENCE" => Some(either),
                _ => None,
            })?;
            Ok(Some(library.pixel(family, &key)?))
        };
        let layers = [
            layer(weather.stratosphere, false)?,
            layer(weather.clouds, weather.normals)?,
        ];
        let vertices = library.vertex(CLOUDS_VERTICES, &library.key(CLOUDS_VERTICES, |_| None)?)?;
        let (clear, fog) = match weather.row.look {
            Look::V026g => (CLEAR, vec![FOG]),
            Look::V011 => (CLEAR_V011, vec![FOG_ADDS_V011, FOG_LEAVES_V011]),
        };
        Ok(Self {
            clear: only(clear)?,
            layers,
            vertices,
            fog: fog.into_iter().map(only).collect::<Result<_>>()?,
        })
    }
}

/// The tables and the clouds' textures, for the four pixels of a run.
struct Answers<'a> {
    air: &'a [AirRow],
    rays: &'a [Ray],
    /// The first answer of the layer that is drawn.
    layer: usize,
    asked: Vec<Asked>,
}

struct Asked {
    slot: usize,
    pixel: usize,
    uv: [Number; 2],
    filter: Filter,
}

impl Answers<'_> {
    /// Between the middles of the rows, and past them the first and the last. The game's sampler goes around there, in
    /// the first half row: fog nearer than 2.5 m. What the clouds get from the air is one row alone.
    fn table(&self, row: impl Fn(&AirRow) -> [f32; 3], ask: &Sample<'_>) -> [Number; 4] {
        let last = self.air.len() - 1;
        let place = f64::from(ask.point[0].nominal()) * self.air.len() as f64;
        let at = match ask.sampler.name.as_str() {
            "s_nofilter" => place.floor(),
            _ => place - 0.5,
        };
        let at = at.clamp(0.0, last as f64);
        let first = (at.floor() as usize).min(last - 1);
        let share = at - first as f64;
        let (a, b) = (row(&self.air[first]), row(&self.air[first + 1]));
        let mut all = [Number::exact(1.0); 4];
        for i in 0..3 {
            let (a, b) = (f64::from(a[i]), f64::from(b[i]));
            all[i] = Number::exact((a + share * (b - a)) as f32);
        }
        all
    }
}

impl Textures for Answers<'_> {
    fn sample(&mut self, ask: &Sample<'_>) -> Result<[Number; 4], TextureFault> {
        let ray = &self.rays[ask.by.pixel];
        let (mip, filter) = match (ask.sampler.name.as_str(), ask.level) {
            ("s_anisotropic", Level::Gradients { .. }) => (0, Filter::AnisotropicAround),
            (_, Level::At(mip)) => (mip.nominal() as usize, Filter::LinearAround),
            _ => (0, Filter::LinearAround),
        };
        let slot = match ask.texture.name.as_str() {
            "t_position" => {
                return Ok([ray.place_view[2] as f32, 0.0, 0.0, 0.0].map(Number::exact));
            }
            "t_rayleigh_scattering" => return Ok(self.table(|row| row.air, ask)),
            "t_mie_scattering" => return Ok(self.table(|row| row.haze, ask)),
            "sky_clouds_texture" => self.layer + mip,
            "sky_clouds_normal_texture" => Slot::CloudNormals as usize * MIPS,
            other => return Err(TextureFault::NoTexture(other.to_owned())),
        };
        self.asked.push(Asked {
            slot,
            pixel: ask.by.pixel,
            uv: [ask.point[0], ask.point[1]],
            filter,
        });
        Ok(ray.texels[slot].map(Number::exact))
    }

    fn load(&mut self, ask: &Load<'_>) -> Result<[Lane; 4], TextureFault> {
        Err(TextureFault::NoTexture(ask.texture.name.clone()))
    }

    fn size(&mut self, ask: &Measure<'_>) -> Result<Size, TextureFault> {
        Err(TextureFault::NoTexture(ask.texture.name.clone()))
    }
}

pub fn prove(
    card: &Card,
    library: &Library,
    weathers: &[Weather],
    changes: &[Change],
    found: &mut Found,
) -> Result<()> {
    let ours = card.program(&source(changes)?, &[]);
    for weather in weathers {
        let mut random = Random::of(&weather.project);
        let programs = Programs::of(library, weather, &mut random)?;
        let rays: Vec<_> = (0..4 * FOURS)
            .map(|_| Ray::new(weather, &mut random))
            .collect();
        let given: Vec<_> = rays.iter().flat_map(|ray| words(&ray.given())).collect();
        let texels: Vec<_> = (rays.iter())
            .flat_map(|ray| ray.texels.as_flattened().iter().map(|x| x.to_bits()))
            .collect();
        let air: Vec<_> = weather.air.iter().flat_map(words).collect();
        let lists = [given, texels, air, words(&weather.row)];
        let lists = lists.each_ref().map(Vec::as_slice);
        let results = card.run(&ours, &lists, RESULT * rays.len(), rays.len())?;
        for (number, (four, ours)) in rays.chunks(4).zip(results.chunks(4 * RESULT)).enumerate() {
            let at = |i: usize| format!("{}, ray {}", weather.project, 4 * number + i);
            compare(&programs, weather, four, ours, &mut found.tallies, &at)?;
        }
        found.rays += rays.len();
    }
    Ok(())
}

/// How far an angle may be off that one of the two programs takes from a direction, in radians: WGSL promises 4096
/// units in the last place of the cotangent's inverse, and lavapipe's polynomial is good to 2e-5.
const ANGLE: f64 = 2e-5;

fn compare(
    programs: &Programs,
    weather: &Weather,
    rays: &[Ray],
    ours: &[f32],
    tallies: &mut Tallies,
    at: &dyn Fn(usize) -> String,
) -> Result<()> {
    let four = |ray: usize, at: usize| -> [f32; 4] {
        std::array::from_fn(|i| ours[ray * RESULT + 4 * at + i])
    };
    let mut answers = Answers {
        air: &weather.air,
        rays,
        layer: 0,
        asked: Vec::new(),
    };
    let clear = clear_sky(&programs.clear, weather, rays, &mut answers)?;
    let mut sky = clear.map(|Clear { colour, .. }| colour.map(|x| f64::from(x.nominal())));
    for (i, clear) in clear.iter().enumerate() {
        for ((ours, theirs), may) in four(i, 0).into_iter().zip(clear.colour).zip(clear.may) {
            let limit = formula(theirs.nominal()) + may;
            let tally = tallies.of("sky: air, haze and glow");
            tally.take(ours, theirs, limit, &|| at(i));
        }
    }

    let layers = [weather.stratosphere, weather.clouds];
    for (number, (program, layer)) in programs.layers.iter().zip(layers).enumerate() {
        let (Some(program), Some(layer)) = (program, layer) else {
            continue;
        };
        answers.layer = number * MIPS;
        let drawn = clouds(
            programs,
            program,
            weather,
            &layer,
            number,
            rays,
            &mut answers,
        )?;
        for (sky, drawn) in sky.iter_mut().zip(drawn) {
            let Some([colour @ .., alpha]) = drawn else {
                continue;
            };
            for (sky, colour) in sky.iter_mut().zip(colour) {
                *sky = match weather.blend {
                    Blend::Multiplies => *sky * colour,
                    Blend::Over => *sky + (colour - *sky) * alpha,
                };
            }
        }
    }
    for (i, theirs) in sky.into_iter().enumerate() {
        for ((ours, theirs), may) in four(i, 1).into_iter().zip(theirs).zip(clear[i].may) {
            let limit = formula(theirs as f32) + may;
            let tally = tallies.of("sky: with its clouds");
            tally.take(ours, Number::exact(theirs as f32), limit, &|| at(i));
        }
    }
    for ask in &answers.asked {
        let [u, v, filter, times] = four(ask.pixel, 4 - 1 + ask.slot);
        let at = || format!("place {}: {}", ask.slot, at(ask.pixel));
        let alike = times == 1.0 && filter == f32::from(ask.filter as u8);
        tallies.of("clouds: sampler").take_same(alike, &at);
        let [their_u, their_v] = ask.uv.map(|x| f64::from(x.nominal()));
        // A picture goes around, so a whole turn more is the same place.
        let turns = (f64::from(u) - their_u).round();
        let whole = (turns * f64::from(weather.row.clouds.tile)).fract() == 0.0;
        tallies.of("clouds: whole turns").take_same(whole, &at);
        let drift = f64::from(u).abs() / f64::from(1_u32 << 22);
        let theirs = (their_u + turns) as f32;
        let tally = tallies.of("clouds: places");
        tally.take(u, Number::exact(theirs), ANGLE / TAU + drift, &at);
        // The picture goes twice over the half turn from straight up to straight down.
        tally.take(v, Number::exact(their_v as f32), 2.0 * ANGLE / PI, &at);
    }
    if weather.row.look == Look::V026g && weather.clouds.is_some() {
        for (i, ray) in rays.iter().enumerate() {
            steps(weather, ray, four(i, 3 + SLOTS), tallies, &|| at(i));
        }
    }
    compare_fog(
        programs,
        weather,
        rays,
        &mut answers,
        &|i| four(i, 2),
        tallies,
        at,
    )
}

/// What the shipped program gives without clouds, and how far that may be off for its roundings alone.
#[derive(Clone, Copy)]
struct Clear {
    colour: [Number; 3],
    may: [f64; 3],
}

/// The sky has places where little changes much: the table's haze near the horizon, and the glow near the sun, a high
/// power of a small difference. So the shipped program runs with the angle down by [`ANGLE`] more and less too, and the
/// glow is taken as far as two roundings of the cosine bring it.
fn clear_sky(
    program: &PixelProgram,
    weather: &Weather,
    rays: &[Ray],
    answers: &mut Answers<'_>,
) -> Result<[Clear; 4]> {
    let mut all = Vec::new();
    // The eye is a constant, so each ray has a run of its own.
    for ray in rays {
        let constants = with_eye(program.program(), weather, ray)?;
        let down = ray.direction[1].clamp(-1.0, 1.0).acos();
        // The dome has 16 rings, each a texel's middle of 16 from the last, down to 100 degrees (0x1D1C60).
        let places = [0.0, ANGLE, -ANGLE, 0.0].map(|off| {
            let place = (down + off).max(0.0).to_degrees() / 100.0;
            (place * 15.0 / 16.0 + 1.0 / 32.0) as f32
        });
        let mut attributes = Attributes::<4>::of(program.program());
        attributes.fill(|element| {
            let on: [f32; 3] = std::array::from_fn(|axis| {
                (f64::from(ray.eye()[axis]) + 1000.0 * ray.direction[axis]) as f32
            });
            let is_place = element.is("TEXCOORD", 2);
            places.map(|place| {
                let value = match is_place {
                    true => [place, 0.5, 0.0, 0.0],
                    false => [on[0], on[1], on[2], 1.0],
                };
                value.map(f32::to_bits)
            })
        });
        let run = program.run(&attributes, &constants, answers)?;
        let written = run.output("SV_Target", 0).context("one target")?;
        let [colour, more, less, _] = written.map(|lanes| numbers::<3>(&lanes));
        let (colour, more, less) = (colour?, more?, less?);
        let glow = glow_may_be_off(weather, ray);
        all.push(Clear {
            colour,
            may: std::array::from_fn(|of| {
                let by_angle = [more, less].map(|other| {
                    (f64::from(other[of].nominal()) - f64::from(colour[of].nominal())).abs()
                });
                let brightest = f64::from(weather.row.sun.shares()[of]);
                by_angle.into_iter().fold(0.0, f64::max) + glow * brightest
            }),
        });
    }
    Ok(all.try_into().unwrap_or_else(|_| unreachable!("four rays")))
}

/// The glow's change by two roundings of the cosine to the sun, as a share of the sun's light.
fn glow_may_be_off(weather: &Weather, ray: &Ray) -> f64 {
    let cosine = -dot(ray.direction, unit(weather.row.to_sun.map(f64::from)));
    let (cosine, power) = match weather.row.look {
        Look::V026g => (cosine.max(-0.9999), f64::from(weather.row.glow_power)),
        Look::V011 => (cosine, 1.5),
    };
    let glow = |cosine: f64| 0.01 / (1.990_025 + 1.99 * cosine).abs().powf(power);
    let off = 2.0_f64.powi(-23);
    (glow(cosine - off) - glow(cosine + off)).abs()
}

fn with_eye<'p>(program: &'p Program, weather: &Weather, ray: &Ray) -> Result<Constants<'p>> {
    let mut constants = weather.constants(program)?;
    set(&mut constants, program, "eye_position", &ray.eye())?;
    set(&mut constants, program, "scene_time", &[ray.time])?;
    Ok(constants)
}

/// What a layer gives each pixel, or that it leaves it as it is.
fn clouds(
    programs: &Programs,
    program: &PixelProgram,
    weather: &Weather,
    layer: &Layer,
    number: usize,
    rays: &[Ray],
    answers: &mut Answers<'_>,
) -> Result<[Option<[f64; 4]>; 4]> {
    let mut all = [None; 4];
    let vertices = &programs.vertices;
    let (sine, cosine) = layer.turned.to_radians().sin_cos();
    for (i, (ray, into)) in rays.iter().zip(&mut all).enumerate() {
        let mut constants = with_eye(vertices.program(), weather, ray)?;
        // A ball around the eye, whose rows have where it is. The program takes the way through the haze from the
        // middle of the map and not from the eye, so the ball is so large here that both are one.
        let [x, y, z] = ray.eye();
        let world = [
            [LARGE, 0.0, 0.0, x],
            [0.0, LARGE, 0.0, y],
            [0.0, 0.0, LARGE, z],
            [0.0, 0.0, 0.0, 1.0],
        ];
        let mut put = |name, values: &[f32]| set(&mut constants, vertices.program(), name, values);
        put("m_W", world[..3].as_flattened())?;
        put("m_VP", world.as_flattened())?;
        put("sky_clouds_parameters2", &[sine, cosine, layer.speed, 1.0])?;
        let vertex = Vertex::new(ray.direction, [f64::from(sine), f64::from(cosine)]);
        let mut attributes = Attributes::<1>::of(vertices.program());
        attributes.fill(|element| {
            [vertex
                .attribute(&element.name, element.index)
                .map(f32::to_bits)]
        });
        let vertex = vertices.run(&attributes, &constants, &mut Nothing)?;

        let mut constants = with_eye(program.program(), weather, ray)?;
        // Both layers have one colour, times this for the stratosphere (0x1A4BA8).
        let colour = weather
            .constants
            .iter()
            .find(|(name, _)| *name == "sky_clouds_parameters0");
        let mut colour = colour.context("a colour of the clouds")?.1.clone();
        if number == 0 {
            colour.iter_mut().for_each(|x| *x *= layer.intensity);
        }
        set(
            &mut constants,
            program.program(),
            "sky_clouds_parameters0",
            &colour,
        )?;
        let mut attributes = Attributes::<4>::of(program.program());
        attributes.fill(|element| {
            let lanes = vertex.output(&element.name, element.index);
            let value: [u32; 4] = std::array::from_fn(|at| {
                let lane = lanes.as_ref().and_then(|[lanes]| *lanes.get(at)?);
                lane.map_or(0, Lane::nominal)
            });
            [value; 4]
        });
        let before = answers.asked.len();
        let run = program.run(&attributes, &constants, &mut *answers)?;
        // The other three have no pixel here.
        let asked = answers.asked.split_off(before);
        let of_this = asked.into_iter().filter(|ask| ask.pixel == i);
        answers.asked.extend(of_this);
        let is_drawn = match run.shaded[i].fate {
            Fate::Kept => true,
            Fate::Discarded => false,
            Fate::Open { nominal_kept } => nominal_kept,
        };
        if is_drawn {
            let written = run.output("SV_Target", 0).context("one target")?;
            let colour: [Number; 4] = numbers(&written[i])?;
            *into = Some(colour.map(|x| f64::from(x.nominal())));
        }
    }
    Ok(all)
}

/// The radius of the ball that the clouds are drawn on, in metres.
const LARGE: f32 = 1e8;

/// A point of the ball that the clouds are drawn on (0x1D0810), in the frame that a layer turns.
struct Vertex {
    on: [f64; 3],
    around: f64,
}

impl Vertex {
    /// The one that the vertex program brings to `direction`.
    fn new(direction: [f64; 3], [sine, cosine]: [f64; 2]) -> Self {
        let [x, y, z] = direction;
        let on = [cosine * x - sine * z, y, sine * x + cosine * z];
        Self {
            on,
            around: on[2].atan2(on[0]).rem_euclid(TAU),
        }
    }

    fn attribute(&self, name: &str, index: u32) -> [f32; 4] {
        let down = self.on[1].clamp(-1.0, 1.0).acos();
        // The way that u grows, the way that v grows, and the way in: the first cross the second, the other way
        // round (0x1D04F0).
        let tangent = [-self.around.sin(), 0.0, self.around.cos()];
        let binormal = [
            down.cos() * self.around.cos(),
            -down.sin(),
            down.cos() * self.around.sin(),
        ];
        let normal = cross(binormal, tangent);
        let vector = |[x, y, z]: [f64; 3]| [x, y, z, 1.0].map(|x| x as f32);
        match (name.to_ascii_uppercase().as_str(), index) {
            ("POSITION", _) => vector(self.on),
            ("TEXCOORD", 0) => [(self.around / TAU) as f32, (down / PI) as f32, 0.0, 0.0],
            ("TEXCOORD", 1) => vector(tangent),
            ("TEXCOORD", 2) => vector(binormal),
            ("TEXCOORD", 3) => vector(normal),
            _ => [f32::NAN; 4],
        }
    }
}

/// How far the normals' place moves to the next pixels. The game has it from its triangles, ours from the directions.
fn steps(
    weather: &Weather,
    ray: &Ray,
    ours: [f32; 4],
    tallies: &mut Tallies,
    at: &dyn Fn() -> String,
) {
    let row = &weather.row.clouds;
    let turn = [row.turn_sine, row.turn_cosine].map(f64::from);
    let place = |direction| {
        let vertex = Vertex::new(direction, turn);
        let down = vertex.on[1].clamp(-1.0, 1.0).acos();
        [vertex.around / TAU, down / PI * 1.92]
    };
    let here = place(ray.direction);
    let steps = [ray.to_the_right, ray.down].map(|beside| {
        let [u, v] = place(beside);
        let across = u - here[0];
        [across - across.round(), v - here[1]]
    });
    for (ours, theirs) in ours.into_iter().zip(steps.as_flattened()) {
        // Two places, each off by its angle, and near the zenith by the roundings of a short way across.
        let flat = ray.direction[0].hypot(ray.direction[2]).max(1e-6);
        let limit = 2.0 * ANGLE + 1e-6 / flat;
        let tally = tallies.of("clouds: steps of normals");
        tally.take(ours, Number::exact(*theirs as f32), limit, at);
    }
}

fn compare_fog(
    programs: &Programs,
    weather: &Weather,
    rays: &[Ray],
    answers: &mut Answers<'_>,
    ours: &dyn Fn(usize) -> [f32; 4],
    tallies: &mut Tallies,
    at: &dyn Fn(usize) -> String,
) -> Result<()> {
    for (i, ray) in rays.iter().enumerate() {
        let mut given = Vec::new();
        for program in &programs.fog {
            let program_of = program.program();
            let mut constants = with_eye(program_of, weather, ray)?;
            let world = transposed(&ray.view_from_world);
            let eye = ray.eye();
            let rows: [[f32; 4]; 3] = std::array::from_fn(|row| {
                let [a, b, c] = world[row].map(|x| x as f32);
                [a, b, c, eye[row]]
            });
            let size = 1024.0_f32;
            let mut put = |name, values: &[f32]| set(&mut constants, program_of, name, values);
            put("m_V2W", rows.as_flattened())?;
            put("s_eye_ray_corner", &[1.0; 3])?;
            put("screen_res", &[size, size, 1.0 / size, 1.0 / size])?;
            let [x, y, z] = ray.place_view;
            // From the upper left, where the ray's x and y are 1.
            let on_picture = [x, y].map(|across| ((1.0 - across / z) / 2.0) as f32);
            let mut attributes = Attributes::<4>::of(program_of);
            attributes.fill(|element| {
                let is_place = element.name.eq_ignore_ascii_case("SV_Position");
                let [u, v] = on_picture;
                let value = if is_place {
                    [u * size, v * size, 0.5, 1.0]
                } else {
                    [u, v, 0.0, 0.0]
                };
                [value.map(f32::to_bits); 4]
            });
            let run = program.run(&attributes, &constants, answers)?;
            let written = run.output("SV_Target", 0).context("one target")?;
            given.push(numbers::<4>(&written[i])?);
        }
        let (added, left) = match given.as_slice() {
            // Blended over what is there by its alpha.
            [[red, green, blue, share]] => {
                let share = f64::from(share.nominal());
                let added = [red, green, blue].map(|x| f64::from(x.nominal()) * share);
                (added.map(|x| x as f32), 1.0 - share)
            }
            [[red, green, blue, _], [left, ..]] => (
                [red, green, blue].map(|x| x.nominal()),
                f64::from(left.nominal()),
            ),
            _ => unreachable!("a weather has one pass of fog, or two"),
        };
        // The place that the shipped program finds is off by some roundings of numbers as large as it and as the eye's
        // height, and the fog changes no faster than by this for each metre of them.
        let way = dot(ray.place_view, ray.place_view).sqrt() + f64::from(ray.eye_height.abs());
        let row = &weather.row;
        let by_metre = match row.look {
            Look::V026g => {
                f64::from(row.air_density / row.air_far)
                    + f64::from(row.dust_density)
                        * f64::from(1.0 / row.dust_far + 1.0 / row.dust_falloff)
            }
            Look::V011 => 4.0 / f64::from(row.inscatter),
        };
        let off = 8.0 * 2.0_f64.powi(-24) * way * by_metre;
        let mine = ours(i);
        let at = || format!("{:.2} m away: {}", way, at(i));
        for (ours, theirs) in mine.into_iter().zip(added) {
            let brightest = added.into_iter().fold(1.0, f32::max);
            let limit = formula(theirs).max(off * f64::from(brightest));
            let tally = tallies.of("fog: what it adds");
            tally.take(ours, Number::exact(theirs), limit, &at);
        }
        let tally = tallies.of("fog: what it leaves");
        tally.take(mine[3], Number::exact(left as f32), 1e-6_f64.max(off), &at);
    }
    Ok(())
}

/// That every weather's place in the list is used: some have clouds that light falls on, some two layers, some neither.
pub fn has_all_kinds(weathers: &[Weather]) -> Result<()> {
    let some = |what: &str, is: &dyn Fn(&Weather) -> bool| -> Result<()> {
        ensure!(weathers.iter().any(is), "no weather {what}");
        Ok(())
    };
    some("of 0.11e", &|weather| weather.row.look == Look::V011)?;
    some("with a stratosphere", &|weather| {
        weather.stratosphere.is_some()
    })?;
    some("with a normal map", &|weather| weather.normals)?;
    some("whose clouds the sun lights", &|weather| weather.lit)?;
    some("whose clouds multiply", &|weather| {
        weather.blend == Blend::Multiplies
    })?;
    some("whose clouds cover", &|weather| {
        weather.blend == Blend::Over
    })
}
