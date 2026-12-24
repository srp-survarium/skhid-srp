//! Moves the boxes of a map's environment probes to the walls of their rooms (docs/notes/room-light.md).
//!
//! A probe's box is a room's light. Where it ends before a wall, the wall has the light of the probe below, mostly the
//! outdoor one's; where it reaches through a wall, the next room has this one's. So first each surface about a box gets
//! its room: the box whose inside sees it, and no other does. Such a surface should have that probe's light alone, and
//! every other one what it has now. Then each of a box's six sides and the width of its edge go where the least is wrong.

use std::error::Error;
use std::path::PathBuf;

use ao_bake::bvh::{Bvh, Sides};
use ao_bake::lights::{Lights, Part, Rgb, Surface};
use ao_bake::math::Vec3;
use ao_bake::probes::Volume;
use ao_bake::scene::{Resources, Scene};
use ao_bake::threads::parallel;
use clap::Parser;

#[derive(Parser)]
struct Arguments {
    /// The game folder: `resources.db` and its patches.
    #[arg(long)]
    game: PathBuf,
    /// `<level>/<weather>_<mode>`
    #[arg(long, required = true)]
    project: Vec<String>,
    #[arg(long, default_value_t = 2)]
    threads: usize,
    /// Moves the boxes; without it only the faults are told.
    #[arg(long)]
    fit: bool,
    /// Writes the surfaces about each box into this folder: `<room's place in the list>.tsv`.
    #[arg(long)]
    pieces: Option<PathBuf>,
}

/// The least width of a ray's cell, metres; a large box has wider ones.
const CELL: f32 = 0.2;
/// How far a side may go out and in, metres.
const OUT: f32 = 1.2;
const IN: f32 = 1.0;
/// A light is wrong when it is this many times its room's, or its room's this many times it.
const WRONG: f32 = 1.25;
/// Of a point's half sphere, from which on open sky makes it no room's.
const OPEN: f32 = 0.2;
/// The places in a box from which its room is looked at.
const SEEDS: usize = 64;
/// The part of a box's places that must see a surface of its room, and how many times the next box's part that is.
const SEES: f32 = 0.04;
const CLEARLY: f32 = 3.0;
/// The narrowest an edge is made: in an open door it is a step on the floor.
const NARROW: f32 = 0.2;
/// What a side's move must mend to be made, square metres times the logarithm of the light's error.
const WORTH: f32 = 1.0;

fn luminance(light: Rgb) -> f32 {
    light[0].mul_add(0.2126, light[1].mul_add(0.7152, light[2] * 0.0722))
}

fn unit(v: Vec3) -> Vec3 {
    v * (1.0 / v.dot(v).sqrt())
}

/// The game's, as the probes' edges go by it.
fn smoothstep(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * 2.0f32.mul_add(-t, 3.0)
}

/// Directions over the half sphere about `normal`, by the cosine.
fn half_sphere(normal: Vec3, count: usize) -> impl Iterator<Item = Vec3> {
    let side = if normal.y.abs() < 0.9 {
        Vec3::new(0.0, 1.0, 0.0)
    } else {
        Vec3::new(1.0, 0.0, 0.0)
    };
    let u = unit(side.cross(normal));
    let v = normal.cross(u);
    (0..count).map(move |i| {
        let square = (i as f32 + 0.5) / count as f32;
        let (sine, cosine) = (i as f32 * 2.399_963).sin_cos();
        let out = square.sqrt();
        u * (out * cosine) + v * (out * sine) + normal * (1.0 - square).sqrt()
    })
}

/// The radical inverse of `index`.
fn halton(mut index: usize, base: usize) -> f32 {
    let (mut part, mut sum) = (1.0, 0.0);
    while index > 0 {
        part /= base as f32;
        sum += part * (index % base) as f32;
        index /= base;
    }
    sum
}

/// A box by its sides: how far each lies from `place`, and the width of the edge inside them.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Sided {
    /// Against and along each axis.
    sides: [[f32; 2]; 3],
    edge: f32,
}

impl Sided {
    /// `Volume::alpha` of the box these sides make.
    fn alpha(&self, local: [f32; 3]) -> f32 {
        (0..3)
            .map(|axis| {
                let [low, high] = self.sides[axis];
                let half = (low + high) / 2.0;
                let away = (local[axis] - (high - low) / 2.0).abs();
                1.0 - smoothstep((half - self.edge).abs(), half, away)
            })
            .product()
    }
}

struct Room {
    index: usize,
    place: Vec3,
    /// Unit.
    axes: [Vec3; 3],
    was: Sided,
    seeds: Vec<Vec3>,
}

impl Room {
    fn local(&self, point: Vec3) -> [f32; 3] {
        self.axes.map(|axis| (point - self.place).dot(axis))
    }

    /// How far a point lies outside its sides, or below 0 inside of them.
    fn outside(&self, point: Vec3) -> f32 {
        let local = self.local(point);
        (0..3)
            .map(|axis| local[axis].abs() - self.was.sides[axis][0])
            .fold(f32::NEG_INFINITY, f32::max)
    }

    fn new(bvh: &Bvh, lights: &Lights, index: usize) -> Option<Self> {
        let probe = &lights.probes[index];
        let Volume::Box {
            axes, half, side, ..
        } = probe.volume
        else {
            return None;
        };
        let half = half.array();
        let mut room = Self {
            index,
            place: probe.place,
            axes: axes.map(unit),
            was: Sided {
                sides: half.map(|half| [half, half]),
                edge: side,
            },
            seeds: Vec::new(),
        };
        // Not in the edge, nor so near it that a next room's strip in the box is taken for the room.
        let inner = half.map(|half| {
            let inner = (half - side).abs();
            inner - (inner * 0.3).min(1.0)
        });
        let up = Vec3::new(0.0, 1.0, 0.0);
        let mut crossed = Vec::new();
        for i in 1..1500 {
            if room.seeds.len() == SEEDS {
                break;
            }
            let mut seed = room.place;
            for (axis, base) in [2, 3, 5].into_iter().enumerate() {
                seed = seed
                    + room.axes[axis] * (halton(i, base).mul_add(2.0, -1.0) * inner[axis]);
            }
            let buried = half_sphere(up, 8)
                .chain(half_sphere(up * -1.0, 8))
                .filter(|&way| {
                    bvh.crossings(seed, way, 60.0, &mut crossed);
                    crossed.first().is_some_and(|first| !first.drawn_to(seed))
                })
                .count();
            if buried > 2 || sky(bvh, seed, up) >= OPEN {
                continue;
            }
            let own = lights.ambient(&Surface {
                point: seed,
                normal: up,
                f0: 0.04,
            });
            if own
                .parts
                .iter()
                .any(|part| part.part == Part::Probe(index) && part.share > 0.5)
            {
                room.seeds.push(seed);
            }
        }
        (room.seeds.len() >= SEEDS / 8).then_some(room)
    }
}

/// The part of the half sphere over a point that is open sky.
fn sky(bvh: &Bvh, point: Vec3, normal: Vec3) -> f32 {
    let ways = 32;
    let open = half_sphere(normal, ways)
        .filter(|&way| !bvh.any(point, way, 500.0))
        .count();
    open as f32 / ways as f32
}

/// The two boxes whose insides see most of a point, and the parts of their places that do.
fn seen(bvh: &Bvh, rooms: &[Room], point: Vec3) -> Vec<(usize, f32)> {
    let mut sees: Vec<_> = rooms
        .iter()
        .enumerate()
        .filter(|(_, room)| room.outside(point) < 2.0)
        .map(|(at, room)| {
            let seen = room
                .seeds
                .iter()
                .filter(|&&seed| {
                    let away = seed - point;
                    let far = away.dot(away).sqrt();
                    !bvh.any(point, away * (1.0 / far), far)
                })
                .count();
            (at, seen as f32 / room.seeds.len() as f32)
        })
        .collect();
    sees.sort_by(|(_, a), (_, b)| b.total_cmp(a));
    sees.truncate(2);
    sees
}

/// The room of a surface: the box whose inside sees it, and no other.
fn owner(seen: &[(usize, f32)]) -> Option<usize> {
    let next = seen.get(1).map_or(0.0, |&(_, part)| part);
    seen.first()
        .filter(|&&(_, part)| part >= SEES && part >= CLEARLY * next)
        .map(|&(at, _)| at)
}

/// A piece of a surface about a box.
struct Piece {
    local: [f32; 3],
    surface: Surface,
    area: f32,
    /// Its room, by its place in the list of rooms.
    owner: Option<usize>,
    seen: Vec<(usize, f32)>,
    sky: f32,
    /// Its luminance as it should be.
    ideal: f32,
}

/// The surfaces that a move of a box's sides can reach.
fn pieces(bvh: &Bvh, lights: &Lights, rooms: &[Room], alone: &[Lights], at: usize) -> Vec<Piece> {
    let room = &rooms[at];
    let half = room.was.sides.map(|[half, _]| half);
    let shell = 8.0 * (half[0] * half[1] + half[1] * half[2] + half[2] * half[0]);
    let cell = (shell / 10_000.0).sqrt().clamp(CELL, 0.5);
    let reach = half.map(|half| half + OUT);
    let mut pieces = Vec::new();
    let mut crossed = Vec::new();
    for axis in 0..3 {
        let [u, v] = [(axis + 1) % 3, (axis + 2) % 3];
        let [columns, rows] = [u, v].map(|at| (2.0 * reach[at] / cell) as usize);
        for place in 0..columns * rows {
            let along = |count: usize, at: usize| (at as f32 + 0.5 - count as f32 / 2.0) * cell;
            let from = room.place
                + room.axes[u] * along(columns, place % columns)
                + room.axes[v] * along(rows, place / columns)
                - room.axes[axis] * reach[axis];
            bvh.crossings(from, room.axes[axis], 2.0 * reach[axis], &mut crossed);
            for crossing in &crossed {
                let point = from + room.axes[axis] * crossing.distance;
                let local = room.local(point);
                if (0..3).all(|axis| local[axis].abs() < half[axis] - room.was.edge - IN) {
                    continue;
                }
                let normal = unit(crossing.normal);
                let leans = room.axes.map(|axis| normal.dot(axis).abs());
                if leans[axis] < leans[u] || leans[axis] < leans[v] {
                    continue;
                }
                let both: &[f32] = match crossing.sides {
                    Sides::Both => &[1.0, -1.0],
                    _ => &[1.0],
                };
                for &way in both {
                    let normal = normal * way;
                    let surface = Surface {
                        point,
                        normal,
                        f0: 0.04,
                    };
                    let now = luminance(lights.ambient(&surface).light);
                    let open = point + normal * 0.03;
                    let sky = sky(bvh, open, normal);
                    let seen = seen(bvh, rooms, open);
                    let owner = owner(&seen).filter(|_| sky < OPEN);
                    let ideal =
                        owner.map_or(now, |owner| luminance(alone[owner].ambient(&surface).light));
                    pieces.push(Piece {
                        local,
                        surface,
                        area: cell * cell / leans[axis],
                        owner,
                        seen,
                        sky,
                        ideal,
                    });
                }
            }
        }
    }
    pieces
}

fn error(light: f32, ideal: f32) -> f32 {
    let (light, ideal) = (light.max(1e-4), ideal.max(1e-4));
    (light / ideal).ln().abs().min(4.0f32.ln())
}

/// A piece's light without and with a box over it: between them it goes by the box's share.
struct Between {
    local: [f32; 3],
    without: f32,
    with: f32,
    ideal: f32,
    area: f32,
}

fn between(lights: &Lights, index: usize, pieces: &[Piece]) -> Vec<Between> {
    let whole = |radius| {
        let mut lights = lights.clone();
        lights.probes[index].volume = Volume::Sphere {
            radius,
            side: radius / 2.0,
        };
        lights
    };
    let (without, with) = (whole(1e-3), whole(1e5));
    pieces
        .iter()
        .map(|piece| Between {
            local: piece.local,
            without: luminance(without.ambient(&piece.surface).light),
            with: luminance(with.ambient(&piece.surface).light),
            ideal: piece.ideal,
            area: piece.area,
        })
        .collect()
}

fn cost(sided: &Sided, pieces: &[Between]) -> f32 {
    pieces
        .iter()
        .map(|piece| {
            let light = (piece.with - piece.without)
                .mul_add(sided.alpha(piece.local), piece.without);
            f64::from(piece.area * error(light, piece.ideal))
        })
        .sum::<f64>() as f32
}

/// The box with the least wrong; a side whose move mends little stays.
fn fitted(was: Sided, pieces: &[Between]) -> Sided {
    let mut best = (cost(&was, pieces), was);
    let mut widths: Vec<_> = (0..)
        .map(|i| 0.05f32.mul_add(i as f32, NARROW))
        .take_while(|&width| width < was.edge)
        .collect();
    widths.push(was.edge);
    for &edge in &widths {
        // Each width from the authors' box, by its outer sides.
        let mut own = Sided { edge, ..was };
        let mut least = cost(&own, pieces);
        for _ in 0..4 {
            let before = least;
            for side in 0..6 {
                for step in [0.05f32, 0.01] {
                    let middle = own.sides[side / 2][side % 2];
                    let count = if step > 0.02 { 40 } else { 5 };
                    for i in -count..=count {
                        let to = step.mul_add(i as f32, middle);
                        let old = was.sides[side / 2][side % 2];
                        if !(old - IN..=old + OUT).contains(&to) || to <= edge {
                            continue;
                        }
                        let mut other = own;
                        other.sides[side / 2][side % 2] = to;
                        let cost = cost(&other, pieces);
                        if cost < least - 1e-3 {
                            (least, own) = (cost, other);
                        }
                    }
                }
            }
            if least > before - 0.05 {
                break;
            }
        }
        // Back to where it was, by its outer or its inner plane, what mends little.
        for side in 0..6 {
            let old = was.sides[side / 2][side % 2];
            for to in [old, old - was.edge + edge] {
                let mut other = own;
                other.sides[side / 2][side % 2] = to;
                let cost = cost(&other, pieces);
                if cost < least + WORTH {
                    (least, own) = (cost, other);
                    break;
                }
            }
        }
        // The authors' width unless a narrower one mends more.
        let margin = if edge == was.edge { WORTH } else { 0.0 };
        if least < best.0 + margin {
            best = (least, own);
        }
    }
    best.1
}

/// Square metres.
#[derive(Default)]
struct Told {
    owned: f32,
    wrong: f32,
    /// The wrong ones' light, now and as it should be.
    now: f64,
    ideal: f64,
    /// Of others than the box's room: with a light further from theirs than before, by more than a tenth.
    worse: f32,
}

fn told(lights: &Lights, was: &Lights, at: usize, pieces: &[Piece]) -> Told {
    let mut told = Told::default();
    for piece in pieces {
        let now = luminance(lights.ambient(&piece.surface).light);
        let before = luminance(was.ambient(&piece.surface).light);
        if error(now, piece.ideal) > error(before, piece.ideal) + 0.1 {
            told.worse += piece.area;
        }
        if piece.owner == Some(at) {
            told.owned += piece.area;
            if error(now, piece.ideal) > WRONG.ln() {
                told.wrong += piece.area;
                told.now += f64::from(piece.area * now);
                told.ideal += f64::from(piece.area * piece.ideal);
            }
        }
    }
    told
}

fn main() -> Result<(), Box<dyn Error>> {
    let arguments = Arguments::parse();
    let mut resources = Resources::of_game(&arguments.game)?;
    println!(
        "project\troom\twrong m2\tof m2\tnow\troom's\twrong after\tworse after\tplace\thalf lengths\tedge\tplace after\thalf lengths after\tedge after"
    );
    for project in &arguments.project {
        let was = Lights::load(&mut resources, project)?;
        let scene = Scene::load(&mut resources, project)?;
        let bvh = Bvh::build(&scene.faces, scene.maps);
        drop(scene.faces);
        let rooms: Vec<_> = parallel(arguments.threads, was.probes.len(), |index| {
            Room::new(&bvh, &was, index)
        })
        .into_iter()
        .flatten()
        .collect();
        let alone: Vec<_> = rooms
            .iter()
            .map(|room| {
                let mut lights = was.clone();
                lights.probes = vec![was.probes[room.index].clone()];
                lights.probes[0].volume = Volume::Sphere {
                    radius: 1e5,
                    side: 5e4,
                };
                lights
            })
            .collect();
        let about = parallel(arguments.threads, rooms.len(), |at| {
            pieces(&bvh, &was, &rooms, &alone, at)
        });
        if let Some(folder) = &arguments.pieces {
            let folder = folder.join(project.replace('/', "_"));
            std::fs::create_dir_all(&folder)?;
            for (at, room) in rooms.iter().enumerate() {
                let between = between(&was, room.index, &about[at]);
                let mut text = format!(
                    "{}\t{:?}\t{:?}\t{:?}\n",
                    was.probes[room.index].name, room.place, room.axes, room.was
                );
                for (piece, light) in about[at].iter().zip(&between) {
                    let [p, n] = [piece.surface.point, piece.surface.normal].map(Vec3::array);
                    let owner = piece
                        .owner
                        .map_or("-", |owner| &was.probes[rooms[owner].index].name);
                    let now = luminance(was.ambient(&piece.surface).light);
                    for value in piece.local.iter().chain(&p).chain(&n).chain(&[
                        piece.area,
                        light.without,
                        light.with,
                        now,
                        piece.ideal,
                    ]) {
                        text.push_str(&format!("{value:.4}\t"));
                    }
                    text.push_str(owner);
                    text.push_str(&format!("\t{:.2}", piece.sky));
                    for &(at, part) in &piece.seen {
                        let light = luminance(alone[at].ambient(&piece.surface).light);
                        let name = &was.probes[rooms[at].index].name;
                        text.push_str(&format!("\t{name}\t{part:.3}\t{light:.4}"));
                    }
                    text.push('\n');
                }
                std::fs::write(folder.join(format!("{at}.tsv")), text)?;
            }
        }
        let faults: Vec<_> = (0..rooms.len())
            .map(|at| told(&was, &was, at, &about[at]))
            .collect();
        let mut order: Vec<_> = (0..rooms.len()).collect();
        order.sort_by(|&a, &b| faults[b].wrong.total_cmp(&faults[a].wrong));
        let mut lights = was.clone();
        let mut boxes: Vec<_> = rooms.iter().map(|room| room.was).collect();
        if arguments.fit {
            for &at in &order {
                let room = &rooms[at];
                let fitted = fitted(room.was, &between(&lights, room.index, &about[at]));
                if fitted == room.was {
                    continue;
                }
                boxes[at] = fitted;
                let half = fitted.sides.map(|[low, high]| (low + high) / 2.0);
                let probe = &mut lights.probes[room.index];
                for axis in 0..3 {
                    let [low, high] = fitted.sides[axis];
                    probe.place = probe.place + room.axes[axis] * ((high - low) / 2.0);
                }
                probe.volume = Volume::Box {
                    axes: std::array::from_fn(|axis| room.axes[axis] * (1.0 / half[axis])),
                    half: Vec3::new(half[0], half[1], half[2]),
                    side: fitted.edge,
                    smart: matches!(probe.volume, Volume::Box { smart: true, .. }),
                };
            }
        }
        for &at in &order {
            let room = &rooms[at];
            let fault = &faults[at];
            let after = told(&lights, &was, at, &about[at]);
            let three = |values: [f32; 3]| {
                format!("{:.3} {:.3} {:.3}", values[0], values[1], values[2])
            };
            let of = |lights: &Lights| {
                let probe = &lights.probes[room.index];
                let Volume::Box { half, side, .. } = probe.volume else {
                    unreachable!("a room's probe is a box");
                };
                format!("{}\t{}\t{side}", three(probe.place.array()), three(half.array()))
            };
            let moved = if boxes[at] == room.was {
                "-\t-\t-".to_owned()
            } else {
                of(&lights)
            };
            let area = f64::from(fault.wrong.max(1e-6));
            println!(
                "{project}\t{}\t{:.1}\t{:.1}\t{:.4}\t{:.4}\t{:.1}\t{:.1}\t{}\t{moved}",
                was.probes[room.index].name,
                fault.wrong,
                fault.owned,
                fault.now / area,
                fault.ideal / area,
                after.wrong,
                after.worse,
                of(&was),
            );
        }
        let names = |lights: &Lights| -> Vec<String> {
            let mut probes = lights.probes.clone();
            probes.sort_by(ao_bake::probes::Probe::over);
            probes.into_iter().map(|probe| probe.name).collect()
        };
        if names(&was) != names(&lights) {
            println!("# {project}: the probes' order changes with the boxes' sizes");
        }
    }
    Ok(())
}
