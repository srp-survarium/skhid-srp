//! `mover-check`: the closed forms of `ao_bake::movers` against counted rays (docs/notes/baked-ao.md, 7).
//!
//! ```text
//! mover-check                                      a box, a capsule and a ball by a floor and a wall
//! mover-check --game <game folder> --model <part of a model's folder> ...     a model's boxes against its mesh
//! mover-check --poses <folder>                     posed people (scripts/mover-shapes/pose.py) against theirs
//! mover-check --walls                              a standing person's shade past a wall: where a real one gives none
//! ```
//!
//! Every line is over the points of a floor or a wall around the thing: the rays' share, then the formula's error.
//! A ray is closed by what it meets by the bake's own rule of distance (1 m in full, none from 2 m).

use std::collections::HashMap;
use std::path::PathBuf;

use ao_bake::bvh::{Bvh, Face, Holes, Sides, Skin};
use ao_bake::math::Vec3;
use ao_bake::movers::{Capsule, Turned, boxes, length, share, smoothstep, unit};
use ao_bake::scene::Resources;
use ao_grid::movers::{PERSON, PERSON_POWER};
use clap::Parser;

#[derive(Parser)]
struct Arguments {
    #[arg(long)]
    game: Option<PathBuf>,
    #[arg(long)]
    model: Vec<String>,
    #[arg(long)]
    poses: Option<PathBuf>,
    #[arg(long)]
    walls: bool,
}

const FULL: f32 = 1.0;
const REACH: f32 = 2.0;
const UP: Vec3 = Vec3::new(0.0, 1.0, 0.0);
const RAYS: usize = 2048;

fn near(distance: f32) -> f32 {
    1.0 - smoothstep(FULL, REACH, distance)
}

/// Directions around `normal`, as dense as their cosine.
fn directions(normal: Vec3) -> impl Iterator<Item = Vec3> {
    let side = if normal.y.abs() < 0.9 {
        UP
    } else {
        Vec3::new(1.0, 0.0, 0.0)
    };
    let tangent = unit(side.cross(normal));
    let other = normal.cross(tangent);
    (0..RAYS).map(move |at| {
        let u = (at as f32 + 0.5) / RAYS as f32;
        let (sine, cosine) = (at as f32 * 2.399_963).sin_cos();
        tangent * (u.sqrt() * cosine) + other * (u.sqrt() * sine) + normal * (1.0 - u).sqrt()
    })
}

/// The share the faces close and the closed directions' mean.
fn counted(faces: &Bvh, point: Vec3, normal: Vec3) -> (f32, Vec3) {
    let from = point + normal * 0.001;
    let (sum, mean) = directions(normal).fold((0.0, Vec3::default()), |(sum, mean), ray| {
        let closed = faces
            .nearest(from, ray, REACH)
            .map_or(0.0, |hit| near(hit.distance));
        (sum + closed, mean + ray * closed)
    });
    (sum / RAYS as f32, mean * (1.0 / RAYS as f32))
}

#[derive(Default)]
struct Errors {
    counted: f32,
    errors: Vec<f32>,
}

impl Errors {
    fn add(&mut self, counted: f32, formula: f32) {
        self.counted += counted;
        self.errors.push(formula - counted);
    }

    fn show(&mut self, name: &str) {
        let count = self.errors.len().max(1) as f32;
        let bias = self.errors.iter().sum::<f32>() / count;
        let mean = self.errors.iter().map(|e| e.abs()).sum::<f32>() / count;
        self.errors.sort_by(|a, b| a.abs().total_cmp(&b.abs()));
        let at = |part: usize| {
            self.errors
                .get(self.errors.len().saturating_sub(1) * part / 100)
                .copied()
                .unwrap_or(0.0)
        };
        println!(
            "{name:46} {:4} points, share {:.3}, bias {bias:+.4}, mean error {mean:.4}, 95 in 100 within {:.4}, worst {:+.3}",
            self.errors.len(),
            self.counted / count,
            at(95).abs(),
            at(100),
        );
    }
}

fn power(shares: impl Iterator<Item = f32>) -> f32 {
    shares
        .map(|s| s.powf(PERSON_POWER))
        .sum::<f32>()
        .powf(1.0 / PERSON_POWER)
        .min(1.0)
}

fn face(corners: [Vec3; 3]) -> Face {
    Face {
        corners,
        skin: Skin::Solid,
        sides: Sides::Front,
    }
}

fn box_faces(shape: &Turned) -> Vec<Face> {
    let mut faces = Vec::new();
    for axis in 0..3 {
        let (u, w) = ((axis + 1) % 3, (axis + 2) % 3);
        for side in [-1.0, 1.0] {
            let c = shape.centre + shape.axes[axis] * (side * shape.half[axis]);
            let (x, y) = (shape.axes[u] * shape.half[u], shape.axes[w] * shape.half[w]);
            faces.push(face([c - x - y, c + x - y, c + x + y]));
            faces.push(face([c - x - y, c + x + y, c - x + y]));
        }
    }
    faces
}

fn capsule_faces(shape: &Capsule) -> Vec<Face> {
    const RINGS: usize = 24;
    const SIDES: usize = 64;
    let along = shape.b - shape.a;
    let axis = unit(along);
    let tangent = unit(
        if axis.y.abs() < 0.9 {
            UP
        } else {
            Vec3::new(1.0, 0.0, 0.0)
        }
        .cross(axis),
    );
    let other = axis.cross(tangent);
    let turn = ((shape.a_radius - shape.b_radius) / length(along))
        .clamp(-1.0, 1.0)
        .acos();
    let pi = std::f32::consts::PI;
    let angle = |from: f32, till: f32, at: usize| from + (till - from) * at as f32 / RINGS as f32;
    let rings: Vec<(Vec3, f32)> = (0..=RINGS)
        .map(|at| (shape.a, shape.a_radius, angle(pi, turn, at)))
        .chain((0..=RINGS).map(|at| (shape.b, shape.b_radius, angle(turn, 0.0, at))))
        .map(|(centre, radius, angle)| {
            (centre + axis * (radius * angle.cos()), radius * angle.sin())
        })
        .collect();
    let at = |ring: usize, side: usize| {
        let (sine, cosine) = (2.0 * pi * side as f32 / SIDES as f32).sin_cos();
        let (centre, radius) = rings[ring];
        centre + tangent * (radius * cosine) + other * (radius * sine)
    };
    let mut faces = Vec::new();
    for ring in 0..rings.len() - 1 {
        for side in 0..SIDES {
            let (p, q, r, s) = (
                at(ring, side),
                at(ring, side + 1),
                at(ring + 1, side),
                at(ring + 1, side + 1),
            );
            faces.push(face([p, q, s]));
            faces.push(face([p, s, r]));
        }
    }
    faces
}

const AXES: [Vec3; 3] = [Vec3::new(1.0, 0.0, 0.0), UP, Vec3::new(0.0, 0.0, 1.0)];

fn shapes() {
    let floor = || {
        (0..24).flat_map(|i| {
            (0..12).map(move |j| Vec3::new(-2.3 + 0.2 * i as f32, 0.0, 0.013 + 0.2 * j as f32))
        })
    };
    let tilted = [Vec3::new(0.8, 0.6, 0.0), Vec3::new(-0.6, 0.8, 0.0), AXES[2]];
    let boxes = [
        (
            "a crate of 0.5 m on the floor",
            Turned {
                centre: UP * 0.2501,
                axes: AXES,
                half: [0.25; 3],
            },
        ),
        (
            "a tilted box over the floor",
            Turned {
                centre: UP * 0.45,
                axes: tilted,
                half: [0.3, 0.1, 0.2],
            },
        ),
        (
            "a flat box 0.8 x 0.05 x 0.2 on the floor",
            Turned {
                centre: UP * 0.0251,
                axes: AXES,
                half: [0.4, 0.025, 0.1],
            },
        ),
    ];
    for (name, shape) in boxes {
        let faces = Bvh::build(&box_faces(&shape), Holes::default());
        let mut errors = Errors::default();
        for point in floor().filter(|&point| shape.distance(point) > 1e-3) {
            errors.add(
                counted(&faces, point, UP).0,
                share(shape.directions(point), UP) * near(shape.distance(point)),
            );
        }
        errors.show(name);
    }
    let capsule = |a, a_radius, b, b_radius| Capsule {
        a,
        a_radius,
        b,
        b_radius,
    };
    let wall = || {
        (0..20).flat_map(|i| {
            (0..20).map(move |j| Vec3::new(0.0, 0.12 * i as f32, -1.0 + 0.12 * j as f32))
        })
    };
    let capsules = [
        (
            "a capsule lying on the floor",
            capsule(
                Vec3::new(-0.3, 0.1001, 0.0),
                0.1,
                Vec3::new(0.3, 0.0701, 0.0),
                0.07,
            ),
            UP,
        ),
        (
            "a capsule standing on the floor",
            capsule(UP * 0.1001, 0.1, Vec3::new(0.05, 1.5, 0.0), 0.15),
            UP,
        ),
        (
            "a capsule 2 cm off a wall",
            capsule(
                Vec3::new(0.14, 0.5, 0.0),
                0.12,
                Vec3::new(0.22, 1.5, 0.3),
                0.16,
            ),
            AXES[0],
        ),
        (
            "a capsule 20 cm off a wall",
            capsule(
                Vec3::new(0.32, 0.5, 0.0),
                0.12,
                Vec3::new(0.4, 1.5, 0.3),
                0.16,
            ),
            AXES[0],
        ),
        (
            "a capsule 60 cm off a wall",
            capsule(
                Vec3::new(0.72, 0.5, 0.0),
                0.12,
                Vec3::new(0.8, 1.5, 0.3),
                0.16,
            ),
            AXES[0],
        ),
    ];
    for (name, shape, normal) in capsules {
        let faces = Bvh::build(&capsule_faces(&shape), Holes::default());
        let points: Vec<Vec3> = if normal == UP {
            floor().collect()
        } else {
            wall().collect()
        };
        let mut errors = Errors::default();
        for point in points
            .into_iter()
            .filter(|&point| shape.distance(point) > 1e-3)
        {
            errors.add(
                counted(&faces, point, normal).0,
                share(shape.directions(point), normal) * near(shape.distance(point)),
            );
        }
        errors.show(name);
    }
}

/// A model on its flattest side and 30 cm up, its fitted boxes against its mesh.
fn model(
    resources: &mut Resources,
    folder: &str,
    surfaces: &[String],
) -> Result<(), Box<dyn std::error::Error>> {
    let Some(model) = resources.movable(folder, surfaces)? else {
        return Ok(());
    };
    if model.triangles.is_empty() {
        return Ok(());
    }
    let corners = || {
        model
            .triangles
            .iter()
            .flat_map(|(corners, _)| corners.iter().copied())
    };
    let first = model.triangles[0].0[0];
    let (low, high) = corners().fold((first, first), |(low, high), c| (low.min(c), high.max(c)));
    let side = (high - low).array();
    let down = if side[1] <= 0.5 * side[0].min(side[2]) || side[1] > 0.4 {
        1
    } else {
        (0..3)
            .min_by(|&a, &b| side[a].total_cmp(&side[b]))
            .unwrap_or(1)
    };
    let turn = |v: Vec3| {
        let v = v.array();
        Vec3::new(v[(down + 2) % 3], v[down], v[(down + 1) % 3])
    };
    let boxes: Vec<(Turned, f32)> = boxes(&model.triangles)
        .iter()
        .map(|shape| {
            let (centre, half) = (
                turn(Vec3::from_array(shape.centre)),
                turn(Vec3::from_array(shape.half)),
            );
            (
                Turned {
                    centre,
                    axes: AXES,
                    half: half.array(),
                },
                shape.solid,
            )
        })
        .collect();
    let faces: Vec<Face> = model
        .triangles
        .iter()
        .map(|(corners, _)| face(corners.map(turn)))
        .collect();
    let faces = Bvh::build(&faces, Holes::default());
    let (low, high) = (turn(low), turn(high));
    println!(
        "{folder}: {} boxes, {:.2} x {:.2} x {:.2} m",
        boxes.len(),
        high.x - low.x,
        high.y - low.y,
        high.z - low.z
    );
    for lift in [0.002, 0.3] {
        let mut errors = [(); 6].map(|()| Errors::default());
        for i in 0..30 {
            for j in 0..30 {
                let at = |low: f32, high: f32, i: usize| {
                    low - 0.25 + (high - low + 0.5) * (i as f32 + 0.5) / 30.0
                };
                let point = Vec3::new(at(low.x, high.x, i), low.y - lift, at(low.z, high.z, j));
                let under =
                    (low.x..high.x).contains(&point.x) && (low.z..high.z).contains(&point.z);
                let truth = counted(&faces, point, UP).0;
                let shares = || {
                    boxes.iter().map(|(shape, solid)| {
                        solid * share(shape.directions(point), UP) * near(shape.distance(point))
                    })
                };
                let rules = [
                    power(shares()),
                    shares().fold(0.0, f32::max),
                    1.0 - shares().map(|s| 1.0 - s).product::<f32>(),
                ];
                for (rule, formula) in rules.into_iter().enumerate() {
                    errors[usize::from(!under) * 3 + rule].add(truth, formula);
                }
            }
        }
        let names = [
            "under, power",
            "under, most",
            "under, product",
            "25 cm around, power",
            "25 cm around, most",
            "25 cm around, product",
        ];
        for (errors, name) in errors.iter_mut().zip(names) {
            errors.show(&format!("  {:.0} cm off, {name}", 100.0 * lift));
        }
    }
    Ok(())
}

struct Posed {
    faces: Vec<Face>,
    capsules: Vec<Capsule>,
    low: Vec3,
    high: Vec3,
}

/// `pose.py`'s file: u32 triangles, their corners; u32 bones, each a name of 32 bytes and four rows of three.
fn posed(bytes: &[u8]) -> Option<Posed> {
    let word = |at: usize| Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
    let float = |at: usize| word(at).map(f32::from_bits);
    let three = |at: usize| Some(Vec3::new(float(at)?, float(at + 4)?, float(at + 8)?));
    let count = word(0)? as usize;
    let faces: Vec<Face> = (0..count)
        .map(|t| {
            Some(face([
                three(4 + 36 * t)?,
                three(16 + 36 * t)?,
                three(28 + 36 * t)?,
            ]))
        })
        .collect::<Option<_>>()?;
    let bones = 8 + 36 * count;
    let moved = |bone: u8, point: [f32; 3]| {
        let row = |at: usize| three(bones + 80 * usize::from(bone) + 32 + 12 * at);
        Some(row(0)? * point[0] + row(1)? * point[1] + row(2)? * point[2] + row(3)?)
    };
    let capsules = PERSON
        .iter()
        .map(|c| {
            Some(Capsule {
                a: moved(c.bone, c.a)?,
                a_radius: c.a_radius,
                b: moved(c.bone, c.b)?,
                b_radius: c.b_radius,
            })
        })
        .collect::<Option<_>>()?;
    let first = faces.first()?.corners[0];
    let (low, high) = faces
        .iter()
        .flat_map(|face| face.corners)
        .fold((first, first), |(low, high), c| (low.min(c), high.max(c)));
    Some(Posed {
        faces,
        capsules,
        low,
        high,
    })
}

/// The person's share at a point, before the bake, and the mean direction it comes from.
fn person(capsules: &[Capsule], point: Vec3, normal: Vec3) -> (f32, Vec3) {
    let shares = capsules.iter().map(|capsule| {
        let weight = near(capsule.distance(point));
        let f = capsule.directions(point) * weight;
        (share(f * (1.0 / weight.max(1e-6)), normal) * weight, f)
    });
    let (mut sum, mut towards) = (Vec::new(), Vec3::default());
    for (part, f) in shares {
        sum.push(part);
        towards = towards + f;
    }
    (power(sum.into_iter()), unit(towards))
}

fn people(folder: &PathBuf) -> Result<(), Box<dyn std::error::Error>> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(folder)?
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.extension().is_some_and(|ending| ending == "pose"))
        .collect();
    files.sort();
    let mut all: HashMap<&str, Errors> = HashMap::new();
    for path in files {
        let name = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let body = posed(&std::fs::read(&path)?).ok_or_else(|| format!("{name}: cut short"))?;
        let faces = Bvh::build(&body.faces, Holes::default());
        let (middle, floor) = ((body.low + body.high) * 0.5, body.low.y);
        let outside = |point: Vec3| {
            body.capsules
                .iter()
                .all(|capsule| capsule.distance(point) > 0.0)
        };
        let mut show = |kind: &'static str, mut errors: Errors| {
            errors.show(&format!("{name}: {kind}"));
            let total = all.entry(kind).or_default();
            total.counted += errors.counted;
            total.errors.append(&mut errors.errors);
        };
        let mut errors = Errors::default();
        for i in 0..26 {
            for j in 0..26 {
                let point = Vec3::new(
                    middle.x - 2.47 + 0.2 * i as f32,
                    floor,
                    middle.z - 2.5 + 0.2 * j as f32,
                );
                if outside(point) {
                    errors.add(
                        counted(&faces, point, UP).0,
                        person(&body.capsules, point, UP).0,
                    );
                }
            }
        }
        show("the floor", errors);
        for (kind, off) in [("a wall 10 cm off", 0.1), ("a wall 80 cm off", 0.8)] {
            let mut errors = Errors::default();
            for i in 0..20 {
                for j in 0..16 {
                    let point = Vec3::new(
                        body.low.x - off,
                        floor + 0.13 * j as f32,
                        middle.z - 1.9 + 0.2 * i as f32,
                    );
                    errors.add(
                        counted(&faces, point, AXES[0]).0,
                        person(&body.capsules, point, AXES[0]).0,
                    );
                }
            }
            show(kind, errors);
        }
        let (mut own, mut nothing) = (Errors::default(), Errors::default());
        for face in body.faces.iter().step_by(23) {
            let [a, b, c] = face.corners;
            let across = (b - a).cross(c - a);
            if length(across) < 4e-5 {
                continue;
            }
            let normal = unit(across);
            let point = (a + b + c) * (1.0 / 3.0) + normal * 0.002;
            let truth = counted(&faces, point, normal).0;
            // Past this it is a layer under another, which no eye sees.
            if truth < 0.9 {
                own.add(truth, person(&body.capsules, point, normal).0);
                nothing.add(truth, 0.0);
            }
        }
        show("its own body", own);
        show("its own body, were it not shaded", nothing);
        // The floor on one side of a wall 4 cm thick that ends 1 m past the body, the body on either side of it.
        for (kind, x, high) in [
            (
                "the floor, its wall behind the body",
                body.high.x + 0.05,
                3.0f32,
            ),
            ("the floor, a wall between, 5 cm", body.low.x - 0.05, 3.0),
            ("the floor, a wall between, 40 cm", body.low.x - 0.4, 3.0),
            (
                "the floor, a 1 m wall between, 5 cm",
                body.low.x - 0.05,
                1.0,
            ),
        ] {
            let wall = Turned {
                centre: Vec3::new(x, floor + 0.5 * high, middle.z - 3.0),
                axes: AXES,
                half: [0.02, 0.5 * high, 4.0],
            };
            let baked = box_faces(&wall);
            let both: Vec<Face> = baked.iter().chain(&body.faces).copied().collect();
            let (baked, both) = (
                Bvh::build(&baked, Holes::default()),
                Bvh::build(&both, Holes::default()),
            );
            let mut errors = Errors::default();
            for i in 0..30 {
                for j in 0..30 {
                    let point = Vec3::new(
                        x - 0.05 - 0.09 * i as f32,
                        floor,
                        middle.z - 1.0 + 0.1 * j as f32,
                    );
                    if !outside(point) || wall.distance(point) < 0.01 {
                        continue;
                    }
                    let (closed, mean) = counted(&baked, point, UP);
                    let along = mean - UP * mean.dot(UP);
                    let (part, towards) = person(&body.capsules, point, UP);
                    // What the bake leaves open towards the body: a plane through its share and mean.
                    let open = (1.0 - closed - 4.0 * along.dot(towards)).clamp(0.0, 1.0);
                    errors.add(
                        counted(&both, point, UP).0 - closed,
                        (part * open).min(1.0 - closed),
                    );
                }
            }
            show(kind, errors);
        }
    }
    println!();
    let mut kinds: Vec<_> = all.into_iter().collect();
    kinds.sort_by_key(|(kind, _)| *kind);
    for (kind, mut errors) in kinds {
        errors.show(&format!("all: {kind}"));
    }
    Ok(())
}

/// The grids' read at a point as `baked_ao_resolve.ps` does it: the received share and the blocked directions' part along
/// the surface, from half-metre cells of the open share and metre cells of the open directions' mean.
fn of_grid(baked: &Bvh, corner: Vec3, point: Vec3, normal: Vec3) -> (f32, Vec3) {
    let rays = ao_bake::bake::directions(512);
    let cell = |centre: Vec3| {
        let (open, mean) = rays
            .iter()
            .fold((0.0, Vec3::default()), |(open, mean), &ray| {
                let left = 1.0
                    - baked
                        .nearest(centre, ray, REACH)
                        .map_or(0.0, |hit| near(hit.distance));
                (open + left, mean + ray * left)
            });
        (open / rays.len() as f32, mean * (1.0 / rays.len() as f32))
    };
    let read = |size: f32| {
        let at =
            (point + normal * (0.75 * size) - corner) * (1.0 / size) - Vec3::new(0.5, 0.5, 0.5);
        let low = Vec3::new(at.x.floor(), at.y.floor(), at.z.floor());
        let part = at - low;
        (0..8).fold((0.0, Vec3::default()), |(open, mean), corner_of| {
            let step = [0, 1, 2].map(|axis| (corner_of >> axis & 1) as f32);
            let weight = [part.x, part.y, part.z]
                .iter()
                .zip(step)
                .map(|(&part, step)| if step > 0.0 { part } else { 1.0 - part })
                .product::<f32>();
            let centre =
                corner + (low + Vec3::new(step[0] + 0.5, step[1] + 0.5, step[2] + 0.5)) * size;
            let (o, m) = cell(centre);
            (open + o * weight, mean + m * weight)
        })
    };
    let (open, mean) = (read(0.5).0, read(1.0).1);
    let along = mean.dot(normal);
    (
        (open + 2.0 * along).clamp(0.0, 1.0),
        (mean - normal * along) * -0.75,
    )
}

/// Who receives a person's shade in `baked_ao_resolve.ps`: a point takes it where the bake knows, on the surface's own
/// texels, what a wall closes; what reads the grids does not, but for a person, who takes its own body's.
#[derive(Clone, Copy, PartialEq)]
enum Receives {
    Texels,
    Grids,
}

/// A person beside a wall 4 cm thick in a room 3 m high, and what is still taken, as a share of all the light, on the
/// wall's other side, where a real one takes nothing.
fn walls() {
    let body: Vec<Capsule> = PERSON
        .iter()
        .map(|c| Capsule {
            a: Vec3::new(c.a[0], c.a[1], c.a[2]),
            a_radius: c.a_radius,
            b: Vec3::new(c.b[0], c.b[1], c.b[2]),
            b_radius: c.b_radius,
        })
        .collect();
    let beside = body
        .iter()
        .map(|c| (c.a.x + c.a_radius).max(c.b.x + c.b_radius))
        .fold(0.0, f32::max);
    for gap in [0.05f32, 0.4, 1.0] {
        let x = beside + gap;
        let slab = |centre, half| {
            box_faces(&Turned {
                centre,
                axes: AXES,
                half,
            })
        };
        let mut faces = slab(Vec3::new(x + 0.02, 1.5, 0.0), [0.02, 1.5, 6.0]);
        faces.extend(slab(Vec3::new(0.0, -0.1, 0.0), [6.0, 0.1, 6.0]));
        faces.extend(slab(Vec3::new(0.0, 3.1, 0.0), [6.0, 0.1, 6.0]));
        let baked = Bvh::build(&faces, Holes::default());
        println!("a wall {:.0} cm from the body:", 100.0 * gap);
        let x = x + 0.04;
        let taken = |point: Vec3, normal: Vec3, received: f32, along: Vec3| {
            let (part, towards) = person(&body, point, normal);
            (part * (received - 4.0 * along.dot(towards)).clamp(0.0, 1.0)).min(received)
        };
        let show = |name: &str, receives: Receives, mut values: Vec<(f32, Vec3)>| {
            if receives == Receives::Grids {
                let most = values.iter().map(|value| value.0).fold(0.0, f32::max);
                println!("  {name:58} takes none (the formula alone would take {most:.4} at most)");
                return;
            }
            values.sort_by(|a, b| b.0.total_cmp(&a.0));
            let at = |part: usize| {
                values
                    .get(values.len() * part / 100)
                    .map_or(0.0, |value| value.0)
            };
            let (most, place) = values.first().copied().unwrap_or_default();
            let mean = values.iter().map(|value| value.0).sum::<f32>() / values.len().max(1) as f32;
            println!(
                "  {name:58} mean {mean:.4}, 1 in 20 past {:.4}, most {most:.4} at {:.2} m from the wall, {:.1} m up",
                at(5),
                place.x - x,
                place.y
            );
        };
        let spread = |from: f32, till: f32, count: usize| {
            (0..count).map(move |i| from + (till - from) * (i as f32 + 0.5) / count as f32)
        };
        for (name, normal, ys) in [
            ("the map's floor", UP, vec![0.0]),
            ("the map's ceiling", UP * -1.0, vec![3.0]),
            (
                "the map, facing along the wall",
                AXES[2],
                spread(0.0, 3.0, 12).collect(),
            ),
            (
                "the map, facing the wall",
                AXES[0] * -1.0,
                spread(0.0, 3.0, 12).collect(),
            ),
            (
                "the wall's own other face",
                AXES[0],
                spread(0.0, 3.0, 12).collect(),
            ),
        ] {
            let mut values = Vec::new();
            for &y in &ys {
                for dx in spread(0.0, 1.5, 15) {
                    for z in spread(-1.5, 1.5, if ys.len() > 1 { 7 } else { 20 }) {
                        let point = Vec3::new(
                            if name.starts_with("the wall") {
                                x
                            } else {
                                x + dx
                            },
                            y,
                            z,
                        );
                        let (closed, mean) = counted(&baked, point, normal);
                        values.push((
                            taken(
                                point,
                                normal,
                                1.0 - closed,
                                mean - normal * mean.dot(normal),
                            ),
                            point,
                        ));
                    }
                }
            }
            show(name, Receives::Texels, values);
        }
        for (side, normal) in [
            ("facing the wall", AXES[0] * -1.0),
            ("facing away from it", AXES[0]),
            ("facing along it", AXES[2]),
            ("facing up", UP),
        ] {
            let mut values = Vec::new();
            // The grid's lines lie anywhere against the wall.
            for phase in [0.0, 0.25, 0.5, 0.75] {
                for y in spread(0.0, 1.8, 5) {
                    for dx in spread(0.05, 1.25, 6) {
                        for z in [-0.6, 0.0, 0.3] {
                            let point = Vec3::new(x + dx, y, z);
                            let (received, along) =
                                of_grid(&baked, Vec3::new(phase - 8.0, -2.0, -8.0), point, normal);
                            values.push((taken(point, normal, received, along), point));
                        }
                    }
                }
            }
            for who in [
                "another person",
                "an item or prop",
                "grass or a particle",
                "a pane",
                "the map without texels",
            ] {
                show(&format!("{who}, {side}"), Receives::Grids, values.clone());
            }
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments = Arguments::parse();
    if arguments.walls {
        walls();
        return Ok(());
    }
    if let Some(folder) = &arguments.poses {
        return people(folder);
    }
    let Some(game) = &arguments.game else {
        shapes();
        return Ok(());
    };
    let mut resources = Resources::of_game(game)?;
    let surfaces = resources.surfaces();
    for folder in resources.models() {
        if arguments.model.contains(&folder) {
            model(
                &mut resources,
                &folder,
                surfaces.get(&folder).map(Vec::as_slice).unwrap_or_default(),
            )?;
        }
    }
    Ok(())
}
