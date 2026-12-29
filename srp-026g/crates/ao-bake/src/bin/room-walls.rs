//! Finds the walls of a room that its environment probe's box misses: they get the light of the probe under it, mostly
//! the outdoor one's (docs/notes/room-light.md).
//!
//! From the middle of each box probe rays go straight to its six faces, one every [`CELL`] m. What one meets first is a
//! surface of that room. Where it lies in the box's soft edge or behind it, its light is compared with the light it
//! would have if the box reached over it, all other probes as they are.

use std::collections::{BTreeMap, HashMap};
use std::error::Error;
use std::path::PathBuf;

use ao_bake::bvh::{Bvh, Crossing, Ray};
use ao_bake::lights::{Lights, Part, Rgb, Surface};
use ao_bake::math::Vec3;
use ao_bake::probes::{Probe, Volume};
use ao_bake::scene::{Resources, Scene};
use ao_bake::threads::parallel;
use clap::Parser;

#[derive(Parser)]
struct Arguments {
    /// The game folder: `resources.db` and its patches.
    #[arg(long)]
    game: PathBuf,
    /// The folder of the levels' surface data (`surface-maker`'s).
    #[arg(long)]
    surfaces: PathBuf,
    /// `<level>/<weather>_<mode>`; none: every project, one of those with the same models and probes.
    #[arg(long)]
    project: Vec<String>,
    #[arg(long, default_value_t = 2)]
    threads: usize,
    /// Prints every face of every room, not only those with a fault.
    #[arg(long)]
    all: bool,
}

/// The width of a ray's cell, metres.
const CELL: f32 = 0.2;
/// How far behind a box a wall is still taken for the room's: a door or a window leads further.
const BEYOND: f32 = 2.0;
/// A light is wrong when it is this many times the room's, or the room's this many times it.
const WRONG: f32 = 1.25;
/// Of a point's open sky, from which on it is no room.
const OPEN: f32 = 0.2;
/// The least area of a face's fault that is told, square metres.
const LEAST: f32 = 1.0;

fn luminance(light: Rgb) -> f32 {
    light[0].mul_add(0.2126, light[1].mul_add(0.7152, light[2] * 0.0722))
}

fn length(v: Vec3) -> f32 {
    v.dot(v).sqrt()
}

/// What stands before a face of a box: the surface a ray from its middle meets.
struct Met {
    /// How far it lies behind the box's outer face; below 0 in the box.
    behind: f32,
    /// To the back of what it stands for: where the wall is seen from the other side.
    thick: Option<f32>,
    now: Rgb,
    room: Rgb,
    /// The probe that gives most of its light.
    by: Option<usize>,
    /// The part of its half sphere that is open sky.
    sky: f32,
    /// The part of the room's own probe in its light.
    share: f32,
}

impl Met {
    fn ratio(&self) -> f32 {
        luminance(self.now) / luminance(self.room).max(1e-6)
    }

    fn wrong(&self) -> bool {
        self.sky < OPEN && !(1.0 / WRONG..WRONG).contains(&self.ratio())
    }
}

/// Directions over the half sphere about `normal`, by the cosine.
fn half_sphere(normal: Vec3, count: usize) -> impl Iterator<Item = Vec3> {
    let side = if normal.y.abs() < 0.9 {
        Vec3::new(0.0, 1.0, 0.0)
    } else {
        Vec3::new(1.0, 0.0, 0.0)
    };
    let u = side.cross(normal);
    let u = u * (1.0 / length(u));
    let v = normal.cross(u);
    (0..count).map(move |i| {
        let square = (i as f32 + 0.5) / count as f32;
        let (sine, cosine) = (i as f32 * 2.399_963).sin_cos();
        let out = square.sqrt();
        u * (out * cosine) + v * (out * sine) + normal * (1.0 - square).sqrt()
    })
}

struct Room<'a> {
    bvh: &'a Bvh,
    lights: &'a Lights,
    /// The same with this room's box over everything.
    over: Lights,
    index: usize,
    place: Vec3,
    /// Unit.
    axes: [Vec3; 3],
    half: [f32; 3],
    side: f32,
}

impl<'a> Room<'a> {
    fn new(bvh: &'a Bvh, lights: &'a Lights, index: usize) -> Option<Self> {
        let probe: &Probe = &lights.probes[index];
        let Volume::Box {
            axes, half, side, ..
        } = probe.volume
        else {
            return None;
        };
        let mut over = lights.clone();
        // A ball that is whole up to half its radius: its fade begins at `radius - side`.
        over.probes[index].volume = Volume::Sphere {
            radius: 1e5,
            side: 5e4,
        };
        Some(Self {
            bvh,
            lights,
            over,
            index,
            place: probe.place,
            axes: axes.map(|axis| axis * (1.0 / length(axis))),
            half: half.array(),
            side,
        })
    }

    /// The surfaces before the face at `sign` along `axis`.
    fn face(&self, axis: usize, sign: f32, crossed: &mut Vec<Crossing>) -> Vec<Met> {
        let [u, v] = [(axis + 1) % 3, (axis + 2) % 3];
        let way = self.axes[axis] * sign;
        // Its corners belong to the faces beside it.
        let [wide, high] = [u, v].map(|at| (self.half[at] - self.side).max(0.0));
        let [columns, rows] = [wide, high].map(|half| (2.0 * half / CELL) as usize);
        let mut met = Vec::new();
        for cell in 0..columns * rows {
            let along = |count: usize, at: usize| (at as f32 + 0.5 - count as f32 / 2.0) * CELL;
            let from = self.place
                + self.axes[u] * along(columns, cell % columns)
                + self.axes[v] * along(rows, cell / columns);
            self.bvh
                .crossings(from, way, self.half[axis] + BEYOND + 1.5, Ray::Eye, crossed);
            // From inside of something no room is seen.
            let Some(first) = crossed.first().filter(|first| first.drawn_to(from)) else {
                continue;
            };
            let behind = first.distance - self.half[axis];
            if behind > BEYOND || first.distance <= self.half[axis] - self.side {
                continue;
            }
            let normal = first.normal * (1.0 / length(first.normal));
            let normal = if normal.dot(way) > 0.0 {
                normal * -1.0
            } else {
                normal
            };
            // A frame's or a pipe's side.
            if normal.dot(way) > -0.7 {
                continue;
            }
            let surface = Surface {
                point: from + way * first.distance,
                normal,
                f0: 0.04,
            };
            let ambient = self.lights.ambient(&surface);
            let mut most: Option<(usize, f32)> = None;
            let mut share = 0.0;
            for part in &ambient.parts {
                if let Part::Probe(index) = part.part {
                    if index == self.index {
                        share = part.share;
                    }
                    if most.is_none_or(|(_, most)| part.share > most) {
                        most = Some((index, part.share));
                    }
                }
            }
            let open = surface.point + normal * 0.02;
            let ways = 64;
            let sky = half_sphere(normal, ways)
                .filter(|&way| !self.bvh.any(open, way, 500.0, Ray::Eye))
                .count();
            met.push(Met {
                behind,
                thick: crossed
                    .iter()
                    .find(|other| {
                        other.distance > first.distance + 0.005 && other.normal.dot(way) > 0.0
                    })
                    .map(|back| back.distance - first.distance),
                now: ambient.light,
                room: self.over.ambient(&surface).light,
                by: most.map(|(index, _)| index),
                sky: sky as f32 / ways as f32,
                share,
            });
        }
        met
    }
}

fn mean(values: impl Iterator<Item = Rgb>) -> Rgb {
    let (mut sum, mut count) = ([0.0; 3], 0.0f32);
    for value in values {
        sum = std::array::from_fn(|i| sum[i] + value[i]);
        count += 1.0;
    }
    sum.map(|sum| sum / count.max(1.0))
}

/// The value at `part` of a list, 0 to 1.
fn at(values: &mut [f32], part: f32) -> f32 {
    values.sort_by(f32::total_cmp);
    values[((values.len() - 1) as f32 * part).round() as usize]
}

/// What makes the found faces: the probes, by all but their names.
fn key(lights: &Lights) -> String {
    let probes = lights.probes.iter();
    probes
        .map(|probe| {
            let light = probe.light(&Surface {
                point: probe.place,
                normal: Vec3::new(0.0, 1.0, 0.0),
                f0: 0.0,
            });
            format!(
                "{:?}{}{:?}{light:?}",
                probe.place, probe.radius, probe.volume
            )
        })
        .collect()
}

fn main() -> Result<(), Box<dyn Error>> {
    let arguments = Arguments::parse();
    let mut resources = Resources::of_game(&arguments.game)?.with_surfaces(&arguments.surfaces);
    let named = !arguments.project.is_empty();
    let projects = if named {
        arguments.project.clone()
    } else {
        resources.projects()
    };
    println!(
        "project\troom\tface\twrong m2\tof m2\ttimes\tnow r g b\troom r g b\tby\tof its light by the room's\tbehind the box 5 % 50 % 95 %\tthick 5 % 50 %\tbox half lengths\tedge"
    );
    let mut done: HashMap<(String, String), String> = HashMap::new();
    for project in projects {
        let lights = match Lights::load(&mut resources, &project) {
            Ok(lights) => lights,
            Err(error) => {
                eprintln!("{project}: {error}");
                continue;
            }
        };
        let level = project.split('/').next().unwrap_or_default().to_owned();
        if let Some(first) = done.get(&(level.clone(), key(&lights))) {
            if !named {
                println!("# {project}: the probes of {first}");
                continue;
            }
        } else {
            done.insert((level, key(&lights)), project.clone());
        }
        let scene = match Scene::load(&mut resources, &project) {
            Ok(scene) => scene,
            Err(error) => {
                eprintln!("{project}: {error}");
                continue;
            }
        };
        let bvh = Bvh::build(&scene.faces, scene.holes);
        drop(scene.faces);
        let rooms: Vec<_> = (0..lights.probes.len())
            .filter_map(|index| Room::new(&bvh, &lights, index))
            .collect();
        let faces = parallel(arguments.threads, rooms.len() * 6, |job| {
            rooms[job / 6].face(job % 6 / 2, [-1.0, 1.0][job % 2], &mut Vec::new())
        });
        for (job, met) in faces.iter().enumerate() {
            let room = &rooms[job / 6];
            let wrong: Vec<_> = met.iter().filter(|met| met.wrong()).collect();
            let area = |count: usize| count as f32 * CELL * CELL;
            if area(wrong.len()) < LEAST && !(arguments.all && !met.is_empty()) {
                continue;
            }
            let told: Vec<_> = if area(wrong.len()) < LEAST {
                met.iter().collect()
            } else {
                wrong.clone()
            };
            let mut by: BTreeMap<Option<usize>, usize> = BTreeMap::new();
            for met in &told {
                *by.entry(met.by).or_default() += 1;
            }
            let by = by.into_iter().max_by_key(|(_, count)| *count);
            let by = by.and_then(|(by, _)| by).map_or("nothing", |index| {
                let name = &lights.probes[index].name;
                name.rsplit('/').next().unwrap_or(name)
            });
            let (now, own) = (
                mean(told.iter().map(|met| met.now)),
                mean(told.iter().map(|met| met.room)),
            );
            let mut behind: Vec<_> = told.iter().map(|met| met.behind).collect();
            let mut thick: Vec<_> = told.iter().filter_map(|met| met.thick).collect();
            let thick = if thick.is_empty() {
                "-".to_owned()
            } else {
                format!("{:.2} {:.2}", at(&mut thick, 0.05), at(&mut thick, 0.5))
            };
            let rgb = |light: Rgb| format!("{:.4} {:.4} {:.4}", light[0], light[1], light[2]);
            let name = &lights.probes[room.index].name;
            println!(
                "{project}\t{}\t{}{}\t{:.1}\t{:.1}\t{:.2}\t{}\t{}\t{by}\t{:.2}\t{:.2} {:.2} {:.2}\t{thick}\t{:.2} {:.2} {:.2}\t{}",
                name.rsplit('/').next().unwrap_or(name),
                ["-", "+"][job % 2],
                ["x", "y", "z"][job % 6 / 2],
                area(wrong.len()),
                area(met.len()),
                luminance(now) / luminance(own).max(1e-6),
                rgb(now),
                rgb(own),
                told.iter().map(|met| met.share).sum::<f32>() / told.len() as f32,
                at(&mut behind, 0.05),
                at(&mut behind, 0.5),
                at(&mut behind, 0.95),
                room.half[0],
                room.half[1],
                room.half[2],
                room.side,
            );
        }
    }
    Ok(())
}
