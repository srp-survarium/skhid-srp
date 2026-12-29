//! Moves the boxes of a map's environment probes to the walls of their rooms (docs/notes/room-light.md).
//!
//! A probe's box is a room's light. Where it ends before a wall, the wall has the light of the probe below, mostly the
//! outdoor one's; where it reaches through a wall, the next room has this one's. So each surface about a box is told
//! whose it is, by which probe holds the space it looks into, and what light it should have. Then each of a box's six sides and the
//! width of its edge go where the least is wrong: with the edge inside the walls, where they are thick enough for it.
//!
//! The boxes are moved from the one drawn last down, for a box counts only where those over it leave it a share. A move
//! that spoils more than a trace of what it mends is taken back: there the walls do not say where the box should end.

use std::error::Error;
use std::path::{Path, PathBuf};

use ao_bake::bvh::{Bvh, Crossing, Ray, Sides};
use ao_bake::lights::{Lights, Rgb, Surface};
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
    /// `<level>/<weather>_<mode>`
    #[arg(long, required = true)]
    project: Vec<String>,
    #[arg(long, default_value_t = 2)]
    threads: usize,
    /// Writes the surfaces about each box into this folder: `<room's place in the list>.tsv`.
    #[arg(long)]
    pieces: Option<PathBuf>,
}

/// The least width of a ray's cell, metres; a large box has wider ones.
const CELL: f32 = 0.2;
/// How far a side may go out and in, metres.
const OUT: f32 = 1.5;
const IN: f32 = 1.0;
/// A light is wrong when it is this many times its room's, or its room's this many times it.
const WRONG: f32 = 1.25;
/// Of a point's half sphere, from which on open sky makes it no room's.
const OPEN: f32 = 0.2;
/// The directions a surface looks along, and how far.
const WAYS: usize = 48;
const FAR: f32 = 10.0;
/// A probe that holds this part of what the first one holds of the space before a surface has its say too: a door.
const CLEARLY: f32 = 3.0;
/// Nearer than this a surface has something before it all over: it is inside of a wall.
const NEAR: f32 = 0.15;
/// The narrowest an edge is made: in an open door it is a step on the floor.
const NARROW: f32 = 0.2;
/// What a box's move must mend to be made, square metres times the logarithm of the light's error, and what the choice
/// of a side is not worth.
const WORTH: f32 = 2.0;
const ALIKE: f32 = 0.1;
/// A change of an error that is seen, the square metres a move must mend, and the part of them that it may spoil.
const SEEN: f32 = 0.1;
const MENDS: f32 = 5.0;
const SPOILS: f32 = 0.05;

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
}

impl Room {
    fn local(&self, point: Vec3) -> [f32; 3] {
        self.axes.map(|axis| (point - self.place).dot(axis))
    }

    fn new(lights: &Lights, index: usize) -> Option<Self> {
        let probe = &lights.probes[index];
        // The edge of one with `smart_attenuation` goes by the surface's normal too: that is another fit.
        let Volume::Box {
            axes,
            half,
            side,
            smart: false,
        } = probe.volume
        else {
            return None;
        };
        Some(Self {
            index,
            place: probe.place,
            axes: axes.map(unit),
            was: Sided {
                sides: half.array().map(|half| [half, half]),
                edge: side,
            },
        })
    }
}

/// The probe whose space a point in the air is: the last drawn that gives it half of its light or more. Where none does,
/// the box with the most: its light fades there before a wall, which is the fault.
fn holder(lights: &Lights, point: Vec3) -> Option<usize> {
    let surface = Surface {
        point,
        normal: Vec3::new(0.0, 1.0, 0.0),
        f0: 0.04,
    };
    let mut most = (None, 0.0);
    for (index, probe) in lights.probes.iter().enumerate().rev() {
        let alpha = probe.alpha(&surface);
        match probe.volume {
            Volume::Box { .. } if alpha >= 0.5 => return Some(index),
            Volume::Box { .. } if alpha > most.1 => most = (Some(index), alpha),
            // The outdoor probe, and what else is a ball, is under what boxes there are.
            _ => {}
        }
    }
    most.0
}

/// What light a surface should have.
enum Should {
    /// Inside of a wall: no one sees it.
    Any,
    /// A luminance from the least to the most.
    Light {
        /// The rooms that hold the space before it, by their places in the list of rooms; none for what no box is for.
        rooms: Vec<Option<usize>>,
        least: f32,
        most: f32,
    },
}

impl Should {
    /// How far a light is off, as a logarithm.
    fn error(&self, light: f32) -> f32 {
        let Self::Light { least, most, .. } = *self else {
            return 0.0;
        };
        let [light, least, most] = [light, least, most].map(|light| light.max(1e-4).ln());
        (least - light).max(light - most).clamp(0.0, 4.0f32.ln())
    }
}

/// A piece of a surface about a box.
struct Piece {
    local: [f32; 3],
    surface: Surface,
    area: f32,
    should: Should,
}

/// What a surface looks into.
enum Before {
    /// Nothing, nearly all over, or the backs of faces.
    Wall,
    Sky,
    /// Whose space it is, by most of it.
    Space(Vec<Option<usize>>),
}

fn before(
    bvh: &Bvh,
    lights: &Lights,
    room_of: &[Option<usize>],
    point: Vec3,
    normal: Vec3,
    crossed: &mut Vec<Crossing>,
) -> Before {
    let (mut shut, mut sky) = (0, 0);
    let mut held: Vec<(Option<usize>, usize)> = Vec::new();
    for (i, way) in half_sphere(normal, WAYS).enumerate() {
        bvh.crossings(point, way, FAR, Ray::Eye, crossed);
        let far = match crossed.first() {
            Some(first) if first.distance < NEAR || !first.drawn_to(point) => {
                shut += 1;
                continue;
            }
            Some(first) => first.distance,
            None => {
                sky += usize::from(!bvh.any(point, way, 500.0, Ray::Eye));
                FAR
            }
        };
        // Somewhere along the way, by the golden ratio.
        let along = (i as f32 * 0.618_034).fract().mul_add(0.8, 0.1);
        let holder = holder(lights, point + way * (far * along)).and_then(|index| room_of[index]);
        match held.iter_mut().find(|(of, _)| *of == holder) {
            Some((_, count)) => *count += 1,
            None => held.push((holder, 1)),
        }
    }
    if shut * 2 >= WAYS {
        return Before::Wall;
    }
    if sky as f32 >= OPEN * WAYS as f32 {
        return Before::Sky;
    }
    let most = held.iter().map(|&(_, count)| count).max().unwrap_or(0);
    let clear = |&(_, count): &(_, usize)| count as f32 * CLEARLY > most as f32;
    Before::Space(held.into_iter().filter(clear).map(|(of, _)| of).collect())
}

/// The surfaces that a move of a box's sides can reach.
fn pieces(bvh: &Bvh, lights: &Lights, rooms: &[Room], alone: &[Lights], at: usize) -> Vec<Piece> {
    let room = &rooms[at];
    let mut room_of = vec![None; lights.probes.len()];
    for (at, room) in rooms.iter().enumerate() {
        room_of[room.index] = Some(at);
    }
    let mut without = lights.clone();
    without.probes.remove(room.index);
    let mut outdoors = lights.clone();
    outdoors
        .probes
        .retain(|probe| !matches!(probe.volume, Volume::Box { .. }));
    let half = room.was.sides.map(|[half, _]| half);
    let shell = 8.0 * (half[0] * half[1] + half[1] * half[2] + half[2] * half[0]);
    let cell = (shell / 10_000.0).sqrt().clamp(CELL, 0.5);
    let reach = half.map(|half| half + OUT);
    let mut pieces = Vec::new();
    let (mut crossed, mut met) = (Vec::new(), Vec::new());
    for axis in 0..3 {
        let [u, v] = [(axis + 1) % 3, (axis + 2) % 3];
        let [columns, rows] = [u, v].map(|at| (2.0 * reach[at] / cell) as usize);
        for place in 0..columns * rows {
            let along = |count: usize, at: usize| (at as f32 + 0.5 - count as f32 / 2.0) * cell;
            let from = room.place
                + room.axes[u] * along(columns, place % columns)
                + room.axes[v] * along(rows, place / columns)
                - room.axes[axis] * reach[axis];
            bvh.crossings(
                from,
                room.axes[axis],
                2.0 * reach[axis],
                Ray::Eye,
                &mut crossed,
            );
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
                    let open = point + normal * 0.03;
                    let rooms = match before(bvh, lights, &room_of, open, normal, &mut met) {
                        Before::Wall => None,
                        Before::Sky => Some(vec![None]),
                        Before::Space(rooms) => Some(rooms),
                    };
                    let should = rooms.map_or(Should::Any, |rooms| {
                        let of = |lights: &Lights| luminance(lights.ambient(&surface).light);
                        let mut fine: Vec<_> =
                            rooms.iter().flatten().map(|&at| of(&alone[at])).collect();
                        // What no box is for has the outdoor light, or what it has now, or once this box lets go of it.
                        if rooms.contains(&None) {
                            fine.extend([of(lights), of(&outdoors)]);
                            if !rooms.contains(&Some(at)) {
                                fine.push(of(&without));
                            }
                        }
                        Should::Light {
                            least: fine.iter().copied().fold(f32::INFINITY, f32::min),
                            most: fine.into_iter().fold(0.0, f32::max),
                            rooms,
                        }
                    });
                    pieces.push(Piece {
                        local,
                        surface,
                        area: cell * cell / leans[axis],
                        should,
                    });
                }
            }
        }
    }
    pieces
}

/// A piece's light without and with a box over it: between them it goes by the box's share.
struct Between<'a> {
    piece: &'a Piece,
    without: f32,
    with: f32,
}

fn between<'a>(
    lights: &Lights,
    rooms: &[Room],
    at: usize,
    pieces: &'a [Piece],
) -> Vec<Between<'a>> {
    let index = rooms[at].index;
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
        .filter_map(|piece| {
            let mut light = luminance(without.ambient(&piece.surface).light);
            let Should::Light {
                rooms: held,
                least,
                most,
            } = &piece.should
            else {
                return None;
            };
            // The boxes under this one are moved after it: their own surfaces are theirs.
            if held
                .iter()
                .flatten()
                .any(|&other| rooms[other].index < index)
            {
                light = light.clamp(*least, *most);
            }
            Some(Between {
                piece,
                without: light,
                with: luminance(with.ambient(&piece.surface).light),
            })
        })
        .filter(|piece| (piece.with - piece.without).abs() > 1e-6)
        .collect()
}

fn cost(sided: &Sided, pieces: &[Between]) -> f32 {
    let costs = pieces.iter().map(|between| {
        let share = sided.alpha(between.piece.local);
        let light = (between.with - between.without).mul_add(share, between.without);
        f64::from(between.piece.area * between.piece.should.error(light))
    });
    costs.sum::<f64>() as f32
}

/// The box with the least wrong.
fn fitted(was: Sided, pieces: &[Between]) -> Sided {
    let mut found = vec![(cost(&was, pieces), was)];
    let mut widths = vec![was.edge];
    let mut width = NARROW;
    while width < was.edge - 0.01 {
        widths.push(width);
        width += if width < 0.5 { 0.05 } else { 0.2 };
    }
    for edge in widths {
        let mut own = Sided { edge, ..was };
        let mut least = cost(&own, pieces);
        let with = |own: &Sided, side: usize, to: f32| {
            let mut other = *own;
            other.sides[side / 2][side % 2] = to;
            other
        };
        let old = |side: usize| was.sides[side / 2][side % 2];
        let allowed =
            |side: usize, to: f32| (old(side) - IN..=old(side) + OUT).contains(&to) && to > edge;
        for _ in 0..4 {
            let before = least;
            for side in 0..6 {
                for (step, count) in [(0.05f32, 50), (0.01, 5)] {
                    let middle = own.sides[side / 2][side % 2];
                    for i in -count..=count {
                        let to = step.mul_add(i as f32, middle);
                        if !allowed(side, to) {
                            continue;
                        }
                        let other = with(&own, side, to);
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
        // A side stays where nothing tells the places apart, by its outer or its inner plane; else it goes to the middle
        // of the places that are as good: the middle of the wall.
        for side in 0..6 {
            let good =
                |to: f32| allowed(side, to) && cost(&with(&own, side, to), pieces) <= least + ALIKE;
            let stays = [old(side), old(side) - was.edge + edge]
                .into_iter()
                .find(|&to| good(to));
            let to = stays.unwrap_or_else(|| {
                let middle = own.sides[side / 2][side % 2];
                let end = |step: f32| {
                    let steps = (1..200).map(|i| step.mul_add(i as f32, middle));
                    steps.take_while(|&to| good(to)).last().unwrap_or(middle)
                };
                f32::midpoint(end(-0.01), end(0.01))
            });
            own = with(&own, side, to);
            least = cost(&own, pieces);
        }
        found.push((least, own));
    }
    // The widest edge of those that are as good as the best, and no move that is not worth it.
    let least = found
        .iter()
        .map(|&(cost, _)| cost)
        .fold(f32::INFINITY, f32::min);
    found.retain(|&(cost, _)| cost <= least + WORTH);
    if found[0].1 == was {
        return was;
    }
    found.sort_by(|(_, a), (_, b)| b.edge.total_cmp(&a.edge));
    found[0].1
}

impl Room {
    /// Gives the probe the box of these sides.
    fn put(&self, probe: &mut Probe, sided: &Sided) {
        let half = sided.sides.map(|[low, high]| f32::midpoint(low, high));
        probe.place = (0..3).fold(self.place, |place, axis| {
            let [low, high] = sided.sides[axis];
            place + self.axes[axis] * ((high - low) / 2.0)
        });
        probe.volume = Volume::Box {
            axes: std::array::from_fn(|axis| self.axes[axis] * (1.0 / half[axis])),
            half: Vec3::new(half[0], half[1], half[2]),
            side: sided.edge,
            smart: false,
        };
    }
}

/// The lights with the rooms' boxes, their probes in the order the game then draws them.
fn lights_with(was: &Lights, rooms: &[Room], boxes: &[Sided]) -> Lights {
    let mut lights = was.clone();
    for (room, sided) in rooms.iter().zip(boxes) {
        if *sided != room.was {
            room.put(&mut lights.probes[room.index], sided);
        }
    }
    lights.probes.sort_by(Probe::over);
    lights
}

/// The areas whose light one set of lights has nearer than another, and further, and what is wrong of a room's own.
#[derive(Default)]
struct Told {
    mended: f32,
    spoilt: f32,
    owned: f32,
    wrong: f32,
}

fn told(lights: &Lights, other: &Lights, at: usize, pieces: &[Piece]) -> Told {
    let mut told = Told::default();
    for piece in pieces {
        let of = |lights: &Lights| {
            let light = lights.ambient(&piece.surface).light;
            piece.should.error(luminance(light))
        };
        let (now, before) = (of(lights), of(other));
        if before > WRONG.ln() && now < before - SEEN {
            told.mended += piece.area;
        } else if now > WRONG.ln() && now > before + SEEN {
            told.spoilt += piece.area;
        }
        if matches!(&piece.should, Should::Light { rooms, .. } if rooms[..] == [Some(at)]) {
            told.owned += piece.area;
            if now > WRONG.ln() {
                told.wrong += piece.area;
            }
        }
    }
    told
}

/// Writes the surfaces about each box: place, normal, area, their light with each of `lights`, and what it should be.
fn dump(
    folder: &Path,
    lights: &dyn Fn(usize) -> [Lights; 3],
    rooms: &[Room],
    names: &[&str],
    about: &[Vec<Piece>],
) -> std::io::Result<()> {
    std::fs::create_dir_all(folder)?;
    for (at, pieces) in about.iter().enumerate() {
        let mut text = format!("{}\n", names[rooms[at].index]);
        let lights = lights(at);
        for piece in pieces {
            let [p, n] = [piece.surface.point, piece.surface.normal].map(Vec3::array);
            let light = |lights: &Lights| luminance(lights.ambient(&piece.surface).light);
            let light = lights.each_ref().map(light);
            for value in p.iter().chain(&n).chain(&[piece.area]).chain(&light) {
                text.push_str(&format!("{value:.4}\t"));
            }
            text.push_str(&match &piece.should {
                Should::Any => "any\t0\t0\n".to_owned(),
                Should::Light {
                    rooms: held,
                    least,
                    most,
                } => {
                    let name = |at: &Option<usize>| at.map_or("none", |at| names[rooms[at].index]);
                    let names: Vec<_> = held.iter().map(name).collect();
                    format!("{}\t{least:.4}\t{most:.4}\n", names.join(","))
                }
            });
        }
        std::fs::write(folder.join(format!("{at}.tsv")), text)?;
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let arguments = Arguments::parse();
    let mut resources = Resources::of_game(&arguments.game)?.with_surfaces(&arguments.surfaces);
    println!(
        "project\tprobe\tposition was\tscale was\tprobe_side_width was\tposition to\tscale to\tprobe_side_width to\tverdict\tof m2\twrong m2\twrong m2 after\twrong m2 with all\tmends m2\tspoils m2"
    );
    for project in &arguments.project {
        let was = Lights::load(&mut resources, project)?;
        let scene = Scene::load(&mut resources, project)?;
        let bvh = Bvh::build(&scene.faces, scene.holes);
        drop(scene.faces);
        let rooms: Vec<_> = (0..was.probes.len())
            .filter_map(|index| Room::new(&was, index))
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
        let mut boxes: Vec<_> = rooms.iter().map(|room| room.was).collect();
        let mut lights = was.clone();
        for at in (0..rooms.len()).rev() {
            let room = &rooms[at];
            boxes[at] = fitted(room.was, &between(&lights, &rooms, at, &about[at]));
            if boxes[at] != room.was {
                room.put(&mut lights.probes[room.index], &boxes[at]);
            }
        }
        // Each move by itself, with the others made; the one that spoils most is taken back first.
        let tried = boxes.clone();
        let alone_told = |boxes: &[Sided]| -> Vec<Told> {
            let lights = lights_with(&was, &rooms, boxes);
            parallel(arguments.threads, rooms.len(), |at| {
                let mut without = boxes.to_vec();
                without[at] = rooms[at].was;
                told(
                    &lights,
                    &lights_with(&was, &rooms, &without),
                    at,
                    &about[at],
                )
            })
        };
        let clear = loop {
            let moves = alone_told(&boxes);
            let over = |at: usize| match &moves[at] {
                Told { mended, .. } if *mended < MENDS => MENDS - mended,
                Told { mended, spoilt, .. } => spoilt - mended * SPOILS,
            };
            let worst = (0..rooms.len())
                .filter(|&at| boxes[at] != rooms[at].was && over(at) > 0.0)
                .max_by(|&a, &b| over(a).total_cmp(&over(b)));
            match worst {
                Some(at) => boxes[at] = rooms[at].was,
                None => break moves,
            }
        };
        let trials = alone_told(&tried);
        if let Some(folder) = &arguments.pieces {
            let names: Vec<_> = was.probes.iter().map(|probe| probe.name.as_str()).collect();
            let lights = |at: usize| {
                let mut without = tried.clone();
                without[at] = rooms[at].was;
                [&boxes[..0], &tried, &without].map(|boxes| lights_with(&was, &rooms, boxes))
            };
            let folder = folder.join(project.replace('/', "_"));
            dump(&folder, &lights, &rooms, &names, &about)?;
        }
        let now = lights_with(&was, &rooms, &boxes);
        let all = lights_with(&was, &rooms, &tried);
        for (at, room) in rooms.iter().enumerate() {
            let before = told(&was, &was, at, &about[at]);
            let after = told(&now, &was, at, &about[at]);
            let tried_after = told(&all, &was, at, &about[at]);
            let three =
                |values: [f32; 3]| format!("{:.3} {:.3} {:.3}", values[0], values[1], values[2]);
            let of = |sided: &Sided| {
                let mut probe = was.probes[room.index].clone();
                if *sided != room.was {
                    room.put(&mut probe, sided);
                }
                let half = sided.sides.map(|[low, high]| f32::midpoint(low, high));
                let edge = sided.edge;
                format!("{}\t{}\t{edge:.3}", three(probe.place.array()), three(half))
            };
            let (verdict, told) = if boxes[at] != room.was {
                ("moves", &clear[at])
            } else if tried[at] != room.was {
                ("not clear", &trials[at])
            } else {
                ("stays", &clear[at])
            };
            println!(
                "{project}\t{}\t{}\t{}\t{verdict}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}",
                was.probes[room.index].name,
                of(&room.was),
                of(&tried[at]),
                before.owned,
                before.wrong,
                after.wrong,
                tried_after.wrong,
                told.mended,
                told.spoilt,
            );
        }
    }
    Ok(())
}
