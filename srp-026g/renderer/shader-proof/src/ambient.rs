// SPDX-License-Identifier: GPL-3.0-or-later
//! `ambient.wgsl` and the cells against the programs that light a map's rooms: 0.26g's probes and ambient lights as
//! players have them, with what our packs added for the maps of 0.32, 0.69d and 0.11e.
//!
//! The rows are those of real maps. Every light of a map is asked alone at places in and around it. Then all of them
//! are asked together: ours by its cells, and the game's by a search over all lights of the map, each drawn by its own
//! program and blended in the game's order.
//!
//! A cube answers both sides with the same smooth function of a direction and a mip, so a wrong axis, a wrong mip and a
//! wrong cube each give another colour.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::f64::consts::SQRT_2;

use anyhow::{Context, Result, anyhow, ensure};
use game_files::TextureName;
use game_files::ambient_lights::{self, AmbientLight, Facing};
use game_files::probes::{self, Counts, Edge, Probe, Tier};
use game_files::space::{Authored, Metres};
use programs::number::Number;
use programs::textures::{Level, Load, Measure, Sample, Size, TextureFault, Textures};
use programs::{Attributes, Constants, Lane, PixelProgram, Program, VertexProgram};
use shaders::ambient::source as ours;
use shaders::bind::Reads;
use shaders::cells::CellRow;
use shaders::fresnel_069d::FRESNEL_069D;
use shaders::shared;
use shaders::shared::{SharedStruct, words};
use shaders::target::Target;
use shaders::weather::Look;

use crate::card::Card;
use crate::harness::{Change, Proof};
use crate::limits::{Tallies, formula};
use crate::random::{Random, cross, dot, transposed, turned};
use crate::rooms::{
    Boxed, ProbeProgram, Room, TheirAmbientLight, TheirProbe, Whole, their_ambient_light,
    their_probe,
};
use crate::shipped::{Library, set};

pub const PROGRAMS: [&str; 14] = [
    PROBE,
    PROBE_BOX_V011,
    PROBE_BALL_V011,
    TIER_WEIGHT,
    TIER_DAMP,
    TIER_LIGHT,
    AMBIENT_LIGHT,
    APPLY_LIGHTS,
    APPLY_HEIGHT,
    SKYLIGHT_V011,
    SKYLIGHT_VERTICES,
    COMPOSITION,
    COMPOSITION_V044,
    COMPOSITION_V011,
];
const PROBE: &str = "environment_probe_lighting.ps";
const PROBE_BOX_V011: &str = "environment_probe_box_v011w.ps";
const PROBE_BALL_V011: &str = "environment_probe_sphere_v011w.ps";
const TIER_WEIGHT: &str = "environment_probe_tier_falloff_weight.ps";
const TIER_DAMP: &str = "environment_probe_tier_falloff_damp.ps";
const TIER_LIGHT: &str = "environment_probe_tier_falloff_light.ps";
const AMBIENT_LIGHT: &str = "ambient_light.ps";
const APPLY_LIGHTS: &str = "apply_ambient_lights.ps";
const APPLY_HEIGHT: &str = "apply_ssao_and_hba.ps";
const SKYLIGHT_V011: &str = "skylight_v011w.ps";
const SKYLIGHT_VERTICES: &str = "skylight.vs";
const COMPOSITION: &str = "composition.ps";
const COMPOSITION_V044: &str = "composition_v044a.ps";
const COMPOSITION_V011: &str = "composition_v011w.ps";

/// Where a fault is put.
#[derive(Clone, Copy)]
pub enum Fault {
    InSource(Change),
    /// Into what `scene` made of the map.
    InRows(fn(&mut scene::ambient::Ambient)),
}

/// Faults that the proof has to find.
pub const PLANTED: [(&str, Fault); 20] = [
    (
        "the probes of a cell in the opposite order",
        Fault::InRows(|map| {
            for CellRow { first, counts } in &map.cells.rows {
                map.cells.entries[*first as usize..][..(counts & 255) as usize].reverse();
            }
        }),
    ),
    (
        "the ambient lights of a cell in the opposite order",
        Fault::InRows(|map| {
            for CellRow { first, counts } in &map.cells.rows {
                let first = (first + (counts & 255)) as usize;
                map.cells.entries[first..][..(counts >> 8 & 255) as usize].reverse();
            }
        }),
    ),
    (
        "one cell of fifty without its last light",
        Fault::InRows(|map| {
            for row in map.cells.rows.iter_mut().step_by(50) {
                row.counts -= u32::from(row.counts >> 8 > 0) << 8;
            }
        }),
    ),
    (
        "the edge of a probe's box outside it",
        Fault::InRows(|map| {
            map.probes = map.probes.map(|_, row| {
                let mut row = *row;
                for axis in 0..3 {
                    let side = row.outer[axis] - row.inner[axis];
                    row.inner[axis] += side;
                    row.outer[axis] += side;
                }
                row
            });
        }),
    ),
    (
        "a cube's smaller mips where its largest is looked for",
        Fault::InRows(|map| {
            map.probes = map.probes.map(|_, row| shaders::ambient::ProbeRow {
                first_mip: row.first_mip + 1.0,
                ..*row
            });
        }),
    ),
    (
        "as many mips as the file has",
        Fault::InRows(|map| {
            let sides = map.cubes.files.map(|_, cube| cube.side);
            map.probes = map.probes.map(|_, row| shaders::ambient::ProbeRow {
                mips: (sides.rows()[row.cube as usize].ilog2() - 2) as f32,
                ..*row
            });
        }),
    ),
    (
        "the next cube",
        Fault::InRows(|map| {
            let cubes = map.cubes.files.rows().len() as u32;
            map.probes = map.probes.map(|_, row| shaders::ambient::ProbeRow {
                cube: (row.cube + 1) % cubes,
                ..*row
            });
        }),
    ),
    (
        "a mip too far for what is mirrored",
        Fault::InSource((
            "p.matter.rough * sqrt(cosine) * probes[number].mips",
            "p.matter.rough * sqrt(cosine) * (probes[number].mips + 1.0)",
        )),
    ),
    (
        "two axes of a probe's box swapped",
        Fault::InSource((
            "vec3f(dot(away, probes[number].x), dot(away, probes[number].y), dot(away, probes[number].z))",
            "vec3f(dot(away, probes[number].z), dot(away, probes[number].y), dot(away, probes[number].x))",
        )),
    ),
    (
        "two axes of an ambient light's box swapped",
        Fault::InSource((
            "vec3f(dot(away, x), dot(away, y), dot(away, z))",
            "vec3f(dot(away, z), dot(away, y), dot(away, x))",
        )),
    ),
    (
        "the light from behind in front",
        Fault::InSource((
            "diffuse_texel(number, p.normal) + behind",
            "diffuse_texel(number, -p.normal) + behind",
        )),
    ),
    (
        "rays that leave a room without its walls",
        Fault::InSource(("if in_box {", "if false {")),
    ),
    (
        "a surface's own way in a box that is no cube",
        Fault::InSource(("dot(normal, z)) / outer)", "dot(normal, z)))")),
    ),
    (
        "every ambient light on what is mirrored too",
        Fault::InSource(("select(0.0, 1.0, does == DOES_TURNS_MIRRORED_TOO)", "1.0")),
    ),
    (
        "what is added turned with the rest",
        Fault::InSource((
            "light.diffuse * tint + added",
            "(light.diffuse + added) * tint",
        )),
    ),
    (
        "probes that only mirror give diffuse light",
        Fault::InSource((
            "select(share, 0.0, probes[number].gives == GIVES_MIRRORED_ALONE)",
            "share",
        )),
    ),
    (
        "lights that an event took away",
        Fault::InSource(("& 1u) != 0u;", "& 1u) != 2u;")),
    ),
    (
        "no change with the height",
        Fault::InSource(("lerp3(around.low_colour, around.high_colour, up)", "1.0")),
    ),
    (
        "a surface's albedo as the file has it",
        Fault::InSource((
            "linear_from_encoded(own_albedo(pixel).rgb)",
            "own_albedo(pixel).rgb",
        )),
    ),
    (
        "roughness where the fresnel is",
        Fault::InSource((
            "params_a.r,\n        params_a.g,",
            "params_a.g,\n        params_a.r,",
        )),
    ),
];

/// Those that only some maps can show: of 0.69d and of 0.11e.
pub const PLANTED_OF_PACKS: [(&str, Fault); 3] = [
    (
        "the probes of a tier one over another",
        Fault::InSource(("mixed == MIXED_ALONE || mixed != layer.mixed", "true")),
    ),
    (
        "0.69d's gradient upside down",
        Fault::InSource((
            "0.5 - 0.5 * along.y / outer.y);\n    }\n    return power(share, probes",
            "0.5 + 0.5 * along.y / outer.y);\n    }\n    return power(share, probes",
        )),
    ),
    (
        "0.11e's sky over its probes",
        Fault::InSource(("light_of_sky(p) * left.x", "light_of_sky(p)")),
    ),
];

shared! {
    struct GivenPoint: 80 {
        place: [f32; 3],
        /// One of the constants below.
        asks: u32,
        eye: [f32; 3],
        /// The row of the light that is asked alone.
        number: u32,
        albedo: [f32; 3],
        unused: f32,
        /// On the octahedron.
        normal: [f32; 2],
        params_a: [f32; 2],
        params_b: [f32; 2],
        unused_too: [f32; 2],
    }
}

const ASKS: [&str; 4] = ["ASKS_ALL", "ASKS_PROBE", "ASKS_AMBIENT_LIGHT", "ASKS_CELL"];
const ALL: u32 = 0;
const ONE_PROBE: u32 = 1;
const ONE_AMBIENT_LIGHT: u32 = 2;
const CELL: u32 = 3;

/// Floats that a point gets back.
const RESULT: usize = 16;

pub fn source(changes: &[Change]) -> Result<String> {
    let reads = [
        Target::Depth,
        Target::Albedo,
        Target::Normal,
        Target::ParamsA,
        Target::ParamsB,
    ];
    let mut source = ours(&reads.map(Reads::Own));
    let mut put = |from: &str, to: &str| -> Result<()> {
        ensure!(source.contains(from), "the source has no longer {from:?}");
        source = source.replace(from, to);
        Ok(())
    };
    for target in reads {
        let name = target.name();
        put(&format!("textureLoad({name}, pixel, 0)"), name)?;
    }
    // Where the pixel is in the map is the picture's proof; here its place is given to the last bit.
    put(
        "place_from_depth(at.xy, vec2f(textureDimensions(depth)), depth_here)",
        "given_place",
    )?;
    put("unit(eye_place() - place)", "unit(given_eye - place)")?;
    for (texture, answer) in [
        ("t_probes", "answer_of_cube"),
        ("t_probes_diffuse", "answer_of_diffuse_cube"),
        ("t_fresnel", "answer_of_fresnel"),
    ] {
        put(
            &format!("textureSampleLevel({texture}, linear_to_edge, "),
            &format!("{answer}("),
        )?;
    }
    put("override ALONE: bool;", "var<private> ALONE: bool;")?;
    put(
        "@fragment\nfn ambient_light(@builtin(position) at: vec4f) -> @location(0) vec4f {",
        "fn ambient_light(at: vec4f) -> vec4f {",
    )?;
    for (number, asks) in ASKS.iter().enumerate() {
        source += &format!("const {asks}: u32 = {number}u;\n");
    }
    let proof = Proof {
        source,
        bindings: "@group(",
        variables: "
var<private> view: View;
var<private> depth: f32;
var<private> albedo: vec4f;
var<private> normal: vec4f;
var<private> params_a: vec4f;
var<private> params_b: vec4f;
var<private> given_place: vec3f;
var<private> given_eye: vec3f;

// A mip below a cube's last is its last. Above its first the array has nothing of it.
fn answer_of_cube(direction: vec3f, cube: u32, level: f32) -> vec4f {
    let mips = cube_mips[cube >> 2u][cube & 3u];
    let own_level = level - f32(mips & 0xFFu);
    if own_level < 0.0 {
        return vec4f(1000.0);
    }
    return seen(direction, cube, min(own_level, f32(mips >> 8u) - 1.0));
}

fn answer_of_diffuse_cube(direction: vec3f, cube: u32, level: f32) -> vec4f {
    return seen(direction, cube + 7u, 12.0 + level);
}

fn seen(direction: vec3f, cube: u32, level: f32) -> vec4f {
    let to = normalize(direction);
    let of_cube = 0.02 * f32(cube % 11u);
    return vec4f(
        0.35 + of_cube + 0.1 * to.x + 0.07 * to.y * to.z + 0.02 * level,
        0.35 + of_cube + 0.1 * to.y - 0.07 * to.z * to.x + 0.02 * level,
        0.35 + of_cube + 0.1 * to.z + 0.07 * to.x * to.y + 0.02 * level,
        0.8 - 0.1 * to.x * to.y - 0.05 * to.z,
    );
}

fn answer_of_fresnel(uv: vec2f, level: f32) -> vec4f {
    return vec4f(0.9 - 0.6 * uv.x * uv.y, 0.1 + 0.3 * uv.y * (1.0 - uv.x), level, 1.0);
}
",
        // The list of flat textures has none, and WGSL no list of nothing.
        slots: vec!["no_texture"],
        mips: 1,
        given: GivenPoint::STRUCT,
        main: include_str!("../wgsl/ambient.wgsl"),
    };
    proof.program(changes)
}

/// `seen` of [`source`].
fn seen(direction: [f64; 3], cube: usize, level: f64) -> [f64; 4] {
    let length = dot(direction, direction).sqrt();
    let [x, y, z] = direction.map(|part| part / length);
    let all = 0.35 + 0.02 * (cube % 11) as f64 + 0.02 * level;
    [
        all + 0.1 * x + 0.07 * y * z,
        all + 0.1 * y - 0.07 * z * x,
        all + 0.1 * z + 0.07 * x * y,
        0.8 - 0.1 * x * y - 0.05 * z,
    ]
}

/// What it showed besides its numbers.
#[derive(Default)]
pub struct Found {
    pub tallies: Tallies,
    pub places: usize,
    pub alone: usize,
    /// Places that were asked for all their lights by a search.
    pub searched: usize,
    /// Lights, by the program that draws them.
    pub drawn: BTreeMap<String, usize>,
}

impl Found {
    /// Prints it, and whether all of it is within its limits.
    pub fn tell(&self, what: &str) -> bool {
        let Self {
            tallies,
            places,
            alone,
            searched,
            drawn,
        } = self;
        println!(
            "light from all sides: {what}; {places} places, {alone} times a light on a surface, the lights of {searched} \
             places\n{tallies}"
        );
        for (program, lights) in drawn {
            println!("  {lights:>6} by {program}");
        }
        tallies.beyond() == 0
    }
}

// ---------------------------------------------------------------------------------------------------------- the places

/// Every place lies on a grid of this many steps in a metre, and the eye so far from it that the shipped programs find
/// the very same place from their depth: the way goes by quarter turns, and no number needs more than 24 bits.
const STEPS: f64 = 8192.0;

struct Place {
    at: [f64; 3],
    eye: [f64; 3],
    /// Row by row, from the view into the map.
    turn: [[f64; 3]; 3],
    /// From the eye 1 m ahead, and how often that.
    ray: [f64; 2],
    ahead: f64,
    surfaces: [Surface; 4],
}

#[derive(Clone, Copy)]
struct Surface {
    /// As the shipped target has the normal.
    encoded: [f32; 2],
    /// What the shipped programs make of that, in the map.
    normal: [f64; 3],
    /// Encoded for a screen, as both targets have it.
    albedo: [f32; 3],
    fresnel: f32,
    rough: f32,
    translucency: f32,
    specular: f32,
}

impl Place {
    fn new(wanted: [f64; 3], random: &mut Random) -> Self {
        Self::exactly(wanted.map(|x| (x * STEPS).round() / STEPS), random)
    }

    /// Past the grid the shipped programs find it with the roundings of their floats.
    fn exactly(at: [f64; 3], random: &mut Random) -> Self {
        let turn = random.quarter_turn();
        let ahead = random.one_of(&[0.5, 1.0, 2.0, 4.0, 8.0]);
        let ray = std::array::from_fn(|_| {
            let steps = 1.0 + random.below(500) as f64;
            if random.coin() {
                steps / 512.0
            } else {
                -steps / 512.0
            }
        });
        let way = turned(&turn, [ray[0] * ahead, ray[1] * ahead, ahead]);
        let eye: [f64; 3] = std::array::from_fn(|i| at[i] - way[i]);
        let to_eye = unit(way.map(|x| -x));
        Self {
            at,
            eye,
            turn,
            ray,
            ahead,
            surfaces: std::array::from_fn(|number| Surface::new(number, &turn, to_eye, random)),
        }
    }

    /// In the picture, from 0 to 1.
    fn uv(&self) -> [f64; 2] {
        self.ray.map(|x| (1.0 - x) / 2.0)
    }

    fn given(&self, asks: u32, number: usize, surface: &Surface) -> GivenPoint {
        GivenPoint {
            place: self.at.map(|x| x as f32),
            asks,
            eye: self.eye.map(|x| x as f32),
            number: number as u32,
            albedo: surface.albedo,
            unused: 0.0,
            normal: octahedral(surface.normal),
            params_a: [surface.fresnel, surface.rough],
            params_b: [surface.translucency, surface.specular],
            unused_too: [0.0; 2],
        }
    }
}

impl Surface {
    fn new(number: usize, turn: &[[f64; 3]; 3], to_eye: [f64; 3], random: &mut Random) -> Self {
        let from_map = transposed(turn);
        let in_view = loop {
            let any: [f64; 3] = std::array::from_fn(|_| random.between(-1.0, 1.0));
            let normal = match number {
                // A floor, a wall or a ceiling.
                0 => {
                    let mut along = [0.0; 3];
                    along[random.below(3)] = if random.coin() { 1.0 } else { -1.0 };
                    along
                }
                // One that the eye sees.
                1 | 2 if dot(any, to_eye) < 0.0 => any.map(|x| -x),
                _ => any,
            };
            if dot(normal, normal) < 0.01 {
                continue;
            }
            // Straight away from the eye the shipped target has no direction.
            let in_view = turned(&from_map, unit(normal));
            if in_view[2] < 0.99 {
                break in_view;
            }
        };
        let encoded = encoded(in_view);
        let amount = |random: &mut Random| random.byte();
        Self {
            encoded,
            normal: turned(turn, decoded(encoded)),
            albedo: std::array::from_fn(|_| random.byte()),
            fresnel: if random.coin() { 0.04 } else { amount(random) },
            rough: amount(random),
            translucency: if random.coin() { 0.0 } else { amount(random) },
            specular: amount(random),
        }
    }
}

/// As the game's materials write a normal of the view into their target.
fn encoded([x, y, z]: [f64; 3]) -> [f32; 2] {
    let shorter = ((1.0 - z) / 2.0).sqrt();
    [x, y].map(|part| ((part / shorter + 2.0) / 4.0) as f32)
}

/// What the shipped programs read from two numbers of their target.
fn decoded(encoded: [f32; 2]) -> [f64; 3] {
    let [x, y] = encoded.map(|x| f64::from(x) * 4.0 - 2.0);
    let square = x * x + y * y;
    let shorter = (1.0 - square / 4.0).abs().sqrt();
    unit([x * shorter, y * shorter, square / 2.0 - 1.0])
}

fn octahedral(direction: [f64; 3]) -> [f32; 2] {
    let sum: f64 = direction.iter().map(|x| x.abs()).sum();
    let [x, y, z] = direction.map(|part| part / sum);
    let folded = |a: f64, b: f64| (1.0 - b.abs()) * if a >= 0.0 { 1.0 } else { -1.0 };
    let on = if z >= 0.0 {
        [x, y]
    } else {
        [folded(x, y), folded(y, x)]
    };
    on.map(|x| x as f32)
}

fn unit(v: [f64; 3]) -> [f64; 3] {
    let length = dot(v, v).sqrt();
    v.map(|x| x / length)
}

/// Places in a light and around its faces.
fn around(boxed: &Boxed, ball: Option<f64>, count: usize, random: &mut Random) -> Vec<[f64; 3]> {
    let mut near = |_| {
        // In all of it, near the outer face, or just past it.
        let reach = match random.below(4) {
            0 | 1 => 1.0,
            2 => random.between(0.9, 1.0),
            _ => random.between(0.98, 1.02),
        };
        let mut along: [f64; 3] = std::array::from_fn(|_| random.between(-1.0, 1.0));
        if let Some(radius) = ball {
            let way = unit(along);
            let far = if reach == 1.0 {
                random.share().cbrt()
            } else {
                reach
            };
            return std::array::from_fn(|i| boxed.at[i] + way[i] * far * radius);
        }
        if reach != 1.0 {
            along[random.below(3)] = if random.coin() { reach } else { -reach };
        }
        boxed.place(along)
    };
    (0..count).map(&mut near).collect()
}

// ------------------------------------------------------------------------------------------------ the shipped programs

/// The programs that draw some lights, by what they are asked for.
struct Shipped {
    probes: BTreeMap<String, PixelProgram>,
    lights: BTreeMap<String, PixelProgram>,
    apply_lights: PixelProgram,
    apply_height: PixelProgram,
    skylight: (VertexProgram, PixelProgram),
    composition: Vec<PixelProgram>,
}

impl Shipped {
    fn of(
        library: &Library,
        whole: &Whole,
        all_probes: &[TheirProbe],
        ambient_lights: &[TheirAmbientLight],
    ) -> Result<Self> {
        let only = |family| library.pixel(family, &library.key(family, |_| None)?);
        let switched = |family: &str, switches: &[(&str, u32)]| -> Result<PixelProgram> {
            let key = library.key(family, |name| {
                let of = switches.iter().find(|(switch, _)| *switch == name);
                // At the best quality, by daylight without a sun, and without what is blended in on the way.
                Some(of.map_or_else(
                    || match name {
                        "LIGHTING_QUALITY" | "SHADOWMAP_QUALITY" => 3,
                        _ => 0,
                    },
                    |(_, value)| *value,
                ))
            })?;
            library.pixel(family, &key)
        };
        let mut probes = BTreeMap::new();
        for probe in all_probes {
            for (family, switches) in families(probe.drawn_by) {
                if let Entry::Vacant(place) = probes.entry(named(family, &switches)) {
                    place.insert(match switches.is_empty() {
                        true => only(family)?,
                        false => switched(family, &switches)?,
                    });
                }
            }
        }
        let mut lights = BTreeMap::new();
        for light in ambient_lights {
            let switches = light_switches(light);
            if let Entry::Vacant(place) = lights.entry(named(AMBIENT_LIGHT, &switches)) {
                place.insert(switched(AMBIENT_LIGHT, &switches)?);
            }
        }
        let composition: &[&str] = match whole.look {
            // The maps of 0.32 and 0.44 have their own. Without a sun both are one.
            Look::V026g => &[COMPOSITION, COMPOSITION_V044],
            Look::V011 => &[COMPOSITION_V011],
        };
        let by_height = u32::from(whole.by_height);
        Ok(Self {
            probes,
            lights,
            apply_lights: only(APPLY_LIGHTS)?,
            apply_height: switched(APPLY_HEIGHT, &[("LOD_INDEX", by_height)])?,
            skylight: (
                library.vertex(
                    SKYLIGHT_VERTICES,
                    &library.key(SKYLIGHT_VERTICES, |_| None)?,
                )?,
                only(SKYLIGHT_V011)?,
            ),
            composition: (composition.iter())
                .map(|family| switched(family, &[]))
                .collect::<Result<_>>()?,
        })
    }
}

type Switches = Vec<(&'static str, u32)>;

/// The program that gives a probe's light and share; of a tier the ones before it that the game runs too.
fn families(drawn_by: ProbeProgram) -> Vec<(&'static str, Switches)> {
    let of = |shines: bool, by_normal: bool, in_box: bool| {
        vec![
            ("TDIFFUSE", u32::from(shines)),
            ("LOD_INDEX", u32::from(by_normal)),
            ("ENV_PROBE_GEOMETRY_TYPE", u32::from(in_box)),
        ]
    };
    match drawn_by {
        ProbeProgram::V026g {
            shines,
            by_normal,
            in_box,
        } => vec![(PROBE, of(shines, by_normal, in_box))],
        ProbeProgram::V011 { in_box: true } => vec![(PROBE_BOX_V011, vec![])],
        ProbeProgram::V011 { in_box: false } => vec![(PROBE_BALL_V011, vec![])],
        ProbeProgram::Tier { shines, .. } => [TIER_LIGHT, TIER_WEIGHT, TIER_DAMP]
            .map(|family| (family, of(shines, false, true)))
            .to_vec(),
    }
}

fn light_switches(light: &TheirAmbientLight) -> Switches {
    vec![
        ("TSPECULAR_COLOR", u32::from(light.mirrored)),
        ("LIGHT_TYPE", light.kind),
        ("LOD_INDEX", u32::from(light.in_box)),
        ("VERTEX_BLENDED_TECHNIQUE", u32::from(light.adds)),
    ]
}

fn named(family: &str, switches: &Switches) -> String {
    let switches = switches
        .iter()
        .map(|(name, value)| format!(" {name} {value}"));
    format!("{family}{}", switches.collect::<String>())
}

/// What the shipped programs read at one place, on its four surfaces.
struct Answers<'a> {
    place: &'a Place,
    /// The cube, the side of its file, and how many mips that has.
    cube: (usize, u32),
    /// What `t_ssao_accumulator` has where nothing is around.
    open: f32,
    /// What our packs' passes for a tier have summed, for each surface.
    weights: [f32; 4],
    /// The light so far, diffuse and mirrored, and what the ambient lights have turned it to.
    light: [[[f32; 3]; 4]; 2],
    turned: [[f32; 3]; 4],
    turned_mirrored: [f32; 4],
}

impl<'a> Answers<'a> {
    fn of(place: &'a Place, whole: &Whole) -> Self {
        Self {
            place,
            cube: (0, 4),
            open: match whole.look {
                Look::V026g => 1.0,
                // Its own programs multiply what they give by 2.5.
                Look::V011 => 0.4,
            },
            weights: [1.0; 4],
            light: [[[0.0; 3]; 4]; 2],
            turned: [[1.0; 3]; 4],
            turned_mirrored: [0.0; 4],
        }
    }
}

impl Textures for Answers<'_> {
    fn sample(&mut self, ask: &Sample<'_>) -> Result<[Number; 4], TextureFault> {
        let pixel = ask.by.pixel;
        let surface = &self.place.surfaces[pixel];
        let point = ask.point.map(|x| f64::from(x.nominal()));
        let level = match ask.level {
            Level::At(level) => f64::from(level.nominal()),
            // The game's cards take a mip of the diffuse cube by the neighbours' normals; ours is always its largest.
            _ => 0.0,
        };
        let (cube, side) = self.cube;
        let three = |[x, y, z]: [f32; 3]| [x, y, z, 1.0];
        let floats = match ask.texture.name.as_str() {
            "t_normal" => [surface.encoded[0], surface.encoded[1], 0.0, 0.0],
            "t_diffuse" => three(surface.albedo),
            "t_parameters" => [
                surface.fresnel,
                surface.rough,
                surface.translucency,
                surface.specular,
            ],
            "t_position" => {
                let [u, v] = self.place.uv();
                let here = (point[0] - u).abs() + (point[1] - v).abs() < 1e-6;
                // 0.11e's probes look at the depth where a ray ends too, and dim what lies near something: nothing does.
                [
                    if here { self.place.ahead as f32 } else { 1e6 },
                    0.0,
                    0.0,
                    0.0,
                ]
            }
            "t_ssao_accumulator" => [self.open; 4],
            "t_probe_weights" => [self.weights[pixel]; 4],
            "t_diffuse_accumulation" => three(self.light[0][pixel]),
            "t_specular_accumulation" => three(self.light[1][pixel]),
            "t_ambient_lights_accumulation" => three(self.turned[pixel]),
            "t_ambient_lights_accumulation_specular_mask" => [self.turned_mirrored[pixel]; 4],
            "t_probe_cubemap" => {
                let level = level.clamp(0.0, f64::from(side.ilog2() - 2));
                return Ok(seen(point, cube, level).map(|x| Number::exact(x as f32)));
            }
            "t_probe_cubemap_diffuse" => {
                return Ok(seen(point, cube + 7, 12.0 + level).map(|x| Number::exact(x as f32)));
            }
            "t_probe_brdf" => {
                let [u, v, _] = point;
                [0.9 - 0.6 * u * v, 0.1 + 0.3 * v * (1.0 - u), 0.0, 1.0].map(|x| x as f32)
            }
            other => return Err(TextureFault::NoTexture(other.to_owned())),
        };
        Ok(floats.map(Number::exact))
    }

    fn load(&mut self, ask: &Load<'_>) -> Result<[Lane; 4], TextureFault> {
        Err(TextureFault::NoTexture(ask.texture.name.clone()))
    }

    fn size(&mut self, ask: &Measure<'_>) -> Result<Size, TextureFault> {
        let (_, side) = self.cube;
        match ask.texture.name.as_str() {
            "t_probe_cubemap" => Ok(Size {
                extent: [side, side, 1],
                levels: side.ilog2() - 1,
            }),
            other => Err(TextureFault::NoTexture(other.to_owned())),
        }
    }
}

/// The constants that hold for a whole picture from the place's eye.
fn of_view<'p>(program: &'p Program, whole: &Whole, place: &Place) -> Result<Constants<'p>> {
    let mut constants = Constants::of(program);
    let mut from_view = Vec::new();
    for (row, eye) in place.turn.iter().zip(place.eye) {
        from_view.extend(row.map(|x| x as f32));
        from_view.push(eye as f32);
    }
    // Straight ahead, wherever it is asked for.
    let mut to_clip = [0.0; 16];
    to_clip[15] = 1.0;
    let of_eye: [(&str, &[f32]); 8] = [
        ("m_V2W", &from_view),
        ("m_VP", &to_clip),
        ("eye_position", &place.eye.map(|x| x as f32)),
        ("screen_res", &[2048.0, 2048.0, 1.0 / 2048.0, 1.0 / 2048.0]),
        ("s_eye_ray_corner", &[1.0; 3]),
        ("debug_multipliers", &[1.0; 4]),
        ("use_rain", &[0.0]),
        ("rain_density", &[0.0]),
    ];
    for (name, values) in of_eye {
        set(&mut constants, program, name, values)?;
    }
    for (name, values) in &whole.constants {
        set(&mut constants, program, name, values)?;
    }
    Ok(constants)
}

/// Four numbers of each target for each of the four surfaces. A target that the program lacks has none.
type Written = [Vec<[Number; 4]>; 4];

fn run(
    program: &PixelProgram,
    constants: &Constants<'_>,
    answers: &mut Answers<'_>,
    more: &dyn Fn(&programs::Element) -> Option<[f32; 4]>,
) -> Result<Written> {
    let [u, v] = answers.place.uv().map(|x| x as f32);
    let mut attributes = Attributes::<4>::of(program.program());
    attributes.fill(|element| {
        let given = more(element).unwrap_or(if element.is("SV_Position", 0) {
            [u * 2048.0, v * 2048.0, 0.5, 1.0]
        } else {
            [u, v, 0.0, 0.0]
        });
        [given.map(f32::to_bits); 4]
    });
    let run = program.run(&attributes, constants, answers)?;
    let mut written: Written = Default::default();
    for target in 0.. {
        let Some(lanes) = run.output("SV_Target", target) else {
            break;
        };
        for (into, lanes) in written.iter_mut().zip(&lanes) {
            let mut four = [Number::exact(0.0); 4];
            for (into, lane) in four.iter_mut().zip(lanes) {
                *into = lane.context("every target is written")?.number();
            }
            into.push(four);
        }
    }
    Ok(written)
}

/// What a probe's program gives on one surface.
#[derive(Clone, Copy)]
struct OfProbe {
    /// Diffuse and mirrored light, each with the share of it.
    light: [[f64; 4]; 2],
    may: [[Number; 4]; 2],
}

/// Alone, also where it is one of a tier.
fn of_probe(
    shipped: &Shipped,
    whole: &Whole,
    probe: &TheirProbe,
    place: &Place,
) -> Result<[OfProbe; 4]> {
    let mut answers = Answers::of(place, whole);
    answers.cube = (probe.cube, probe.side);
    let programs = families(probe.drawn_by);
    let drawn = |(family, switches): &(&str, Switches), answers: &mut Answers<'_>| {
        let program = &shipped.probes[&named(family, switches)];
        let constants = of_one_probe(program, whole, probe, place)?;
        run(program, &constants, answers, &|_| None)
    };
    // The light's program of a tier divides by the sum of all shares, which is the probe's own where it stands alone.
    let own = match programs.get(1) {
        None => None,
        Some(weight) => {
            let written = drawn(weight, &mut answers)?;
            let quarters = written.map(|targets| targets[0][0]);
            answers.weights = quarters.map(|quarter| 1.0 - quarter.nominal());
            Some(quarters)
        }
    };
    let written = drawn(&programs[0], &mut answers)?;
    let times = match probe.drawn_by {
        ProbeProgram::V011 { .. } => [0.4, 1.0],
        _ => [1.0, 1.0],
    };
    Ok(std::array::from_fn(|surface| {
        let mut may = [written[surface][0], written[surface][1]];
        let mut light = may.map(|four| four.map(|x| f64::from(x.nominal())));
        if let Some(quarters) = &own {
            let share = 4.0 * f64::from(quarters[surface].nominal());
            for (light, may) in light.iter_mut().zip(&mut may) {
                for (x, may) in light.iter_mut().zip(may.iter_mut()) {
                    *x /= share;
                    *may = Number::exact(*x as f32);
                }
                light[3] = share;
                may[3] = Number::exact(share as f32);
            }
        }
        for (light, times) in light.iter_mut().zip(times) {
            for x in &mut light[..3] {
                *x *= times;
            }
        }
        OfProbe { light, may }
    }))
}

fn of_one_probe<'p>(
    program: &'p PixelProgram,
    whole: &Whole,
    probe: &TheirProbe,
    place: &Place,
) -> Result<Constants<'p>> {
    let program = program.program();
    let mut constants = of_view(program, whole, place)?;
    for (name, values) in &probe.constants {
        set(&mut constants, program, name, values)?;
    }
    let mut all = program.blocks.iter().flat_map(|block| &block.constants);
    if all.any(|constant| constant.name == "num_mips") {
        constants.set_wholes("num_mips", &[probe.mips])?;
    }
    Ok(constants)
}

/// Its colour and share, and what it does to the share of what is mirrored.
fn of_ambient_light(
    shipped: &Shipped,
    whole: &Whole,
    light: &TheirAmbientLight,
    place: &Place,
) -> Result<Written> {
    let program = &shipped.lights[&named(AMBIENT_LIGHT, &light_switches(light))];
    let mut constants = of_view(program.program(), whole, place)?;
    // This program works in the view.
    let from_map = transposed(&place.turn);
    let in_view = turned(
        &from_map,
        std::array::from_fn(|i| light.boxed.at[i] - place.eye[i]),
    );
    let [x, y, z] = in_view.map(|x| x as f32);
    let [red, green, blue] = light.colour;
    let into_box = light.boxed.matrix(&from_map, place.eye);
    let given: [(&str, &[f32]); 4] = [
        ("view_to_local", &into_box),
        (
            "ambient_light_location_and_radius",
            &[x, y, z, light.radius],
        ),
        (
            "ambient_light_color_and_power",
            &[red, green, blue, light.power],
        ),
        ("local_side_width", &light.local_side),
    ];
    for (name, values) in given {
        set(&mut constants, program.program(), name, values)?;
    }
    run(program, &constants, &mut Answers::of(place, whole), &|_| {
        None
    })
}

// ----------------------------------------------------------------------------------------------------------- the limits

/// A number of the shipped programs, and how far ours may lie from it.
#[derive(Clone, Copy, Debug)]
struct Near {
    is: f64,
    by: f64,
}

impl Near {
    const NOTHING: Self = Self { is: 0.0, by: 0.0 };

    fn plus(self, other: Self) -> Self {
        Self {
            is: self.is + other.is,
            by: self.by + other.by,
        }
    }

    fn times(self, other: Self) -> Self {
        Self {
            is: self.is * other.is,
            by: self.by * other.is.abs() + other.by * self.is.abs() + self.by * other.by,
        }
    }

    /// `share` of `other` over what is left of this one.
    fn under(self, other: Self, share: Self) -> Self {
        let left = Self {
            is: 1.0 - share.is,
            by: 0.0,
        };
        let mut sum = self
            .times(left)
            .plus(other.times(Self { by: 0.0, ..share }));
        // Both parts move with the share, one against the other.
        sum.by += share.by * ((other.is - self.is).abs() + self.by + other.by);
        sum
    }

    fn rounded(self) -> Self {
        Self {
            by: self.by + formula(self.is as f32),
            ..self
        }
    }
}

/// Of a share, for its roundings alone. The shares of a box that asks for the normal are a power of 0.75, which makes
/// 1.1e-5 of the four roundings of a 1 that are left near 0.
const SHARE: f64 = 1.1e-5;

/// A light is asked at its place, at places beside it along each axis, and with its normal tilted by a little each way.
/// By how much is what the shipped programs' own roundings do to the place and to the normal, so what ours changes by
/// is how far the two may be apart.
const ASKED: usize = 11;

/// The matrix into a box is off by half a unit in the last place of each number, and so is each product and each sum of
/// four: five for each part, whose parts are no more than the place's and the light's own numbers.
fn place_may_be_off(place: &Place, boxed: &Boxed) -> f64 {
    let sum = |v: [f64; 3]| v.iter().map(|x| x.abs()).sum::<f64>();
    // On each axis of the box, so more along the map's.
    3.0_f64.sqrt() * 5.0 * 2.0_f64.powi(-24) * (sum(place.at) + sum(boxed.at))
}

/// Two numbers of 24 bits, times 4, and a handful of roundings.
const TILT: f64 = 1.0 / (1 << 20) as f64;

fn asked(
    place: &Place,
    asks: u32,
    number: usize,
    surface: &Surface,
    off: f64,
) -> [GivenPoint; ASKED] {
    let given = place.given(asks, number, surface);
    let beside = if surface.normal[0].abs() < 0.5 {
        cross(surface.normal, [1.0, 0.0, 0.0])
    } else {
        cross(surface.normal, [0.0, 1.0, 0.0])
    };
    let beside = unit(beside);
    let across = cross(surface.normal, beside);
    std::array::from_fn(|n| {
        let mut given = given;
        match n {
            0 => {}
            1..=6 => {
                let axis = (n - 1) / 2;
                let to = if n % 2 == 1 { off } else { -off };
                let moved = (place.at[axis] + to) as f32;
                // No less than to the next number.
                given.place[axis] = match moved == given.place[axis] {
                    true if n % 2 == 1 => moved.next_up(),
                    true => moved.next_down(),
                    false => moved,
                };
            }
            _ => {
                let way = if n < 9 { beside } else { across };
                let tilt = if n % 2 == 1 { TILT } else { -TILT };
                let normal = std::array::from_fn(|i| surface.normal[i] + SQRT_2 * tilt * way[i]);
                given.normal = octahedral(unit(normal));
            }
        }
        given
    })
}

/// How far number `of` of a result moves over the asked places.
fn moves(results: &[f32], of: usize) -> f64 {
    let at = |n: usize| f64::from(results[n * RESULT + of]);
    let pair = |n: usize| {
        let away = [at(n), at(n + 1)].map(|x| (x - at(0)).abs());
        away[0].max(away[1])
    };
    (0..5).map(|k| pair(1 + 2 * k)).sum()
}

// ------------------------------------------------------------------------------------------------- the game's constants

/// Shares that the exe's own code gave for eight lights of a map, from the fields of their objects to the draw.
const OF_THE_EXE: &str = include_str!("../data/light-shapes.tsv");

/// The file has six digits, and its places are off by a hundredth of a millimetre here at the most: at the steepest of
/// its edges, 0.4 m wide, that is 4e-5, and a power of the share may double it.
const DIGITS: f64 = 1e-4;

/// Holds what this proof gives the shipped programs for a light to what the exe gives them.
pub fn prove_constants(library: &Library, tallies: &mut Tallies) -> Result<()> {
    let whole = Whole {
        look: Look::V026g,
        by_height: false,
        constants: vec![("atmosphere_parameters3", vec![0.0; 4])],
    };
    let mut random = Random::of("what the exe itself gives");
    for line in OF_THE_EXE.lines().filter(|line| !line.starts_with('#')) {
        let fields: Vec<_> = line.split('\t').collect();
        let numbers = |field: usize| -> Result<Vec<f32>> {
            let numbers = fields.get(field).context("a line has 13 fields")?;
            let numbers = numbers.split(' ').map(str::parse::<f32>);
            Ok(numbers.collect::<Result<_, _>>()?)
        };
        let three = |field: usize| -> Result<[f32; 3]> {
            numbers(field)?
                .try_into()
                .map_err(|_| anyhow!("three numbers: {line}"))
        };
        let one = |field: usize| Ok::<_, anyhow::Error>(numbers(field)?[0]);
        let flag = |field: usize| Ok::<_, anyhow::Error>(one(field)? != 0.0);
        let boxed = Boxed::new(three(4)?, three(2)?, three(3)?);
        let (radius, side) = (Metres(one(5)?), Metres(one(6)?));
        let (is_box, cosine, smart) = (flag(1)?, flag(8)?, flag(9)?);
        let normal = three(11)?.map(f64::from);
        let mut place = Place::exactly(three(10)?.map(f64::from), &mut random);
        let encoded = encoded(turned(&transposed(&place.turn), unit(normal)));
        for surface in &mut place.surfaces {
            surface.encoded = encoded;
        }
        let share = if fields[0] == "probe" {
            let edge = if smart { Edge::ByNormal } else { Edge::ByPlace };
            let reach = match is_box {
                true => probes::Reach::Box { side, edge },
                false => probes::Reach::Ball { side },
            };
            let probe = Probe {
                cube: TextureName::new("nothing")?,
                side: 128,
                counts: Counts::Over {
                    width: radius,
                    reach,
                },
                diffuse: Some(1.0),
                mirrored: 1.0,
            };
            let theirs = their_probe(&probe, boxed, whole.look, [1.0; 2], (0, 128));
            let shipped = Shipped::of(library, &whole, std::slice::from_ref(&theirs), &[])?;
            of_probe(&shipped, &whole, &theirs, &place)?[0].may[0][3]
        } else {
            let reach = match (is_box, smart, cosine) {
                (true, false, false) => ambient_lights::Reach::Box {
                    side,
                    edge: ambient_lights::Edge::ByPlace,
                },
                (true, ..) => ambient_lights::Reach::Box {
                    side,
                    edge: ambient_lights::Edge::ByNormal,
                },
                (false, ..) => ambient_lights::Reach::Ball {
                    power: one(7)?,
                    facing: match (smart, cosine) {
                        (true, _) => Facing::Half,
                        (false, true) => Facing::Cosine,
                        (false, false) => Facing::Any,
                    },
                },
            };
            let light = AmbientLight {
                colour: Authored([1.0; 4]),
                intensity: 1.0,
                mirrored: true,
                radius,
                reach,
            };
            let theirs = their_ambient_light(&light, boxed, 0);
            let shipped = Shipped::of(library, &whole, &[], std::slice::from_ref(&theirs))?;
            of_ambient_light(&shipped, &whole, &theirs, &place)?[0][0][3]
        };
        // The game draws no more than the light's mesh.
        let outside = is_box && boxed.along(place.at).iter().any(|x| x.abs() > 1.0);
        let share = if outside { 0.0 } else { share.nominal() };
        let tally = tallies.of("a share, by the exe's own run");
        tally.take(share, Number::exact(one(12)?), DIGITS, &|| line.to_owned());
    }
    Ok(())
}

// ------------------------------------------------------------------------------------------------------------- the proof

/// How many places a proof takes.
#[derive(Clone, Copy)]
pub struct Many {
    /// In and around each light of a map.
    pub of_each: usize,
    /// For the search of the cells.
    pub searched: usize,
}

/// Lights that a place asks alone.
struct Asked {
    number: usize,
    is_probe: bool,
    /// The first of its results, for the four surfaces one after another.
    first: usize,
}

pub fn prove(
    card: &Card,
    library: &Library,
    rooms: &[Room],
    many: Many,
    faults: &[Fault],
    found: &mut Found,
) -> Result<()> {
    let changes: Vec<Change> = (faults.iter())
        .filter_map(|fault| match fault {
            Fault::InSource(change) => Some(*change),
            Fault::InRows(_) => None,
        })
        .collect();
    let program = card.program(&source(&changes)?, &[]);
    for room in rooms {
        let mut map = room.ours.clone();
        for fault in faults {
            if let Fault::InRows(change) = fault {
                change(&mut map);
            }
        }
        prove_room(card, library, &program, room, &map, many, found)
            .with_context(|| room.project.clone())?;
    }
    Ok(())
}

fn prove_room(
    card: &Card,
    library: &Library,
    program: &wgpu::ComputePipeline,
    room: &Room,
    map: &scene::ambient::Ambient,
    many: Many,
    found: &mut Found,
) -> Result<()> {
    let shipped = Shipped::of(library, &room.whole, &room.probes, &room.ambient_lights)?;
    let mut random = Random::of(&room.project);
    // One light of sixteen is switched off.
    let mut is_lit =
        |count: usize| -> Vec<bool> { (0..count).map(|_| random.below(16) > 0).collect() };
    let lit = [is_lit(room.probes.len()), is_lit(room.ambient_lights.len())];
    let of_map = OfMap::new(room, map, &lit);
    for probe in &room.probes {
        for (family, switches) in families(probe.drawn_by) {
            *found.drawn.entry(named(family, &switches)).or_default() += 1;
        }
    }
    for light in &room.ambient_lights {
        let name = named(AMBIENT_LIGHT, &light_switches(light));
        *found.drawn.entry(name).or_default() += 1;
    }

    let probes = room.probes.iter().map(|probe| (&probe.boxed, probe.ball));
    let lights = (room.ambient_lights.iter()).map(|light| (&light.boxed, light.ball));
    let mut wanted = Vec::new();
    for (boxed, ball) in probes.chain(lights) {
        wanted.extend(around(boxed, ball, many.of_each, &mut random));
    }
    let of_lights = wanted.len();
    let middles: Vec<_> = (wanted.iter().copied()).take(of_lights).collect();
    // Anywhere between the lights, and far from all of them.
    let anywhere = |random: &mut Random| -> [f64; 3] {
        let from = |random: &mut Random| match middles.is_empty() {
            true => [0.0; 3],
            false => middles[random.below(middles.len())],
        };
        let (one, other) = (from(random), from(random));
        std::array::from_fn(|i| {
            let share = random.between(-0.1, 1.1);
            (one[i] + share * (other[i] - one[i])).clamp(-1000.0, 1000.0)
        })
    };
    for _ in 0..64 {
        wanted.push(anywhere(&mut random));
    }
    let places: Vec<_> = (wanted.iter())
        .filter(|at| at.iter().all(|x| x.abs() < 1000.0))
        .map(|at| Place::new(*at, &mut random))
        .collect();
    found.places += places.len();
    for places in places.chunks(64) {
        prove_places(card, program, &shipped, room, &of_map, &lit, places, found)?;
    }

    let mut searched = Vec::with_capacity(many.searched);
    while searched.len() < many.searched {
        let at = match random.below(2) {
            0 => anywhere(&mut random),
            _ if wanted.is_empty() => [0.0; 3],
            _ => wanted[random.below(wanted.len())].map(|x| x + random.between(-0.5, 0.5)),
        };
        let place = Place::new(at, &mut random);
        searched.push(place.given(CELL, 0, &place.surfaces[3]));
    }
    let results = of_map.run(card, program, &searched)?;
    for (given, found_here) in searched.iter().zip(results.chunks(RESULT)) {
        let [probes, lights, no_probes, no_lights] = std::array::from_fn(|i| found_here[i]);
        let named = found.tallies.of("a cell names its lights");
        named.take_same(no_probes == 0.0 && no_lights == 0.0, &|| {
            format!(
                "{:?} has {probes} probes and {lights} ambient lights, of which its cell lacks {no_probes} and \
                 {no_lights}: {}",
                given.place, room.project
            )
        });
    }
    found.searched += searched.len();
    Ok(())
}

/// The lists that ours reads, in the order of wgsl/ambient.wgsl.
struct OfMap(Vec<Vec<u32>>);

impl OfMap {
    fn new(room: &Room, map: &scene::ambient::Ambient, lit: &[Vec<bool>; 2]) -> Self {
        let mut bits = vec![0_u32; map.row.ambient_lights_from as usize];
        bits.resize(bits.len() + lit[1].len().div_ceil(32).max(1), 0);
        let from = [0, map.row.ambient_lights_from as usize];
        for (from, lit) in from.into_iter().zip(lit) {
            for (number, is_lit) in lit.iter().enumerate() {
                bits[from + number / 32] |= u32::from(*is_lit) << (number % 32);
            }
        }
        // As the room has them: what is asked is not what may be wrong.
        let cubes = &room.ours.cubes;
        let mut mips: Vec<_> = (cubes.files.rows().iter())
            .map(|cube| (cubes.side.ilog2() - cube.side.ilog2()) | (cube.side.ilog2() - 1) << 8)
            .collect();
        mips.resize(1024, 0);
        let or_one = |mut words: Vec<u32>, least: usize| {
            words.resize(words.len().max(least), 0);
            words
        };
        let rows = |cells: &[CellRow]| {
            cells
                .iter()
                .flat_map(|row| [row.first, row.counts])
                .collect()
        };
        Self(vec![
            words(&map.row),
            words(&FRESNEL_069D),
            or_one(map.probes.rows().iter().flat_map(words).collect(), 32),
            or_one(
                map.ambient_lights.rows().iter().flat_map(words).collect(),
                32,
            ),
            bits,
            words(&map.cells.grid),
            rows(&map.cells.rows),
            or_one(map.cells.entries.to_vec(), 1),
            mips,
        ])
    }

    fn run(
        &self,
        card: &Card,
        program: &wgpu::ComputePipeline,
        given: &[GivenPoint],
    ) -> Result<Vec<f32>> {
        let given_words: Vec<_> = given.iter().flat_map(words).collect();
        let lists: Vec<&[u32]> = std::iter::once(&given_words)
            .chain(&self.0)
            .map(Vec::as_slice)
            .collect();
        card.run(program, &lists, RESULT * given.len(), given.len())
    }
}

#[expect(clippy::too_many_arguments, reason = "one step of one loop")]
fn prove_places(
    card: &Card,
    program: &wgpu::ComputePipeline,
    shipped: &Shipped,
    room: &Room,
    map: &OfMap,
    lit: &[Vec<bool>; 2],
    places: &[Place],
    found: &mut Found,
) -> Result<()> {
    let is_in = |boxed: &Boxed, ball: Option<f64>, at: [f64; 3]| match ball {
        Some(radius) => {
            let away: [f64; 3] = std::array::from_fn(|i| at[i] - boxed.at[i]);
            dot(away, away) <= radius * radius
        }
        None => boxed.along(at).iter().all(|x| x.abs() <= 1.0),
    };
    let mut given = Vec::new();
    let mut of_places = Vec::new();
    for place in places {
        let first = given.len();
        given.extend(
            place
                .surfaces
                .iter()
                .map(|surface| place.given(ALL, 0, surface)),
        );
        let mut alone = Vec::new();
        let mut ask = |is_probe: bool, number: usize, boxed: &Boxed| {
            let off = place_may_be_off(place, boxed);
            let asks = if is_probe {
                ONE_PROBE
            } else {
                ONE_AMBIENT_LIGHT
            };
            alone.push(Asked {
                number,
                is_probe,
                first: given.len(),
            });
            for surface in &place.surfaces {
                given.extend(asked(place, asks, number, surface, off));
            }
        };
        // In the game's order. A box ends where its mesh does, and past a ball's radius nothing is left of it.
        for &number in &room.probes_drawn {
            let probe = &room.probes[number];
            if is_in(&probe.boxed, probe.ball, place.at) {
                ask(true, number, &probe.boxed);
            }
        }
        for &number in &room.ambient_lights_drawn {
            let light = &room.ambient_lights[number];
            if is_in(&light.boxed, light.ball, place.at) {
                ask(false, number, &light.boxed);
            }
        }
        of_places.push((place, first, alone));
    }
    let results = map.run(card, program, &given)?;
    for (place, first, alone) in &of_places {
        let mut drawn = Drawn::new(shipped, room, place)?;
        for one in alone {
            let results = &results[one.first * RESULT..][..4 * ASKED * RESULT];
            found.alone += 4;
            if one.is_probe {
                let probe = &room.probes[one.number];
                let theirs = of_probe(shipped, &room.whole, probe, place)?;
                let shares =
                    compare_probe(room, probe, place, &theirs, results, &mut found.tallies);
                if lit[0][one.number] {
                    drawn.probes.push((one.number, theirs, shares));
                }
            } else {
                let light = &room.ambient_lights[one.number];
                let theirs = of_ambient_light(shipped, &room.whole, light, place)?;
                let shares =
                    compare_ambient_light(room, light, place, &theirs, results, &mut found.tallies);
                if lit[1][one.number] {
                    drawn.lights.push((one.number, theirs, shares));
                }
            }
        }
        let ours = &results[first * RESULT..][..4 * RESULT];
        drawn.compare(ours, &mut found.tallies)?;
    }
    Ok(())
}

fn at(room: &Room, place: &Place, surface: usize, what: &str) -> String {
    let Surface {
        normal,
        fresnel,
        rough,
        translucency,
        ..
    } = place.surfaces[surface];
    format!(
        "{what} at {:?} seen from {:?}, normal {normal:.4?}, fresnel {fresnel}, rough {rough}, translucency \
         {translucency}: {}",
        place.at, place.eye, room.project
    )
}

/// How far the shares, and each number of the light, may be apart on each surface.
type MayBeApart = [([f64; 1], [[f64; 3]; 2]); 4];

fn compare_probe(
    room: &Room,
    probe: &TheirProbe,
    place: &Place,
    theirs: &[OfProbe; 4],
    results: &[f32],
    tallies: &mut Tallies,
) -> MayBeApart {
    std::array::from_fn(|surface| {
        let results = &results[surface * ASKED * RESULT..][..ASKED * RESULT];
        let theirs = &theirs[surface];
        let what = || {
            at(
                room,
                place,
                surface,
                &format!("{:?} {:?}", probe.drawn_by, probe.boxed),
            )
        };
        let shares = SHARE + moves(results, 0);
        // Of the two the mirrored one is whole: a probe that only mirrors has 0 for the other.
        let tally = tallies.of("a probe's share");
        tally.take(results[0], theirs.may[1][3], shares, &what);
        let mut lights = [[0.0; 3]; 2];
        let names = ["a probe's diffuse light", "a probe's mirrored light"];
        for (part, (name, limits)) in names.into_iter().zip(&mut lights).enumerate() {
            let shines = !matches!(
                probe.drawn_by,
                ProbeProgram::V026g { shines: false, .. }
                    | ProbeProgram::Tier { shines: false, .. }
            );
            for (i, may) in limits.iter_mut().enumerate() {
                let number = 4 * (1 + part) + i;
                let theirs = theirs.light[part][i];
                let limit = formula(theirs as f32) + moves(results, number);
                *may = limit;
                // Past a tier's own share there is nothing to divide by.
                if (part == 0 && !shines) || theirs.is_nan() {
                    continue;
                }
                let tally = tallies.of(name);
                tally.take(results[number], Number::exact(theirs as f32), limit, &what);
            }
        }
        ([shares], lights)
    })
}

fn compare_ambient_light(
    room: &Room,
    light: &TheirAmbientLight,
    place: &Place,
    theirs: &Written,
    results: &[f32],
    tallies: &mut Tallies,
) -> MayBeApart {
    std::array::from_fn(|surface| {
        let results = &results[surface * ASKED * RESULT..][..ASKED * RESULT];
        let theirs = theirs[surface][0];
        let what = || {
            let form = if light.in_box { "box" } else { "ball" };
            let what = format!("{form} {} of {:?}", light.kind, light.boxed);
            at(room, place, surface, &what)
        };
        let shares = SHARE + moves(results, 0);
        let tally = tallies.of("an ambient light's share");
        tally.take(results[0], theirs[3], shares, &what);
        let mut lights = [[0.0; 3]; 2];
        for i in 0..3 {
            let limit = formula(theirs[i].nominal());
            lights[0][i] = limit;
            let tally = tallies.of("an ambient light's colour");
            tally.take(results[4 + i], theirs[i], limit, &what);
        }
        ([shares], lights)
    })
}

/// Of one surface: what a tier leaves of the light below it, and its own.
#[derive(Clone, Copy)]
struct OfTier {
    left: Near,
    light: [[Near; 3]; 2],
}

struct Tiered([OfTier; 4]);

/// All that the game draws at one place, before it is blended.
struct Drawn<'a> {
    shipped: &'a Shipped,
    room: &'a Room,
    place: &'a Place,
    probes: Vec<(usize, [OfProbe; 4], MayBeApart)>,
    lights: Vec<(usize, Written, MayBeApart)>,
    /// Under the probes.
    sky: [[f64; 3]; 4],
}

impl<'a> Drawn<'a> {
    fn new(shipped: &'a Shipped, room: &'a Room, place: &'a Place) -> Result<Self> {
        let mut sky = [[0.0; 3]; 4];
        if room.whole.look == Look::V011 {
            let (vertices, program) = &shipped.skylight;
            let constants = of_view(vertices.program(), &room.whole, place)?;
            let mut attributes = Attributes::<1>::of(vertices.program());
            attributes.fill(|_| [[0.0, 0.0, 0.0, 1.0].map(f32::to_bits)]);
            let mut answers = Answers::of(place, &room.whole);
            let corner = vertices.run(&attributes, &constants, &mut answers)?;
            let axis = |element: &programs::Element| {
                let is_axis = (1..=3).find(|index| element.is("TEXCOORD", *index))?;
                let [lanes] = corner.output("TEXCOORD", is_axis)?;
                let mut four = [0.0; 4];
                for (into, lane) in four.iter_mut().zip(&lanes) {
                    *into = lane.as_ref()?.number().nominal();
                }
                Some(four)
            };
            let constants = of_view(program.program(), &room.whole, place)?;
            let written = run(program, &constants, &mut answers, &axis)?;
            for (sky, written) in sky.iter_mut().zip(&written) {
                for (sky, x) in sky.iter_mut().zip(written[0]) {
                    // Its own 2.5 and what nothing around has in the game's picture.
                    *sky = f64::from(x.nominal()) * 0.4;
                }
            }
        }
        Ok(Self {
            shipped,
            room,
            place,
            probes: Vec::new(),
            lights: Vec::new(),
            sky,
        })
    }

    /// The light on one surface: diffuse and mirrored.
    fn blended(&self, surface: usize, tiers: &[Tiered]) -> [[Near; 3]; 2] {
        let mut light = [[Near::NOTHING; 3]; 2];
        for (light, sky) in light[0].iter_mut().zip(self.sky[surface]) {
            *light = Near { is: sky, by: 0.0 }.rounded();
        }
        for (number, theirs, may) in &self.probes {
            let (theirs, ([share], lights)) = (&theirs[surface], &may[surface]);
            if let ProbeProgram::Tier { .. } = self.room.probes[*number].drawn_by {
                continue;
            }
            let near = |part: usize, i: usize| Near {
                is: theirs.light[part][i],
                by: lights[part][i],
            };
            let of = |part: usize| Near {
                is: theirs.light[part][3],
                by: *share,
            };
            for (part, light) in light.iter_mut().enumerate() {
                let share = of(part);
                // What it does not give is not the other's either.
                if share.is == 0.0 && part == 0 && theirs.light[1][3] != 0.0 {
                    continue;
                }
                for (i, light) in light.iter_mut().enumerate() {
                    *light = light.under(near(part, i), share);
                }
            }
        }
        for tier in tiers {
            let OfTier { left, light: own } = &tier.0[surface];
            for (light, own) in light.iter_mut().zip(own) {
                for (light, own) in light.iter_mut().zip(own) {
                    *light = light.times(*left).plus(*own);
                }
            }
        }
        light
    }

    /// The tiers in the order that they are drawn in, each by our packs' three passes: the sum of the shares, what that
    /// leaves of all that lies below, and the light of each by its share, or by its part of all shares where they are
    /// more than 1.
    fn tiers(&self) -> Result<Vec<Tiered>> {
        let mut tiers: BTreeMap<Tier, Vec<_>> = BTreeMap::new();
        for drawn in &self.probes {
            if let ProbeProgram::Tier { tier, .. } = self.room.probes[drawn.0].drawn_by {
                tiers.entry(tier).or_default().push(drawn);
            }
        }
        let mut all = Vec::new();
        for drawn in tiers.values() {
            let share = |(_, theirs, may): &(usize, [OfProbe; 4], MayBeApart), surface: usize| {
                let ([by], _) = may[surface];
                let is = theirs[surface].light[1][3];
                Near { is, by }
            };
            let sums: [Near; 4] = std::array::from_fn(|surface| {
                let shares = drawn.iter().map(|one| share(one, surface));
                shares.fold(Near::NOTHING, Near::plus)
            });
            let mut answers = Answers::of(self.place, &self.room.whole);
            answers.weights = sums.map(|sum| (1.0 - sum.is / 4.0) as f32);
            let nothing = OfTier {
                left: Near { is: 1.0, by: 0.0 },
                light: [[Near::NOTHING; 3]; 2],
            };
            let mut of_surfaces = [nothing; 4];
            for one in drawn {
                let (number, theirs, may) = one;
                let probe = &self.room.probes[*number];
                answers.cube = (probe.cube, probe.side);
                let programs = families(probe.drawn_by);
                let [light, _, damp] = &programs[..] else {
                    unreachable!("a tier has three passes");
                };
                let mut written = |(family, switches): &(&str, Switches)| {
                    let program = &self.shipped.probes[&named(family, switches)];
                    let constants = of_one_probe(program, &self.room.whole, probe, self.place)?;
                    run(program, &constants, &mut answers, &|_| None)
                };
                let (light, damp) = (written(light)?, written(damp)?);
                for (surface, all) in of_surfaces.iter_mut().enumerate() {
                    let (share, sum) = (share(one, surface), sums[surface]);
                    all.left.is *= f64::from(damp[surface][0][3].nominal());
                    let ours_by = share.by + share.is * sum.by;
                    if share.is == 0.0 {
                        continue;
                    }
                    for (part, written) in light[surface].iter().take(2).enumerate() {
                        for (i, all) in all.light[part].iter_mut().enumerate() {
                            let own = theirs[surface].light[part][i];
                            let own_by = may[surface].1[part][i] * share.is;
                            let is = f64::from(written[i].nominal());
                            let by = own_by + own.abs() * ours_by;
                            *all = all.plus(Near { is, by }.rounded());
                        }
                    }
                }
            }
            for (all, sum) in of_surfaces.iter_mut().zip(sums) {
                all.left.by = sum.by + SHARE;
            }
            all.push(Tiered(of_surfaces));
        }
        Ok(all)
    }

    /// What the ambient lights that turn it do, and what the others add.
    fn compare(&self, ours: &[f32], tallies: &mut Tallies) -> Result<()> {
        let mut answers = Answers::of(self.place, &self.room.whole);
        let mut may = [[[0.0; 3]; 4]; 2];
        let mut turned_may = [([0.0; 3], 0.0); 4];
        let mut lights = [[[Near::NOTHING; 3]; 2]; 4];
        let mut added = [[Near::NOTHING; 3]; 4];
        let tiers = self.tiers()?;
        for surface in 0..4 {
            lights[surface] = self.blended(surface, &tiers);
            let mut turned = [Near { is: 1.0, by: 0.0 }; 3];
            let mut mirrored_too = Near::NOTHING;
            for (number, theirs, may) in &self.lights {
                let ([share], [colour_may, _]) = &may[surface];
                let theirs = &theirs[surface];
                let share = Near {
                    is: f64::from(theirs[0][3].nominal()),
                    by: *share,
                };
                let colour = |i: usize| Near {
                    is: f64::from(theirs[0][i].nominal()),
                    by: colour_may[i],
                };
                if self.room.ambient_lights[*number].adds {
                    for (i, added) in added[surface].iter_mut().enumerate() {
                        *added = added.plus(colour(i).times(share));
                    }
                    continue;
                }
                for (i, turned) in turned.iter_mut().enumerate() {
                    *turned = turned.under(colour(i), share);
                }
                let too = Near {
                    is: f64::from(theirs[1][0].nominal()),
                    by: 0.0,
                };
                mirrored_too = mirrored_too.under(too, share);
            }
            answers.turned[surface] = turned.map(|x| x.is as f32);
            answers.turned_mirrored[surface] = mirrored_too.is as f32;
            turned_may[surface] = (turned.map(|x| x.by), mirrored_too.by);
        }

        let program = &self.shipped.apply_lights;
        let constants = of_view(program.program(), &self.room.whole, self.place)?;
        let applied = run(program, &constants, &mut answers, &|_| None)?;
        let program = &self.shipped.apply_height;
        let constants = of_view(program.program(), &self.room.whole, self.place)?;
        let by_height = run(program, &constants, &mut answers, &|_| None)?;
        // 0.11e's own programs multiply by 2.5 what the open has 0.4 of; `of_probe` and the sky have that already.
        let open = f64::from(answers.open);
        for surface in 0..4 {
            let (turned, mirrored) = turned_may[surface];
            for i in 0..3 {
                let near = |target: usize, by: f64| Near {
                    is: f64::from(applied[surface][target][i].nominal()),
                    by,
                };
                let height = Near {
                    is: f64::from(by_height[surface][0][i].nominal()) / open,
                    by: 0.0,
                };
                let [diffuse, mirror] = &mut lights[surface];
                let sum = diffuse[i].times(near(0, turned[i])).plus(added[surface][i]);
                diffuse[i] = sum.times(height).rounded();
                let away = (answers.turned[surface][i] - 1.0).abs();
                let by = turned[i] + mirrored * f64::from(away);
                mirror[i] = mirror[i].times(near(1, by)).rounded();
                for part in 0..2 {
                    let light = lights[surface][part][i];
                    answers.light[part][surface][i] = light.is as f32;
                    may[part][surface][i] = light.by;
                }
            }
            let what = || at(self.room, self.place, surface, "all lights");
            let ours = &ours[surface * RESULT..][..RESULT];
            for i in 0..3 {
                let [diffuse, mirrored] = [0, 1].map(|part| lights[surface][part][i]);
                for (name, ours, theirs) in [
                    ("all: diffuse light", ours[8 + i], diffuse),
                    ("all: mirrored light", ours[12 + i], mirrored),
                    ("all: on white alone", ours[4 + i], diffuse),
                ] {
                    let tally = tallies.of(name);
                    tally.take(ours, Number::exact(theirs.is as f32), theirs.by, &what);
                }
            }
            let covers = ours[3] == 0.0 && ours[7] == 1.0;
            tallies
                .of("all: how it is blended")
                .take_same(covers, &what);
        }
        for program in &self.shipped.composition {
            let constants = of_view(program.program(), &self.room.whole, self.place)?;
            let sent = run(program, &constants, &mut answers, &|_| None)?;
            for (surface, sent) in sent.iter().enumerate() {
                let what = || at(self.room, self.place, surface, "all lights");
                for i in 0..3 {
                    // No colour here is more than 1.3.
                    let by = may[0][surface][i] + 1.3 * may[1][surface][i];
                    let limit = formula(sent[0][i].nominal()) + by;
                    let tally = tallies.of("all: sent to the eye");
                    tally.take(ours[surface * RESULT + i], sent[0][i], limit, &what);
                }
            }
        }
        Ok(())
    }
}
