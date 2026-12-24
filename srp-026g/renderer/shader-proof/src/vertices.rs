// SPDX-License-Identifier: GPL-3.0-or-later
//! The vertex programs of `surface.wgsl` against `vertex_base.vs`, and what the thin pass adds against plain sums in 64
//! bits.

use anyhow::{Context, Result};
use programs::number::Number;
use programs::textures::{Load, Measure, Sample, Size, TextureFault, Textures};
use programs::{Attributes, Constants, Lane, VertexProgram};
use shaders::seen::{Seen, Side};
use shaders::shared;
use shaders::shared::{Rows3, SharedStruct, words};
use shaders::surface::{Form, Pass, Program};
use shaders::view::{Projection, View};

use crate::card::Card;
use crate::harness::{self, Change};
use crate::limits::{Tallies, formula};
use crate::pixels::degrees_between;
use crate::random::{Random, cross, dot, turned};
use crate::shipped::{Library, VERTICES, Vertices, set};

/// Floats of one `Result` of vertices.wgsl.
const RESULT: usize = 20;
const COUNT: usize = 1 << 14;
const PICTURE: [f64; 2] = [2560.0, 1440.0];

/// The shipped program turns a normal by the placement's axes at length 1, whatever the scale. With this in place of
/// ours the two are held to each other; ours is then held to what is true.
pub const NORMALS_AS_SHIPPED: [Change; 3] = [
    ("dot(x, x)", "length(x)"),
    ("dot(y, y)", "length(y)"),
    ("dot(z, z)", "length(z)"),
];

shared! {
    struct GivenVertex: 368 {
        world_from_own: Rows3,
        view: View,
        position: [f32; 3],
        unused: f32,
        normal: [f32; 4],
        tangent: [f32; 4],
        binormal: [f32; 4],
        uv: [f32; 2],
        unused_too: [f32; 2],
        colour: [f32; 4],
    }
}

/// How the made-up placements are scaled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scales {
    Even,
    Uneven,
}

struct Vertex {
    given: GivenVertex,
    /// Coordinate `i` in the world is `rows[i] · (x, y, z, 1)`, before it was rounded.
    world: [[f64; 4]; 3],
    eyes: [Eye; 2],
}

/// A view and its projection, before they were rounded. The last one is of the last picture.
struct Eye {
    view: [[f64; 4]; 3],
    scale: [f64; 2],
}

/// The largest angle between our normal and the shipped one, and between ours and the true one, in degrees.
#[derive(Default)]
pub struct Angles {
    pub to_shipped: Vec<f32>,
    pub to_true: f64,
}

pub fn source(changes: &[Change]) -> Result<String> {
    let main = include_str!("../wgsl/vertices.wgsl");
    harness::surface(changes, GivenVertex::STRUCT, main)
}

pub fn prove(
    card: &Card,
    library: &Library,
    scales: Scales,
    changes: &[Change],
    tallies: &mut Tallies,
) -> Result<Angles> {
    let source = source(changes)?;
    let program = card.program(&source, &Program::of(Pass::Thin, Form::Whole).overrides);

    let mut angles = Angles::default();
    for vertices in [Vertices::Plain, Vertices::Coloured] {
        let key = library.key(VERTICES, |name| match name {
            "VERTEX_INPUT_TYPE" => Some(vertices as u32),
            _ => Some(0),
        })?;
        let shipped = library.vertex(VERTICES, &key)?;
        let mut random = Random::of(&key);
        let made: Vec<Vertex> = (0..COUNT).map(|_| vertex(scales, &mut random)).collect();
        let given: Vec<u32> = made
            .iter()
            .flat_map(|vertex| words(&vertex.given))
            .collect();
        let results = card.run(&program, &[&given], RESULT * COUNT, COUNT)?;
        for (at, (vertex, ours)) in made.iter().zip(results.chunks(RESULT)).enumerate() {
            let place = || format!("{vertices:?}, {scales:?}, vertex {at}");
            let seen = Ok(Seen::StillPlain {
                still: at as u32,
                side: Side::Back,
            });
            tallies
                .of("surface word")
                .take_same(Seen::read(ours[11].to_bits()) == seen, &place);
            compare_place(&shipped, vertices, vertex, ours, &place, tallies)?;
            compare_last_picture(vertex, ours, &place, tallies);
            if changes.is_empty() {
                angles.take(&shipped, vertices, vertex, ours)?;
            } else {
                compare_axes(&shipped, vertices, vertex, ours, &place, tallies)?;
            }
        }
    }
    Ok(angles)
}

impl Eye {
    fn made_up(position: [f64; 3], random: &mut Random) -> Self {
        let axes = random.turn();
        let half_width = random.between(20.0, 50.0).to_radians().tan();
        Self {
            view: axes.map(|axis| [axis[0], axis[1], axis[2], -dot(axis, position)]),
            scale: [1.0 / half_width, PICTURE[0] / PICTURE[1] / half_width],
        }
    }

    fn projection(&self) -> Projection {
        // Near is 1 at 5 cm, far 0.
        Projection::new(self.scale.map(|x| x as f32), [0.0; 2], 0.0, 0.05)
    }

    fn rows(&self) -> Rows3 {
        Rows3(rounded(&self.view))
    }

    /// Where a place of the world is in the picture, in parts of it with y down, and its depth.
    fn sees(&self, world: [f64; 3]) -> ([f64; 2], f64) {
        let [x, y, z] = moved(&self.view, world);
        let [u, v] = [x * self.scale[0] / z, y * self.scale[1] / z];
        ([u * 0.5 + 0.5, 0.5 - v * 0.5], z)
    }
}

fn rounded<const N: usize>(rows: &[[f64; 4]; N]) -> [[f32; 4]; N] {
    rows.map(|row| row.map(|x| x as f32))
}

fn moved(rows: &[[f64; 4]; 3], [x, y, z]: [f64; 3]) -> [f64; 3] {
    rows.map(|[a, b, c, at]| a * x + b * y + c * z + at)
}

/// A placed vertex within 60 m of the eye, on a map of 600 m.
fn vertex(scales: Scales, random: &mut Random) -> Vertex {
    let mut around =
        |middle: [f64; 3], reach: f64| middle.map(|x| x + random.between(-reach, reach));
    let eye = around([0.0; 3], 300.0);
    let was = around(eye, 0.3);
    let at = around(eye, 60.0);
    let own = around([0.0; 3], 3.0);
    let turn = random.turn();
    let stretch = |random: &mut Random| random.between(0.1_f64.ln(), 10.0_f64.ln()).exp();
    let scale: [f64; 3] = match scales {
        Scales::Even => [stretch(random); 3],
        Scales::Uneven => std::array::from_fn(|_| {
            let sign = if random.coin() { 1.0 } else { -1.0 };
            sign * stretch(random)
        }),
    };
    let world: [[f64; 4]; 3] = std::array::from_fn(|i| {
        let [a, b, c] = turn[i];
        [a * scale[0], b * scale[1], c * scale[2], at[i]]
    });
    let eyes = [Eye::made_up(eye, random), Eye::made_up(was, random)];
    let mut bytes = || std::array::from_fn(|_| random.byte());
    let given = GivenVertex {
        world_from_own: Rows3(rounded(&world)),
        view: View {
            view_from_world: eyes[0].rows(),
            clip_from_view: eyes[0].projection(),
            was_view_from_world: eyes[1].rows(),
            was_clip_from_view: eyes[1].projection(),
        },
        position: own.map(|x| x as f32),
        unused: 0.0,
        normal: bytes(),
        tangent: bytes(),
        binormal: bytes(),
        uv: std::array::from_fn(|_| random.between(-8.0, 8.0) as f32),
        unused_too: [0.0; 2],
        colour: std::array::from_fn(|_| random.byte()),
    };
    Vertex { given, world, eyes }
}

struct NoTextures;

impl Textures for NoTextures {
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

/// What the shipped program gives the pixels.
struct Theirs {
    clip: [Number; 4],
    /// Row `i` has coordinate `i` in the view of the tangent, the binormal and the normal.
    axes: [[Number; 3]; 3],
    uv: [Number; 2],
    /// Without a colour the uv's x (`static_mesh_vertex_input.h`).
    weight: Option<Number>,
}

fn run(shipped: &VertexProgram, vertices: Vertices, vertex: &Vertex) -> Result<Theirs> {
    let program = shipped.program();
    let given = &vertex.given;
    let mut constants = Constants::of(program);
    let view = &vertex.eyes[0].view;
    // The game multiplies the two on the processor.
    let world_view: [[f64; 4]; 3] = std::array::from_fn(|i| {
        std::array::from_fn(|j| {
            let sum: f64 = (0..3).map(|k| view[i][k] * vertex.world[k][j]).sum();
            if j == 3 { sum + view[i][3] } else { sum }
        })
    });
    let mut put =
        |name: &str, rows: &[[f32; 4]]| set(&mut constants, program, name, rows.as_flattened());
    put("m_W", &given.world_from_own.0)?;
    put("m_V", &given.view.view_from_world.0)?;
    put("m_WV", &rounded(&world_view))?;
    put("m_P", given.view.clip_from_view.rows())?;
    let mut attributes = Attributes::<1>::of(program);
    let [x, y, z] = given.position;
    attributes.set("POSITION", 0, [[x, y, z, 1.0]])?;
    attributes.set("NORMAL", 0, [given.normal])?;
    attributes.set("TANGENT", 0, [given.tangent])?;
    attributes.set("BINORMAL", 0, [given.binormal])?;
    attributes.set("TEXCOORD", 0, [[given.uv[0], given.uv[1], 0.0, 0.0]])?;
    if vertices == Vertices::Coloured {
        attributes.set("COLOR", 0, [given.colour])?;
    }
    let result = shipped.run(&attributes, &constants, &mut NoTextures)?;
    let output = |name: &str, index| -> Result<[Number; 4]> {
        let [lanes] = result
            .output(name, index)
            .with_context(|| format!("no {name}{index}"))?;
        let mut numbers = [Number::exact(0.0); 4];
        for (number, lane) in numbers.iter_mut().zip(lanes) {
            *number = lane
                .with_context(|| format!("{name}{index} was not written"))?
                .number();
        }
        Ok(numbers)
    };
    let mut axes = [[Number::exact(0.0); 3]; 3];
    for (i, row) in axes.iter_mut().enumerate() {
        let [x, y, z, _] = output("TEXCOORD", i as u32)?;
        *row = [x, y, z];
    }
    let [u, v, ..] = output("TEXCOORD", 6)?;
    Ok(Theirs {
        clip: output("SV_Position", 0)?,
        axes,
        uv: [u, v],
        weight: match vertices {
            Vertices::Plain => None,
            Vertices::Coloured => Some(output("TEXCOORD", 8)?[0]),
        },
    })
}

fn compare_place(
    shipped: &VertexProgram,
    vertices: Vertices,
    vertex: &Vertex,
    ours: &[f32],
    place: &dyn Fn() -> String,
    tallies: &mut Tallies,
) -> Result<()> {
    let theirs = run(shipped, vertices, vertex)?;
    for (ours, shipped) in ours[16..18].iter().zip(theirs.uv) {
        tallies.of("uv").take(*ours, shipped, 0.0, place);
    }
    if let Some(weight) = theirs.weight {
        tallies
            .of("vertex alpha")
            .take(ours[15], weight, 0.0, place);
    }
    let w = theirs.clip[3].nominal();
    if w < 0.05 {
        // Before the near plane: no place in the picture.
        for (ours, shipped) in ours[..4].iter().zip(theirs.clip) {
            tallies
                .of("clip, behind near")
                .take(*ours, shipped, formula(shipped.nominal()), place);
        }
        return Ok(());
    }
    // 1/256 of a pixel, and 1e-6 in depth; as distances of clip's own numbers.
    let ahead = f64::from(w);
    let limits = [2.0 / PICTURE[0] / 256.0, 2.0 / PICTURE[1] / 256.0, 1e-6];
    for (i, limit) in limits.into_iter().enumerate() {
        let what = ["clip x", "clip y", "clip depth"][i];
        tallies
            .of(what)
            .take(ours[i], theirs.clip[i], limit * ahead, place);
    }
    // An error of w moves a place at the picture's edge by as much of its half.
    tallies
        .of("clip w")
        .take(ours[3], theirs.clip[3], limits[0] * ahead, place);
    Ok(())
}

/// Our axis `number` (tangent, binormal, normal), turned into the view.
fn axis_in_view(vertex: &Vertex, ours: &[f32], number: usize) -> [f64; 3] {
    let at = 4 + 4 * number;
    let world: [f64; 3] = std::array::from_fn(|i| f64::from(ours[at + i]));
    let axes = vertex.eyes[0].view.map(|[x, y, z, _]| [x, y, z]);
    turned(&axes, world)
}

fn compare_axes(
    shipped: &VertexProgram,
    vertices: Vertices,
    vertex: &Vertex,
    ours: &[f32],
    place: &dyn Fn() -> String,
    tallies: &mut Tallies,
) -> Result<()> {
    let theirs = run(shipped, vertices, vertex)?;
    for (number, what) in ["tangent", "binormal", "normal"].into_iter().enumerate() {
        for (i, ours) in axis_in_view(vertex, ours, number).into_iter().enumerate() {
            let shipped = theirs.axes[i][number];
            tallies
                .of(what)
                .take(ours as f32, shipped, formula(shipped.nominal()), place);
        }
    }
    Ok(())
}

/// The motion and the depth of the last picture against 64 bits. The map's coordinates have 32: at 300 m a place is
/// known to 0.03 mm, and the sums add some of these: less than 1/16 of a pixel from two metres on.
fn compare_last_picture(
    vertex: &Vertex,
    ours: &[f32],
    place: &dyn Fn() -> String,
    tallies: &mut Tallies,
) {
    let world = moved(&vertex.world, vertex.given.position.map(f64::from));
    let ((now, ahead), (was, was_ahead)) = (vertex.eyes[0].sees(world), vertex.eyes[1].sees(world));
    tallies
        .of("depth it had")
        .take(ours[7], Number::exact(was_ahead as f32), 2e-4, place);
    if ahead < 2.0 || was_ahead < 2.0 {
        return;
    }
    for i in 0..2 {
        let motion = Number::exact((was[i] - now[i]) as f32);
        // Far outside the picture a pixel is not one: the limit grows with the distance from its middle.
        let far = 1.0 + (now[i] - 0.5).abs() + (was[i] - 0.5).abs();
        tallies
            .of("motion")
            .take(ours[18 + i], motion, far / 16.0 / PICTURE[i], place);
    }
}

impl Angles {
    fn take(
        &mut self,
        shipped: &VertexProgram,
        vertices: Vertices,
        vertex: &Vertex,
        ours: &[f32],
    ) -> Result<()> {
        let own = vertex.given.normal;
        let own = [own[2], own[1], own[0]].map(|x| f64::from(x) * 2.0 - 1.0);
        let length = dot(own, own).sqrt();
        let ours = axis_in_view(vertex, ours, 2);
        let theirs = run(shipped, vertices, vertex)?.axes;
        let theirs = theirs.map(|row| f64::from(row[2].nominal()));
        self.to_shipped.push(degrees_between(ours, theirs) as f32);

        // What a normal is: square to two directions that lie in the surface, wherever these are moved to.
        let aside = if own[0].abs() < 0.6 * length {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 1.0, 0.0]
        };
        let first = cross(own, aside);
        let second = cross(own, first);
        let axes = vertex.world.map(|[x, y, z, _]| [x, y, z]);
        let (first, second) = (turned(&axes, first), turned(&axes, second));
        let mut truth = cross(first, second);
        // A mirror turns the cross product round, and not the surface.
        let determinant = dot(axes[0], cross(axes[1], axes[2]));
        if determinant < 0.0 {
            truth = truth.map(|x| -x);
        }
        let truth = turned(&vertex.eyes[0].view.map(|[x, y, z, _]| [x, y, z]), truth);
        self.to_true = self.to_true.max(degrees_between(ours, truth));
        Ok(())
    }
}
