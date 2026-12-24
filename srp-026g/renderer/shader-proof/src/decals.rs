// SPDX-License-Identifier: GPL-3.0-or-later
//! `decal.wgsl` against `decal_base.ps`, from the place in the world onwards. How a pixel's place comes from its depth,
//! and which mip is read, the two do in different ways: `still-proof` has the first, frame.md's differences the second.

use anyhow::{Context, Result, ensure};
use game_files::TextureName;
use game_files::material::{Decal, DecalAmount, Paint as Base};
use game_files::space::Authored;
use programs::number::Number;
use programs::textures::{Level, Load, Measure, Sample, Size, TextureFault, Textures};
use programs::{Attributes, Constants, Fate, Lane, PixelProgram, Program, Run};
use scene::decals::numbers;
use shaders::bind::{Filter, Reads};
use shaders::decal::{DecalRow, Slot, source as ours};
use shaders::shared;
use shaders::shared::{SharedStruct, words};
use shaders::target::Target;

use crate::card::Card;
use crate::game::Paint;
use crate::harness::{Change, Proof};
use crate::limits::{PLACE, Tallies, formula, half_a_step_of_f16};
use crate::listed::{ROUNDING, away_normal};
use crate::pixels::{degrees_between, packed, unfolded, unpacked};
use crate::random::{Random, cross, dot, transposed, turned};
use crate::shipped::{DECALS, Library, light, set, value_in};

const SLOTS: usize = Slot::ALL.len();
/// Floats of one `Result` of decals.wgsl.
const RESULT: usize = 4 * (4 + SLOTS);
/// Quads that each shipped program is tried with: with made-up numbers, and with those of each material it draws.
const MADE_UP: usize = 256;
const OF_MATERIAL: usize = 64;
/// Of the picture that the pixels are said to be of.
const PICTURE: f64 = 1024.0;

/// Faults that the proof has to find.
pub const PLANTED: [(&str, Change); 7] = [
    (
        "the picture upside down",
        ("vec2f(1.0, -1.0)", "vec2f(1.0)"),
    ),
    (
        "painted behind the box",
        ("in_box.z > 0.0 && in_box.z < 1.0", "in_box.z > 0.0"),
    ),
    (
        "fades from where it is cut",
        ("saturate(facing - row.fade)", "saturate(facing - row.clip)"),
    ),
    (
        "what covers the colour covers the parameters",
        (
            "base.a * look.params_alpha * params_mask",
            "base.a * look.colour_alpha",
        ),
    ),
    (
        "roughness in place of its opposite",
        ("1.0 - roughness", "roughness"),
    ),
    (
        "the flat normal under a bumped one",
        ("look.lies == LIES_ON_THE_SURFACE", "false"),
    ),
    (
        "a normal on the far side of the octahedron's seam",
        (
            "octahedral_beside(normal_world, surface)",
            "octahedral(normal_world)",
        ),
    ),
];

shared! {
    /// One pixel of what is under a decal.
    struct GivenPixel: 32 {
        place_world: [f32; 3],
        look: u32,
        /// On the octahedron.
        normal: [f32; 2],
        unused: [f32; 2],
    }
}

pub fn source(changes: &[Change]) -> Result<String> {
    let reads = [
        Reads::Whole(Target::Depth),
        Reads::Own(Target::Surface),
        Reads::Own(Target::Normal),
    ];
    let proof = Proof {
        source: ours(&reads),
        bindings: "@group(2)",
        variables: "\nvar<private> look: LookRow;\n",
        slots: Slot::ALL.map(|slot| slot.name()).to_vec(),
        mips: 1,
        given: GivenPixel::STRUCT,
        main: include_str!("../wgsl/decals.wgsl"),
    };
    proof.program(changes)
}

#[derive(Clone, Copy)]
struct Pixel {
    row: DecalRow,
    /// In the view, whose eye is at 0.
    place_view: [f64; 3],
    /// As the shipped program finds it in the target.
    normal: [f32; 2],
    texels: [[f32; 4]; SLOTS],
}

struct Quad<'a> {
    look: usize,
    decal: &'a Decal<'static>,
    /// By quarters, so that both programs are given the same numbers to the bit.
    view_from_world: [[f64; 3]; 3],
    /// Four that have nothing to do with one another: which mip is read is not compared.
    pixels: [Pixel; 4],
}

/// What it showed besides its numbers.
#[derive(Default)]
pub struct Found {
    pub tallies: Tallies,
    pub programs: usize,
    pub materials: usize,
    pub pixels: usize,
    pub painted: usize,
    /// In or out of the box by one program and not by the other, nearer to its side than both round.
    pub at_the_edge: usize,
    /// Degrees between our normal and what the shipped target gives back, at the materials' own numbers.
    pub tilted: Vec<f32>,
}

pub fn prove(
    card: &Card,
    library: &Library,
    paints: &[Paint],
    changes: &[Change],
    found: &mut Found,
) -> Result<()> {
    let ours = card.program(&source(changes)?, &[]);
    let mut untried: Vec<_> = paints.iter().collect();
    for key in library.keys(DECALS)? {
        let shipped = library.pixel(DECALS, &key)?;
        let (own, others): (Vec<_>, Vec<_>) = untried
            .into_iter()
            .partition(|paint| is_drawn_by(&paint.decal, &key));
        untried = others;
        let mut random = Random::of(&key);
        let made_up = made_up(&key, &mut random)?;
        found.programs += 1;
        found.materials += own.len();
        let looks: Vec<_> = (own.iter().map(|paint| (&paint.decal, OF_MATERIAL)))
            .chain(made_up.iter().map(|decal| (decal, 1)))
            .collect();
        let quads: Vec<_> = (looks.iter().enumerate())
            .flat_map(|(look, (decal, quads))| (0..*quads).map(move |_| (look, *decal)))
            .map(|(look, decal)| quad(look, decal, &mut random))
            .collect();
        let mut given_looks = Vec::new();
        for (decal, _) in &looks {
            given_looks.extend(words(&numbers(decal)?));
        }
        let (mut rows, mut given, mut texels) = (Vec::new(), Vec::new(), Vec::new());
        for quad in &quads {
            for pixel in &quad.pixels {
                rows.extend(words(&pixel.row));
                given.extend(words(&pixel.given(quad)));
                texels.extend(pixel.texels.as_flattened().iter().map(|x| x.to_bits()));
            }
        }
        let count = 4 * quads.len();
        let lists = [&rows, &given_looks, &given, &texels].map(Vec::as_slice);
        let results = card.run(&ours, &lists, RESULT * count, count)?;
        for (number, (quad, ours)) in quads.iter().zip(results.chunks(4 * RESULT)).enumerate() {
            let is_of_material = quad.look < own.len();
            compare(&shipped, quad, ours, is_of_material, found, &|pixel| {
                format!("{key}, quad {number}, pixel {pixel}")
            })?;
        }
        found.pixels += count;
    }
    let untried: Vec<_> = untried.iter().map(|paint| &paint.name).collect();
    ensure!(untried.is_empty(), "no shipped program draws {untried:?}");
    Ok(())
}

/// Which macros a decal asks for (0x1E3070).
fn switches(decal: &Decal<'_>) -> [(&'static str, bool); 6] {
    let mapped = |amount: &DecalAmount<'_>| matches!(amount, DecalAmount::Mapped(_));
    [
        ("TDIFFUSE", decal.base.texture.is_some()),
        ("TNORMAL", decal.normal.is_some()),
        ("TDETAIL_NORMAL", decal.normal_mask.is_some()),
        ("TROUGHNESS", mapped(&decal.smoothness)),
        ("TFRESNEL", mapped(&decal.fresnel)),
        ("TTRANSPARENCY", mapped(&decal.specular)),
    ]
}

fn is_drawn_by(decal: &Decal<'_>, key: &str) -> bool {
    (switches(decal).into_iter()).all(|(name, on)| value_in(key, name) == Some(on.into()))
}

/// Decals with any numbers for the program `key`.
fn made_up(key: &str, random: &mut Random) -> Result<Vec<Decal<'static>>> {
    let texture = TextureName::new("made up")?;
    let map = |name| (value_in(key, name) == Some(1)).then(|| texture.clone());
    let of = |random: &mut Random| {
        let mut upto = |most: f64| random.between(0.0, most) as f32;
        let mut amount = |name, most| match map(name) {
            Some(texture) => DecalAmount::Mapped(texture),
            None => DecalAmount::Same(upto(most)),
        };
        Decal {
            smoothness: amount("TROUGHNESS", 1.0),
            fresnel: amount("TFRESNEL", 1.0),
            specular: amount("TTRANSPARENCY", 1.0),
            base: Base {
                texture: map("TDIFFUSE"),
                colour: Authored([upto(4.0), upto(4.0), upto(4.0), upto(2.0)]),
            },
            alpha: upto(2.0),
            normal: map("TNORMAL"),
            normal_mask: map("TDETAIL_NORMAL"),
            normal_multiplier: [upto(3.0), upto(3.0), 0.1 + upto(3.0)],
            on_the_geometry: random.coin(),
        }
    };
    Ok((0..MADE_UP).map(|_| of(random)).collect())
}

fn quad<'a>(look: usize, decal: &'a Decal<'static>, random: &mut Random) -> Quad<'a> {
    let view_from_world = random.quarter_turn();
    Quad {
        look,
        decal,
        view_from_world,
        pixels: std::array::from_fn(|_| pixel(decal, &view_from_world, random)),
    }
}

/// A box of the sizes that maps have, turned any way, and a surface in or near it.
fn pixel(decal: &Decal<'_>, view_from_world: &[[f64; 3]; 3], random: &mut Random) -> Pixel {
    let ahead_of_eye = random.between(0.5, 3.0);
    let mut beside = || random.between(-0.99, 0.99) * ahead_of_eye;
    let place_view = [beside(), beside(), ahead_of_eye];
    let place = turned(&transposed(view_from_world), place_view);

    let [right, up, ahead] = random.turn();
    let size = [random.between(0.25, 12.0), random.between(0.25, 12.0)];
    let depth = random.one_of(&[0.016, 0.1, 0.5, 2.32]);
    let (x, y) = (random.between(-0.55, 0.55), random.between(-0.55, 0.55));
    let z = random.between(-0.05, 1.05);
    let at = |axis: usize| {
        let away = right[axis] * x * size[0] + up[axis] * y * size[1] + ahead[axis] * z * depth;
        (place[axis] - away) as f32
    };
    // The files have -90 almost everywhere, and 1 and 47.7 at one map.
    let row = DecalRow {
        right: right.map(|x| x as f32),
        width: size[0] as f32,
        up: up.map(|x| x as f32),
        height: size[1] as f32,
        at: std::array::from_fn(at),
        depth: depth as f32,
        clip: random.one_of(&[-1.0, 47.7 / 90.0, 0.2]),
        fade: random.one_of(&[-1.0, 1.0 / 90.0, 0.2]),
        unused: Default::default(),
        unused_too: Default::default(),
    };

    // Of most the surface looks out of the box, as where a mapper puts one, and some of the rest look anywhere.
    let spread = if random.coin() { 0.5 } else { 5.0 };
    let normal = ahead.map(|x| -x + random.between(-spread, spread));
    let length = dot(normal, normal).sqrt();
    let normal = turned(view_from_world, normal.map(|x| x / length));
    Pixel {
        row,
        place_view,
        normal: packed(normal).map(|x| x as f32),
        texels: Slot::ALL.map(|slot| match scene::decals::textures(decal)[slot] {
            None => slot.neutral().texel(),
            Some(_) => std::array::from_fn(|_| random.byte()),
        }),
    }
}

impl Pixel {
    /// What the shipped program reads back.
    fn normal_view(&self) -> [f64; 3] {
        unpacked(self.normal.map(f64::from))
    }

    fn given(&self, quad: &Quad<'_>) -> GivenPixel {
        let world = transposed(&quad.view_from_world);
        GivenPixel {
            place_world: turned(&world, self.place_view).map(|x| x as f32),
            look: quad.look as u32,
            normal: folded(turned(&world, self.normal_view())).map(|x| x as f32),
            unused: [0.0; 2],
        }
    }
}

fn folded([x, y, z]: [f64; 3]) -> [f64; 2] {
    let sum = x.abs() + y.abs() + z.abs();
    let (u, v) = (x / sum, y / sum);
    if z >= 0.0 {
        return [u, v];
    }
    [
        (1.0 - v.abs()) * 1.0_f64.copysign(u),
        (1.0 - u.abs()) * 1.0_f64.copysign(v),
    ]
}

/// Past an edge of the square the octahedron goes on, turned by half about the edge's middle.
fn unfolded_past_the_edge([u, v]: [f64; 2]) -> [f64; 3] {
    let past = |x: f64| 2.0_f64.copysign(x) - x;
    let [u, v] = if u.abs() > 1.0 { [past(u), -v] } else { [u, v] };
    unfolded(if v.abs() > 1.0 { [-u, past(v)] } else { [u, v] })
}

// --------------------------------------------------------------------------------------------------- the shipped ones

struct Answers<'q> {
    quad: &'q Quad<'q>,
    asked: Vec<Asked>,
}

struct Asked {
    slot: usize,
    pixel: usize,
    uv: [Number; 2],
    filter: Filter,
}

impl Textures for Answers<'_> {
    fn sample(&mut self, ask: &Sample<'_>) -> Result<[Number; 4], TextureFault> {
        let pixel = &self.quad.pixels[ask.by.pixel];
        let slot = match ask.texture.name.as_str() {
            "t_position" => {
                return Ok([pixel.place_view[2] as f32, 0.0, 0.0, 0.0].map(Number::exact));
            }
            "t_normal" => {
                let [u, v] = pixel.normal;
                return Ok([u, v, 0.0, 0.0].map(Number::exact));
            }
            "t_base" => Slot::Base,
            "t_normal_map" => Slot::Normal,
            "t_normal_mask" => Slot::NormalMask,
            "t_smoothness" => Slot::Roughness,
            "t_fresnel" => Slot::Fresnel,
            "t_specular_mask" => Slot::ParamsMask,
            other => return Err(TextureFault::NoTexture(other.to_owned())),
        } as usize;
        // It brings each place into the picture itself.
        let filter = match (ask.sampler.name.as_str(), ask.level) {
            ("s_anisotropic", Level::Gradients { .. }) => Filter::AnisotropicToEdge,
            ("s_linear", Level::Gradients { .. }) => Filter::LinearToEdge,
            (other, _) => return Err(TextureFault::NoSampler(other.to_owned())),
        };
        self.asked.push(Asked {
            slot,
            pixel: ask.by.pixel,
            uv: [ask.point[0], ask.point[1]],
            filter,
        });
        Ok(pixel.texels[slot].map(Number::exact))
    }

    fn load(&mut self, ask: &Load<'_>) -> Result<[Lane; 4], TextureFault> {
        Err(TextureFault::NoTexture(ask.texture.name.clone()))
    }

    fn size(&mut self, ask: &Measure<'_>) -> Result<Size, TextureFault> {
        Err(TextureFault::NoTexture(ask.texture.name.clone()))
    }
}

/// The four pixels are of four decals, and constants are of one: each is run for the whole quad and gives its own pixel.
fn run<'p>(
    program: &'p PixelProgram,
    quad: &Quad<'_>,
    pixel: usize,
    answers: &mut Answers<'_>,
) -> Result<Run<'p, 4>> {
    let constants = constants(program.program(), quad, &quad.pixels[pixel].row)?;
    let mut attributes = Attributes::<4>::of(program.program());
    attributes.fill(|element| {
        std::array::from_fn(|i| {
            let [x, y, z] = quad.pixels[i].place_view;
            // From the upper left, where the ray's x and y are 1.
            let at = [x, y].map(|across| ((1.0 - across / z) / 2.0 * PICTURE) as f32);
            let is_place = element.name.eq_ignore_ascii_case("SV_Position");
            let value = if is_place {
                [at[0], at[1], 0.5, 1.0]
            } else {
                [0.5; 4]
            };
            value.map(f32::to_bits)
        })
    });
    Ok(program.run(&attributes, &constants, answers)?)
}

fn constants<'p>(program: &'p Program, quad: &Quad<'_>, row: &DecalRow) -> Result<Constants<'p>> {
    let mut constants = Constants::of(program);
    let mut put = |name: &str, values: &[f32]| set(&mut constants, program, name, values);
    let decal = quad.decal;
    let [red, green, blue] = light(decal.base.colour);
    put(
        "constant_diffuse",
        &[red, green, blue, decal.base.colour.0[3]],
    )?;
    put("constant_normal_multiplier", &decal.normal_multiplier)?;
    let number = |amount: &DecalAmount<'_>| match amount {
        DecalAmount::Same(number) => *number,
        // The program with the texture does not read it.
        DecalAmount::Mapped(_) => f32::NAN,
    };
    put("constant_smoothness", &[number(&decal.smoothness)])?;
    put("constant_fresnel", &[number(&decal.fresnel)])?;
    put("constant_specular_mask", &[number(&decal.specular)])?;
    put("diffuse_alpha", &[decal.alpha])?;
    let blend = if decal.on_the_geometry { 1.0 } else { -1.0 };
    put("blend_with_geometry_normals", &[blend])?;
    put("decal_angle_parameters", &[row.fade, row.clip])?;

    let size = PICTURE as f32;
    put("screen_res", &[size, size, 1.0 / size, 1.0 / size])?;
    put("s_eye_ray_corner", &[1.0; 3])?;
    let no_move = |rows: [[f64; 3]; 3]| rows.map(|[a, b, c]| [a, b, c, 0.0].map(|x| x as f32));
    put("m_V", no_move(quad.view_from_world).as_flattened())?;
    put(
        "m_V2W",
        no_move(transposed(&quad.view_from_world)).as_flattened(),
    )?;

    let of = |v: [f32; 3]| v.map(f64::from);
    let (right, up, at) = (of(row.right), of(row.up), of(row.at));
    let ahead = cross(right, up);
    put(
        "decal_tangent_to_view_space_matrix",
        no_move([right, up, ahead]).as_flattened(),
    )?;
    let along = |axis: [f64; 3], from: f64, length: f64| {
        let [a, b, c] = axis.map(|x| (x / length) as f32);
        [a, b, c, (-(dot(axis, at) + from) / length) as f32]
    };
    // Between 0.01 and its depth ahead (0xEEF40).
    let world_to_decal = [
        along(right, 0.0, f64::from(row.width) / 2.0),
        along(up, 0.0, f64::from(row.height) / 2.0),
        along(ahead, 0.01, f64::from(row.depth) - 0.01),
        [0.0, 0.0, 0.0, 1.0],
    ];
    put("world_to_decal", world_to_decal.as_flattened())?;
    Ok(constants)
}

// --------------------------------------------------------------------------------------------------------- comparing

/// How far the two programs' numbers for one pixel may lie apart, counted from their steps, each of which rounds once.
struct Bounds {
    in_box: [f64; 3],
    uv: [f64; 2],
}

/// Of the cosine between two directions of length 1. In the shipped program eleven steps to the target's normal, five
/// for the cosine; in ours twelve.
const COSINE: f64 = 32.0 * ROUNDING;

impl Bounds {
    fn of(pixel: &Pixel, quad: &Quad<'_>, in_box: [f64; 3]) -> Self {
        let row = &pixel.row;
        let world = turned(&transposed(&quad.view_from_world), pixel.place_view);
        let sum = |v: [f64; 3]| v.iter().map(|x| x.abs()).sum::<f64>();
        // In the shipped program eight to the place in the world and eight to the one in the box; in ours three less
        // and nine; and the numbers that they are given. All on products that are no larger than this sum.
        let away = 32.0 * ROUNDING * (sum(world) + sum(row.at.map(f64::from)));
        let [x, y, z] = [
            f64::from(row.width) / 2.0,
            f64::from(row.height) / 2.0,
            f64::from(row.depth) - 0.01,
        ]
        .map(|length| away / length);
        // Outwards by the third power of z less 1/2, along x and y of the length 1.
        let far = (in_box[2] - 0.5).clamp(0.0, 1.0);
        let from_middle = in_box[0].hypot(in_box[1]).max(1e-9);
        let outwards = 3.0 * far * far * z + far * far * far * (x + y) / from_middle;
        Self {
            in_box: [x, y, z],
            uv: [x, y].map(|across| across / 2.0 + outwards + PLACE),
        }
    }
}

fn compare(
    shipped: &PixelProgram,
    quad: &Quad<'_>,
    ours: &[f32],
    is_of_material: bool,
    found: &mut Found,
    at: &dyn Fn(usize) -> String,
) -> Result<()> {
    for (i, (pixel, ours)) in quad.pixels.iter().zip(ours.chunks(RESULT)).enumerate() {
        let at = || at(i);
        let mut answers = Answers {
            quad,
            asked: Vec::new(),
        };
        let result = run(shipped, quad, i, &mut answers)?;
        let four = |at: usize| -> [f32; 4] { std::array::from_fn(|i| ours[4 * at + i]) };
        let [x, y, z, is_painted] = four(0);
        let (albedo, normal, params) = (four(1), four(2), four(3));

        let in_box = [x, y, z].map(f64::from);
        let bounds = Bounds::of(pixel, quad, in_box);
        let from_side = [
            1.0 - in_box[0].abs(),
            1.0 - in_box[1].abs(),
            in_box[2],
            1.0 - in_box[2],
        ];
        let [bx, by, bz] = bounds.in_box;
        let is_near = from_side
            .iter()
            .zip([bx, by, bz, bz])
            .any(|(far, bound)| far.abs() <= bound);
        let is_out = from_side.iter().any(|far| *far < 0.0);
        let world = turned(&transposed(&quad.view_from_world), pixel.normal_view());
        let ahead = cross(pixel.row.right.map(f64::from), pixel.row.up.map(f64::from));
        let facing = -dot(world, ahead);
        let is_cut_near = (facing - f64::from(pixel.row.clip)).abs() <= COSINE;
        let discards = match result.shaded[i].fate {
            Fate::Kept => false,
            Fate::Discarded => true,
            Fate::Open { nominal_kept } => !nominal_kept,
        };
        if is_near || is_cut_near {
            found.at_the_edge += 1;
            continue;
        }
        found
            .tallies
            .of("decal: in its box")
            .take_same(discards == is_out, &at);
        if discards || is_out {
            found
                .tallies
                .of("decal: painted")
                .take_same(is_painted == 0.0, &at);
            continue;
        }

        let target = |index| -> Result<[Number; 4]> {
            let written = result
                .output("SV_Target", index)
                .context("a decal has three targets")?;
            let mut numbers = [Number::exact(0.0); 4];
            for (number, lane) in numbers.iter_mut().zip(&written[i]) {
                *number = lane.context("written")?.number();
            }
            Ok(numbers)
        };
        let (of_normal, of_albedo, of_params) = (target(0)?, target(1)?, target(2)?);
        // Where the surface turns away too far the shipped program paints with nothing, and ours does not paint.
        let covers = [of_normal, of_albedo, of_params].map(|numbers| numbers[3]);
        let paints = facing > f64::from(pixel.row.clip);
        let nothing = covers.iter().all(|cover| cover.nominal() == 0.0);
        found
            .tallies
            .of("decal: painted")
            .take_same(is_painted == f32::from(u8::from(paints)), &at);
        if !paints {
            found
                .tallies
                .of("decal: covers nothing")
                .take_same(nothing, &at);
            continue;
        }
        found.painted += 1;

        for ask in answers.asked.iter().filter(|ask| ask.pixel == i) {
            let [u, v, filter, times] = four(4 + ask.slot);
            let slot = Slot::ALL[ask.slot];
            let alike = times == 1.0 && filter == f32::from(ask.filter as u8);
            let at = || format!("{slot:?}: {}", at());
            found.tallies.of("decal: sampler").take_same(alike, &at);
            for ((ours, shipped), bound) in [u, v].into_iter().zip(ask.uv).zip(bounds.uv) {
                found
                    .tallies
                    .of("decal: places")
                    .take(ours, shipped, bound, &at);
            }
        }
        for (ours, shipped) in albedo.into_iter().zip(of_albedo).take(3) {
            let limit = formula(shipped.nominal());
            found
                .tallies
                .of("decal: albedo, encoded")
                .take(ours, shipped, limit, &at);
        }
        for (ours, shipped) in params.into_iter().zip(of_params).take(2) {
            let limit = formula(shipped.nominal());
            found
                .tallies
                .of("decal: parameters")
                .take(ours, shipped, limit, &at);
        }
        // How much it covers is the cosine times numbers of the material, no more than 2 by 2.
        for (ours, shipped) in [normal[3], albedo[3], params[3]].into_iter().zip(covers) {
            let limit = formula(shipped.nominal()).max(4.0 * COSINE);
            found
                .tallies
                .of("decal: covers")
                .take(ours, shipped, limit, &at);
        }

        // The shipped program shortens the normal by how much it covers before it packs it, and what is unpacked from
        // that is another direction. Its own fault: ours is held to what goes in.
        let strength = (facing - f64::from(pixel.row.fade)).clamp(0.0, 1.0);
        let shortened = match quad.decal.normal_mask {
            Some(_) => strength * f64::from(pixel.texels[Slot::NormalMask as usize][3]),
            None => strength,
        };
        let octahedral = [normal[0], normal[1]].map(f64::from);
        let ours_world = unfolded_past_the_edge(octahedral);
        let length = dot(ours_world, ours_world).sqrt();
        let ours_view = turned(&quad.view_from_world, ours_world.map(|x| x / length));
        let as_shipped = packed(ours_view.map(|x| x * shortened));
        let read = [of_normal[0], of_normal[1]].map(|x| f64::from(x.nominal()));
        let apart = degrees_between(unpacked(read), unpacked(as_shipped));
        let listed = Some(apart / away_normal(ours_view, false));
        // The normal is made of two products with the picture's lower edge, which are as long as the sine between them.
        let out = if quad.decal.on_the_geometry {
            world
        } else {
            ahead
        };
        let side = cross(pixel.row.right.map(f64::from), out);
        let sine = dot(side, side).sqrt();
        for (as_shipped, shipped) in as_shipped.into_iter().zip([of_normal[0], of_normal[1]]) {
            let limit = half_a_step_of_f16(shipped.nominal()) + COSINE / sine;
            let tally = found.tallies.of("decal: normal, as shipped");
            tally.take_or_listed(as_shipped as f32, shipped, limit, listed, &at);
        }
        if is_of_material && shortened > 0.0 && read.iter().all(|x| x.is_finite()) {
            found
                .tilted
                .push(degrees_between(unpacked(read), ours_view) as f32);
        }
        // Halfway from the surface's normal to ours, as a target blends them, lies a direction between the two.
        let under = folded(world);
        let halfway = std::array::from_fn(|i| (under[i] + octahedral[i]) / 2.0);
        let halfway = unfolded_past_the_edge(halfway);
        let whole = degrees_between(world, ours_world);
        if whole < 45.0 {
            let far = degrees_between(world, halfway).max(degrees_between(halfway, ours_world));
            let between = far <= whole + 0.01;
            found
                .tallies
                .of("decal: blends between")
                .take_same(between, &|| {
                    format!(
                        "{far} degrees from one of two that are {whole} apart: {}",
                        at()
                    )
                });
        }
    }
    Ok(())
}
