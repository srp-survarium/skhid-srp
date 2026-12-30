// SPDX-License-Identifier: GPL-3.0-or-later
//! `finish.wgsl` and `present.wgsl` against the programs that make the last picture: 0.26g's with the curves that our
//! packs added to it, and 0.11e's. Bloom, scattered light and grain are 0 in both: ours have none yet.

use std::collections::BTreeMap;

use anyhow::{Context, Result, ensure};
use programs::number::Number;
use programs::textures::{Load, Measure, Sample, Size, TextureFault, Textures};
use programs::{Attributes, Constants, Lane, PixelProgram};
use shaders::bind::Reads;
use shaders::shared;
use shaders::shared::{SharedStruct, words};
use shaders::target::Target;
use shaders::weather::Look;
use shaders::{finish, present};

use crate::card::Card;
use crate::harness::{Change, Proof};
use crate::limits::{Tallies, formula};
use crate::random::Random;
use crate::shipped::{Library, set};
use crate::weathers::{LIGHTS, Weather};

pub const PROGRAMS: [&str; 5] = [CURVE, CURVE_V011, SHARPEN, GAMMA, GAMMA_V011];
const CURVE: &str = "complex_post_process_blend.ps";
const CURVE_V011: &str = "complex_post_process_blend_v011w_026g.ps";
const SHARPEN: &str = "aberration.ps";
const GAMMA: &str = "copy_image.ps";
const GAMMA_V011: &str = "copy_image_v011w_026g.ps";

/// Faults that the proof has to find.
pub const PLANTED_CURVE: [(&str, Change); 6] = [
    (
        "gamma twice",
        (
            "encoded = encoded_from_linear(colour);",
            "encoded = encoded_from_linear(encoded_from_linear(colour));",
        ),
    ),
    (
        "0.11e's colours with 0.26g's gamma",
        ("if last.look == LOOK_V026G {", "if true {"),
    ),
    (
        "the dark turned blue before the curve",
        (
            "dot(colour, vec3f(0.3, 0.7, 0.2))",
            "dot(seen, vec3f(0.3, 0.7, 0.2))",
        ),
    ),
    (
        "the cube read from edge to edge",
        (
            "encoded * ((CUBE_SIDE - 1.0) / CUBE_SIDE) + 0.5 / CUBE_SIDE",
            "encoded",
        ),
    ),
    (
        "the darker edges on encoded colours",
        (
            "(graded + last.toe) * pow(1.0 - away, last.vignette) - last.toe",
            "graded * pow(1.0 - away, last.vignette)",
        ),
    ),
    ("no lens", ("1.0 + away * last.lens * last.lens", "1.0")),
];
pub const PLANTED_WAY: [(&str, Change); 3] = [
    (
        "sharpened by encoded colours",
        (
            "sqrt(max(way.sharpen * (here * here - square) + square, vec3f(0.0)))",
            "way.sharpen * (here - around) + around",
        ),
    ),
    (
        "around the next pixel",
        ("vec2i(x, y) - 2", "vec2i(x, y) - 1"),
    ),
    (
        "the player's gamma on a colour with its toe",
        ("(encoded + way.toe) / (1.0 + way.toe)", "encoded"),
    ),
];

/// What a screen can show at the best is steps of 10 bits, as our picture has.
const HALF_A_STEP: f64 = 0.5 / 1023.0;

shared! {
    struct GivenLight: 48 {
        seen: [f32; 3],
        row: u32,
        from_cube: [f32; 3],
        unused: f32,
        place: [f32; 2],
        unused_too: f32,
        unused_as_well: f32,
    }
}

shared! {
    struct GivenWay: 16 {
        sharpen: f32,
        power: f32,
        toe: f32,
        unused: f32,
    }
}

pub fn curve_source(changes: &[Change]) -> Result<String> {
    let source = finish::source(&[Reads::Own(Target::Light)]);
    let source = source.replace("textureSampleLevel(t_grading, ", "answer_of_cube(");
    let proof = Proof {
        source,
        bindings: "@group(0)",
        variables: "
var<private> last: FinishRow;
var<private> from_cube: vec3f;
// Coordinates and the filter's number.
var<private> asked_of_cube: vec4f;

fn answer_of_cube(filter_number: u32, place: vec3f, mip: f32) -> vec4f {
    asked_of_cube = vec4f(place, f32(filter_number) + mip);
    return vec4f(from_cube, 1.0);
}
",
        // The list of flat textures has none, and WGSL no list of nothing.
        slots: vec!["no_texture"],
        mips: 1,
        given: GivenLight::STRUCT,
        main: include_str!("../wgsl/finish.wgsl"),
    };
    proof.program(changes)
}

pub fn way_source(changes: &[Change]) -> Result<String> {
    let source = present::source(&present::READS);
    let source = source.replace(
        "textureLoad(picture, pixel, 0)",
        "pixels[pixel.y * 5 + pixel.x]",
    );
    let source = source.replace("textureDimensions(picture)", "vec2u(5u)");
    let proof = Proof {
        source,
        bindings: "@group(0)",
        variables: "
var<private> way: PresentRow;
var<private> pixels: array<vec4f, 25>;
",
        slots: vec!["no_texture"],
        mips: 1,
        given: GivenWay::STRUCT,
        main: include_str!("../wgsl/present.wgsl"),
    };
    proof.program(changes)
}

/// What the shipped programs read.
struct Answers<'a> {
    /// By their names, for each of the four pixels.
    flat: BTreeMap<&'a str, [[f32; 3]; 4]>,
    cube: [[f32; 3]; 4],
    asked: [Option<[Number; 3]>; 4],
}

impl Textures for Answers<'_> {
    fn sample(&mut self, ask: &Sample<'_>) -> Result<[Number; 4], TextureFault> {
        let pixel = ask.by.pixel;
        let [x, y, z] = if ask.texture.name == "t_color_grading_lut" {
            self.asked[pixel] = Some(ask.point);
            self.cube[pixel]
        } else {
            let of = self.flat.get(ask.texture.name.as_str());
            of.ok_or_else(|| TextureFault::NoTexture(ask.texture.name.clone()))?[pixel]
        };
        Ok([x, y, z, 1.0].map(Number::exact))
    }

    fn load(&mut self, ask: &Load<'_>) -> Result<[Lane; 4], TextureFault> {
        let of = self.flat.get(ask.texture.name.as_str());
        let of = of.ok_or_else(|| TextureFault::NoTexture(ask.texture.name.clone()))?;
        let [x, y, z] = of[ask.by.pixel];
        Ok([x, y, z, 1.0].map(|x| Lane::from(Number::exact(x))))
    }

    fn size(&mut self, ask: &Measure<'_>) -> Result<Size, TextureFault> {
        Err(TextureFault::NoTexture(ask.texture.name.clone()))
    }
}

/// The colours that a program writes, where each pixel has its place in the picture.
fn written(
    program: &PixelProgram,
    constants: &Constants<'_>,
    places: [[f32; 2]; 4],
    answers: &mut Answers<'_>,
) -> Result<[[Number; 3]; 4]> {
    let mut attributes = Attributes::<4>::of(program.program());
    attributes.fill(|_| places.map(|[u, v]| [u, v, 0.0, 0.0].map(f32::to_bits)));
    let run = program.run(&attributes, constants, answers)?;
    let written = run.output("SV_Target", 0).context("one target")?;
    let mut all = [[Number::exact(0.0); 3]; 4];
    for (into, lanes) in all.iter_mut().zip(&written) {
        for (into, lane) in into.iter_mut().zip(lanes) {
            *into = lane.context("written")?.number();
        }
    }
    Ok(all)
}

/// `copy_image.ps`, with which the game goes from light to the screen.
struct Gamma([PixelProgram; 2]);

impl Gamma {
    fn of(library: &Library) -> Result<Self> {
        let only = |family| library.pixel(family, &library.key(family, |_| None)?);
        Ok(Self([only(GAMMA)?, only(GAMMA_V011)?]))
    }

    fn encoded(&self, look: Look, of: [[f32; 3]; 4], gamma: f32) -> Result<[[Number; 3]; 4]> {
        let program = &self.0[look as usize];
        let mut constants = Constants::of(program.program());
        set(
            &mut constants,
            program.program(),
            "gamma_correction_factor",
            &[gamma],
        )?;
        let mut answers = Answers {
            flat: BTreeMap::from([("t_base", of)]),
            cube: [[0.0; 3]; 4],
            asked: [None; 4],
        };
        written(program, &constants, [[0.5; 2]; 4], &mut answers)
    }
}

/// Fours of pixels for each light that the eye may be used to.
const FOURS: usize = 12;

pub fn prove_curve(
    card: &Card,
    library: &Library,
    weathers: &[Weather],
    changes: &[Change],
    tallies: &mut Tallies,
) -> Result<()> {
    let ours = card.program(&curve_source(changes)?, &[]);
    let key = library.key(CURVE, |name| {
        Some(if name == "POST_PROCESS_QUALITY" { 2 } else { 0 })
    })?;
    let shipped = [
        library.pixel(CURVE, &key)?,
        library.pixel(CURVE_V011, &library.key(CURVE_V011, |_| None)?)?,
    ];
    let gamma = Gamma::of(library)?;
    for weather in weathers {
        // A map whose curve is not read has none.
        ensure!(
            weather.finish.is_empty() || weather.finish.len() == LIGHTS.len(),
            "a row for each light"
        );
        let mut random = Random::of(&weather.project);
        let given: Vec<_> = (0..weather.finish.len() * FOURS * 4)
            .map(|at| {
                let brightest = 10.0_f64.powf(random.between(-4.0, 1.7));
                GivenLight {
                    // Now and then there is none.
                    seen: std::array::from_fn(|_| match random.below(8) {
                        0 => 0.0,
                        _ => (random.share() * brightest) as f32,
                    }),
                    row: (at / (FOURS * 4)) as u32,
                    from_cube: std::array::from_fn(|_| random.byte()),
                    unused: 0.0,
                    place: std::array::from_fn(|_| random.share() as f32),
                    unused_too: 0.0,
                    unused_as_well: 0.0,
                }
            })
            .collect();
        if given.is_empty() {
            continue;
        }
        let lists = [
            given.iter().flat_map(words).collect::<Vec<_>>(),
            weather.finish.iter().flat_map(words).collect(),
        ];
        let lists = lists.each_ref().map(Vec::as_slice);
        let results = card.run(&ours, &lists, 8 * given.len(), given.len())?;
        let shipped = &shipped[weather.row.look as usize];
        for (four, ours) in given.chunks(4).zip(results.chunks(4 * 8)) {
            let of = |field: fn(&GivenLight) -> [f32; 3]| -> [[f32; 3]; 4] {
                std::array::from_fn(|i| field(&four[i]))
            };
            let light = LIGHTS[four[0].row as usize];
            let mut answers = Answers {
                flat: BTreeMap::from([
                    ("t_frame_color", of(|one| one.seen)),
                    ("t_frame_luminance", [[light, 0.0, 0.0]; 4]),
                    ("t_light_scattering_result", [[0.0; 3]; 4]),
                    ("t_bloom_combine", [[0.0; 3]; 4]),
                ]),
                cube: of(|one| one.from_cube),
                asked: [None; 4],
            };
            let mut constants = weather.constants(shipped.program())?;
            set(
                &mut constants,
                shipped.program(),
                "bloom_parameters",
                &[0.0],
            )?;
            let places = std::array::from_fn(|i| four[i].place);
            let linear = written(shipped, &constants, places, &mut answers)?;
            let linear = linear.map(|colour| colour.map(Number::nominal));
            let theirs = gamma.encoded(weather.row.look, linear, 1.0)?;
            for (i, theirs) in theirs.into_iter().enumerate() {
                let ours = &ours[8 * i..8 * (i + 1)];
                let at = || {
                    let GivenLight { seen, place, .. } = &four[i];
                    let project = &weather.project;
                    format!("{seen:?} at {place:?}, an eye used to {light}: {project}")
                };
                let asked = answers.asked[i].context("the cube is read")?;
                // The colours before the cube, half a step of 10 bits in any of its 16 texels.
                for (ours, theirs) in ours[4..7].iter().zip(asked) {
                    let tally = tallies.of("last picture: in the cube");
                    tally.take(*ours, theirs, HALF_A_STEP * 15.0 / 16.0, &at);
                }
                let to_edge = ours[7] == f32::from(finish::FILTER as u8);
                tallies.of("last picture: sampler").take_same(to_edge, &at);
                for (ours, theirs) in ours.iter().zip(theirs) {
                    let tally = tallies.of("last picture: encoded");
                    tally.take(*ours, theirs, HALF_A_STEP, &at);
                }
            }
        }
    }
    Ok(())
}

/// The gammas that a player can choose lie between these two.
const GAMMAS: [f64; 2] = [0.5, 2.0];
const PICTURES: usize = 4096;

/// Five rows of five, whose middle is the one that is looked at.
type Pixels = [[f32; 4]; 25];

/// `sharpens` are those that the maps have.
pub fn prove_way(
    card: &Card,
    library: &Library,
    sharpens: &[f32],
    changes: &[Change],
    tallies: &mut Tallies,
) -> Result<()> {
    let ours = card.program(&way_source(changes)?, &[]);
    let key = library.key(SHARPEN, |name| Some(u32::from(name == "TNORMAL")))?;
    let sharpen = library.pixel(SHARPEN, &key)?;
    let gamma = Gamma::of(library)?;
    let mut random = Random::of("the way to a screen");
    let given: Vec<(GivenWay, Pixels)> = (0..PICTURES)
        .map(|at| {
            // Half of them flat but for some noise, as most of a picture is.
            let around: [f32; 3] = std::array::from_fn(|_| random.share() as f32);
            let much = random.one_of(&[0.05, 1.0]);
            let pixels = std::array::from_fn(|_| {
                let [red, green, blue] = around.map(|x| x + (random.byte() - x) * much);
                [red, green, blue, 1.0]
            });
            let look = [Look::V026g, Look::V011][at % 2];
            let way = GivenWay {
                sharpen: random.one_of(sharpens),
                power: 1.0 / random.between(GAMMAS[0], GAMMAS[1]) as f32,
                toe: match look {
                    Look::V026g => 0.055,
                    Look::V011 => 0.0,
                },
                unused: 0.0,
            };
            (way, pixels)
        })
        .collect();
    let ways: Vec<_> = given.iter().flat_map(|(way, _)| words(way)).collect();
    let pixels = given.iter().flat_map(|(_, pixels)| pixels.as_flattened());
    let pixels: Vec<_> = pixels.map(|x| x.to_bits()).collect();
    let results = card.run(&ours, &[&ways, &pixels], 8 * given.len(), given.len())?;
    for (number, ((one, pixels), ours)) in given.iter().zip(results.chunks(8)).enumerate() {
        let at = || format!("picture {number}, sharpened by {}", one.sharpen);
        let [red, green, blue, _] = pixels[12];
        let here = [red, green, blue];
        let mut constants = Constants::of(sharpen.program());
        let parameters = [f32::NAN, f32::NAN, one.sharpen, f32::NAN];
        set(
            &mut constants,
            sharpen.program(),
            "aberration_parameters",
            &parameters,
        )?;
        let mut answers = Answers {
            flat: BTreeMap::from([
                ("t_frame_color", [here; 4]),
                ("t_frame_color_downsampled", [game_blurred(pixels); 4]),
            ]),
            cube: [[0.0; 3]; 4],
            asked: [None; 4],
        };
        let [theirs, ..] = written(&sharpen, &constants, [[0.5; 2]; 4], &mut answers)?;
        for (ours, theirs) in ours.iter().zip(theirs) {
            let tally = tallies.of("on the way: sharpened");
            // It ends in a root, which makes much of a rounding near 0.
            let limit = formula(theirs.nominal()).max(1e-4);
            tally.take(*ours, theirs, limit, &at);
        }

        let look = [Look::V026g, Look::V011][number % 2];
        // Before its own gamma the shipped program has light, ours a colour that is encoded for a gamma of 1.
        let linear = here.map(|x| {
            let (toe, power) = match look {
                Look::V026g => (0.055, 2.4),
                Look::V011 => (0.0, 2.2),
            };
            ((f64::from(x) + toe) / (1.0 + toe)).powf(power) as f32
        });
        let [theirs, ..] = gamma.encoded(look, [linear; 4], 1.0 / one.power)?;
        for (ours, theirs) in ours[4..].iter().zip(theirs) {
            let tally = tallies.of("on the way: gamma");
            tally.take(*ours, theirs, HALF_A_STEP / 4.0, &at);
        }
    }
    Ok(())
}

/// What the game has as the mean around the middle one of 25 pixels: a picture of half the size, each pixel of it the
/// mean of four (0x141700), read between its pixels. That goes four ways, by where the four lie; ours is their mean.
fn game_blurred(pixels: &Pixels) -> [f32; 3] {
    let pixel = |x: i32, y: i32, of: usize| f64::from(pixels[(y * 5 + x) as usize][of]);
    let mut sum = [0.0; 3];
    for (odd_x, odd_y) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
        // Where the middle pixel lies in the half picture: past the middle of its own pixel there, or before it.
        let along = |odd: i32| {
            let nearest = 2 - odd;
            let other = if odd == 1 { nearest + 2 } else { nearest - 2 };
            [(nearest, 0.75), (other, 0.25)]
        };
        for (x, share_x) in along(odd_x) {
            for (y, share_y) in along(odd_y) {
                for (of, sum) in sum.iter_mut().enumerate() {
                    let four = [(0, 0), (0, 1), (1, 0), (1, 1)];
                    let mean = four
                        .map(|(i, j)| pixel(x + i, y + j, of))
                        .iter()
                        .sum::<f64>();
                    *sum += mean / 4.0 * share_x * share_y / 4.0;
                }
            }
        }
    }
    sum.map(|x| x as f32)
}

/// The sharpenings that the maps have.
pub fn sharpens(weathers: &[Weather]) -> Vec<f32> {
    let mut all: Vec<_> = weathers
        .iter()
        .filter_map(|weather| weather.sharpen)
        .collect();
    all.sort_by(f32::total_cmp);
    all.dedup();
    all
}
