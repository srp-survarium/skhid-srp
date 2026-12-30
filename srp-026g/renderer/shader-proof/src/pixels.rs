// SPDX-License-Identifier: GPL-3.0-or-later
//! The pixel programs of `surface.wgsl` against `gbuffer_pass.ps`, `gbuffer_emissive_pass.ps` and `z_only.ps`.

use std::collections::BTreeMap;

use anyhow::{Context, Result, ensure};
use game_files::material::{Amount, Layers, Reflectance, Roughness, Surface, TiledMask};
use game_files::space::{Authored, Degrees, Hertz};
use programs::number::Number;
use programs::textures::{Level, Load, Measure, Sample, Size, TextureFault, Textures};
use programs::{Attributes, Certainty, Constants, Fate, Lane, PixelProgram, Remark, Run};
use scene::material::{key, numbers, textures};
use shaders::bind::Filter;
use shaders::seen::{Seen, Side};
use shaders::shared;
use shaders::shared::{SharedStruct, words};
use shaders::slots::Neutral;
use shaders::surface::{Form, Pass, Program, Slot};

use crate::card::Card;
use crate::game::Solid;
use crate::harness::{self, Change};
use crate::limits::{Listed, PLACE, Tallies, formula, half_a_step_of_f16};
use crate::listed::{away_normal, mask_place, mixed_colour};
use crate::random::{Random, cross, dot, transposed, turned};
use crate::shipped::{DEPTH, EMISSION, Library, MATERIALS, Vertices, constants};

pub const SLOTS: usize = Slot::ALL.len();
/// Floats of one `Result` of pixels.wgsl.
const RESULT: usize = 4 * (5 + SLOTS);
/// Pixels of one run of the card.
const BATCH: usize = 1 << 16;

shared! {
    /// What a card would interpolate for one pixel.
    struct GivenPixel: 64 {
        uv: [f32; 2],
        vertex_alpha: f32,
        front: u32,
        tangent_world: [f32; 3],
        row: u32,
        binormal_world: [f32; 3],
        time: f32,
        normal_world: [f32; 3],
        unused: f32,
    }
}

/// Our pixel programs, each made for the forms that surfaces have.
pub struct Ours(BTreeMap<Form, wgpu::ComputePipeline>);

pub fn source(changes: &[Change]) -> Result<String> {
    let main = include_str!("../wgsl/pixels.wgsl");
    harness::surface(changes, GivenPixel::STRUCT, main)
}

impl Ours {
    pub fn new(card: &Card, changes: &[Change]) -> Result<Self> {
        let source = source(changes)?;
        let of = |form| {
            let program = Program::of(Pass::Materials, form);
            (form, card.program(&source, &program.overrides))
        };
        Ok(Self(Form::ALL.into_iter().map(of).collect()))
    }
}

/// The surfaces that one shipped program draws on one kind of vertices.
pub struct Set<'a> {
    pub key: String,
    pub vertices: Vertices,
    pub solids: Vec<&'a Solid>,
}

/// Which pixels a set is tried with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Inputs {
    /// Every material's own numbers, 64 made-up pixels each.
    Materials,
    /// Numbers and texels at the ends of their ranges.
    Ends,
    /// Numbers and texels anywhere in their ranges.
    Random,
    /// A dark first layer that covers a bright second one all but for a trace. The same as `Random` for one layer.
    Covered,
    /// What makes a NaN or an infinity somewhere.
    Breaking,
}

pub struct Quad<'a> {
    row: usize,
    surface: &'a Surface<'static>,
    time: f32,
    /// The view's axes in the world. By quarters, so that both programs are given the same numbers to the bit.
    view_from_world: [[f64; 3]; 3],
    pixels: [Pixel; 4],
}

#[derive(Clone, Copy)]
struct Pixel {
    uv: [f32; 2],
    /// Of the vertex's colour.
    alpha: f32,
    front: bool,
    /// Tangent, binormal, normal in the view.
    axes: [[f64; 3]; 3],
    texels: [[f32; 4]; SLOTS],
}

/// What a set showed besides its numbers.
#[derive(Default)]
pub struct Found {
    pub tallies: Tallies,
    pub pixels: u64,
    /// Cut by one program and kept by the other, where what is tested lies within 1e-6 of the threshold.
    pub at_the_edge: u64,
    /// Pixels whose cut Direct3D leaves open.
    pub open: u64,
    /// Quads in which an instruction of the shipped program made a NaN, by the inputs and the instruction.
    pub nans: BTreeMap<String, u64>,
    pub away_normals: AwayNormals,
    pub mask_places: MaskPlaces,
    /// Degrees between our normal and the one read back from the shipped target, where the normal is a mix of two.
    pub mixed_normals: Vec<f32>,
}

/// The normals over the limit, in degrees at most.
#[derive(Default)]
pub struct AwayNormals {
    /// Between the directions that ours and the shipped numbers stand for.
    pub apart: f64,
    /// From straight away from the eye, which nothing that is seen has.
    pub from_away: f64,
}

/// How far the places on the tiled masks lie from where the author's numbers put them.
#[derive(Default)]
pub struct MaskPlaces {
    pub ours: FromExact,
    pub shipped: FromExact,
}

#[derive(Default)]
pub struct FromExact {
    pub count: u64,
    pub sum: f64,
    pub most: f64,
}

impl FromExact {
    fn take(&mut self, away: f64) {
        self.count += 1;
        self.sum += away;
        self.most = self.most.max(away);
    }
}

pub fn prove(
    card: &Card,
    ours: &Ours,
    library: &Library,
    set: &Set<'_>,
    inputs: &[Inputs],
    found: &mut Found,
) -> Result<()> {
    let first = set.solids.first().context("a set has a surface")?;
    let form = key(&first.surface).form;
    let shipped = Theirs::read(library, set, &first.surface)?;
    let mut random = Random::of(&set.key);
    for &inputs in inputs {
        let surfaces: Vec<Surface<'static>> = match inputs {
            Inputs::Materials => set
                .solids
                .iter()
                .map(|solid| solid.surface.clone())
                .collect(),
            Inputs::Ends | Inputs::Breaking => (0..64)
                .map(|_| made_up(&first.surface, inputs, &mut random))
                .collect(),
            Inputs::Random | Inputs::Covered => (0..1024)
                .map(|_| made_up(&first.surface, inputs, &mut random))
                .collect(),
        };
        let quads_a_row = match inputs {
            Inputs::Materials => 16,
            Inputs::Ends | Inputs::Breaking => 4,
            Inputs::Random | Inputs::Covered => 1,
        };
        let quads: Vec<Quad<'_>> = (surfaces.iter().enumerate())
            .flat_map(|(row, surface)| (0..quads_a_row).map(move |_| (row, surface)))
            .map(|(row, surface)| quad(row, surface, set.vertices, inputs, &mut random))
            .collect();
        let mut rows = Vec::new();
        for surface in &surfaces {
            rows.extend(words(&numbers(surface)?));
        }
        for quads in quads.chunks(BATCH / 4) {
            let (mut given, mut texels) = (Vec::new(), Vec::new());
            for quad in quads {
                for pixel in &quad.pixels {
                    given.extend(words(&pixel.given(quad)));
                    texels.extend(pixel.texels.as_flattened().iter().map(|x| x.to_bits()));
                }
            }
            let count = 4 * quads.len();
            let results = card.run(
                &ours.0[&form],
                &[&rows, &given, &texels],
                RESULT * count,
                count,
            )?;
            for (at, (quad, results)) in quads.iter().zip(results.chunks(4 * RESULT)).enumerate() {
                let results = std::array::from_fn(|pixel| {
                    results[RESULT * pixel..][..RESULT]
                        .try_into()
                        .expect("so long")
                });
                let case = Case {
                    shipped: &shipped,
                    set,
                    form,
                    inputs,
                    quad,
                    number: at,
                };
                compare(&case, &results, found)?;
            }
            found.pixels += count as u64;
        }
    }
    Ok(())
}

impl Quad<'_> {
    /// The same with one texture that has one colour.
    pub fn with_texel(mut self, slot: Slot, texel: [f32; 4]) -> Self {
        for pixel in &mut self.pixels {
            pixel.texels[slot as usize] = texel;
        }
        self
    }
}

impl Pixel {
    fn given(&self, quad: &Quad<'_>) -> GivenPixel {
        let world = transposed(&quad.view_from_world);
        let [tangent_world, binormal_world, normal_world] =
            self.axes.map(|axis| turned(&world, axis).map(|x| x as f32));
        GivenPixel {
            uv: self.uv,
            vertex_alpha: self.alpha,
            front: u32::from(self.front),
            tangent_world,
            row: quad.row as u32,
            binormal_world,
            time: quad.time,
            normal_world,
            unused: 0.0,
        }
    }
}

// ---------------------------------------------------------------------------------------------------- made-up inputs

/// Which vertices have the weight in their colour, and which in the uv (0x1DE124).
fn weight(vertices: Vertices, form: Form, uv: [f32; 2], alpha: f32) -> f32 {
    let weighs = !matches!(form, Form::Whole | Form::Cut);
    match vertices {
        Vertices::Coloured => alpha,
        Vertices::Plain if weighs => uv[0],
        Vertices::Plain => 1.0,
    }
}

pub fn quad<'a>(
    row: usize,
    surface: &'a Surface<'static>,
    vertices: Vertices,
    inputs: Inputs,
    random: &mut Random,
) -> Quad<'a> {
    let form = key(surface).form;
    let corner: [f64; 2] = std::array::from_fn(|_| random.between(-4.0, 4.0));
    let steps: [[f64; 2]; 2] =
        std::array::from_fn(|_| std::array::from_fn(|_| random.between(-0.01, 0.01)));
    let front = random.coin();
    let axes = random.turn();
    let pixels = std::array::from_fn(|number| {
        let (across, down) = ((number % 2) as f64, (number / 2) as f64);
        let uv: [f32; 2] =
            std::array::from_fn(|i| (corner[i] + across * steps[0][i] + down * steps[1][i]) as f32);
        let alpha = match inputs {
            Inputs::Ends => random.one_of(&[0.0, 1.0, 0.5, 1.0 / 255.0]),
            Inputs::Breaking => random.one_of(&[0.0, 1.0]),
            Inputs::Materials | Inputs::Random | Inputs::Covered => random.share() as f32,
        };
        Pixel {
            uv,
            alpha: weight(vertices, form, uv, alpha),
            front,
            axes: pixel_axes(&axes, surface.normal.is_some(), inputs, random),
            texels: texels(surface, inputs, random),
        }
    });
    Quad {
        row,
        surface,
        time: random.between(0.0, 1200.0) as f32,
        view_from_world: random.quarter_turn(),
        pixels,
    }
}

/// Interpolated axes: neither of length 1 nor square to each other. The shipped program takes the normal as it comes
/// where there is no normal map, and ours makes its length 1: there it has that length already.
fn pixel_axes(
    axes: &[[f64; 3]; 3],
    has_map: bool,
    inputs: Inputs,
    random: &mut Random,
) -> [[f64; 3]; 3] {
    if inputs == Inputs::Breaking && random.coin() {
        return [[0.0; 3]; 3];
    }
    let mut interpolated = axes.map(|axis| axis.map(|x| x * 0.9 + random.between(-0.1, 0.1)));
    if !has_map {
        interpolated[2] = axes[2];
    }
    interpolated
}

fn texels(surface: &Surface<'_>, inputs: Inputs, random: &mut Random) -> [[f32; 4]; SLOTS] {
    let reads = textures(surface);
    Slot::ALL.map(|slot| match reads[slot] {
        None => slot.neutral().texel(),
        Some(_) => match (inputs, slot) {
            (Inputs::Breaking, Slot::SecondBase) => [f32::INFINITY; 4],
            // The mask is the first layer's alpha or a texture of its own. Where it is 1 the weight is the strength.
            (Inputs::Covered, Slot::Base) => [1.0 / 255.0, 1.0 / 255.0, 1.0 / 255.0, 1.0],
            (Inputs::Covered, Slot::Mask) => [1.0; 4],
            (Inputs::Covered, Slot::SecondBase) => {
                std::array::from_fn(|_| (128 + random.below(128)) as f32 / 255.0)
            }
            (Inputs::Breaking | Inputs::Ends, _) => std::array::from_fn(|_| {
                random.one_of(&[0.0, 1.0, 127.0 / 255.0, 128.0 / 255.0, 1.0 / 255.0])
            }),
            // Most of a normal map is nearly flat.
            (Inputs::Materials, Slot::Normal | Slot::SecondNormal | Slot::DetailNormal) => {
                std::array::from_fn(|_| (104 + random.below(48)) as f32 / 255.0)
            }
            _ => std::array::from_fn(|_| random.byte()),
        },
    })
}

/// The surface with other numbers, from the ranges that the materials have (shaders.md, 3.2).
fn made_up(surface: &Surface<'static>, inputs: Inputs, random: &mut Random) -> Surface<'static> {
    let mut pick = |low: f32, high: f32| -> f32 {
        if matches!(inputs, Inputs::Random | Inputs::Covered) {
            return random.between(f64::from(low), f64::from(high)) as f32;
        }
        let ends = [
            low,
            high,
            0.0_f32.clamp(low, high),
            1.0_f32.clamp(low, high),
        ];
        random.one_of(&ends)
    };
    let mut made = surface.clone();
    let mut colour = |most: f32| Authored([pick(0.0, most), pick(0.0, most), pick(0.0, most), 1.0]);
    made.base.colour = colour(if inputs == Inputs::Covered { 0.3 } else { 4.0 });
    made.specular.0 = colour(1.0);
    if let Some(emission) = &mut made.emission {
        emission.paint.colour = colour(1.23);
    }
    made.specular.1 = [pick(0.0, 3.0), 1.0, 1.0];
    match &mut made.roughness {
        Amount::Same(same) => *same = Roughness(pick(-0.16, 1.0)),
        Amount::Mapped(map) => {
            (map.from, map.to) = (Roughness(pick(-0.16, 1.0)), Roughness(pick(-0.16, 1.0)));
        }
    }
    match &mut made.fresnel {
        Amount::Same(same) => *same = Reflectance(pick(0.0, 1.0)),
        Amount::Mapped(map) => {
            (map.from, map.to) = (Reflectance(pick(0.0, 1.0)), Reflectance(pick(0.0, 1.0)));
        }
    }
    if let Some(map) = &mut made.specular_map {
        (map.from, map.to) = (pick(-0.04, 7.0), pick(-0.04, 7.0));
    }
    if let Some(below) = &mut made.cut.below {
        below.alpha = pick(0.0, 0.8);
    }
    if let Some(detail) = &mut made.detail_normal {
        (detail.scale, detail.tile) = (pick(0.1, 10.0), pick(0.1, 20.0));
    }
    let weight = match &mut made.layers {
        Layers::One => None,
        Layers::Two(second) => {
            second.tile = pick(0.6, 16.0);
            Some(&mut second.weight)
        }
        Layers::Torn(weight) => Some(weight),
    };
    if let Some(weight) = weight {
        weight.falloff = pick(0.5, 20.0);
        weight.strength = match inputs {
            // The light whose encoding is 0 is 0.0008.
            Inputs::Covered => pick(0.999, 0.9995),
            Inputs::Random => pick(0.0, 15.0),
            Inputs::Materials | Inputs::Ends | Inputs::Breaking => pick(-3.4e7, 15.0),
        };
        if let Some(mask) = &mut weight.mask {
            (mask.scale, mask.turn) = (pick(0.5, 30.0), Degrees(pick(0.0, 100.0)));
        }
    }
    if let Some(emission) = &mut made.emission {
        emission.multiplier = pick(0.0, 500.0);
        if let Some(flicker) = &mut emission.flicker {
            (flicker.frequency, flicker.intensity) = (Hertz(pick(0.1, 30.0)), pick(0.5, 5.0));
        }
    }
    made
}

// ------------------------------------------------------------------------------------------------ the shipped programs

struct Theirs {
    materials: PixelProgram,
    emission: Option<PixelProgram>,
    /// Where it cuts by the same rule: one layer, by its texture's alpha.
    depth: Option<PixelProgram>,
}

impl Theirs {
    fn read(library: &Library, set: &Set<'_>, surface: &Surface<'_>) -> Result<Self> {
        let other = |family: &str| -> Result<PixelProgram> {
            let key = library.pixel_key(family, surface, set.vertices)?;
            library.pixel(
                family,
                &key.with_context(|| format!("no {family} for {}", set.key))?,
            )
        };
        let form = key(surface).form;
        let cut_alike = form == Form::Cut && surface.base.texture.is_some();
        Ok(Self {
            materials: library.pixel(MATERIALS, &set.key)?,
            emission: surface
                .emission
                .is_some()
                .then(|| other(EMISSION))
                .transpose()?,
            depth: cut_alike.then(|| other(DEPTH)).transpose()?,
        })
    }
}

/// One read of a texture by a shipped program.
struct Asked {
    slot: usize,
    pixel: usize,
    uv: [Number; 2],
    filter: Filter,
    /// By the pixels' own distances and nothing more.
    plain: bool,
}

struct Answers<'q> {
    quad: &'q Quad<'q>,
    asked: Vec<Asked>,
}

fn slot_of(texture: &str) -> Option<Slot> {
    Some(match texture {
        "t_base" => Slot::Base,
        "t_normal" => Slot::Normal,
        "t_roughness" => Slot::Roughness,
        "t_fresnel" => Slot::Fresnel,
        "t_specular_intensity" => Slot::Specular,
        "t_detail_normal" => Slot::DetailNormal,
        "t_translucency" => Slot::Translucency,
        "t_emission" => Slot::Emission,
        "t_vertex_blended_diffuse" => Slot::SecondBase,
        "t_vertex_blended_normal" => Slot::SecondNormal,
        "t_vertex_blended_tiled_mask" => Slot::Mask,
        _ => return None,
    })
}

impl Textures for Answers<'_> {
    fn sample(&mut self, ask: &Sample<'_>) -> Result<[Number; 4], TextureFault> {
        let none = || TextureFault::NoTexture(ask.texture.name.clone());
        let slot = slot_of(&ask.texture.name).ok_or_else(none)? as usize;
        let filter = match ask.sampler.name.as_str() {
            "s_anisotropic" => Filter::Anisotropic,
            "s_base" | "s_linear" => Filter::Linear,
            other => return Err(TextureFault::NoSampler(other.to_owned())),
        };
        let by_distance =
            matches!(ask.level, Level::Gradients { bias, .. } if bias.sure() == Some(0.0));
        self.asked.push(Asked {
            slot,
            pixel: ask.by.pixel,
            uv: [ask.point[0], ask.point[1]],
            filter,
            plain: by_distance && ask.offset == [0; 3] && ask.reference.is_none(),
        });
        Ok(self.quad.pixels[ask.by.pixel].texels[slot].map(Number::exact))
    }

    fn load(&mut self, ask: &Load<'_>) -> Result<[Lane; 4], TextureFault> {
        Err(TextureFault::NoTexture(ask.texture.name.clone()))
    }

    fn size(&mut self, ask: &Measure<'_>) -> Result<Size, TextureFault> {
        Err(TextureFault::NoTexture(ask.texture.name.clone()))
    }
}

fn run<'p>(
    program: &'p PixelProgram,
    constants: &Constants<'_>,
    quad: &Quad<'_>,
    answers: &mut Answers<'_>,
) -> Result<Run<'p, 4>> {
    let mut attributes = Attributes::<4>::of(program.program());
    let each = |of: &dyn Fn(&Pixel) -> [f32; 4]| -> [[u32; 4]; 4] {
        std::array::from_fn(|i| of(&quad.pixels[i]).map(f32::to_bits))
    };
    // The rows of the matrix whose columns are the axes.
    let row = |i: usize| {
        each(&|pixel| {
            let [x, y, z] = pixel.axes.map(|axis| axis[i] as f32);
            [x, y, z, 0.0]
        })
    };
    attributes.fill(
        |element| match (element.name.to_ascii_uppercase().as_str(), element.index) {
            ("TEXCOORD", i @ 0..=2) => row(i as usize),
            ("TEXCOORD", 6) => each(&|pixel| [pixel.uv[0], pixel.uv[1], 0.0, 0.0]),
            ("TEXCOORD", 7) => each(&|pixel| [1.0, 1.0, 1.0, pixel.alpha]),
            ("TEXCOORD", 8) => each(&|pixel| [pixel.alpha, 0.0, 0.0, 0.0]),
            ("SV_ISFRONTFACE", _) => {
                std::array::from_fn(|i| [if quad.pixels[i].front { u32::MAX } else { 0 }; 4])
            }
            // Places, which no program of the sets reads for a number.
            _ => each(&|_| [0.5, 0.5, 0.5, 1.0]),
        },
    );
    Ok(program.run(&attributes, constants, answers)?)
}

/// Every number that a shipped program writes for a quad.
pub fn outputs(program: &PixelProgram, surface: &Surface<'_>, quad: &Quad<'_>) -> Result<Vec<f32>> {
    let numbers = constants(program.program(), surface, quad.time)?;
    let mut answers = Answers {
        quad,
        asked: Vec::new(),
    };
    let result = run(program, &numbers, quad, &mut answers)?;
    let written = result
        .shaded
        .iter()
        .flat_map(|pixel| pixel.outputs.as_flattened());
    Ok(written
        .flatten()
        .map(|lane| lane.number().nominal())
        .collect())
}

// --------------------------------------------------------------------------------------------------------- comparing

struct Case<'c> {
    shipped: &'c Theirs,
    set: &'c Set<'c>,
    form: Form,
    inputs: Inputs,
    quad: &'c Quad<'c>,
    /// Of the quad, in its run of the card.
    number: usize,
}

fn compare(case: &Case<'_>, ours: &[[f32; RESULT]; 4], found: &mut Found) -> Result<()> {
    let &Case {
        shipped,
        set,
        form,
        inputs,
        quad,
        number,
    } = case;
    let mut answers = Answers {
        quad,
        asked: Vec::new(),
    };
    let program = &shipped.materials;
    let numbers = constants(program.program(), quad.surface, quad.time)?;
    let result = run(program, &numbers, quad, &mut answers)?;
    for note in &result.notes {
        if note.remark == Remark::Nan(Certainty::Nominal) {
            let what = format!("{inputs:?}: {}", note.opcode.name());
            *found.nans.entry(what).or_default() += 1;
        }
    }
    let target = |index| {
        result
            .output("SV_Target", index)
            .context("the G-buffer has three targets")
    };
    let (normal, colour, parameters) = (target(0)?, target(1)?, target(2)?);

    let emission = match &shipped.emission {
        None => None,
        Some(program) => {
            let numbers = constants(program.program(), quad.surface, quad.time)?;
            let result = run(program, &numbers, quad, &mut answers)?;
            Some(
                result
                    .output("SV_Target", 0)
                    .context("the emission has a target")?,
            )
        }
    };
    let depth = match &shipped.depth {
        None => None,
        Some(program) => {
            let numbers = constants(program.program(), quad.surface, quad.time)?;
            Some(run(program, &numbers, quad, &mut answers)?)
        }
    };

    for (i, pixel) in quad.pixels.iter().enumerate() {
        let ours = OurPixel::read(&ours[i]);
        let at = || {
            let Set { key, vertices, .. } = set;
            format!("{key} on {vertices:?}, {inputs:?}, quad {number}, pixel {i}")
        };
        let mut kept = true;
        for (what, run) in [("cut", Some(&result)), ("cut of z_only", depth.as_ref())] {
            let Some(run) = run else { continue };
            let hole = ours.above_the_cut < 0.0;
            let theirs = match run.shaded[i].fate {
                Fate::Kept => false,
                Fate::Discarded => true,
                Fate::Open { nominal_kept } => {
                    found.open += 1;
                    !nominal_kept
                }
            };
            kept &= !theirs;
            if hole != theirs && ours.above_the_cut.abs() <= 1e-6 {
                found.at_the_edge += 1;
                continue;
            }
            found.tallies.of(what).take_same(hole == theirs, &|| {
                format!(
                    "ours {} above the threshold, shipped {:?}: {}",
                    ours.above_the_cut,
                    run.shaded[i].fate,
                    at()
                )
            });
        }
        compare_asked(&answers.asked, i, &ours, quad, &at, found)?;
        if !kept {
            continue;
        }
        compare_normal(&normal[i], pixel, quad, &ours, (form, inputs), &at, found)?;
        let numbers = |lanes: &[Option<Lane>]| -> Result<Vec<Number>> {
            lanes
                .iter()
                .map(|lane| Ok(lane.context("written")?.number()))
                .collect()
        };
        let bounds = mixed_colour(quad.surface, &pixel.texels, pixel.alpha);
        for (share, (ours, shipped)) in (ours.albedo.iter())
            .zip(numbers(&colour[i][..3])?)
            .enumerate()
        {
            let listed = bounds.map(|bounds| distance(*ours, shipped) / bounds[share]);
            found.tallies.of("albedo, encoded").take_or_listed(
                *ours,
                shipped,
                formula(shipped.nominal()),
                listed,
                &at,
            );
        }
        let names = ["Fresnel", "smoothness", "translucency", "specular scale"];
        for ((ours, shipped), name) in ours.params.iter().zip(numbers(&parameters[i])?).zip(names) {
            found
                .tallies
                .of(name)
                .take(*ours, shipped, formula(shipped.nominal()), &at);
        }
        let seen = Seen::StillPlain {
            still: (4 * number + i) as u32,
            side: if pixel.front { Side::Front } else { Side::Back },
        };
        found
            .tallies
            .of("surface word")
            .take_same(Seen::read(ours.seen) == Ok(seen), &at);
        // Without colours the shipped emission is not dimmed, and the weight is no alpha: ours reads one number for both.
        let weighs_by_uv =
            set.vertices == Vertices::Plain && !matches!(form, Form::Whole | Form::Cut);
        match &emission {
            None => {
                let dark = ours.light == [0.0; 3];
                found.tallies.of("no emission").take_same(dark, &at);
            }
            Some(_) if weighs_by_uv => {}
            Some(emission) => {
                for (ours, shipped) in ours.light.iter().zip(numbers(&emission[i][..3])?) {
                    let limit = formula(shipped.nominal());
                    found
                        .tallies
                        .of("emission")
                        .take(*ours, shipped, limit, &at);
                }
            }
        }
    }
    Ok(())
}

/// One `Result` of pixels.wgsl.
struct OurPixel {
    above_the_cut: f32,
    seen: u32,
    octahedral: [f32; 2],
    normal_world: [f32; 3],
    albedo: [f32; 3],
    params: [f32; 4],
    light: [f32; 3],
    asked: [[f32; 4]; SLOTS],
}

impl OurPixel {
    fn read(floats: &[f32; RESULT]) -> Self {
        let four = |at: usize| -> [f32; 4] { std::array::from_fn(|i| floats[4 * at + i]) };
        let three = |at: usize| -> [f32; 3] { std::array::from_fn(|i| floats[4 * at + i]) };
        let [above_the_cut, seen, u, v] = four(0);
        Self {
            above_the_cut,
            seen: seen.to_bits(),
            octahedral: [u, v],
            normal_world: three(1),
            albedo: three(2),
            params: four(3),
            light: three(4),
            asked: std::array::from_fn(|slot| four(5 + slot)),
        }
    }
}

fn compare_asked(
    asked: &[Asked],
    pixel: usize,
    ours: &OurPixel,
    quad: &Quad<'_>,
    at: &dyn Fn() -> String,
    found: &mut Found,
) -> Result<()> {
    let mut by_shipped = [false; SLOTS];
    for ask in asked.iter().filter(|ask| ask.pixel == pixel) {
        ensure!(
            ask.plain,
            "a shipped program chooses its mip or moves its texels"
        );
        by_shipped[ask.slot] = true;
        let [u, v, filter, times] = ours.asked[ask.slot];
        let slot = Slot::ALL[ask.slot];
        let alike = times == 1.0 && filter == f32::from(ask.filter as u8);
        found
            .tallies
            .of("sampler")
            .take_same(alike, &|| format!("{slot:?}: {}", at()));
        let on_mask = (tiled_mask(quad.surface).filter(|_| slot == Slot::Mask))
            .map(|mask| mask_place(mask, quad.pixels[pixel].uv));
        for (i, (ours, shipped)) in [u, v].into_iter().zip(ask.uv).enumerate() {
            let listed: Listed = on_mask.as_ref().map(|place| {
                let away = |x: f32| (f64::from(x) - place.exact[i]).abs();
                found.mask_places.ours.take(away(ours));
                found.mask_places.shipped.take(away(shipped.nominal()));
                distance(ours, shipped) / place.bound[i]
            });
            found.tallies.of("places in textures").take_or_listed(
                ours,
                shipped,
                PLACE,
                listed,
                &|| format!("{slot:?}: {}", at()),
            );
        }
    }
    // What only ours reads has to be neutral.
    for (slot, file) in textures(quad.surface).iter() {
        if ours.asked[slot as usize][3] > 0.0 && !by_shipped[slot as usize] {
            found
                .tallies
                .of("only ours reads")
                .take_same(file.is_none(), &|| format!("{slot:?}: {}", at()));
        }
    }
    Ok(())
}

fn distance(ours: f32, shipped: Number) -> f64 {
    (f64::from(ours) - f64::from(shipped.nominal())).abs()
}

fn tiled_mask<'s, 'b>(surface: &'s Surface<'b>) -> Option<&'s TiledMask<'b>> {
    match &surface.layers {
        Layers::One => None,
        Layers::Two(second) => second.weight.mask.as_ref(),
        Layers::Torn(weight) => weight.mask.as_ref(),
    }
}

/// `gbuffer_pack_normal`, rounded nowhere.
pub fn packed([x, y, z]: [f64; 3]) -> [f64; 2] {
    let length = (z * -8.0 + 8.0).max(0.0).sqrt().max(1e-7);
    [x / length + 0.5, y / length + 0.5]
}

/// The direction that a light pass reads back from that.
pub fn unpacked([u, v]: [f64; 2]) -> [f64; 3] {
    let (x, y) = (u - 0.5, v - 0.5);
    let z = 8.0 * (x * x + y * y) - 1.0;
    let length = (8.0 - 8.0 * z).max(0.0).sqrt();
    [x * length, y * length, z]
}

pub fn unfolded([u, v]: [f64; 2]) -> [f64; 3] {
    let z = 1.0 - u.abs() - v.abs();
    if z >= 0.0 {
        return [u, v, z];
    }
    [
        (1.0 - v.abs()) * 1.0_f64.copysign(u),
        (1.0 - u.abs()) * 1.0_f64.copysign(v),
        z,
    ]
}

pub fn degrees_between(a: [f64; 3], b: [f64; 3]) -> f64 {
    let across = cross(a, b);
    dot(across, across).sqrt().atan2(dot(a, b)).to_degrees()
}

fn compare_normal(
    shipped: &[Option<Lane>],
    pixel: &Pixel,
    quad: &Quad<'_>,
    ours: &OurPixel,
    (form, inputs): (Form, Inputs),
    at: &dyn Fn() -> String,
    found: &mut Found,
) -> Result<()> {
    let world = ours.normal_world.map(f64::from);
    let view = turned(&quad.view_from_world, world);
    let as_shipped = packed(view);
    let two = matches!(
        form,
        Form::TwoLayers | Form::TwoLayersCut | Form::TwoLayersCutByWeight
    );
    let mixed = two && pixel.texels[Slot::SecondNormal as usize] != Neutral::Half.texel();
    let lanes: [Number; 2] = [
        shipped[0].context("written")?.number(),
        shipped[1].context("written")?.number(),
    ];
    let read = lanes.map(|lane| f64::from(lane.nominal()));
    let apart = degrees_between(unpacked(read), unpacked(as_shipped));
    let listed: Listed = Some(apart / away_normal(view, mixed));
    let tally = found.tallies.of("normal, as shipped");
    let before = tally.listed;
    for (as_shipped, shipped) in as_shipped.into_iter().zip(lanes) {
        let limit = half_a_step_of_f16(shipped.nominal());
        tally.take_or_listed(as_shipped as f32, shipped, limit, listed, at);
    }
    if tally.listed > before {
        let from_away = degrees_between(view, [0.0, 0.0, 1.0]);
        let AwayNormals {
            apart: most,
            from_away: widest,
        } = &mut found.away_normals;
        (*most, *widest) = (most.max(apart), widest.max(from_away));
    }
    if world == [0.0; 3] {
        return Ok(());
    }
    // Ours is a direction in the world: it has to come back from the target's two numbers.
    let back = unfolded(ours.octahedral.map(f64::from));
    let away = degrees_between(back, world);
    let tally = found.tallies.of("normal, unfolded");
    tally.take_same(away < 1e-3, &|| format!("{away} degrees: {}", at()));
    // Made-up normal maps say nothing about how far it is, but nearly flat ones do, on what faces the eye.
    let real = inputs == Inputs::Materials && view[2] < 0.0;
    if mixed && real && read.iter().all(|x| x.is_finite()) {
        found
            .mixed_normals
            .push(degrees_between(unpacked(read), view) as f32);
    }
    Ok(())
}
