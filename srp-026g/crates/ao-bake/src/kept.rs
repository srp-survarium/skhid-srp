//! What a finished bake leaves for the next one of the same map (`--keep`), and what that one takes over of it (`--from`).
//!
//! Another mode or weather of a map differs by a few of its placed models, and a changed map by those that were changed.
//! A tile's values say what the rays of its points meet, so a tile whose rays come to nothing that differs has the same
//! ones, to the bit. There are two kinds of rays:
//!
//! - The light's: from a point and from the faces after it, each no longer than the bake's reach.
//! - Those by which a point's eyes are looked for (`look.rs`), up to [`FAR`]. A tile keeps how far they went before a face or
//!   an eye ended them, by direction ([`Reach`]): what is behind that decides nothing. The rays from a face near the point
//!   to the point's eyes go beside them.
//!
//! What differs is found from the two scenes: the models only one of them has, the faces that an eye looks through in one
//! alone, and the cells where an eye can be in one alone. It is known by its cubes of a metre, and a tile counts as one box:
//! a box can include places none of its rays visited, so it can err on the side of baking more tiles. Equidistant hits
//! are special: the acceleration structure can resolve a tie differently when a distant model moves. Check every
//! affected footprint again whenever the scene changes, or the whole tile if the affected points are uncertain.

#[path = "checkpoint.rs"]
mod checkpoint;
pub use checkpoint::Checkpoint;

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::ops::Range;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

use bytemuck::{Pod, Zeroable};
use sha2::{Digest, Sha256};

use crate::bvh::Face;
use crate::charts::{Chart, Model};
use crate::eyes::{CELL, Eyes};
use crate::look::{FAR, Point, View};
use crate::math::Vec3;
use crate::scene::Scene;
use crate::texels::Values;
use crate::threads::parallel;

/// The parts of all directions: the squares of an octahedron unfolded, [`SIDE`] a side (`note` in `look.comp`).
const SIDE: usize = 8;
const PARTS: usize = SIDE * SIDE;
/// What the card tells a tile about one of its points.
pub(crate) enum Note<'a> {
    Tie,
    Eyes(&'a Reach),
    NoEyes(&'a Point, &'a Reach),
    Narrow(&'a Point, &'a Reach, &'a View),
}

/// How far the rays went by which a point's eyes were looked for, by the part of all directions they are of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Pod, Zeroable)]
#[repr(transparent)]
pub(crate) struct Reach([[u8; PARTS]; 3]);

/// The three rows the card writes. Removing a wall can expose a ray that missed
/// an eye behind it. Adding one only matters along a ray that actually found an eye.
#[derive(Clone, Copy)]
enum Search {
    Found,
    Blocked,
    Empty,
}

// All the bits sent to the card, including the direction set, surface normals and skip distance.
// A nearby point or even another normal at this point can have a different answer.
type PointBits = [u32; 12];

/// A point that needed the entire search. A missing wall can expose a blocked
/// ray. A newly reachable cell can expose an eye on a previously empty ray.
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
#[repr(C)]
struct Paths {
    point: PointBits,
    blocked: u8,
    empty: u8,
    found: u8,
    padding: u8,
}

impl Paths {
    fn new(point: &Point, reach: &Reach) -> Self {
        let far = |kind: Search| {
            reach.0[kind as usize]
                .iter()
                .copied()
                .max()
                .unwrap_or_default()
        };
        Self {
            point: bytemuck::cast(*point),
            blocked: far(Search::Blocked),
            empty: far(Search::Empty),
            found: far(Search::Found),
            padding: 0,
        }
    }

    fn near(&self, tree: &Tree, radius: f32) -> bool {
        let point: Point = bytemuck::cast(self.point);
        let here = Around {
            low: point.at,
            high: point.at,
            reach: None,
        };
        // Include hits at zero, which have no nonzero entry in Reach, and leave
        // room for rounding on cell boundaries and in the card's distances.
        tree.any(&|low, side| here.apart(low, side) <= radius.max(CELL) + 0.001)
    }

    fn distance(far: u8) -> f32 {
        f32::from(far) * (FAR / 255.0)
    }

    fn still_empty(&self, removed: &Tree, new_eyes: &Tree) -> bool {
        !self.near(removed, Self::distance(self.blocked))
            && !self.near(new_eyes, Self::distance(self.blocked.max(self.empty)))
    }

    fn still_seen(&self, faces: &Tree, eyes: &Tree, light: &Tree, reach: f32, beside: f32) -> bool {
        // The successful paths include rays from faces within one bounce of the point.
        // All the rays for the light itself stay within the full bounce distance.
        let far = Self::distance(self.found);
        !self.near(light, reach) && !self.near(faces, far + beside) && !self.near(eyes, far)
    }
}

/// A search that found eyes only through a narrow opening. Only saved when
/// the lighting calculation over those eyes had no ambiguous hit.
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
#[repr(C)]
struct Narrow {
    paths: Paths,
    view: View,
}

/// Expensive searches still valid in this scene. A miss uses the new first pass,
/// a narrow opening uses the result of the old second pass.
pub struct Searches<'a> {
    points: HashMap<&'a PointBits, Option<&'a View>>,
    skipped: [AtomicUsize; 2],
    /// Full precision, before filling holes. Only for otherwise unchanged tiles with tied rays.
    pub(crate) fine: HashMap<(usize, usize), &'a [f32]>,
}

impl Searches<'_> {
    pub(crate) fn restore(&self, point: &Point, view: &mut View) -> bool {
        let Some(saved) = self.points.get(bytemuck::cast_ref::<_, PointBits>(point)) else {
            return false;
        };
        match saved {
            Some(seen) => *view = **seen,
            None => view.eyes = 0,
        }
        true
    }

    pub(crate) fn count(&self, skipped: [usize; 2]) {
        for (total, number) in self.skipped.iter().zip(skipped) {
            total.fetch_add(number, Ordering::Relaxed);
        }
    }

    pub fn skipped(&self) -> [usize; 2] {
        self.skipped
            .each_ref()
            .map(|one| one.load(Ordering::Relaxed))
    }

    pub fn unaffected(&self) -> usize {
        self.fine
            .values()
            .map(|one| one.iter().filter(|&&value| value >= 0.0).count())
            .sum()
    }
}

/// The rays of a tile's points, by the cubes of [`CUBE`] the points lie in.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rays {
    cubes: Vec<([i16; 3], Around)>,
    misses: Vec<Paths>,
    narrow: Vec<Narrow>,
    /// Fine values before filling holes. A negative value needs another bake.
    pub(crate) fine: Vec<f32>,
    /// A tie can change the selected triangle when the acceleration structure changes.
    pub(crate) uncertain: bool,
}

/// The rays of some points near one another: the box the points are in, and how far those went that looked for eyes; `None`:
/// none did.
#[derive(Clone, Debug, PartialEq)]
struct Around {
    low: Vec3,
    high: Vec3,
    reach: Option<Box<Reach>>,
}

impl Rays {
    /// A point its light's rays begin at.
    pub(crate) fn add(&mut self, at: Vec3) {
        if !self.uncertain {
            self.around(at);
        }
    }

    pub(crate) fn discard(&mut self) {
        self.uncertain = true;
        self.cubes.clear();
        self.fine.clear();
    }

    pub(crate) fn went(&mut self, at: Vec3, note: Note<'_>) {
        let reach = match note {
            Note::Tie => return self.discard(),
            Note::Eyes(reach) => reach,
            Note::NoEyes(point, reach) => {
                self.misses.push(Paths::new(point, reach));
                reach
            }
            Note::Narrow(point, reach, view) => {
                self.narrow.push(Narrow {
                    paths: Paths::new(point, reach),
                    view: *view,
                });
                reach
            }
        };
        if self.uncertain {
            return;
        }
        let around = self.around(at);
        let all = around
            .reach
            .get_or_insert_with(|| Box::new(Reach::zeroed()));
        for (all, &one) in all.0.iter_mut().flatten().zip(reach.0.iter().flatten()) {
            *all = (*all).max(one);
        }
    }

    fn around(&mut self, at: Vec3) -> &mut Around {
        let cube = cube_of(at);
        let place = self.cubes.iter().position(|(one, _)| *one == cube);
        let place = place.unwrap_or_else(|| {
            let around = Around {
                low: at,
                high: at,
                reach: None,
            };
            self.cubes.push((cube, around));
            self.cubes.len() - 1
        });
        let around = &mut self.cubes[place].1;
        around.low = around.low.min(at);
        around.high = around.high.max(at);
        around
    }
}

impl Around {
    /// How far a cube is from the box of its points; 0: it touches it.
    fn apart(&self, low: Vec3, side: f32) -> f32 {
        let part = |low: f32, high: f32, from: f32| (from - high).max(low - (from + side)).max(0.0);
        let apart = Vec3::new(
            part(self.low.x, self.high.x, low.x),
            part(self.low.y, self.high.y, low.y),
            part(self.low.z, self.high.z, low.z),
        );
        apart.dot(apart).sqrt()
    }

    /// Whether one of the rays that looked for eyes, or one from a face within `beside` of its point to its eye, can come to
    /// a cube of the changed faces or eye cells.
    fn looked_at(&self, parts: &Parts, low: Vec3, side: f32, beside: f32, search: Search) -> bool {
        let Some(reach) = &self.reach else {
            return false;
        };
        let beside = beside + 0.001; // Include rounding at cell and distance boundaries.
        let apart = self.apart(low, side) - beside;
        if apart > FAR {
            return false;
        }
        let half = Vec3::new(side, side, side) * 0.5;
        let (from, size) = ((self.low + self.high) * 0.5, self.high - self.low);
        let to = low + half - from;
        let distance = to.dot(to).sqrt();
        // The balls about the points' box and about the cube, and `beside`: the sine of how far off the direction between their
        // middles a ray to the cube can be.
        let wide = 0.5 * size.dot(size).sqrt() + half.dot(half).sqrt() + beside;
        let sine = wide / distance;
        let cosine = (1.0 - sine * sine).max(0.0).sqrt();
        reach.0[search as usize]
            .iter()
            .zip(&parts.0)
            .any(|(&went, part)| {
                let far = f32::from(went) * (FAR / 255.0);
                far > 0.0
                    && far >= apart
                    && (sine >= 1.0
                        || part.middle.dot(to)
                            >= distance * (cosine * part.cosine - sine * part.sine))
            })
    }
}

/// The middle direction of a part, and the cosine and sine of how far off it the part goes.
struct Part {
    middle: Vec3,
    cosine: f32,
    sine: f32,
}

struct Parts(Vec<Part>);

impl Parts {
    fn new() -> Self {
        let unit = |v: Vec3| v * (1.0 / v.dot(v).sqrt());
        // The direction of a place of the unfolded octahedron (shine.rs, SkyMap).
        let direction = |at: [f32; 2]| {
            let [x, z] = at.map(|k| 2.0 * k - 1.0);
            let y = 1.0 - x.abs() - z.abs();
            let [x, z] = if y < 0.0 {
                [(1.0 - z.abs()).copysign(x), (1.0 - x.abs()).copysign(z)]
            } else {
                [x, z]
            };
            unit(Vec3::new(x, y, z))
        };
        // A square lies in one octant of the unfolded plane or the fold cuts it on a diagonal.
        // On each triangle the unnormalised direction is affine. A cone of less than a right angle
        // containing the corners therefore contains the whole square, also after normalisation.
        let part = |index: usize| {
            let square = [index % SIDE, index / SIDE];
            let corners = [[0, 0], [1, 0], [0, 1], [1, 1]].map(|offset| {
                direction([0, 1].map(|k| (square[k] + offset[k]) as f32 / SIDE as f32))
            });
            let middle = unit(corners.iter().fold(Vec3::default(), |sum, &at| sum + at));
            let least = corners.iter().map(|at| at.dot(middle)).fold(1.0, f32::min);
            let off = least.acos() + 0.001; // Include rounding when the card chooses the square.
            Part {
                middle,
                cosine: off.cos(),
                sine: off.sin(),
            }
        };
        Self((0..PARTS).map(part).collect())
    }
}

/// A cube's side, metres.
const CUBE: f32 = 1.0;

/// The cubes that hold any of some triangles.
fn cubes_of<'f>(faces: impl Iterator<Item = &'f Face>) -> Vec<[i16; 3]> {
    let mut cubes = Vec::new();
    let mut left: Vec<[Vec3; 3]> = Vec::new();
    for face in faces {
        left.push(face.corners);
        while let Some([a, b, c]) = left.pop() {
            let (low, high) = (a.min(b).min(c), a.max(b).max(c));
            let span = (high - low).array().into_iter().fold(0.0, f32::max);
            let (first, last) = (cube_of(low), cube_of(high));
            let many: i64 = (0..3)
                .map(|k| i64::from(last[k]) - i64::from(first[k]) + 1)
                .product();
            if span <= CUBE || many <= 4 {
                cubes.extend(cubes_between(first, last));
                continue;
            }
            // In two across its longest edge.
            let length = |x: Vec3, y: Vec3| (y - x).dot(y - x);
            let [a, b, c] = [[a, b, c], [b, c, a], [c, a, b]]
                .into_iter()
                .max_by(|x, y| length(x[0], x[1]).total_cmp(&length(y[0], y[1])))
                .expect("three");
            let middle = (a + b) * 0.5;
            left.extend([[a, middle, c], [middle, b, c]]);
        }
    }
    cubes.sort_unstable();
    cubes.dedup();
    cubes
}

fn cube_of(at: Vec3) -> [i16; 3] {
    at.array().map(|at| (at / CUBE).floor() as i16)
}

fn cubes_between([x0, y0, z0]: [i16; 3], [x1, y1, z1]: [i16; 3]) -> impl Iterator<Item = [i16; 3]> {
    (z0..=z1).flat_map(move |z| (y0..=y1).flat_map(move |y| (x0..=x1).map(move |x| [x, y, z])))
}

/// Cubes, and the larger ones they are in up to the topmost, each twice the side of those in it.
struct Tree {
    nodes: Vec<Node>,
    top: Range<usize>,
}

struct Node {
    low: Vec3,
    side: f32,
    /// Those in it; none: it is one of the cubes.
    within: Range<usize>,
}

impl Tree {
    /// How many times the side doubles.
    const LEVELS: u32 = 6;

    fn new(mut cubes: Vec<[i16; 3]>) -> Self {
        cubes.sort_unstable();
        cubes.dedup();
        let mut level: Vec<([i16; 3], Range<usize>)> =
            cubes.into_iter().map(|cube| (cube, 0..0)).collect();
        let mut nodes = Vec::new();
        for doubled in 0..=Self::LEVELS {
            // Those in one of the next level are one after another.
            let over = |cube: &[i16; 3]| cube.map(|at| at >> 1);
            level.sort_unstable_by_key(|(cube, _)| over(cube));
            let first = nodes.len();
            let side = CUBE * f32::from(1u16 << doubled);
            nodes.extend(level.iter().map(|(cube, within)| {
                let [x, y, z] = cube.map(|at| f32::from(at) * side);
                Node {
                    low: Vec3::new(x, y, z),
                    side,
                    within: within.clone(),
                }
            }));
            let mut at = first;
            level = level
                .chunk_by(|a, b| over(&a.0) == over(&b.0))
                .map(|run| {
                    at += run.len();
                    (over(&run[0].0), at - run.len()..at)
                })
                .collect();
            if doubled == Self::LEVELS {
                return Self {
                    top: first..nodes.len(),
                    nodes,
                };
            }
        }
        unreachable!("the last level returns")
    }

    /// Whether `may` holds for one of the cubes and for all it is in.
    fn any(&self, may: &impl Fn(Vec3, f32) -> bool) -> bool {
        self.any_of(self.top.clone(), may)
    }

    fn any_of(&self, nodes: Range<usize>, may: &impl Fn(Vec3, f32) -> bool) -> bool {
        (self.nodes[nodes].iter()).any(|node| {
            may(node.low, node.side)
                && (node.within.is_empty() || self.any_of(node.within.clone(), may))
        })
    }
}

/// A bake's scene as it is compared with another's.
pub struct Compared<'a, 'card> {
    pub scene: &'a Scene,
    pub eyes: &'a Eyes,
    /// The same scene on the card, including the faces an eye looks through.
    pub traced: &'a crate::card::Scene<'card>,
    pub charts: &'a [Chart],
    pub models: &'a [Model],
    /// What else its values depend on: the bake's settings.
    pub settings: &'a [f32],
    pub threads: usize,
}

impl Compared<'_, '_> {
    /// A model's faces by their numbers: those that are in the way of the others' rays.
    fn faces(&self, model: &Model) -> impl Iterator<Item = usize> + use<'_> {
        (self.scene.placed[model.surfaces.clone()].iter())
            .filter(|one| one.lod == 0 && one.occludes)
            .flat_map(|one| one.first..one.first + one.count)
    }

    fn cubes(&self, model: &Model) -> Vec<[i16; 3]> {
        cubes_of(self.faces(model).map(|at| &self.scene.faces[at]))
    }
}

/// A placed model of a finished bake.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Record {
    /// Of all its own texels' values depend on ([`Scene::whole_models`]).
    digest: [u8; 16],
    /// How many faces it has that are in the others' way, cubes they are in, and tiles.
    faces: u32,
    cubes: u32,
    tiles: u32,
}

/// A tile of it: how many values it has, and how many cubes its points lie in.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Kind {
    fine: u32,
    coarse: u32,
    parts: u32,
    uncertain: u32,
    partial: u32,
}

/// The rays of one of those cubes.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Cube {
    cube: [i16; 3],
    none: [u8; 2],
    low: Vec3,
    high: Vec3,
    /// 1 and the number of its [`Reach`]; 0: none.
    reach: u32,
}

/// A finished bake, as `--keep` wrote it.
pub struct Kept {
    tracer: [u32; 7],
    settings: Vec<f32>,
    eyes: Eyes,
    models: Vec<Record>,
    /// Whether an eye looks through each face, the cubes, the tiles: a model's after another's.
    through: Vec<u8>,
    cubes: Vec<[i16; 3]>,
    tiles: Vec<Kind>,
    parts: Vec<Cube>,
    reaches: Vec<Reach>,
    misses: Vec<Paths>,
    narrow: Vec<Narrow>,
    partial: Vec<f32>,
    /// The tiles' values, one's after another's, and where each one's begin.
    fine: Vec<u8>,
    coarse: Vec<[u8; 3]>,
    tint: Vec<[u16; 3]>,
    first: Vec<[usize; 4]>,
}

/// The tiles and individual eye searches this scene can take from the earlier bake.
pub struct Taken<'a> {
    pub tiles: Vec<Vec<Option<usize>>>,
    pub searches: Searches<'a>,
}

const MAGIC: &[u8; 8] = b"AOKEPT09";

// A cache file may be hundreds of megabytes. Check the contents while reading, and each
// count against what is left in the file before allocating an array of that many elements.
struct Checked<T> {
    file: T,
    hash: Sha256,
}

impl<T: Read> Read for Checked<T> {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        let n = self.file.read(bytes)?;
        self.hash.update(&bytes[..n]);
        Ok(n)
    }
}

impl<T: Write> Write for Checked<T> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let n = self.file.write(bytes)?;
        self.hash.update(&bytes[..n]);
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

type Reader = BufReader<Checked<io::Take<File>>>;

/// Writes some values with their count before them.
fn put<T: Pod>(file: &mut impl Write, values: &[T]) -> std::io::Result<()> {
    file.write_all(&(values.len() as u64).to_le_bytes())?;
    file.write_all(bytemuck::cast_slice(values))
}

fn take<T: Pod>(file: &mut Reader) -> std::io::Result<Vec<T>> {
    let mut count = [0; 8];
    file.read_exact(&mut count)?;
    let left = file.get_ref().file.limit() + file.buffer().len() as u64;
    let count = u64::from_le_bytes(count);
    if count > left / size_of::<T>() as u64 || count > usize::MAX as u64 / size_of::<T>() as u64 {
        return Err(io::Error::other("a count exceeds the size of the file"));
    }
    let mut values = vec![T::zeroed(); count as usize];
    file.read_exact(bytemuck::cast_slice_mut(&mut values))?;
    Ok(values)
}

impl Kept {
    /// Writes a finished bake.
    pub fn write(
        path: &Path,
        of: &Compared<'_, '_>,
        values: &[Vec<Values>],
        rays: &[Vec<Rays>],
    ) -> std::io::Result<()> {
        let digests = of.scene.whole_models(of.threads);
        let cubes = parallel(of.threads, of.models.len(), |at| of.cubes(&of.models[at]));
        let (mut models, mut through) = (Vec::new(), Vec::new());
        for ((model, digest), cubes) in of.models.iter().zip(digests).zip(&cubes) {
            let before = through.len();
            through.extend(
                of.faces(model)
                    .map(|face| u8::from(of.traced.through()[face])),
            );
            let tiles = of.charts[model.charts.clone()]
                .iter()
                .map(|chart| chart.tiles.len());
            models.push(Record {
                digest,
                faces: (through.len() - before) as u32,
                cubes: cubes.len() as u32,
                tiles: tiles.sum::<usize>() as u32,
            });
        }
        let (mut kinds, mut parts, mut reaches) = (Vec::new(), Vec::new(), Vec::<Reach>::new());
        for (values, rays) in values.iter().flatten().zip(rays.iter().flatten()) {
            kinds.push(Kind {
                fine: values.fine.len() as u32,
                coarse: values.coarse.len() as u32,
                parts: rays.cubes.len() as u32,
                uncertain: u32::from(rays.uncertain),
                partial: rays.fine.len() as u32,
            });
            for (cube, around) in &rays.cubes {
                reaches.extend(around.reach.as_deref());
                parts.push(Cube {
                    cube: *cube,
                    none: [0; 2],
                    low: around.low,
                    high: around.high,
                    reach: around.reach.as_ref().map_or(0, |_| reaches.len() as u32),
                });
            }
        }
        let writing = path.with_extension("aokept.writing");
        let mut file = BufWriter::with_capacity(
            1 << 20,
            Checked {
                file: File::create(&writing)?,
                hash: Sha256::new(),
            },
        );
        file.write_all(MAGIC)?;
        put(&mut file, crate::RULE.as_bytes())?;
        put(&mut file, &of.traced.tracer())?;
        put(&mut file, of.settings)?;
        put(&mut file, &of.eyes.low.array())?;
        put(&mut file, &of.eyes.cells.map(|side| side as u64))?;
        put(&mut file, &of.eyes.away)?;
        put(&mut file, &models)?;
        put(&mut file, &through)?;
        put(&mut file, &cubes.concat())?;
        put(&mut file, &kinds)?;
        put(&mut file, &parts)?;
        put(&mut file, &reaches)?;
        let count = rays
            .iter()
            .flatten()
            .map(|one| one.misses.len() as u64)
            .sum::<u64>();
        file.write_all(&count.to_le_bytes())?;
        for one in rays.iter().flatten() {
            file.write_all(bytemuck::cast_slice(&one.misses))?;
        }
        let count = rays
            .iter()
            .flatten()
            .map(|one| one.narrow.len() as u64)
            .sum::<u64>();
        file.write_all(&count.to_le_bytes())?;
        for one in rays.iter().flatten() {
            file.write_all(bytemuck::cast_slice(&one.narrow))?;
        }
        let count = rays
            .iter()
            .flatten()
            .map(|one| one.fine.len() as u64)
            .sum::<u64>();
        file.write_all(&count.to_le_bytes())?;
        for one in rays.iter().flatten() {
            file.write_all(bytemuck::cast_slice(&one.fine))?;
        }
        let all = |count: fn(&Values) -> usize| values.iter().flatten().map(count).sum::<usize>();
        file.write_all(&(all(|one| one.fine.len()) as u64).to_le_bytes())?;
        for one in values.iter().flatten() {
            file.write_all(&one.fine)?;
        }
        file.write_all(&(all(|one| one.coarse.len()) as u64).to_le_bytes())?;
        for one in values.iter().flatten() {
            file.write_all(bytemuck::cast_slice(&one.coarse))?;
        }
        file.write_all(&(all(|one| one.tint.len()) as u64).to_le_bytes())?;
        for one in values.iter().flatten() {
            file.write_all(bytemuck::cast_slice(&one.tint))?;
        }
        let Checked { mut file, hash } = file.into_inner().map_err(|error| error.into_error())?;
        file.write_all(&hash.finalize())?;
        drop(file);
        std::fs::rename(writing, path)
    }

    /// Reads one this same build has made.
    pub fn read(path: &Path) -> Result<Self, String> {
        let failed = |error: std::io::Error| format!("{}: {error}", path.display());
        let file = File::open(path).map_err(failed)?;
        let len = file.metadata().map_err(failed)?.len().saturating_sub(32);
        let mut file = BufReader::with_capacity(
            1 << 20,
            Checked {
                file: file.take(len),
                hash: Sha256::new(),
            },
        );
        let mut magic = [0; 8];
        file.read_exact(&mut magic).map_err(failed)?;
        if &magic != MAGIC || take::<u8>(&mut file).map_err(failed)? != crate::RULE.as_bytes() {
            return Err(format!(
                "{}: another build of ao-bake made it",
                path.display()
            ));
        }
        let kept = Self::rest(&mut file).map_err(failed)?;
        let end = file.buffer().is_empty() && file.get_ref().file.limit() == 0;
        let Checked { file, hash } = file.into_inner();
        let mut sum = [0; 32];
        file.into_inner().read_exact(&mut sum).map_err(failed)?;
        if !end || hash.finalize()[..] != sum {
            return Err(format!("{}: it is damaged", path.display()));
        }
        let whole = |count: usize, held: usize| count == held;
        let sum = |of: fn(&Record) -> u32| kept.models.iter().map(|one| of(one) as usize).sum();
        let [fine, coarse, parts, partial] = kept.first.last().copied().unwrap_or_default();
        let holds = whole(sum(|one| one.faces), kept.through.len())
            && whole(sum(|one| one.cubes), kept.cubes.len())
            && whole(sum(|one| one.tiles), kept.tiles.len())
            && whole(fine, kept.fine.len())
            && whole(coarse, kept.coarse.len())
            && whole(coarse, kept.tint.len())
            && whole(partial, kept.partial.len())
            && kept.tiles.iter().all(|tile| {
                tile.partial == 0 || (tile.partial == tile.fine && tile.uncertain == 0)
            })
            && kept
                .eyes
                .cells
                .into_iter()
                .try_fold(1usize, usize::checked_mul)
                == Some(kept.eyes.away.len())
            && whole(parts, kept.parts.len())
            && (kept.parts.iter()).all(|part| part.reach as usize <= kept.reaches.len());
        holds
            .then_some(kept)
            .ok_or_else(|| format!("{}: it is damaged", path.display()))
    }

    fn rest(file: &mut Reader) -> std::io::Result<Self> {
        let tracer = take(file)?
            .try_into()
            .map_err(|_| io::Error::other("invalid card identifier"))?;
        let settings = take(file)?;
        let three = || std::io::Error::other("a place is not of three numbers");
        let low: [f32; 3] = take(file)?.try_into().map_err(|_| three())?;
        let cells: [u64; 3] = take(file)?.try_into().map_err(|_| three())?;
        let eyes = Eyes {
            low: Vec3::from_array(low),
            cells: cells.map(|side| side as usize),
            away: take(file)?,
        };
        let (models, through, cubes) = (take(file)?, take(file)?, take(file)?);
        let (tiles, parts, reaches): (Vec<Kind>, _, _) = (take(file)?, take(file)?, take(file)?);
        let mut first = vec![[0; 4]];
        for tile in &tiles {
            let [fine, coarse, parts, partial] = first[first.len() - 1];
            first.push([
                fine + tile.fine as usize,
                coarse + tile.coarse as usize,
                parts + tile.parts as usize,
                partial + tile.partial as usize,
            ]);
        }
        Ok(Self {
            tracer,
            settings,
            eyes,
            models,
            through,
            cubes,
            tiles,
            parts,
            reaches,
            misses: take(file)?,
            narrow: take(file)?,
            partial: take(file)?,
            fine: take(file)?,
            coarse: take(file)?,
            tint: take(file)?,
            first,
        })
    }

    /// The tile of number `at`, whole.
    pub fn tile(&self, at: usize, keep: bool) -> (Values, Rays) {
        let part = |lane: usize| self.first[at][lane]..self.first[at + 1][lane];
        let values = Values {
            fine: self.fine[part(0)].to_vec(),
            coarse: self.coarse[part(1)].to_vec(),
            tint: self.tint[part(1)].to_vec(),
        };
        (values, if keep { self.rays(at) } else { Rays::default() })
    }

    fn rays(&self, at: usize) -> Rays {
        let parts = self.parts[self.first[at][2]..self.first[at + 1][2]].iter();
        let around = |part: &Cube| Around {
            low: part.low,
            high: part.high,
            reach: (part.reach.checked_sub(1)).map(|reach| Box::new(self.reaches[reach as usize])),
        };
        Rays {
            cubes: parts.map(|part| (part.cube, around(part))).collect(),
            // Only keep searches actually run for this scene. The inherited
            // tile still has all the bounds required for another tile comparison.
            misses: Vec::new(),
            narrow: Vec::new(),
            fine: self.partial[self.first[at][3]..self.first[at + 1][3]].to_vec(),
            uncertain: self.tiles[at].uncertain != 0,
        }
    }

    /// For each tile of each of the scene's charts the number of the one here with the same values, where that is known.
    /// `reach`: how far the light's rays go in all; `beside`: how far from a point the faces are that are asked for its eyes.
    pub fn taken(
        &self,
        by: &Compared<'_, '_>,
        reach: f32,
        beside: f32,
    ) -> Result<(Taken<'_>, Differs), String> {
        if self.tracer != by.traced.tracer() {
            return Err("the earlier bake used another kind of card or driver".into());
        }
        let bits = |settings: &[f32]| settings.iter().map(|one| one.to_bits()).collect::<Vec<_>>();
        if bits(&self.settings) != bits(by.settings) {
            return Err("the bake to take over from has other settings or another box".into());
        }
        if self.eyes.low != by.eyes.low || self.eyes.cells != by.eyes.cells {
            return Err("the bake to take over from has other cells for the eyes".into());
        }
        // Where each model's parts begin here.
        let mut firsts = vec![[0usize; 3]];
        for one in &self.models {
            let [faces, cubes, tiles] = firsts[firsts.len() - 1];
            firsts.push([
                faces + one.faces as usize,
                cubes + one.cubes as usize,
                tiles + one.tiles as usize,
            ]);
        }
        let mut held: HashMap<[u8; 16], Vec<usize>> = HashMap::new();
        for (at, one) in self.models.iter().enumerate().rev() {
            held.entry(one.digest).or_default().push(at);
        }
        let mut gone = vec![true; self.models.len()];
        let same: Vec<Option<usize>> = (by.scene.whole_models(by.threads).iter())
            .map(|digest| {
                let at = held.get_mut(digest)?.pop()?;
                gone[at] = false;
                Some(at)
            })
            .collect();
        let mut differs = Differs {
            removed: gone.iter().filter(|&&gone| gone).count(),
            added: same.iter().filter(|same| same.is_none()).count(),
            ..Differs::default()
        };
        let mut faces: Vec<[i16; 3]> = Vec::new();
        for (at, _) in gone.iter().enumerate().filter(|(_, gone)| **gone) {
            faces.extend(&self.cubes[firsts[at][1]..firsts[at + 1][1]]);
        }
        let removed = Tree::new(faces.clone());
        for (model, _) in by
            .models
            .iter()
            .zip(&same)
            .filter(|(_, same)| same.is_none())
        {
            faces.extend(by.cubes(model));
        }
        // To the light's rays, a face an eye looks through is another one too.
        let mut to_light = faces.clone();
        for (model, at) in by.models.iter().zip(&same) {
            let Some(at) = *at else { continue };
            let before = &self.through[firsts[at][0]..firsts[at + 1][0]];
            let turned: Vec<usize> = (by.faces(model).zip(before))
                .filter(|&(face, &before)| by.traced.through()[face] != (before != 0))
                .map(|(face, _)| face)
                .collect();
            differs.through += turned.len();
            to_light.extend(cubes_of(turned.iter().map(|&at| &by.scene.faces[at])));
        }
        let mut eyes = Vec::new();
        let mut new_eyes = Vec::new();
        let [w, h, _] = self.eyes.cells;
        for (at, (before, now)) in self.eyes.away.iter().zip(&by.eyes.away).enumerate() {
            if (*before == 0) != (*now == 0) {
                differs.cells += 1;
                let cell = [at % w, at / w % h, at / (w * h)].map(|k| k as f32 * CELL);
                let low = self.eyes.low + Vec3::from_array(cell);
                let high = low + Vec3::new(CELL, CELL, CELL);
                eyes.extend(cubes_between(cube_of(low), cube_of(high)));
                if *now == 0 {
                    new_eyes.extend(cubes_between(cube_of(low), cube_of(high)));
                }
            }
        }
        let [to_light, faces, eyes, new_eyes] = [to_light, faces, eyes, new_eyes].map(Tree::new);
        let parts = Parts::new();
        let unchanged = differs.removed == 0
            && differs.added == 0
            && differs.through == 0
            && differs.cells == 0
            && same
                .iter()
                .enumerate()
                .all(|(index, &at)| at == Some(index));
        let stays = |at: usize| {
            if unchanged {
                return true;
            }
            if self.tiles[at].uncertain != 0 {
                return false;
            }
            self.rays(at).cubes.iter().all(|(_, rays)| {
                if to_light.any(&|low, side| rays.apart(low, side) <= reach) {
                    return false;
                }
                if rays.reach.is_none() {
                    return true;
                }
                let near = |tree: &Tree, search, width| {
                    tree.any(&|low, side| rays.looked_at(&parts, low, side, width, search))
                };
                // A successful direction can lose its eye, gain a closer one, or have the path
                // to it changed, including the paths from nearby faces. A miss can only gain
                // an eye along its empty part or lose the face that ended the search.
                !near(&faces, Search::Found, beside)
                    && !near(&eyes, Search::Found, 0.0)
                    && !near(&removed, Search::Blocked, 0.0)
                    && !near(&new_eyes, Search::Blocked, 0.0)
                    && !near(&new_eyes, Search::Empty, 0.0)
            })
        };
        let taken = parallel(by.threads, by.models.len(), |index| {
            let charts = &by.charts[by.models[index].charts.clone()];
            let Some(at) = same[index] else {
                return Ok(charts
                    .iter()
                    .map(|chart| vec![None; chart.tiles.len()])
                    .collect());
            };
            let mut next = firsts[at][2];
            let mut taken: Vec<Vec<Option<usize>>> = Vec::new();
            for chart in charts {
                let mut of_chart = Vec::new();
                for tile in &chart.tiles {
                    let own = |texels: usize| match tile.from {
                        Some(_) => 0,
                        None => chart.sides.count() * texels,
                    };
                    let fits = next < firsts[at + 1][2]
                        && self.tiles[next].fine as usize == own(tile.fine.texels.len())
                        && self.tiles[next].coarse as usize == own(tile.coarse.texels.len());
                    if !fits {
                        return Err("the same model has other tiles in the bake to take over from");
                    }
                    of_chart.push(stays(next).then_some(next));
                    next += 1;
                }
                taken.push(of_chart);
            }
            if next != firsts[at + 1][2] {
                return Err("the same model has more tiles in the bake to take over from");
            }
            Ok(taken)
        });
        let mut taken = taken.into_iter().collect::<Result<Vec<_>, _>>()?.concat();
        let mut fine = HashMap::new();
        if !unchanged {
            for (i, chart) in taken.iter_mut().enumerate() {
                for (j, tile) in chart.iter_mut().enumerate() {
                    if let Some(at) = *tile
                        && self.tiles[at].partial > 0
                    {
                        // stays() established that no changed face or reachable cell
                        // can affect this tile. Revisit only the ties on the fine side.
                        fine.insert(
                            (i, j),
                            &self.partial[self.first[at][3]..self.first[at + 1][3]],
                        );
                        *tile = None;
                    }
                }
            }
        }
        let mut points = HashMap::with_capacity(self.misses.len() + self.narrow.len());
        for miss in &self.misses {
            if miss.still_empty(&removed, &new_eyes) {
                points.insert(&miss.point, None);
            }
        }
        for saved in &self.narrow {
            let paths = &saved.paths;
            if paths.still_empty(&removed, &new_eyes)
                && paths.still_seen(&faces, &eyes, &to_light, reach, beside)
            {
                points.insert(&paths.point, Some(&saved.view));
            }
        }
        Ok((
            Taken {
                tiles: taken,
                searches: Searches {
                    points,
                    fine,
                    skipped: Default::default(),
                },
            },
            differs,
        ))
    }
}

/// By how much two scenes differ.
#[derive(Clone, Copy, Debug, Default)]
pub struct Differs {
    /// The models only the finished bake's scene has, and those only the new one has.
    pub removed: usize,
    pub added: usize,
    /// Faces of the others that an eye looks through in one of the two alone.
    pub through: usize,
    /// Cells where an eye can be in one of the two alone.
    pub cells: usize,
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::bvh::{Bvh, Holes};
    use crate::card::{self, tests::CARD};
    use crate::charts::{Lattice, models, of_scene};
    use crate::eyes::tests::{around, level};
    use crate::paint::Gives;
    use crate::scene::Placed;
    use crate::shine::Shine;
    use crate::texels::{self, Meshes, Settings, Ways};
    use crate::volume::Box3;

    #[test]
    fn a_missed_eye_is_specific_to_the_whole_point_even_on_a_tied_tile() {
        let point = Point {
            at: Vec3::new(0.1, 0.1, 0.1),
            face: Vec3::new(0.0, 1.0, 0.0),
            normal: Vec3::new(0.0, 1.0, 0.0),
            ..Point::zeroed()
        };
        let mut reach = Reach::zeroed();
        reach.0[Search::Blocked as usize][0] = 8; // 1.26 m
        reach.0[Search::Empty as usize][63] = 32; // 5.02 m
        let mut tile = Rays::default();
        tile.went(point.at, Note::Tie);
        tile.went(point.at, Note::NoEyes(&point, &reach));
        assert!(tile.uncertain && tile.cubes.is_empty());
        let miss = tile.misses[0];
        let empty = Tree::new(Vec::new());
        let cubes = |x| Tree::new(vec![[x, 0, 0]]);
        assert!(!miss.still_empty(&cubes(1), &empty));
        assert!(miss.still_empty(&cubes(2), &empty));
        assert!(!miss.still_empty(&empty, &cubes(5)));
        assert!(miss.still_empty(&empty, &cubes(6)));
        let zero = Paths::new(&point, &Reach::zeroed());
        assert!(!zero.still_empty(&cubes(0), &empty));
        let misses = Searches {
            points: HashMap::from([(&miss.point, None)]),
            fine: HashMap::new(),
            skipped: Default::default(),
        };
        let mut view = View {
            eyes: 1,
            light: 0.5,
            ..View::default()
        };
        assert!(misses.restore(&point, &mut view));
        assert_eq!(view.eyes, 0);
        assert_eq!(view.light, 0.5);
        for word in 0..miss.point.len() {
            let mut other = miss.point;
            other[word] ^= 1;
            assert!(!misses.restore(&bytemuck::cast(other), &mut view));
        }
    }

    #[test]
    fn a_narrow_opening_needs_the_same_light_faces_and_eye_cells() {
        let point = Point {
            at: Vec3::new(0.1, 0.1, 0.1),
            ..Point::zeroed()
        };
        let mut reach = Reach::zeroed();
        reach.0[Search::Found as usize][10] = 32; // 5.02 m
        let paths = Paths::new(&point, &reach);
        let empty = Tree::new(Vec::new());
        let at = |x| Tree::new(vec![[x, 0, 0]]);
        let same = |faces, eyes, light| paths.still_seen(&faces, &eyes, &light, 3.1, 1.1);
        assert!(same(at(7), at(6), at(4)));
        assert!(!same(at(6), at(6), at(4)));
        assert!(!same(at(7), at(5), at(4)));
        assert!(!same(at(7), at(6), at(3)));
        assert!(paths.still_empty(&empty, &empty));
        let seen = View {
            eyes: 3,
            open: 0.125,
            ..View::default()
        };
        let searches = Searches {
            points: HashMap::from([(&paths.point, Some(&seen))]),
            fine: HashMap::new(),
            skipped: Default::default(),
        };
        let mut view = View::default();
        assert!(searches.restore(&point, &mut view));
        assert_eq!(view, seen);
    }

    #[test]
    fn a_tie_without_a_footprint_discards_the_whole_tile() {
        let mut rays = Rays::default();
        let at = Vec3::default();
        let reach = Reach::zeroed();
        rays.went(at, Note::Eyes(&reach));
        assert_eq!(rays.cubes.len(), 1);
        rays.went(at, Note::Tie);
        rays.add(at);
        rays.went(at, Note::Eyes(&reach));
        assert!(rays.uncertain && rays.cubes.is_empty());
    }

    #[test]
    fn the_three_kinds_of_eye_search_keep_their_own_reach() {
        let mut rays = Rays::default();
        let at = Vec3::default();
        let parts = Parts::new();
        let mut reach = Reach::zeroed();
        for (search, distance) in [
            (Search::Found, 3),
            (Search::Blocked, 9),
            (Search::Empty, 20),
        ] {
            reach.0[search as usize].fill(distance);
            rays.went(at, Note::Eyes(&reach));
            reach.0[search as usize].fill(0);
        }
        let around = &rays.cubes[0].1;
        let sees = |distance, search| {
            around.looked_at(&parts, Vec3::new(distance, 0.0, 0.0), 0.1, 0.0, search)
        };
        assert!(sees(0.25, Search::Found));
        assert!(!sees(1.0, Search::Found));
        assert!(sees(1.0, Search::Blocked));
        assert!(!sees(2.0, Search::Blocked));
        assert!(sees(2.0, Search::Empty));
        assert!(!sees(4.0, Search::Empty));
    }

    /// A scene of some models, each its faces.
    fn scene(parts: &[&[Face]]) -> Scene {
        let faces = parts.concat();
        let normal = |face: &Face| {
            let [a, b, c] = face.corners;
            let normal = (b - a).cross(c - a);
            [normal * (1.0 / normal.dot(normal).sqrt()); 3]
        };
        let mut first = 0;
        let placed = (0..).zip(parts).map(|(visual, part)| {
            first += part.len();
            Placed {
                visual,
                model: String::new(),
                surface: String::new(),
                material: String::new(),
                lod: 0,
                place: 0,
                first: first - part.len(),
                count: part.len(),
                thin: false,
                occludes: true,
            }
        });
        Scene {
            normals: faces.iter().map(normal).collect(),
            gives: vec![
                Gives {
                    back: 0.5,
                    through: 0.0,
                    tint: Vec3::new(1.2, 1.0, 0.7),
                };
                faces.len()
            ],
            lesser: Vec::new(),
            lesser_normals: Vec::new(),
            lesser_gives: Vec::new(),
            placed: placed.collect(),
            visuals: vec![Vec3::default(); parts.len()],
            occludes: vec![true; parts.len()],
            holes: Holes::default(),
            positions: Vec::new(),
            spawns: vec![Vec3::new(1.5, 0.0, 1.5)],
            digest: [0; 16],
            counts: BTreeMap::new(),
            faces,
        }
    }

    /// A box on a floor, its top drawn from above.
    fn crate_at([x, z]: [f32; 2], side: f32, height: f32) -> Vec<Face> {
        let (low, high) = ([x, z], [x + side, z + side]);
        let mut faces = around(low, high, 0.0, height, true);
        faces.extend(level(low, high, height, true));
        faces
    }

    type Baked = (Vec<Vec<Values>>, Vec<Vec<Rays>>);

    /// Bakes a scene, from what `from` has when it is given; also how many tiles are baked and how many are taken over. What
    /// is left for the next one goes to `keep`.
    fn bake(scene: &Scene, from: Option<&Path>, keep: Option<&Path>) -> (Baked, [usize; 3]) {
        let near = Box3 {
            min: Vec3::new(-1.0, -1.0, -1.0),
            max: Vec3::new(41.0, 5.0, 41.0),
        };
        let lattice = Lattice {
            spacing: 0.1,
            near,
            step: 8.0,
        };
        let settings = Settings {
            full: 0.25,
            reach: 1.0,
            rays: 64,
            bounces: 2,
            lamps: 0,
            contact: 0.25,
            threads: 2,
            every: 1,
        };
        let eyes = Eyes::of(&scene.faces, &scene.holes, &scene.spawns, &near);
        let mut ways = Vec::new();
        let of_texels = Ways::new(&settings, &mut ways);
        let traced = card::Scene::new(
            &CARD,
            &scene.faces,
            &scene.gives,
            &scene.holes,
            &[],
            &eyes,
            &Shine::none(),
            &ways,
            2,
        )
        .unwrap();
        assert!(traced.through().contains(&true));
        let charts = of_scene(&scene.placed, &scene.faces, &[], &lattice, 2);
        let models = models(&scene.placed, &charts);
        let compared = Compared {
            scene,
            eyes: &eyes,
            traced: &traced,
            charts: &charts,
            models: &models,
            settings: &[1.0],
            threads: 2,
        };
        let kept = from.map(|path| Kept::read(path).unwrap());
        let taken = (kept.as_ref()).map(|kept| kept.taken(&compared, 3.1, 1.1).unwrap().0);
        let meshes = Meshes {
            faces: &scene.faces,
            normals: &scene.normals,
            gives: &scene.gives,
            lesser: &[],
            lesser_normals: &[],
            lesser_gives: &[],
        };
        let file = keep.map(|file| file.with_extension("batches"));
        let mut checkpoint = file
            .as_ref()
            .map(|path| Checkpoint::open(path.clone(), &compared, true).unwrap());
        let run = |checkpoint: Option<&mut Checkpoint>| {
            texels::bake(
                &charts,
                &scene.placed,
                &lattice,
                meshes,
                &Bvh::build(&scene.faces, Holes::default()),
                &traced,
                of_texels,
                &settings,
                None,
                keep.is_some(),
                taken.as_ref().map(|taken| &taken.searches),
                checkpoint,
                |chart, tile| {
                    Some(
                        kept.as_ref()?
                            .tile(taken.as_ref()?.tiles[chart][tile]?, keep.is_some()),
                    )
                },
                |_| (),
            )
            .unwrap()
        };
        let baked = run(checkpoint.as_mut());
        drop(checkpoint);
        if let Some(path) = file {
            let mut reopened = Checkpoint::open(path, &compared, true).unwrap();
            let recovered = run(Some(&mut reopened));
            assert_eq!(baked, recovered);
            reopened.finish().unwrap();
        }
        if let Some(path) = keep {
            Kept::write(path, &compared, &baked.0, &baked.1).unwrap();
        }
        let all: Vec<_> = taken
            .iter()
            .flat_map(|taken| &taken.tiles)
            .flatten()
            .collect();
        let over = all.iter().filter(|taken| taken.is_some()).count();
        let fine = taken.as_ref().map_or(0, |one| one.searches.unaffected());
        (baked, [all.len() - over, over, fine])
    }

    #[test]
    fn a_tied_floor_with_a_distant_model_added() {
        let floor = level([0.0, 0.0], [8.0, 8.0], 0.0, true);
        let shelf = level([3.0, 3.0], [4.0, 4.0], 0.08, false);
        let distant = crate_at([32.0, 32.0], 0.6, 0.9);
        let make = |added| {
            let mut pieces: Vec<&[Face]> = vec![&floor, &shelf, &shelf];
            if added {
                pieces.push(&distant);
            }
            let mut layout = scene(&pieces);
            // Coincident geometry that would give back different amounts of light.
            for face in &mut layout.gives[4..6] {
                face.back = 0.2;
            }
            layout
        };
        let path = std::env::temp_dir().join(format!("ao-ties-{}", std::process::id()));
        let (original, _) = bake(&make(false), None, Some(&path));
        assert!(
            original
                .1
                .iter()
                .flatten()
                .any(|rays| !rays.fine.is_empty())
        );
        let next = make(true);
        let (whole, _) = bake(&next, None, None);
        let (partial, [_, _, fine]) = bake(&next, Some(&path), None);
        assert!(fine > 0);
        assert_eq!(whole.0, partial.0);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_scene_baked_from_another_is_as_baked_whole() {
        // A hall of 40 m, on whose floor lie slabs that are drawn from under them only, so that an eye looks through them: there
        // the points look for eyes. A wall across it, with a door.
        let mut hall = level([0.0, 0.0], [40.0, 40.0], 0.0, true).to_vec();
        hall.extend(level([0.0, 0.0], [40.0, 40.0], 3.0, false));
        hall.extend(around([0.0, 0.0], [40.0, 40.0], 0.0, 3.0, false));
        hall.extend(around([20.0, 0.0], [20.2, 30.0], 0.0, 3.0, true));
        let slabs: Vec<Face> = (0..10)
            .flat_map(|at| {
                let [x, z] = [3.0 + 3.7 * at as f32, 5.0 + 7.0 * (at % 5) as f32];
                level([x, z], [x + 1.0, z + 1.0], 0.02, false)
            })
            .collect();
        let (one, another) = (
            crate_at([6.0, 8.0], 0.8, 1.2),
            crate_at([31.0, 33.0], 0.6, 0.9),
        );
        let (moved, high) = (
            crate_at([31.0, 32.0], 0.6, 0.9),
            crate_at([12.0, 25.0], 1.0, 2.0),
        );
        let path = std::env::temp_dir().join(format!("ao-bake-kept-{}", std::process::id()));
        let next = path.with_extension("next");
        let first = scene(&[&hall, &slabs, &one, &another]);
        bake(&first, None, Some(&path));
        for parts in [
            // As it was; one more; one less; one moved, and the models in another order.
            &[&hall, &slabs, &one, &another][..],
            &[&hall, &slabs, &one, &another, &high],
            &[&hall, &slabs, &another],
            &[&moved, &slabs, &one, &hall],
        ] {
            let parts: Vec<&[Face]> = parts.iter().map(|part| &part[..]).collect();
            let scene = scene(&parts);
            let (whole, _) = bake(&scene, None, None);
            let (from, [again, over, _]) = bake(&scene, Some(&path), Some(&next));
            assert_eq!(whole.0, from.0);
            assert!(over > 20, "{again} {over}");
            assert_eq!(
                again == 0,
                parts.len() == 4
                    && scene.faces.len() == first.faces.len()
                    && parts[0].len() == hall.len()
            );
            // What it leaves for the next one is as good.
            let (of_next, [again, _, _]) = bake(&scene, Some(&next), None);
            assert_eq!((whole.0, 0), (of_next.0, again));
        }
        // The intermediate is not a trusted source of new lighting. Reject even damage to an
        // otherwise readable value, a truncated checksum, or a size larger than the file.
        let mut bytes = std::fs::read(&path).unwrap();
        let value = bytes.len() - 33;
        bytes[value] ^= 0x80;
        std::fs::write(&path, &bytes).unwrap();
        assert!(Kept::read(&path).is_err());
        bytes[value] ^= 0x80;
        std::fs::write(&path, &bytes[..bytes.len() - 1]).unwrap();
        assert!(Kept::read(&path).is_err());
        bytes[8..16].copy_from_slice(&u64::MAX.to_le_bytes());
        std::fs::write(&path, &bytes).unwrap();
        assert!(Kept::read(&path).is_err());
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_file(&next).unwrap();
    }

    #[test]
    fn a_part_holds_every_direction_the_card_counts_to_it() {
        let parts = Parts::new();
        for at in 0..20_000 {
            let turn = at as f32 * 2.399_963;
            let y = 1.0 - (at as f32 + 0.5) / 10_000.0;
            let across = (1.0 - y * y).sqrt();
            let d = Vec3::new(across * turn.cos(), y, across * turn.sin());
            // As `note` in look.comp does it.
            let sum = d.x.abs() + d.y.abs() + d.z.abs();
            let [mut x, mut z] = [d.x / sum, d.z / sum];
            if d.y < 0.0 {
                [x, z] = [(1.0 - z.abs()).copysign(x), (1.0 - x.abs()).copysign(z)];
            }
            let square = [x, z].map(|k| (((k * 0.5 + 0.5) * SIDE as f32) as usize).min(SIDE - 1));
            let part = &parts.0[square[1] * SIDE + square[0]];
            assert!(part.middle.dot(d) >= part.cosine, "{d:?}");
        }
        assert!(parts.0.iter().all(|part| part.cosine > 0.8));
    }
}
