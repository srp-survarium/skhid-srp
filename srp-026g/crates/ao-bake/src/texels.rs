//! The texels' values: what each lattice point of a chart's tile sees from its surface.
//!
//! A fine texel holds the share of an even ambient light its surface point receives: of directions spread over the
//! half sphere about the surface's normal by their cosine, the open share, a face within `full` metres closing a
//! direction and one from `reach` on leaving it open (the grids' rule). A coarse texel holds the mean of the
//! blocked directions, weighted the same way, as its parts along the chart's two axes, and the open share by the faces
//! alone: what the lights' occlusion reads, the side the blockers are on and how much they close. A lamp's own light is
//! stopped by a face, whatever that face gives back of the light around it. It also holds the tint of the received share:
//! what the faces give back has their colour.
//!
//! With the map's own light ([`Light`]) it holds that in the tint's place, over the received share there. The light of a
//! coarse point has lost what stands near it, and the fine share that multiplies it in the game takes that away once more.
//! So it is divided by the share of the same points: near faces are in both and go out, what is left is the light there is
//! to be had there, which changes slowly, and the fine share puts the near faces back once, at their own size.
//!
//! A point under a triangle is on that triangle. A point only read from beside (a chart's ring) is where the
//! nearest triangle's plane continues, when a surface is there (the next chart's, which then holds the same value
//! at the same point), and else the nearest point of the chart's triangles.
//!
//! The game reads the texels with a bilinear filter, so a texel stands for the surface up to a spacing away from it along
//! either axis. A face can cover a part of that only from within √2 spacings. Where one is that near, what is under it (the
//! floor under a leaf) is dark and hardly seen, and what is beside it is seen and lit. So there a texel is the mean over
//! five points of that footprint, each as much as the filter takes of the texel there and as it is open: a covered
//! point is dark and says nothing of what is seen beside the cover. When all are closed the texel has no value of its
//! own and takes its neighbours'.

use std::f32::consts::SQRT_2;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use crate::bc6h::half;
use crate::bvh::{Bvh, Face, Holes, Sides};
use crate::card::{Own, Scene};
use crate::charts::{COARSE, Chart, Lattice, Rect, Texel, Tile};
use crate::join::{Comes, tint};
use crate::kept::{Checkpoint, Note, Rays, Searches};
use crate::look::{MANY, Point, View, Way, about, seeking};
use crate::math::Vec3;
use crate::paint::Gives;
use crate::scene::Placed;
use crate::threads::parallel;
use crate::verify::Model;

#[derive(Clone, Copy, Debug)]
pub struct Settings {
    /// A face nearer than this closes its direction in full, metres.
    pub full: f32,
    /// A face from here on leaves it open, metres.
    pub reach: f32,
    /// Directions a point.
    pub rays: usize,
    /// How many faces after one another give light back ([`Way::bounces`]).
    pub bounces: u32,
    /// How many faces after one another the map's own light is followed over ([`Way::lamps`]); 0: it is not baked.
    pub lamps: u32,
    /// How far the contact shade goes, metres ([`Way::contact`]).
    pub contact: f32,
    pub threads: usize,
    /// Every which tile to bake: 1 for all of them, more to time and compare a sample.
    pub every: usize,
}

impl Settings {
    /// Whether a tile is among those baked: the same ones in every project of a level.
    fn picks(&self, chart: &Chart, tile: &Tile) -> bool {
        let [u, v] = tile.at.map(i32::unsigned_abs);
        (chart.triangles.len() + chart.triangles[0] as usize + (7 * u + 13 * v) as usize)
            .is_multiple_of(self.every)
    }
}

/// A tile's values, in its rectangles' order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Values {
    /// The received share, 255 all of it.
    pub fine: Vec<u8>,
    /// The blocked directions' mean along the chart's u and v (`128 + 127 * part`), and the open share by the faces alone.
    pub coarse: Vec<[u8; 3]>,
    /// The red, green and blue of the received share for a brightness of 1, half floats: a coarse texel's each.
    pub tint: Vec<[u16; 3]>,
}

/// `count` unit vectors over the half sphere about +z, as many a solid angle as its cosine to z (a Fibonacci spiral
/// on the disc, lifted).
pub fn hemisphere(count: usize) -> Vec<Vec3> {
    let golden = std::f64::consts::PI * (3.0 - 5f64.sqrt());
    (0..count)
        .map(|index| {
            let radius = ((index as f64 + 0.5) / count as f64).sqrt();
            let turn = golden * index as f64;
            Vec3::new(
                (turn.cos() * radius) as f32,
                (turn.sin() * radius) as f32,
                (1.0 - radius * radius).sqrt() as f32,
            )
        })
        .collect()
}

/// A surface point to bake.
#[derive(Clone, Copy, Debug)]
struct Place {
    at: Vec3,
    /// The surface's normal there as the game shades it, unit, on the face's outer side.
    normal: Vec3,
    /// The face's own normal, unit.
    face: Vec3,
}

impl Place {
    /// The same place on the face's other side.
    fn turned(self) -> Self {
        Self {
            normal: self.normal * -1.0,
            face: self.face * -1.0,
            ..self
        }
    }
}

/// How far off its face a point's rays start, metres.
const LIFT: f32 = 0.002;

/// The texels of a rectangle of `size` in whose footprints the point `at` of [`Baker::between`] is, each with how much a
/// read there takes of it.
fn beside(at: [usize; 2], lower: [bool; 2], size: [u8; 2]) -> impl Iterator<Item = (usize, f32)> {
    let along = move |k: usize| {
        // Between the texels before it and its own: a quarter of the way from the nearer.
        let shares = if lower[k] { [0.25, 0.75] } else { [0.75, 0.25] };
        [(at[k].checked_sub(1), shares[0]), (Some(at[k]), shares[1])]
            .into_iter()
            .filter_map(|(texel, share)| Some((texel?, share)))
            .filter(move |&(texel, _)| texel < usize::from(size[k]))
    };
    along(1).flat_map(move |(v, across)| {
        along(0).map(move |(u, share)| (v * usize::from(size[0]) + u, across * share))
    })
}

/// [`beside`] of a point by its index in [`Baker::between`]'s: the texels of both sides, the front's first.
fn in_footprints(
    index: usize,
    lower: [bool; 2],
    size: [u8; 2],
) -> impl Iterator<Item = (usize, f32)> {
    let [width, height] = size.map(|side| usize::from(side) + 1);
    let (back, index) = (index / (width * height), index % (width * height));
    let texels = usize::from(size[0]) * usize::from(size[1]);
    beside([index % width, index / width], lower, size)
        .map(move |(texel, share)| (back * texels + texel, share))
}

/// A triangle of a chart seen along the chart's axis, with what a point on it needs.
struct Seen<'a> {
    face: &'a Face,
    normals: &'a [Vec3; 3],
    axis: usize,
}

impl Seen<'_> {
    fn flat(&self, corner: Vec3) -> [f32; 2] {
        let c = corner.array();
        [c[(self.axis + 1) % 3], c[(self.axis + 2) % 3]]
    }

    /// The weights of its corners at `(u, v)`; `None` for a triangle with no area along the axis.
    fn weights(&self, p: [f32; 2]) -> Option<[f32; 3]> {
        let [a, b, c] = self.face.corners.map(|corner| self.flat(corner));
        let edge = |q: [f32; 2], r: [f32; 2], p: [f32; 2]| {
            (r[0] - q[0]) * (p[1] - q[1]) - (r[1] - q[1]) * (p[0] - q[0])
        };
        let area = edge(a, b, c);
        (area != 0.0).then(|| {
            [
                edge(b, c, p) / area,
                edge(c, a, p) / area,
                edge(a, b, p) / area,
            ]
        })
    }

    /// The point of the triangle's plane over `(u, v)` by its corners' weights there, and the point of the triangle
    /// itself nearest to it.
    fn points(&self, p: [f32; 2]) -> Option<(Vec3, Place)> {
        let weights = self.weights(p)?;
        let [a, b, c] = self.face.corners;
        let plane = a * weights[0] + b * weights[1] + c * weights[2];
        // The nearest place of the triangle itself, each weight a little over 0: a point on its very edge is on the
        // plane of whatever meets it there (a floor's edge on its wall), and its rays would start inside that face.
        let (held, _) = self.nearest(p)?;
        let held = held.map(|w| w.max(1e-3));
        let sum = held[0] + held[1] + held[2];
        Some((plane, self.place(held.map(|w| w / sum))))
    }

    /// Its place by its corners' weights.
    fn place(&self, held: [f32; 3]) -> Place {
        let [a, b, c] = self.face.corners;
        let at = a * held[0] + b * held[1] + c * held[2];
        let face = (b - a).cross(c - a);
        let face = face * (1.0 / face.dot(face).sqrt());
        let shaded =
            self.normals[0] * held[0] + self.normals[1] * held[1] + self.normals[2] * held[2];
        let length = shaded.dot(shaded).sqrt();
        let mut normal = if length > 1e-6 {
            shaded * (1.0 / length)
        } else {
            face
        };
        if normal.dot(face) < 0.0 {
            normal = normal * -1.0;
        }
        // A shaded normal that lies in the face's plane or under it would send every direction into the face.
        if normal.dot(face) < 0.2 {
            normal = face;
        }
        Place { at, normal, face }
    }

    /// The weights of the triangle's place nearest to `(u, v)`, along the axis, and how far off that is: 0 inside.
    fn nearest(&self, p: [f32; 2]) -> Option<([f32; 3], f32)> {
        let weights = self.weights(p)?;
        if weights.iter().all(|&w| w >= 0.0) {
            return Some((weights, 0.0));
        }
        let corners = self.face.corners.map(|corner| self.flat(corner));
        (0..3)
            .map(|from| {
                let to = (from + 1) % 3;
                let [a, b] = [corners[from], corners[to]];
                let (edge, off) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
                let along =
                    (off[0] * edge[0] + off[1] * edge[1]) / (edge[0] * edge[0] + edge[1] * edge[1]);
                let along = along.clamp(0.0, 1.0);
                let apart = [0, 1].map(|k| off[k] - along * edge[k]);
                let mut weights = [0.0; 3];
                (weights[from], weights[to]) = (1.0 - along, along);
                (weights, apart[0].hypot(apart[1]))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// How far `(u, v)` is outside the triangle, along the axis; 0 inside.
    fn outside(&self, p: [f32; 2]) -> f32 {
        self.nearest(p).map_or(f32::INFINITY, |(_, apart)| apart)
    }
}

/// A triangle's box along its chart's axis.
struct Around {
    triangle: u32,
    low: [f32; 2],
    high: [f32; 2],
}

impl Around {
    /// Of a tile's triangles.
    fn all<'m>(triangles: &[u32], of: impl Fn(u32) -> Seen<'m>) -> Vec<Self> {
        let around = |&triangle: &u32| {
            let seen = of(triangle);
            let [a, b, c] = seen.face.corners.map(|corner| seen.flat(corner));
            Self {
                triangle,
                low: [0, 1].map(|k| a[k].min(b[k]).min(c[k])),
                high: [0, 1].map(|k| a[k].max(b[k]).max(c[k])),
            }
        };
        triangles.iter().map(around).collect()
    }

    /// The triangle nearest to `(u, v)`, the first of equally near ones.
    fn nearest<'m>(all: &[Self], p: [f32; 2], of: impl Fn(u32) -> Seen<'m>) -> Option<Seen<'m>> {
        /// More than a distance is off by its rounding, metres.
        const ROUNDING: f32 = 1e-4;
        let mut nearest: Option<(f32, Seen<'m>)> = None;
        for one in all {
            let apart = [0, 1].map(|k| (one.low[k] - p[k]).max(p[k] - one.high[k]));
            let least = apart[0].max(apart[1]) - ROUNDING;
            if nearest.as_ref().is_some_and(|(best, _)| least > *best) {
                continue;
            }
            let seen = of(one.triangle);
            let apart = seen.outside(p);
            if (nearest.as_ref()).is_none_or(|(best, _)| apart.total_cmp(best).is_lt()) {
                nearest = Some((apart, seen));
            }
        }
        nearest.map(|(_, seen)| seen)
    }
}

/// What a ring point's probe finds of the surface continuing there: a front face within this far of the plane,
/// metres.
const CONTINUES: f32 = 0.02;

/// A surface's triangles and their corners' normals, in the mesh's order.
#[derive(Clone, Copy)]
pub struct Mesh<'a> {
    faces: &'a [Face],
    normals: &'a [[Vec3; 3]],
    gives: &'a [Gives],
}

/// The scene's triangles: the detailed level's, which occlude, and the less detailed levels'.
#[derive(Clone, Copy)]
pub struct Meshes<'a> {
    pub faces: &'a [Face],
    pub normals: &'a [[Vec3; 3]],
    /// What each triangle gives back of the light on it.
    pub gives: &'a [Gives],
    pub lesser: &'a [Face],
    pub lesser_normals: &'a [[Vec3; 3]],
    pub lesser_gives: &'a [Gives],
}

/// The ways the points of a texel's footprint look, among a scene's: its own point, and the four beside it ([`LOWER`]).
#[derive(Clone, Copy)]
struct Footprint {
    own: u32,
    beside: [u32; 4],
}

/// The ways the points of the texels look: only the coarse ones' ask for the map's own light.
#[derive(Clone, Copy)]
pub struct Ways {
    fine: Footprint,
    coarse: Footprint,
}

/// How a coarse texel holds the map's own light.
#[derive(Clone, Copy)]
pub struct Light<'a> {
    /// What the texel at this place of a surface, with this normal, holds of what comes there; `None`: its neighbours' value.
    pub holds: &'a (dyn Fn(Vec3, Vec3, &Comes) -> Option<Vec3> + Sync),
}

impl Ways {
    /// Puts them among a scene's `ways`.
    pub fn new(settings: &Settings, ways: &mut Vec<Way>) -> Self {
        let many = hemisphere(MANY);
        let mut footprint = |lamps: u32| {
            let mut add = |directions: Vec<Vec3>| {
                let eyes = seeking(&directions, &many);
                ways.push(Way {
                    directions,
                    over: 0.02,
                    full: settings.full,
                    reach: settings.reach,
                    eyes,
                    bounces: settings.bounces,
                    lamps,
                    contact: settings.contact,
                    about: about(),
                });
                ways.len() as u32 - 1
            };
            Footprint {
                own: add(hemisphere(settings.rays)),
                // A quarter as many each, turned from one another's.
                beside: [0, 1, 2, 3].map(|turn| {
                    let (sin, cos) = (1.0 + turn as f32).sin_cos();
                    let turned =
                        |d: Vec3| Vec3::new(d.x * cos - d.y * sin, d.x * sin + d.y * cos, d.z);
                    add(hemisphere(settings.rays / 4)
                        .into_iter()
                        .map(turned)
                        .collect())
                }),
            }
        };
        Self {
            fine: footprint(0),
            coarse: footprint(settings.lamps),
        }
    }

    /// Points spread evenly over the drawn sides of the scene's surfaces, one to `each` square metres, that look as a coarse
    /// texel's own.
    pub fn spread(
        &self,
        placed: &[Placed],
        meshes: &Meshes<'_>,
        holes: &Holes,
        each: f32,
    ) -> Vec<Point> {
        let mut points = Vec::new();
        let (mut area, mut count) = (0.0, 0.0f64);
        for one in placed.iter().filter(|one| one.lod == 0 && one.occludes) {
            let Mesh { faces, normals, .. } = meshes.of(one);
            for (face, normals) in faces.iter().zip(normals) {
                let [a, b, c] = face.corners;
                let cross = (b - a).cross(c - a);
                area += 0.5 * cross.dot(cross).sqrt() / each;
                while area >= 1.0 {
                    area -= 1.0;
                    // Over the unit square evenly, however many there are; its far half folded onto the triangle.
                    count += 1.0;
                    let [u, v] =
                        [0.754_877_666_2, 0.569_840_291].map(|step| (count * step).fract() as f32);
                    let [u, v] = if u + v > 1.0 {
                        [1.0 - u, 1.0 - v]
                    } else {
                        [u, v]
                    };
                    if face.skin.stops(holes, u, v) == 0.0 {
                        continue;
                    }
                    let seen = Seen {
                        face,
                        normals,
                        axis: 0,
                    };
                    let place = seen.place([1.0 - u - v, u, v]);
                    let mut add = |place: Place| {
                        points.push(Point {
                            at: place.at + place.face * LIFT,
                            skip: 0.0,
                            normal: place.normal,
                            way: self.coarse.own,
                            face: place.face,
                            model: 0,
                        });
                    };
                    add(place);
                    if face.sides == Sides::Both {
                        add(place.turned());
                    }
                }
            }
        }
        points
    }
}

/// The surfaces whose triangles a ray can meet: the scene's, or those of models that are not among its faces.
fn met(placed: &[Placed], occludes: bool) -> impl Iterator<Item = &Placed> {
    (placed.iter()).filter(move |one| one.lod == 0 && one.occludes == occludes)
}

/// The models that are not among the scene's faces: only their own points meet them.
pub fn own_models(placed: &[Placed], meshes: &Meshes<'_>) -> Vec<Own> {
    // A placed model's surfaces are a run of the placed ones.
    let own: Vec<&Placed> = met(placed, false).collect();
    own.chunk_by(|a, b| a.visual == b.visual)
        .map(|run| {
            let meshes = || run.iter().map(|one| meshes.of(one));
            Own {
                model: number(run[0]),
                faces: meshes().flat_map(|mesh| mesh.faces).copied().collect(),
                gives: meshes().flat_map(|mesh| mesh.gives).copied().collect(),
            }
        })
        .collect()
}

/// The records a finished bake has of the scene's faces and, after them, of the [`own_models`]'.
pub fn records(placed: &[Placed], bake: &Model) -> Vec<u32> {
    let surfaces = met(placed, true).chain(met(placed, false));
    let of = |one: &Placed| {
        let (visual, place) = (one.visual, one.place);
        (0..one.count as u32).map(move |triangle| bake.record(visual, 0, place, triangle))
    };
    surfaces.flat_map(of).collect()
}

/// The number of a surface's model among [`own_models`].
fn number(placed: &Placed) -> u32 {
    placed.visual + 1
}

/// One of a tile's two rectangles of texels, and how its points look.
struct Rectangle<'a> {
    chart: &'a Chart,
    tile: &'a Tile,
    rect: &'a Rect,
    mesh: Mesh<'a>,
    spacing: f32,
    skip: f32,
    /// 0: the surface is among the scene's.
    model: u32,
    ways: Footprint,
}

impl Rectangle<'_> {
    fn asks<'p>(&self, places: &'p [Option<Place>], way: u32) -> Asked<'p> {
        Asked {
            places,
            way,
            skip: self.skip,
            model: self.model,
        }
    }

    /// The axes its texels run along, of the chart's.
    fn axes(&self) -> [usize; 2] {
        [1, 2].map(|next| (usize::from(self.chart.axis) + next) % 3)
    }
}

/// Places that look the same way.
struct Asked<'p> {
    places: &'p [Option<Place>],
    way: u32,
    skip: f32,
    model: u32,
}

impl Asked<'_> {
    fn point(&self, place: &Place) -> Point {
        Point {
            at: place.at + place.face * LIFT,
            skip: self.skip,
            normal: place.normal,
            way: self.way,
            face: place.face,
            model: self.model,
        }
    }
}

/// What the places of each of `asked` see; `note` is told how far one of the lot of that number looked for its eyes.
fn look(
    scene: &Scene<'_>,
    asked: &[Asked<'_>],
    keep: bool,
    searches: Option<&Searches<'_>>,
    mut note: impl FnMut(usize, usize, Vec3, Note<'_>),
) -> Vec<Vec<Option<View>>> {
    let points: Vec<Point> = asked
        .iter()
        .flat_map(|asked| {
            asked
                .places
                .iter()
                .flatten()
                .map(|place| asked.point(place))
        })
        .collect();
    let views = if keep {
        let lots: Vec<[u32; 2]> = (asked.iter().enumerate())
            .flat_map(|(lot, asked)| {
                asked
                    .places
                    .iter()
                    .enumerate()
                    .filter_map(move |(i, point)| point.as_ref().map(|_| [lot as u32, i as u32]))
            })
            .collect();
        scene.look_noting(&points, true, None, |at, what| {
            let [lot, i] = lots[at];
            note(lot as usize, i as usize, points[at].at, what)
        })
    } else {
        scene.look_noting(&points, false, searches, |_, _| ())
    };
    let mut views = views.into_iter();
    asked
        .iter()
        .map(|asked| {
            let view = |place: &Option<Place>| place.and_then(|_| views.next());
            asked.places.iter().map(view).collect()
        })
        .collect()
}

/// The points beside a texel's own, along u and along v: a quarter of a spacing to either side, so four a texel, evenly
/// spread. Whether each of the four is on the lower side.
const LOWER: [[bool; 2]; 4] = [[false, false], [true, false], [false, true], [true, true]];

/// What the points of a texel's footprint add up to, each as much as it counts.
#[derive(Clone, Copy, Default)]
struct Mean {
    weight: f32,
    sum: Lit,
}

impl Mean {
    /// Adds a point of which the filter takes `share`: as much as it is open.
    fn add(&mut self, share: f32, view: &View) {
        let (weight, one) = (share * view.open, Lit::from(view));
        self.weight += weight;
        self.sum.light += weight * one.light;
        self.sum.colour = self.sum.colour + one.colour * weight;
        self.sum.blocked = self.sum.blocked + one.blocked * weight;
        self.sum.shine = self.sum.shine + one.shine * weight;
        self.sum.sky += weight * one.sky;
        self.sum.open += weight * one.open;
    }

    fn texel(&self) -> Option<Lit> {
        let scale = 1.0 / self.weight;
        (self.weight > 0.0).then(|| Lit {
            light: self.sum.light * scale,
            colour: self.sum.colour * scale,
            blocked: self.sum.blocked * scale,
            shine: self.sum.shine * scale,
            sky: self.sum.sky * scale,
            open: self.sum.open * scale,
        })
    }
}

/// What a texel holds, before it is made bytes.
#[derive(Clone, Copy, Default)]
struct Lit {
    light: f32,
    colour: Vec3,
    blocked: Vec3,
    /// The map's own, and the share of the directions that reach the sky.
    shine: Vec3,
    sky: f32,
    /// By the faces alone.
    open: f32,
}

impl From<&View> for Lit {
    fn from(view: &View) -> Self {
        Self {
            light: view.light,
            colour: view.colour,
            blocked: view.blocked,
            shine: view.shine,
            sky: view.sky,
            open: view.open,
        }
    }
}

/// A tie can change the light returned by a ray on a different acceleration
/// structure. A point between texels can matter to every footprint touching it.
#[derive(Default, Clone)]
struct Ties {
    any: bool,
    fine: Vec<usize>,
}

impl Ties {
    fn mark(&mut self, rectangle: usize, point: usize, between: Option<([bool; 2], [u8; 2])>) {
        self.any = true;
        if rectangle.is_multiple_of(2) {
            if let Some((lower, size)) = between {
                self.fine
                    .extend(in_footprints(point, lower, size).map(|(i, _)| i));
            } else {
                self.fine.push(point);
            }
        }
    }

    fn keep(&self, rays: &mut Rays, lit: &[Option<Lit>], sides: Sides) {
        if !self.any || rays.uncertain {
            return;
        }
        // Keep both sides together. A short tile costs less to trace than to
        // carry its full precision values and all of its visibility bounds.
        if sides == Sides::Both || lit.len() < 128 {
            rays.discard();
            return;
        }
        rays.fine = lit
            .iter()
            .map(|one| one.map_or(-1.0, |one| one.light))
            .collect();
        for &i in &self.fine {
            rays.fine[i] = -1.0;
        }
    }
}

/// What the texels are baked against.
struct Baker<'a, 'c> {
    lattice: &'a Lattice,
    placed: &'a [Placed],
    meshes: Meshes<'a>,
    bvh: &'a Bvh,
    scene: &'a Scene<'c>,
    ways: Ways,
    light: Option<Light<'a>>,
    keep: bool,
    searches: Option<&'a Searches<'a>>,
}

impl<'a> Baker<'a, '_> {
    /// A tile's fine rectangle and its coarse one.
    fn rectangles(&self, chart: &'a Chart, tile: &'a Tile) -> [Rectangle<'a>; 2] {
        let surface = &self.placed[chart.surface as usize];
        // A less detailed mesh's points may lie under the detailed one's faces by what it leaves out.
        let skip = if surface.lod == 0 {
            0.0
        } else {
            2.0 * self.lattice.spacing_of(tile.level)
        };
        let sizes = [
            (&tile.fine, 0, self.ways.fine),
            (&tile.coarse, COARSE, self.ways.coarse),
        ];
        sizes.map(|(rect, coarser, ways)| Rectangle {
            chart,
            tile,
            rect,
            mesh: self.meshes.of(surface),
            spacing: self.lattice.spacing_of(tile.level + coarser),
            skip,
            model: if surface.occludes { 0 } else { number(surface) },
            ways,
        })
    }

    /// The values of some tiles.
    fn tiles(
        &self,
        tiles: &[(&'a Chart, &'a Tile)],
        indices: &[(usize, usize)],
    ) -> Vec<(Values, Rays)> {
        let rectangles: Vec<Rectangle<'_>> = tiles
            .iter()
            .flat_map(|(chart, tile)| self.rectangles(chart, tile))
            .collect();
        // A tile's: two rectangles.
        let mut rays = vec![Rays::default(); tiles.len()];
        let mut places: Vec<Vec<Option<Place>>> = (rectangles.iter().enumerate())
            .map(|(at, one)| self.points(one, &mut rays[at / 2]))
            .collect();
        let mut ties = vec![Ties::default(); tiles.len()];
        // When keeping another bake we need all its paths. Otherwise, each
        // saved fine texel needs neither its own rays nor its neighbours'.
        let cached = |i: usize| {
            if self.keep {
                return None;
            }
            self.searches?.fine.get(&indices[i]).copied()
        };
        for (i, one) in places.iter_mut().step_by(2).enumerate() {
            if let Some(saved) = cached(i) {
                assert_eq!(one.len(), saved.len());
                for (place, &value) in one.iter_mut().zip(saved) {
                    if value >= 0.0 {
                        *place = None;
                    }
                }
            }
        }
        let asked: Vec<_> = (rectangles.iter().zip(&places))
            .map(|(one, places)| one.asks(places, one.ways.own))
            .collect();
        let own = look(
            self.scene,
            &asked,
            self.keep,
            self.searches,
            |lot, point, at, reach| {
                if matches!(reach, Note::Tie) {
                    ties[lot / 2].mark(lot, point, None);
                } else {
                    rays[lot / 2].went(at, reach);
                }
            },
        );
        // Where a face can cover a part of a texel's footprint, the points beside its own.
        let near = |one: &Rectangle<'_>, own: &[Option<View>]| -> Vec<bool> {
            let near =
                |view: &Option<View>| view.is_some_and(|view| view.near < SQRT_2 * one.spacing);
            own.iter().map(near).collect()
        };
        let near: Vec<Vec<bool>> = (rectangles.iter().zip(&own))
            .map(|(one, own)| near(one, own))
            .collect();
        let beside: Vec<[Vec<Option<Place>>; 4]> = (rectangles.iter().enumerate())
            .zip(&near)
            .map(|((at, one), near)| {
                LOWER.map(|lower| {
                    if near.contains(&true) {
                        self.between(one, lower, near, &mut rays[at / 2])
                    } else {
                        Vec::new()
                    }
                })
            })
            .collect();
        let asked: Vec<_> = (rectangles.iter().zip(&beside))
            .flat_map(|(one, beside)| {
                let lots = beside.iter().zip(one.ways.beside);
                lots.map(|(places, way)| one.asks(places, way))
            })
            .collect();
        let beside = look(
            self.scene,
            &asked,
            self.keep,
            self.searches,
            |lot, point, at, reach| {
                let rect = lot / LOWER.len();
                if matches!(reach, Note::Tie) {
                    let lower = LOWER[lot % LOWER.len()];
                    ties[rect / 2].mark(rect, point, Some((lower, rectangles[rect].rect.size)));
                } else {
                    rays[rect / 2].went(at, reach);
                }
            },
        );
        let mut lit: Vec<Vec<Option<Lit>>> = (rectangles.iter().zip(&own).zip(&near))
            .zip(beside.chunks(LOWER.len()))
            .map(|(((one, own), near), beside)| footprints(one.rect, own, near, beside))
            .collect();
        for (i, one) in lit.iter_mut().step_by(2).enumerate() {
            if self.keep {
                ties[i].keep(&mut rays[i], one, tiles[i].0.sides);
            } else if let Some(saved) = cached(i) {
                // Fill from unrounded neighbours, including any changed ones.
                // Only the fine light channel is read by values().
                for (slot, &light) in one.iter_mut().zip(saved) {
                    if light >= 0.0 {
                        *slot = Some(Lit {
                            light,
                            ..Lit::default()
                        });
                    }
                }
            }
        }
        (rectangles
            .chunks(2)
            .zip(places.chunks(2))
            .zip(lit.chunks(2)))
        .map(|((rectangles, places), lit)| {
            let light = self.light.map(|light| (light, &places[1][..]));
            values([&rectangles[0], &rectangles[1]], [&lit[0], &lit[1]], light)
        })
        .zip(rays)
        .collect()
    }

    /// The surface points of a rectangle: one for each texel that is read, the front's and after them, on a surface drawn
    /// from both sides, the back's.
    fn points(&self, one: &Rectangle<'_>, rays: &mut Rays) -> Vec<Option<Place>> {
        let &Rectangle {
            chart,
            tile,
            rect,
            spacing,
            ..
        } = one;
        let Mesh { faces, normals, .. } = one.mesh;
        let axis = usize::from(chart.axis);
        let squares = (self.lattice.tile() / spacing).round() as i32;
        let of = |triangle: u32| Seen {
            face: &faces[triangle as usize],
            normals: &normals[triangle as usize],
            axis,
        };
        let around = Around::all(&tile.triangles, of);
        let sides: &[bool] = match chart.sides {
            Sides::Front | Sides::Paint => &[false],
            Sides::Both => &[false, true],
        };
        let mut out = Vec::with_capacity(sides.len() * rect.texels.len());
        for (&back, v) in sides
            .iter()
            .flat_map(|back| (0..rect.size[1]).map(move |v| (back, v)))
        {
            let side = |point: Place| if back { point.turned() } else { point };
            for u in 0..rect.size[0] {
                let texel =
                    rect.texels[usize::from(v) * usize::from(rect.size[0]) + usize::from(u)];
                let place = [0, 1].map(|k| {
                    let local = i32::from(rect.origin[k]) + i32::from([u, v][k]);
                    ((tile.at[k] * squares - 1 + local) as f32 + 0.5) * spacing
                });
                out.push(match texel {
                    Texel::Unused => None,
                    Texel::Covered(triangle) => {
                        of(triangle).points(place).map(|(_, point)| side(point))
                    }
                    Texel::Border => {
                        // The chart's triangle in this tile it is nearest to.
                        Around::nearest(&around, place, of)
                            .and_then(|seen| seen.points(place))
                            .map(|(plane, point)| {
                                let point = side(point);
                                // Where the triangle's plane continues: on a surface there (the next chart's), or not.
                                self.continues(plane, point, rays).unwrap_or(point)
                            })
                    }
                });
            }
        }
        if self.keep {
            out.iter().flatten().for_each(|place| rays.add(place.at));
        }
        out
    }

    /// The points beside the texels of a rectangle, on the side `lower` of each along u and v, and one lot more at the end
    /// where the first or last texel's footprint goes past it; the front's and after them the back's: on the chart's
    /// triangle there, or where its nearest one's plane continues on a surface; none where there is no surface, and none
    /// beside no texel of `asked`.
    fn between(
        &self,
        one: &Rectangle<'_>,
        lower: [bool; 2],
        asked: &[bool],
        rays: &mut Rays,
    ) -> Vec<Option<Place>> {
        let &Rectangle {
            chart,
            tile,
            rect,
            mesh,
            spacing,
            ..
        } = one;
        let squares = (self.lattice.tile() / spacing).round() as i32;
        let of = |triangle: u32| Seen {
            face: &mesh.faces[triangle as usize],
            normals: &mesh.normals[triangle as usize],
            axis: usize::from(chart.axis),
        };
        let first: [f32; 2] = core::array::from_fn(|k| {
            (tile.at[k] * squares - 1 + i32::from(rect.origin[k])) as f32
                + 0.5
                + if lower[k] { -0.25 } else { -0.75 }
        });
        let size: [usize; 2] = rect.size.map(|side| usize::from(side) + 1);
        // Which triangle each is under.
        let mut under: Vec<Option<u32>> = vec![None; size[0] * size[1]];
        for &triangle in &tile.triangles {
            let seen = of(triangle);
            let corners = seen.face.corners.map(|corner| seen.flat(corner));
            let span = |k: usize| {
                let along = corners.map(|corner| corner[k] / spacing - first[k]);
                let low = along.into_iter().fold(f32::INFINITY, f32::min).ceil();
                let high = along.into_iter().fold(f32::NEG_INFINITY, f32::max).floor();
                low.max(0.0) as i32..(high as i32 + 1).min(size[k] as i32)
            };
            for v in span(1) {
                for u in span(0) {
                    let place = [
                        (first[0] + u as f32) * spacing,
                        (first[1] + v as f32) * spacing,
                    ];
                    let under = &mut under[v as usize * size[0] + u as usize];
                    if under.is_none() && seen.outside(place) == 0.0 {
                        *under = Some(triangle);
                    }
                }
            }
        }
        let around = Around::all(&tile.triangles, of);
        let texels = rect.texels.len();
        let mut out = Vec::with_capacity(chart.sides.count() * under.len());
        for back in 0..chart.sides.count() {
            let asked = &asked[back * texels..][..texels];
            for (index, under) in under.iter().enumerate() {
                let at = [index % size[0], index / size[0]];
                let beside = beside(at, lower, rect.size).any(|(texel, _)| asked[texel]);
                let place = [0, 1].map(|k| (first[k] + at[k] as f32) * spacing);
                out.push(if beside {
                    self.on_surface(place, *under, &around, back == 1, of, rays)
                } else {
                    None
                });
            }
        }
        if self.keep {
            out.iter().flatten().for_each(|place| rays.add(place.at));
        }
        out
    }

    /// The point of a chart over `place`: on the triangle `under`, or where the plane of the nearest of its tile's
    /// continues on a surface.
    fn on_surface<'m>(
        &self,
        place: [f32; 2],
        under: Option<u32>,
        around: &[Around],
        back: bool,
        of: impl Fn(u32) -> Seen<'m>,
        rays: &mut Rays,
    ) -> Option<Place> {
        let side = |point: Place| if back { point.turned() } else { point };
        if let Some(triangle) = under {
            return of(triangle).points(place).map(|(_, point)| side(point));
        }
        let (plane, point) = Around::nearest(around, place, of)?.points(place)?;
        self.continues(plane, side(point), rays)
    }

    /// `point` moved to its triangle's plane at `plane`, when a surface continues it there.
    fn continues(&self, plane: Vec3, point: Place, rays: &mut Rays) -> Option<Place> {
        let origin = plane + point.face * CONTINUES;
        let direction = point.face * -1.0;
        let hit = self.bvh.nearest(origin, direction, 2.0 * CONTINUES);
        if self.keep && !rays.uncertain {
            rays.add(plane);
            if self.bvh.uncertain(origin, direction, 2.0 * CONTINUES, hit) {
                rays.discard();
            }
        }
        let hit = hit.filter(|hit| !hit.from_inside)?;
        Some(Place {
            at: plane + point.face * (CONTINUES - hit.distance),
            ..point
        })
    }
}

/// What the texels of a rectangle hold, from what their own points see and, for those `near` a face, the points beside
/// them ([`LOWER`]); `None` for one with no point, and for one whose points are all closed.
fn footprints(
    rect: &Rect,
    own: &[Option<View>],
    near: &[bool],
    beside: &[Vec<Option<View>>],
) -> Vec<Option<Lit>> {
    let mut means = vec![Mean::default(); own.len()];
    for (mean, view) in means.iter_mut().zip(own) {
        if let Some(view) = view {
            mean.add(1.0, view);
        }
    }
    for (views, lower) in beside.iter().zip(LOWER) {
        for (index, view) in views.iter().enumerate() {
            if let Some(view) = view {
                for (texel, share) in in_footprints(index, lower, rect.size) {
                    means[texel].add(share, view);
                }
            }
        }
    }
    (own.iter().zip(near).zip(&means))
        .map(|((own, &near), mean)| {
            let own = own.as_ref()?;
            if near {
                mean.texel()
            } else {
                Some(Lit::from(own))
            }
        })
        .collect()
}

/// A tile's bytes: its fine rectangle's texels and its coarse one's, with the coarse ones' places for the map's own light.
fn values(
    [fine, coarse]: [&Rectangle<'_>; 2],
    [lit, coarsely]: [&[Option<Lit>]; 2],
    light: Option<(Light<'_>, &[Option<Place>])>,
) -> Values {
    // A whole rectangle with no value is seen by no one; closed.
    let mut open: Vec<Option<[f32; 1]>> =
        lit.iter().map(|lit| lit.map(|lit| [lit.light])).collect();
    fill(&mut open, fine.rect, [0.0]);
    let axes = coarse.axes();
    let parts = |lit: Lit| {
        let blocked = lit.blocked.array();
        [blocked[axes[0]], blocked[axes[1]], lit.open]
    };
    let mut blocked: Vec<Option<[f32; 3]>> = coarsely.iter().map(|lit| lit.map(parts)).collect();
    fill(&mut blocked, coarse.rect, [0.0; 3]);
    // Where no light comes there is no tint: its neighbours'.
    let mut tints: Vec<Option<[f32; 3]>> = match light {
        None => coarsely
            .iter()
            .map(|lit| tint((*lit)?.colour).map(Vec3::array))
            .collect(),
        Some((light, places)) => (coarsely.iter().zip(places))
            .map(|(lit, place)| {
                let (lit, place) = ((*lit)?, (*place)?);
                let comes = Comes::over(lit.light, lit.colour, lit.open, lit.shine, lit.sky)?;
                (light.holds)(place.at, place.normal, &comes).map(Vec3::array)
            })
            .collect(),
    };
    fill(&mut tints, coarse.rect, [1.0; 3]);
    Values {
        fine: open
            .into_iter()
            .map(|open| open.map_or(0, |[open]| byte(open)))
            .collect(),
        coarse: blocked
            .into_iter()
            .map(|parts| {
                parts.map_or([128, 128, 0], |[u, v, open]| {
                    [signed(u), signed(v), byte(open)]
                })
            })
            .collect(),
        tint: tints
            .into_iter()
            .map(|tint| tint.unwrap_or([1.0; 3]).map(half))
            .collect(),
    }
}

/// [`fill_side`] for each side's values of a rectangle.
fn fill<const N: usize>(values: &mut [Option<[f32; N]>], rect: &Rect, fallback: [f32; N]) {
    for side in values.chunks_mut(rect.texels.len().max(1)) {
        let used = |index: usize| rect.texels[index] != Texel::Unused;
        fill_side(side, rect.size, used, fallback);
    }
}

/// Gives each texel of a rectangle that has no value (`None`: inside a solid) the mean of its neighbours' (of its
/// eight) that have, those beside a value first; one that never gets any (the whole rectangle is inside) is
/// `fallback`.
fn fill_side<const N: usize>(
    values: &mut [Option<[f32; N]>],
    size: [u8; 2],
    used: impl Fn(usize) -> bool,
    fallback: [f32; N],
) {
    let (width, height) = (i32::from(size[0]), i32::from(size[1]));
    loop {
        let before = values.to_vec();
        let mut changed = false;
        for index in 0..values.len() {
            if before[index].is_some() || !used(index) {
                continue;
            }
            let (x, y) = (index as i32 % width, index as i32 / width);
            let (mut sum, mut count) = ([0.0f32; N], 0.0f32);
            for (dx, dy) in [
                (-1, -1),
                (0, -1),
                (1, -1),
                (-1, 0),
                (1, 0),
                (-1, 1),
                (0, 1),
                (1, 1),
            ] {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx >= width || ny >= height {
                    continue;
                }
                if let Some(value) = before[(ny * width + nx) as usize] {
                    for lane in 0..N {
                        sum[lane] += value[lane];
                    }
                    count += 1.0;
                }
            }
            if count > 0.0 {
                values[index] = Some(sum.map(|sum| sum / count));
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    for (index, value) in values.iter_mut().enumerate() {
        if value.is_none() && used(index) {
            *value = Some(fallback);
        }
    }
}

fn byte(share: f32) -> u8 {
    (255.0 * share).round().clamp(0.0, 255.0) as u8
}

fn signed(part: f32) -> u8 {
    (128.0 + 127.0 * part).round().clamp(1.0, 255.0) as u8
}

impl<'a> Meshes<'a> {
    /// A placed surface's triangles and normals.
    pub fn of(&self, placed: &Placed) -> Mesh<'a> {
        Mesh {
            faces: placed.of(self.faces, self.lesser),
            normals: placed.of(self.normals, self.lesser_normals),
            gives: placed.of(self.gives, self.lesser_gives),
        }
    }
}

/// The tiles of each chart, and where their rays went when keeping the bake.
pub type Baked = (Vec<Vec<Values>>, Vec<Vec<Rays>>);

/// Every chart's tiles' values, in the charts' and tiles' order, and what their rays were; a tile that reads another's texels
/// has none. Those `kept` has, by the chart's number and the tile's in it, are taken as they are.
#[allow(clippy::too_many_arguments)]
pub fn bake<'a>(
    charts: &'a [Chart],
    placed: &'a [Placed],
    lattice: &'a Lattice,
    meshes: Meshes<'a>,
    bvh: &'a Bvh,
    scene: &'a Scene<'_>,
    ways: Ways,
    settings: &Settings,
    light: Option<Light<'a>>,
    keep: bool,
    searches: Option<&Searches<'_>>,
    mut checkpoint: Option<&mut Checkpoint>,
    kept: impl Fn(usize, usize) -> Option<(Values, Rays)>,
    progress: impl Fn(Progress) + Sync,
) -> std::io::Result<Baked> {
    let baker = Baker {
        lattice,
        placed,
        meshes,
        bvh,
        scene,
        ways,
        light,
        keep,
        searches,
    };
    let texels = |chart: &Chart, tile: &Tile| chart.sides.count() * tile.fine.texels.len();
    // A thread's turn is tiles that make about a piece of the card's work: a chart can be a whole ground.
    let mut turns: Vec<Vec<(usize, usize)>> = Vec::new();
    let mut values: Vec<Vec<Values>> = (charts.iter())
        .map(|chart| vec![Values::default(); chart.tiles.len()])
        .collect();
    let mut rays: Vec<Vec<Rays>> = (charts.iter())
        .map(|chart| vec![Rays::default(); chart.tiles.len()])
        .collect();
    let mut held = 0;
    for (index, chart) in charts.iter().enumerate() {
        for (at, tile) in chart.tiles.iter().enumerate() {
            if tile.from.is_some() || !settings.picks(chart, tile) {
                continue;
            }
            if let Some(kept) = kept(index, at) {
                (values[index][at], rays[index][at]) = kept;
                continue;
            }
            match turns.last_mut().filter(|_| held < TURN) {
                Some(turn) => turn.push((index, at)),
                None => {
                    turns.push(vec![(index, at)]);
                    held = 0;
                }
            }
            held += texels(chart, tile);
        }
    }
    let complete = match checkpoint.as_deref_mut() {
        Some(file) => file.restore(&turns, charts, &mut values, &mut rays)?,
        None => vec![false; turns.len()],
    };
    let todo: Vec<_> = (0..turns.len()).filter(|&turn| !complete[turn]).collect();
    let total = todo
        .iter()
        .flat_map(|&turn| &turns[turn])
        .map(|&(i, j)| texels(&charts[i], &charts[i].tiles[j]) as u64)
        .sum();
    if todo.len() < turns.len() {
        progress(Progress {
            done: 0,
            total,
            restored: turns.len() - todo.len(),
            elapsed: Duration::ZERO,
        });
    }
    // A partial write must be the last one. Keep the first error and stop starting new turns.
    let writer = checkpoint.map(|file| Mutex::new(Ok(file)));
    let done = AtomicU64::new(0);
    let started = Instant::now();
    let said = Mutex::new(started);
    let baked = parallel(settings.threads, todo.len(), |i| {
        if writer
            .as_ref()
            .is_some_and(|writer| writer.lock().unwrap().is_err())
        {
            return Vec::new();
        }
        let turn = todo[i];
        let tiles: Vec<_> = turns[turn]
            .iter()
            .map(|&(index, at)| (&charts[index], &charts[index].tiles[at]))
            .collect();
        let values = baker.tiles(&tiles, &turns[turn]);
        if let Some(writer) = &writer {
            let mut state = writer.lock().unwrap();
            if let Ok(file) = &mut *state
                && let Err(error) = file.save(turn, &values)
            {
                *state = Err(error);
            }
        }
        let len: usize = tiles.iter().map(|(chart, tile)| texels(chart, tile)).sum();
        let done = done.fetch_add(len as u64, Ordering::Relaxed) + len as u64;
        if let Ok(mut said) = said.try_lock()
            && said.elapsed() >= SAY
        {
            *said = Instant::now();
            progress(Progress {
                done,
                restored: 0,
                total,
                elapsed: started.elapsed(),
            });
        }
        values
    });
    if let Some(writer) = writer {
        writer.into_inner().unwrap()?;
    }
    for (turn, result) in todo.into_iter().zip(baked) {
        for (&(index, at), baked) in turns[turn].iter().zip(result) {
            (values[index][at], rays[index][at]) = baked;
        }
    }
    Ok((values, rays))
}

/// How many fine texels a thread takes at a time.
const TURN: usize = 1 << 15;

/// How often a long bake says how far it is.
const SAY: Duration = Duration::from_secs(10);

/// How far a bake is, in the fine texels of its tiles.
#[derive(Clone, Copy, Debug)]
pub struct Progress {
    pub restored: usize,
    pub done: u64,
    pub total: u64,
    pub elapsed: Duration,
}

impl std::fmt::Display for Progress {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.restored > 0 {
            return write!(
                f,
                "restored {} batches from checkpoint, {} fine texels left",
                self.restored, self.total
            );
        }
        let share = self.done as f64 / self.total.max(1) as f64;
        let elapsed = self.elapsed.as_secs_f64();
        write!(f, "{:.0} % in {elapsed:.0} s", 100.0 * share)?;
        if share > 0.01 {
            write!(f, ", about {:.0} s left", elapsed * (1.0 / share - 1.0))?;
        }
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::bvh::{Holes, Skin};
    use crate::card::tests::CARD;
    use crate::charts;
    use crate::eyes::Eyes;
    use crate::join::{Join, Means};
    use crate::lights::Source;
    use crate::look::Plain;
    use crate::shine::{MIRRORS, Shine, SkyMap, tests::under};
    use crate::volume::Box3;

    /// [`super::bake`] of a scene without alpha maps, whole.
    pub fn bake(
        charts: &[Chart],
        placed: &[Placed],
        lattice: &Lattice,
        meshes: Meshes<'_>,
        eyes: &Eyes,
        settings: &Settings,
    ) -> Vec<Vec<Values>> {
        let mut all = Vec::new();
        let ways = Ways::new(settings, &mut all);
        let own = own_models(placed, &meshes);
        let scene = Scene::new(
            &CARD,
            meshes.faces,
            meshes.gives,
            &Holes::default(),
            &own,
            eyes,
            &Shine::none(),
            &all,
            2,
        )
        .unwrap();
        let bvh = Bvh::build(meshes.faces, Holes::default());
        super::bake(
            charts,
            placed,
            lattice,
            meshes,
            &bvh,
            &scene,
            ways,
            settings,
            None,
            false,
            None,
            None,
            |_, _| None,
            |_| (),
        )
        .unwrap()
        .0
    }

    fn quad(a: Vec3, b: Vec3, c: Vec3, d: Vec3) -> [Face; 2] {
        [
            Face {
                corners: [a, b, c],
                skin: Skin::Solid,
                sides: Sides::Front,
            },
            Face {
                corners: [a, c, d],
                skin: Skin::Solid,
                sides: Sides::Front,
            },
        ]
    }

    #[test]
    fn a_tied_sample_recomputes_all_the_fine_texels_touching_it() {
        let lit = Some(Lit {
            light: 0.123_456,
            ..Lit::default()
        });
        let mut tile = vec![lit; 16 * 12];
        tile[45] = None;
        let mut rays = Rays::default();
        let mut ties = Ties::default();
        ties.mark(0, 32, None);
        ties.mark(1, 21, None);
        for lower in LOWER {
            ties.mark(0, 17 * 6 + 8, Some((lower, [16, 12])));
        }
        ties.keep(&mut rays, &tile, Sides::Front);
        for (i, &saved) in rays.fine.iter().enumerate() {
            let affected = [32, 45, 87, 88, 103, 104].contains(&i);
            assert_eq!(saved, if affected { -1.0 } else { 0.123_456 }, "texel {i}");
        }
        assert_eq!(rays.fine.len(), tile.len());
        ties.keep(&mut rays, &tile, Sides::Both);
        assert!(rays.uncertain && rays.fine.is_empty());
        ties.keep(&mut rays, &tile, Sides::Front);
        assert!(rays.uncertain && rays.fine.is_empty());
    }

    #[test]
    fn the_directions_are_spread_by_their_cosine() {
        let directions = hemisphere(256);
        assert!(
            directions
                .iter()
                .all(|d| (d.dot(*d) - 1.0).abs() < 1e-5 && d.z > 0.0)
        );
        // The mean of z under a cosine spread is 2/3, and the spread has no side.
        let mean = directions.iter().fold(Vec3::default(), |sum, &d| sum + d) * (1.0 / 256.0);
        assert!(
            (mean.z - 2.0 / 3.0).abs() < 0.01 && mean.x.abs() < 0.01 && mean.y.abs() < 0.01,
            "{mean:?}"
        );
    }

    #[test]
    fn a_place_beside_a_sliver_is_its_nearest_not_metres_along_it() {
        // 20 m long and a decimetre wide, seen from above (u is z, v is x).
        let face = Face {
            corners: [
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(0.0, 0.0, 0.1),
                Vec3::new(20.0, 0.0, 0.0),
            ],
            skin: Skin::Solid,
            sides: Sides::Front,
        };
        let normals = [Vec3::new(0.0, 1.0, 0.0); 3];
        let seen = super::Seen {
            face: &face,
            normals: &normals,
            axis: 1,
        };
        for (place, at) in [([-0.1, 5.0], 5.0), ([0.2, 5.0], 5.0), ([0.05, -0.1], 0.0)] {
            let (_, point) = seen.points(place).unwrap();
            assert!((point.at.x - at).abs() < 0.05, "{place:?} {:?}", point.at);
            assert!((0.0..=0.1).contains(&point.at.z));
        }
        assert!((seen.outside([-0.1, 5.0]) - 0.1).abs() < 1e-6);
        assert_eq!(seen.outside([0.05, 5.0]), 0.0);
    }

    #[test]
    fn a_floor_at_a_wall_gets_half_the_light_and_the_wall_is_on_its_blocked_side() {
        let v = Vec3::new;
        let mut faces = Vec::new();
        // A floor (y = 0, facing up) over x 0..8, z -4..4, and a wall (x = 0, facing +x) 8 m high.
        faces.extend(quad(
            v(0.0, 0.0, -4.0),
            v(0.0, 0.0, 4.0),
            v(8.0, 0.0, 4.0),
            v(8.0, 0.0, -4.0),
        ));
        faces.extend(quad(
            v(0.0, 0.0, -4.0),
            v(0.0, 8.0, -4.0),
            v(0.0, 8.0, 4.0),
            v(0.0, 0.0, 4.0),
        ));
        let normals: Vec<[Vec3; 3]> = faces
            .iter()
            .map(|face| {
                [(face.corners[1] - face.corners[0]).cross(face.corners[2] - face.corners[0]); 3]
            })
            .collect();
        let placed = vec![Placed {
            visual: 0,
            model: String::new(),
            surface: String::new(),
            material: String::new(),
            lod: 0,
            place: 0,
            first: 0,
            count: 4,
            thin: false,
            occludes: true,
        }];
        let lattice = Lattice {
            spacing: 0.25,
            near: Box3 {
                min: v(-10.0, -10.0, -10.0),
                max: v(10.0, 10.0, 10.0),
            },
            step: 8.0,
        };
        let charts = charts::of_scene(&placed, &faces, &[], &lattice, 2);
        let settings = Settings {
            full: 1.0,
            reach: 2.0,
            rays: 256,
            bounces: 0,
            lamps: 0,
            contact: 0.0,
            threads: 2,
            every: 1,
        };
        let meshes = Meshes {
            faces: &faces,
            normals: &normals,
            gives: &vec![Gives::default(); faces.len()],
            lesser: &[],
            lesser_normals: &[],
            lesser_gives: &[],
        };
        let nowhere = Eyes::nowhere();
        let values = bake(&charts, &placed, &lattice, meshes, &nowhere, &settings);
        // The floor's chart is seen along y: u is z, v is x. Its tile from (z 0, x 0).
        let floor = charts.iter().position(|chart| chart.axis == 1).unwrap();
        let at = charts[floor]
            .tiles
            .iter()
            .position(|tile| tile.at == [0, 0])
            .unwrap();
        let (tile, held) = (&charts[floor].tiles[at], &values[floor][at]);
        let fine = |z: u8, x: u8| {
            held.fine[usize::from(x - tile.fine.origin[1]) * usize::from(tile.fine.size[0])
                + usize::from(z - tile.fine.origin[0])]
        };
        // The tile's point 1 is the map's point 0 (12.5 cm from the wall); its point 21 is 5.1 m out.
        assert!((115..=150).contains(&fine(5, 1)), "{}", fine(5, 1));
        assert_eq!(fine(5, 21), 255);
        assert!(fine(5, 1) < fine(5, 3) && fine(5, 3) < fine(5, 6));
        // The ring's point under the wall's line (the tile's point 0, the map's -1) is the floor's edge.
        assert!(
            fine(5, 0).abs_diff(fine(5, 1)) < 40,
            "{} {}",
            fine(5, 0),
            fine(5, 1)
        );
        // Coarse points are 1 m apart: at the first, half a metre out, the blockers are towards -x (v), and the
        // wall closes a part; 5.5 m out nothing is blocked.
        let coarse = |z: u8, x: u8| {
            held.coarse[usize::from(x - tile.coarse.origin[1]) * usize::from(tile.coarse.size[0])
                + usize::from(z - tile.coarse.origin[0])]
        };
        let [along_z, along_x, open] = coarse(2, 1);
        assert!(
            along_x < 110 && along_z.abs_diff(128) < 6 && (140..235).contains(&open),
            "{along_z} {along_x} {open}"
        );
        assert_eq!(coarse(2, 6), [128, 128, 255]);
    }

    #[test]
    fn a_near_face_takes_the_light_away_once() {
        // Under an even sky a floor meets a red wall, and beside that a slab hangs 10 cm over it.
        let v = Vec3::new;
        let slab = |y: f32| {
            [
                v(0.8, y, -4.0),
                v(0.8, y, 4.0),
                v(1.2, y, 4.0),
                v(1.2, y, -4.0),
            ]
        };
        let [a, b, c, d] = slab(0.15);
        let [e, f, g, h] = slab(0.1);
        let mut faces = Vec::new();
        faces.extend(quad(
            v(0.0, 0.0, -4.0),
            v(0.0, 0.0, 4.0),
            v(8.0, 0.0, 4.0),
            v(8.0, 0.0, -4.0),
        ));
        faces.extend(quad(
            v(0.0, 0.0, -4.0),
            v(0.0, 3.0, -4.0),
            v(0.0, 3.0, 4.0),
            v(0.0, 0.0, 4.0),
        ));
        faces.extend(quad(a, b, c, d));
        faces.extend(quad(e, h, g, f));
        faces.extend(quad(a, e, f, b));
        faces.extend(quad(c, g, h, d));
        let normals: Vec<[Vec3; 3]> = faces
            .iter()
            .map(|face| {
                [(face.corners[1] - face.corners[0]).cross(face.corners[2] - face.corners[0]); 3]
            })
            .collect();
        let give = |back: f32, tint: Vec3| Gives {
            back,
            through: 0.0,
            tint,
        };
        let mut gives = vec![give(0.4, v(1.0, 1.0, 1.0)); faces.len()];
        gives[2..4].fill(give(0.4, v(2.2, 0.7, 0.4)));
        let placed = [Placed {
            visual: 0,
            model: String::new(),
            surface: String::new(),
            material: String::new(),
            lod: 0,
            place: 0,
            first: 0,
            count: 2,
            thin: false,
            occludes: true,
        }];
        let lattice = Lattice {
            spacing: 0.05,
            near: Box3 {
                min: v(-10.0, -10.0, -10.0),
                max: v(10.0, 10.0, 10.0),
            },
            step: 8.0,
        };
        let settings = Settings {
            full: 0.25,
            reach: 1.0,
            rays: 1024,
            bounces: 2,
            lamps: 3,
            contact: 0.0,
            threads: 2,
            every: 1,
        };
        let meshes = Meshes {
            faces: &faces,
            normals: &normals,
            gives: &gives,
            lesser: &[],
            lesser_normals: &[],
            lesser_gives: &[],
        };
        let mut all = Vec::new();
        let ways = Ways::new(&settings, &mut all);
        let shine = Shine {
            sky: SkyMap::new(1, |_| [1.0; 3]),
            ..Shine::none()
        };
        let eyes = Eyes::nowhere();
        let scene = Scene::new(
            &CARD,
            &faces,
            &gives,
            &Holes::default(),
            &[],
            &eyes,
            &shine,
            &all,
            2,
        )
        .unwrap();
        let charts = charts::of_scene(&placed, &faces, &[], &lattice, 2);
        let light = Light {
            holds: &|_, _, comes| Some(comes.traced * (1.0 / (1.0 - MIRRORS))),
        };
        let bvh = Bvh::build(&faces, Holes::default());
        let bake = |scene: &Scene, light: Option<Light>| {
            super::bake(
                &charts,
                &placed,
                &lattice,
                meshes,
                &bvh,
                scene,
                ways,
                &settings,
                light,
                false,
                None,
                None,
                |_, _| None,
                |_| (),
            )
            .unwrap()
            .0
        };
        let values = bake(&scene, Some(light));
        // Where the map has no light of its own its texels are as without any.
        let none = Shine::none();
        let dark = Scene::new(
            &CARD,
            &faces,
            &gives,
            &Holes::default(),
            &[],
            &eyes,
            &none,
            &all,
            2,
        )
        .unwrap();
        let mut lights = Shine::none().lights;
        lights.sources = vec![Source {
            name: String::new(),
            kind: under([0.2, 0.7, 0.3]),
            fixture: None,
        }];
        let means = Means::default();
        let holds =
            |at, normal, comes: &Comes| Join::Spread(&means).holds(&lights, at, normal, comes);
        let of_dark = Light { holds: &holds };
        let tints = |light| -> Vec<_> {
            let values = bake(&dark, light);
            let tiles = values.iter().flatten();
            tiles.flat_map(|tile| tile.tint.clone()).collect()
        };
        assert_eq!(tints(Some(of_dark)), tints(None));
        // The floor is seen along y: u is z, v is x. As the game reads it at (x, z), along a line from the wall.
        let squares = (lattice.tile() / lattice.spacing).round() as i32;
        let coarse_spacing = lattice.spacing_of(COARSE);
        let z = 0.525;
        let read = |x: f32| -> Vec3 {
            let at = [0, (x / lattice.tile()) as i32];
            let index = charts[0].tiles.iter().position(|one| one.at == at);
            let (tile, held) = (&charts[0].tiles[index.unwrap()], &values[0][index.unwrap()]);
            let texel = |rect: &Rect, spacing: f32, u: i32, v: i32| {
                let local =
                    [u, v].map(|at| at.rem_euclid((lattice.tile() / spacing).round() as i32));
                assert!(local[0] + 1 < squares);
                let at = |k: usize| (local[k] + 1) as usize - usize::from(rect.origin[k]);
                at(1) * usize::from(rect.size[0]) + at(0)
            };
            let [u, v] = [z, x].map(|at| (at / lattice.spacing) as i32);
            let fine = held.fine[texel(&tile.fine, lattice.spacing, u, v)];
            // Between the four coarse texels around it.
            let [u, v] = [z, x].map(|at| {
                at / coarse_spacing
                    - 0.5
                    - at.div_euclid(lattice.tile()) * lattice.tile() / coarse_spacing
            });
            let mut sum = Vec3::default();
            for (dv, du) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                let share = |at: f32, step: i32| {
                    let part = at - at.floor();
                    if step == 1 { part } else { 1.0 - part }
                };
                let place = |at: f32, step: i32, k: usize| {
                    (at.floor() as i32 + step + 1) as usize - usize::from(tile.coarse.origin[k])
                };
                let index = place(v, dv, 1) * usize::from(tile.coarse.size[0]) + place(u, du, 0);
                let texel = held.tint[index].map(crate::bc6h::value);
                sum = sum + Vec3::from_array(texel) * (share(u, du) * share(v, dv));
            }
            sum * (f32::from(fine) / 255.0)
        };
        let points: Vec<Point> = (0..60)
            .map(|at| Point {
                at: v((at as f32 + 0.5) * lattice.spacing, LIFT, z),
                skip: 0.0,
                normal: v(0.0, 1.0, 0.0),
                way: ways.coarse.own,
                face: v(0.0, 1.0, 0.0),
                model: 0,
            })
            .collect();
        // The sums along a stretch of the line: as read, as it is where each point is traced by itself, and what the
        // near faces' share taken twice would make of it.
        let whole = scene.look(&points);
        let along = |from: f32, to: f32| -> [Vec3; 3] {
            let held = |point: &Point| (from..to).contains(&point.at.x);
            let pairs = points.iter().zip(&whole).filter(|(point, _)| held(point));
            pairs.fold([Vec3::default(); 3], |sums, (point, view)| {
                [
                    sums[0] + read(point.at.x),
                    sums[1] + view.shine,
                    sums[2] + view.shine * view.light,
                ]
            })
        };
        // The corner, and that with what is under and around the slab: a coarse texel is half as wide as the slab.
        for (from, to, off) in [(0.0, 0.7, 0.015), (0.0, 1.4, 0.015), (0.7, 1.4, 0.05)] {
            let [read, right, twice] = along(from, to).map(Vec3::array);
            for channel in 0..3 {
                let share = read[channel] / right[channel];
                assert!(
                    (share - 1.0).abs() < off,
                    "{from}..{to}: {read:?} {right:?}"
                );
                assert!(twice[channel] / right[channel] < 0.9);
            }
        }
    }

    #[test]
    fn a_leaf_on_a_floor_darkens_no_more_of_it_than_is_seen() {
        // A room, and 1 cm over its floor a leaf as wide as a texel, right over one of them.
        let v = Vec3::new;
        let (w, h) = (6.0, 3.0);
        let mut faces = Vec::new();
        faces.extend(quad(v(0., 0., 0.), v(0., 0., w), v(w, 0., w), v(w, 0., 0.)));
        faces.extend(quad(v(0., h, 0.), v(w, h, 0.), v(w, h, w), v(0., h, w)));
        faces.extend(quad(v(0., 0., 0.), v(w, 0., 0.), v(w, h, 0.), v(0., h, 0.)));
        faces.extend(quad(v(0., 0., w), v(0., h, w), v(w, h, w), v(w, 0., w)));
        faces.extend(quad(v(0., 0., 0.), v(0., h, 0.), v(0., h, w), v(0., 0., w)));
        faces.extend(quad(v(w, 0., 0.), v(w, 0., w), v(w, h, w), v(w, h, 0.)));
        let (low, high) = (3.0, 3.05);
        let leaf = |x, z| v(x, 0.01, z);
        faces.extend(
            quad(
                leaf(low, low),
                leaf(low, high),
                leaf(high, high),
                leaf(high, low),
            )
            .map(|face| Face {
                sides: Sides::Both,
                ..face
            }),
        );
        let normals: Vec<[Vec3; 3]> = faces
            .iter()
            .map(|face| {
                [(face.corners[1] - face.corners[0]).cross(face.corners[2] - face.corners[0]); 3]
            })
            .collect();
        let placed = [Placed {
            visual: 0,
            model: String::new(),
            surface: String::new(),
            material: String::new(),
            lod: 0,
            place: 0,
            first: 0,
            count: 2,
            thin: false,
            occludes: true,
        }];
        let near = Box3 {
            min: v(-1.0, -1.0, -1.0),
            max: v(w + 1.0, h + 1.0, w + 1.0),
        };
        let eyes = Eyes::of(&faces, &Holes::default(), &[v(1.5, 0.0, 1.5)], &near);
        let lattice = Lattice {
            spacing: 0.05,
            near,
            step: 8.0,
        };
        let charts = charts::of_scene(&placed, &faces, &[], &lattice, 2);
        let meshes = Meshes {
            faces: &faces,
            normals: &normals,
            gives: &vec![Gives::default(); faces.len()],
            lesser: &[],
            lesser_normals: &[],
            lesser_gives: &[],
        };
        let settings = Settings {
            full: 1.0,
            reach: 2.0,
            rays: 256,
            bounces: 0,
            lamps: 0,
            contact: 0.0,
            threads: 2,
            every: 1,
        };
        let values = bake(&charts, &placed, &lattice, meshes, &eyes, &settings);
        // The floor's texel over (x, z): seen along y, u is z and v is x.
        let at = |x: f32, z: f32| {
            let point = [z, x].map(|place| (place / lattice.spacing).floor() as i32);
            let squares = (lattice.tile() / lattice.spacing).round() as i32;
            let tile = point.map(|point| point.div_euclid(squares));
            let index = charts[0]
                .tiles
                .iter()
                .position(|one| one.at == tile)
                .unwrap();
            let rect = &charts[0].tiles[index].fine;
            let [u, v] = [0, 1]
                .map(|k| (point[k].rem_euclid(squares) + 1) as usize - usize::from(rect.origin[k]));
            let texel = v * usize::from(rect.size[0]) + u;
            // What its own point sees.
            let alone = Plain {
                bvh: &Bvh::build(&faces, Holes::default()),
                through: &vec![false; faces.len()],
                eyes: &eyes,
                gives: &vec![Gives::default(); faces.len()],
                shine: &Shine::none(),
            };
            let up = Vec3::new(0.0, 1.0, 0.0);
            let own = Point {
                at: Vec3::new(x, LIFT, z),
                skip: 0.0,
                normal: up,
                way: 0,
                face: up,
                model: 0,
            };
            let mut ways = Vec::new();
            Ways::new(&settings, &mut ways);
            (
                values[0][index].fine[texel],
                byte(alone.look(&own, &ways[0]).open),
            )
        };
        let (under, alone) = at(3.025, 3.025);
        assert!(alone < 40 && under > 190, "{alone} {under}");
        // What a wall closes stays.
        let (wall, alone) = at(3.025, 0.025);
        assert!(wall.abs_diff(alone) < 12, "{alone} {wall}");
    }

    #[test]
    fn a_strip_narrower_than_a_texel_has_what_is_seen_of_it() {
        let v = Vec3::new;
        let (w, h) = (6.0, 3.0);
        let mut faces = Vec::new();
        faces.extend(quad(v(0., 0., 0.), v(0., 0., w), v(w, 0., w), v(w, 0., 0.)));
        faces.extend(quad(v(0., h, 0.), v(w, h, 0.), v(w, h, w), v(0., h, w)));
        faces.extend(quad(v(0., 0., 0.), v(w, 0., 0.), v(w, h, 0.), v(0., h, 0.)));
        faces.extend(quad(v(0., 0., w), v(0., h, w), v(w, h, w), v(w, 0., w)));
        faces.extend(quad(v(0., 0., 0.), v(0., h, 0.), v(0., h, w), v(0., 0., w)));
        faces.extend(quad(v(w, 0., 0.), v(w, 0., w), v(w, h, w), v(w, h, 0.)));
        // A cable half sunk in it: its sides are 2.4 cm high and 1.1 cm of them over the floor, so that of the points
        // a quarter texel to either side of a texel's middle one is on them, and that one is under the floor.
        let (near, far, under, over) = (3.01, 3.03, -0.013, 0.011);
        faces.extend(quad(
            v(near, under, 1.),
            v(near, under, 5.),
            v(near, over, 5.),
            v(near, over, 1.),
        ));
        faces.extend(quad(
            v(far, under, 1.),
            v(far, over, 1.),
            v(far, over, 5.),
            v(far, under, 5.),
        ));
        faces.extend(quad(
            v(near, over, 1.),
            v(near, over, 5.),
            v(far, over, 5.),
            v(far, over, 1.),
        ));
        let normals: Vec<[Vec3; 3]> = faces
            .iter()
            .map(|face| {
                [(face.corners[1] - face.corners[0]).cross(face.corners[2] - face.corners[0]); 3]
            })
            .collect();
        let placed = [Placed {
            visual: 0,
            model: String::new(),
            surface: String::new(),
            material: String::new(),
            lod: 0,
            place: 0,
            first: 12,
            count: 4,
            thin: false,
            occludes: true,
        }];
        let near = Box3 {
            min: v(-1.0, -1.0, -1.0),
            max: v(w + 1.0, h + 1.0, w + 1.0),
        };
        let eyes = Eyes::of(&faces, &Holes::default(), &[v(1.5, 0.0, 1.5)], &near);
        let lattice = Lattice {
            spacing: 0.05,
            near,
            step: 8.0,
        };
        let charts = charts::of_scene(&placed, &faces, &[], &lattice, 2);
        let meshes = Meshes {
            faces: &faces,
            normals: &normals,
            gives: &vec![Gives::default(); faces.len()],
            lesser: &[],
            lesser_normals: &[],
            lesser_gives: &[],
        };
        let settings = Settings {
            full: 1.0,
            reach: 2.0,
            rays: 256,
            bounces: 0,
            lamps: 0,
            contact: 0.0,
            threads: 2,
            every: 1,
        };
        let values = bake(&charts, &placed, &lattice, meshes, &eyes, &settings);
        // Its side over the floor is half open, all along.
        assert_eq!(charts.len(), 2);
        for (chart, values) in charts.iter().zip(&values) {
            let tile = chart.tiles.len() / 2;
            let texels = &chart.tiles[tile].fine.texels;
            for (&value, _) in
                (values[tile].fine.iter().zip(texels)).filter(|(_, t)| **t != Texel::Unused)
            {
                assert!((90..150).contains(&value), "{:?}", values[tile].fine);
            }
        }
    }
}
