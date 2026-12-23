//! The texels' values: what each lattice point of a chart's tile sees from its surface.
//!
//! A fine texel holds the share of an even ambient light its surface point receives: of directions spread over the
//! half sphere about the surface's normal by their cosine, the open share, a face within `full` metres closing a
//! direction and one from `reach` on leaving it open (the grids' rule). A coarse texel holds the mean of the
//! blocked directions, weighted the same way, as its parts along the chart's two axes (what the lights' occlusion
//! reads: the side the blockers are on), and the share of the directions above the horizon that meet no face up
//! to `sky_reach`.
//!
//! A point under a triangle is on that triangle. A point only read from beside (a chart's ring) is where the
//! nearest triangle's plane continues, when a surface is there (the next chart's, which then holds the same value
//! at the same point), and else the nearest point of the chart's triangles.
//!
//! A texel stands for what eyes see of the surface it is read over: a read mixes it in up to a spacing away. Where a
//! face lies near, what is under it (the floor under a leaf) is dark and hardly seen, and what is beside it is seen
//! and lit. So there a texel is the mean over the points of that footprint, each as much as the read takes of the texel
//! there and as eyes see of it ([`Baker::footprints`]). One with no seen point (or, with nothing near, one whose directions
//! mostly end on the back of a face within `full`, or are nearly all closed, and that no eye sees) has no value of its
//! own and takes its neighbours'.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::simd::cmp::SimdPartialOrd;
use std::simd::num::SimdFloat;
use std::simd::{Select, f32x8};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use crate::beam::{Beam, Eight, Lanes, RAYS, Rays, Stack, WIDTH, Wide, eight_wide};
use crate::bvh::{Bvh, Face, Sides};
use crate::charts::{COARSE, Chart, Lattice, Rect, Texel, Tile};
use crate::eyes::{CLOSED, Looking, Sight, Span, Views};
use crate::math::Vec3;
use crate::scene::Placed;

#[derive(Clone, Copy, Debug)]
pub struct Settings {
    /// A face nearer than this closes its direction in full, metres.
    pub full: f32,
    /// A face from here on leaves it open, metres.
    pub reach: f32,
    /// Directions a point.
    pub rays: usize,
    /// How far a direction above the horizon looks for a face before it is the sky's, metres.
    pub sky_reach: f32,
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
    /// The blocked directions' mean along the chart's u and v (`128 + 127 * part`), and the sky's share.
    pub coarse: Vec<[u8; 3]>,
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

/// Two unit vectors square to the unit `normal` and to each other, the same for the same normal (Duff et al.,
/// "Building an orthonormal basis, revisited").
fn frame(normal: Vec3) -> (Vec3, Vec3) {
    let sign = 1f32.copysign(normal.z);
    let a = -1.0 / (sign + normal.z);
    let b = normal.x * normal.y * a;
    (
        Vec3::new(
            1.0 + sign * normal.x * normal.x * a,
            sign * b,
            -sign * normal.x,
        ),
        Vec3::new(b, sign + normal.y * normal.y * a, -normal.y),
    )
}

/// A surface point to bake.
#[derive(Clone, Copy, Debug)]
struct Point {
    at: Vec3,
    /// The surface's normal there as the game shades it, unit, on the face's outer side.
    normal: Vec3,
    /// The face's own normal, unit.
    face: Vec3,
}

impl Point {
    /// The same place on the face's other side.
    fn turned(self) -> Self {
        Self {
            normal: self.normal * -1.0,
            face: self.face * -1.0,
            ..self
        }
    }
}

/// Whether a point of such a received share (`None`: in a solid, by its rays) is buried unless an eye sees it.
fn buried(share: Option<u8>) -> bool {
    share.is_none_or(|open| open < byte(CLOSED))
}

/// How far off its face a point's rays start, metres.
const LIFT: f32 = 0.002;

/// What a point sees.
#[derive(Clone, Copy, Debug, PartialEq)]
struct View {
    /// The received share and the blocked directions' mean, of the faces within reach; `None` inside a solid.
    near: Option<(f32, Vec3)>,
    /// The share of its directions above the horizon that meet no face up to `sky_reach`: 1 for a point with no
    /// direction above it.
    sky: f32,
}

/// The rays above the horizon that met a face, for each run of points, each direction and each packet of the run: a
/// bit a lane. What another project's faces change of the sky is found from it.
type Shut = Vec<u8>;

/// What each of `points` (at most [`RAYS`], beside each other) sees. `skip`: the backs of faces nearer than this are
/// passed through (a less detailed mesh lies a little inside the detailed one that occludes). `own`: the faces of the points' own model, when they are not among the scene's. `sky`: also look for the
/// sky, and add what is shut to it.
#[allow(clippy::too_many_arguments)]
fn views(
    wide: &Wide,
    own: Option<&Wide>,
    points: &[Point],
    directions: &[Vec3],
    settings: &Settings,
    skip: f32,
    sky: Option<&mut Shut>,
    stack: &mut Stack,
) -> [View; RAYS] {
    eight_wide(
        #[inline(always)]
        || views_inlined(wide, own, points, directions, settings, skip, sky, stack),
    )
}

/// The frames eight points' directions stand in.
struct Frames {
    used: Lanes,
    tangent: Eight,
    bitangent: Eight,
    normal: Eight,
    face: Eight,
}

impl Frames {
    #[inline(always)]
    fn new(points: &[Point]) -> Self {
        let of = |pick: fn(&Point) -> Vec3| {
            Eight::of((0..WIDTH).map(|lane| pick(points.get(lane).unwrap_or(&points[0]))))
        };
        Self {
            used: Lanes::from_array(core::array::from_fn(|lane| lane < points.len())),
            tangent: of(|point| frame(point.normal).0),
            bitangent: of(|point| frame(point.normal).1),
            normal: of(|point| point.normal),
            face: of(|point| point.face),
        }
    }

    /// The points' rays along the direction `local` of the half sphere: those over each one's own face.
    #[inline(always)]
    fn rays(&self, local: Vec3, reach: f32) -> Rays {
        let [x, y, z] = local.array().map(f32x8::splat);
        let (t, b, n) = (&self.tangent, &self.bitangent, &self.normal);
        let direction = Eight {
            x: t.x * x + b.x * y + n.x * z,
            y: t.y * x + b.y * y + n.y * z,
            z: t.z * x + b.z * y + n.z * z,
        };
        Rays {
            direction,
            // Under the face's own plane the surface itself is in the way: not a direction of this point.
            asked: self.used & direction.dot(&self.face).simd_gt(f32x8::splat(0.02)),
            distance: f32x8::splat(reach),
            inside: Lanes::splat(false),
        }
    }
}

/// The plane none of the points' rays go under, when they are of one face: its normal and its height along it.
fn plane(points: &[Point], origins: &[Vec3]) -> Option<(Vec3, f32)> {
    let face = points[0].face;
    points.iter().all(|point| point.face == face).then(|| {
        (
            face,
            origins
                .iter()
                .map(|at| face.dot(*at))
                .fold(f32::INFINITY, f32::min),
        )
    })
}

/// What has been counted of eight points.
#[derive(Clone, Copy, Default)]
struct Packet {
    open: f32x8,
    blocked: Eight,
    counted: f32x8,
    inside: f32x8,
    up: f32x8,
    clear: f32x8,
}

#[allow(clippy::too_many_arguments)]
#[inline(always)]
fn views_inlined(
    wide: &Wide,
    own: Option<&Wide>,
    points: &[Point],
    directions: &[Vec3],
    settings: &Settings,
    skip: f32,
    sky: Option<&mut Shut>,
    stack: &mut Stack,
) -> [View; RAYS] {
    let mut sky = sky;
    let origins: Vec<Vec3> = points
        .iter()
        .map(|point| point.at + point.face * LIFT)
        .collect();
    let over = plane(points, &origins);
    let near = Beam::new(wide, &origins, settings.reach, over);
    let far = sky
        .is_some()
        .then(|| Beam::new(wide, &origins, settings.sky_reach, over));
    let itself = own.map(|own| Beam::new(own, &origins, settings.sky_reach, over));
    let frames: Vec<Frames> = points.chunks(WIDTH).map(Frames::new).collect();
    let mut packets = vec![Packet::default(); frames.len()];
    let mut rays = [Rays::NONE; RAYS / WIDTH];
    let rays = &mut rays[..packets.len()];
    let (zero, one) = (f32x8::splat(0.0), f32x8::splat(1.0));
    let (full, reach) = (f32x8::splat(settings.full), f32x8::splat(settings.reach));
    for &local in directions {
        for (frames, rays) in frames.iter().zip(rays.iter_mut()) {
            *rays = frames.rays(local, settings.reach);
        }
        if !near.is_clear() {
            near.walk::<false>(rays, skip, stack);
        }
        if let Some(itself) = &itself {
            itself.walk::<false>(rays, skip, stack);
        }
        for (packet, rays) in packets.iter_mut().zip(rays.iter()) {
            packet.counted += rays.asked.select(one, zero);
            packet.inside += (rays.inside & rays.distance.simd_lt(full)).select(one, zero);
            // No face met: the distance is the reach, whose share is 1.
            let t = ((rays.distance - full) / (reach - full)).simd_clamp(zero, one);
            let share = t * t * (f32x8::splat(3.0) - f32x8::splat(2.0) * t);
            packet.open += rays.asked.select(share, zero);
            let shut = rays.asked.select(one - share, zero);
            packet.blocked.x += rays.direction.x * shut;
            packet.blocked.y += rays.direction.y * shut;
            packet.blocked.z += rays.direction.z * shut;
        }
        if let (Some(far), Some(shut)) = (&far, &mut sky) {
            let mut any = false;
            let mut ups = [Lanes::splat(false); RAYS / WIDTH];
            for ((packet, rays), all) in packets.iter_mut().zip(rays.iter_mut()).zip(&mut ups) {
                let up = rays.asked & rays.direction.y.simd_gt(zero);
                *all = up;
                packet.up += up.select(one, zero);
                // What met a face within reach does not see the sky.
                rays.asked = up & rays.distance.simd_ge(reach);
                rays.distance = f32x8::splat(settings.sky_reach);
                any |= rays.asked.any();
            }
            if any && !far.is_clear() {
                far.walk::<true>(rays, skip, stack);
            }
            if let Some(itself) = &itself {
                itself.walk::<true>(rays, skip, stack);
            }
            for ((packet, rays), up) in packets.iter_mut().zip(rays.iter()).zip(ups) {
                packet.clear += rays.asked.select(one, zero);
                shut.push((up & !rays.asked).to_bitmask() as u8);
            }
        }
    }
    core::array::from_fn(|index| {
        let (at, lane) = (index / WIDTH, index % WIDTH);
        let Some(packet) = packets.get(at) else {
            return View {
                near: None,
                sky: 1.0,
            };
        };
        let (counted, inside) = (packet.counted[lane], packet.inside[lane]);
        let scale = 1.0 / counted;
        let blocked = Vec3::new(
            packet.blocked.x[lane],
            packet.blocked.y[lane],
            packet.blocked.z[lane],
        );
        let up = packet.up[lane];
        View {
            near: (counted > 0.0 && inside * 2.0 <= counted)
                .then(|| (packet.open[lane] * scale, blocked * scale)),
            sky: if up == 0.0 {
                1.0
            } else {
                packet.clear[lane] / up
            },
        }
    })
}

/// The sky of points another scene had too. `shut` is what [`views`] found shut there; `added` and `removed` are the
/// faces only this scene has and only that one had. A ray that was open is shut by an added face alone; one that was
/// shut stays so unless it met a removed face, and is asked again of the whole scene if it did. `None`: no ray meets a
/// face that differs, all is as it was.
#[allow(clippy::too_many_arguments)]
fn sky_again(
    wide: &Wide,
    [added, removed]: [&Wide; 2],
    points: &[Point],
    directions: &[Vec3],
    settings: &Settings,
    skip: f32,
    shut: &mut [u8],
    stack: &mut Stack,
) -> Option<[f32; RAYS]> {
    eight_wide(
        #[inline(always)]
        || {
            let origins: Vec<Vec3> = points
                .iter()
                .map(|point| point.at + point.face * LIFT)
                .collect();
            let over = plane(points, &origins);
            let [added, removed] =
                [added, removed].map(|wide| Beam::new(wide, &origins, settings.sky_reach, over));
            if added.is_clear() && removed.is_clear() {
                return None;
            }
            let far = Beam::new(wide, &origins, settings.sky_reach, over);
            let frames: Vec<Frames> = points.chunks(WIDTH).map(Frames::new).collect();
            let mut counts = [[f32x8::splat(0.0); 2]; RAYS / WIDTH];
            let (zero, one) = (f32x8::splat(0.0), f32x8::splat(1.0));
            let mut changed = false;
            for (&local, shut) in directions.iter().zip(shut.chunks_mut(frames.len())) {
                let mut first = [Rays::NONE; RAYS / WIDTH];
                let (mut opened, mut closed) = (first, first);
                let (mut any_open, mut any_shut) = (false, false);
                for (at, frames) in frames.iter().enumerate() {
                    let mut rays = frames.rays(local, settings.sky_reach);
                    rays.asked &= rays.direction.y.simd_gt(zero);
                    let was = Lanes::from_bitmask(u64::from(shut[at]));
                    first[at] = rays;
                    opened[at] = Rays {
                        asked: rays.asked & !was,
                        ..rays
                    };
                    closed[at] = Rays {
                        asked: rays.asked & was,
                        ..rays
                    };
                    any_open |= opened[at].asked.any();
                    any_shut |= closed[at].asked.any();
                }
                let open_before = opened;
                if any_open && !added.is_clear() {
                    added.walk::<true>(&mut opened[..frames.len()], 0.0, stack);
                }
                let shut_before = closed;
                if any_shut && !removed.is_clear() {
                    removed.walk::<true>(&mut closed[..frames.len()], 0.0, stack);
                }
                // Those that met a removed face: asked of all there is now.
                let mut asked = false;
                for at in 0..frames.len() {
                    let met = shut_before[at].asked & !closed[at].asked;
                    closed[at] = Rays {
                        asked: met,
                        ..first[at]
                    };
                    asked |= met.any();
                    changed |= (open_before[at].asked & !opened[at].asked).any();
                }
                if asked && !far.is_clear() {
                    far.walk::<true>(&mut closed[..frames.len()], skip, stack);
                }
                for at in 0..frames.len() {
                    // Open: what stayed open, and what no longer meets a face.
                    let open = opened[at].asked | closed[at].asked;
                    changed |= closed[at].asked.any();
                    counts[at][0] += first[at].asked.select(one, zero);
                    counts[at][1] += open.select(one, zero);
                    shut[at] = (first[at].asked & !open).to_bitmask() as u8;
                }
            }
            changed.then(|| {
                core::array::from_fn(|index| {
                    let [up, clear] = counts[index / WIDTH].map(|count| count[index % WIDTH]);
                    if up == 0.0 { 1.0 } else { clear / up }
                })
            })
        },
    )
}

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

/// How many points of a lot of [`Footing`] lie in a row.
fn lot_width(lot: usize, size: [u8; 2]) -> u8 {
    size[0] + u8::from(lot != OWN)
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

/// A block's side in texels: the points of one are near enough each other to go together.
const BLOCK: usize = 8;
/// The least cosine between the normals of points that go together, and the most metres between them.
const ALIKE: f32 = 0.9;
const BESIDE: f32 = 2.0;

/// The points of a rectangle in runs that go together: of one block of it, their normals not far apart.
fn runs(points: &[Option<Point>], width: usize) -> Vec<Vec<u32>> {
    let height = points.len().checked_div(width).unwrap_or(0);
    let mut runs: Vec<Vec<u32>> = Vec::new();
    for top in (0..height).step_by(BLOCK) {
        for left in (0..width).step_by(BLOCK) {
            let first = runs.len();
            // Four by two at a time: a packet's points are beside each other.
            for place in 0..BLOCK * BLOCK {
                let (packet, lane) = (place / WIDTH, place % WIDTH);
                let (x, y) = (
                    left + packet % 2 * 4 + lane % 4,
                    top + packet / 2 * 2 + lane / 4,
                );
                if x >= width || y >= height {
                    continue;
                }
                let index = y * width + x;
                let Some(point) = &points[index] else {
                    continue;
                };
                let alike = |run: &&mut Vec<u32>| {
                    points[run[0] as usize].is_some_and(|head| {
                        let apart = head.at - point.at;
                        head.normal.dot(point.normal) > ALIKE && apart.dot(apart) < BESIDE * BESIDE
                    })
                };
                match runs[first..].iter_mut().find(alike) {
                    Some(run) => run.push(index as u32),
                    None => runs.push(vec![index as u32]),
                }
            }
        }
    }
    runs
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
    fn points(&self, p: [f32; 2]) -> Option<(Vec3, Point)> {
        let weights = self.weights(p)?;
        let [a, b, c] = self.face.corners;
        let plane = a * weights[0] + b * weights[1] + c * weights[2];
        // The nearest place of the triangle itself, each weight a little over 0: a point on its very edge is on the
        // plane of whatever meets it there (a floor's edge on its wall), and its rays would start inside that face.
        let (held, _) = self.nearest(p)?;
        let held = held.map(|w| w.max(1e-3));
        let sum = held[0] + held[1] + held[2];
        let held = held.map(|w| w / sum);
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
        Some((plane, Point { at, normal, face }))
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

/// What a ring point's probe finds of the surface continuing there: a front face within this far of the plane,
/// metres.
const CONTINUES: f32 = 0.02;

/// A surface's triangles and their corners' normals, in the mesh's order.
#[derive(Clone, Copy)]
pub struct Mesh<'a> {
    faces: &'a [Face],
    normals: &'a [[Vec3; 3]],
}

/// The scene's triangles: the detailed level's, which occlude, and the less detailed levels'.
#[derive(Clone, Copy)]
pub struct Meshes<'a> {
    pub faces: &'a [Face],
    pub normals: &'a [[Vec3; 3]],
    pub lesser: &'a [Face],
    pub lesser_normals: &'a [[Vec3; 3]],
}

/// What the texels are baked against.
struct Baker<'a> {
    lattice: &'a Lattice,
    views: &'a Views<'a>,
    wide: &'a Wide,
    directions: &'a [Vec3],
    /// Those of the points of a footprint, by their lot ([`Footing`]): a fifth as many each, each lot turned from the
    /// others.
    fifths: &'a [Vec<Vec3>; LOTS],
    settings: &'a Settings,
}

/// The points of a texel's footprint, along u and along v: a quarter of a spacing to either side of each texel, so four
/// a texel, evenly spread. Whether each lot is on the lower side.
const LOWER: [[bool; 2]; 4] = [[false, false], [true, false], [false, true], [true, true]];

/// The lots of a footprint's points: the four of [`LOWER`], and after them the texels' own. Those lie on the surface
/// itself, so one narrower than the others are apart (a cable's side) has its own among them.
const LOTS: usize = 5;
const OWN: usize = 4;

/// How the texels of a rectangle are looked at for the eyes ([`Baker::footing`]).
struct Footing {
    /// Which are by their footprints; the rest are by their own points.
    texels: Vec<bool>,
    /// The points of those footprints.
    lots: [Vec<Option<Point>>; LOTS],
}

/// What the points of a texel's footprint add up to, each as much as it counts.
#[derive(Clone, Copy, Default)]
struct Mean {
    weight: f32,
    open: f32,
    blocked: Vec3,
    sky: f32,
}

impl Mean {
    fn add(&mut self, weight: f32, (open, blocked): (f32, Vec3), sky: f32) {
        self.weight += weight;
        self.open += weight * open;
        self.blocked = self.blocked + blocked * weight;
        self.sky += weight * sky;
    }

    fn view(&self) -> View {
        let scale = 1.0 / self.weight;
        View {
            near: (self.weight > 0.0).then(|| (self.open * scale, self.blocked * scale)),
            sky: if self.weight > 0.0 {
                self.sky * scale
            } else {
                0.0
            },
        }
    }
}

impl Baker<'_> {
    /// The surface points of a rectangle of spacing `spacing` in tile `tile`: one for each texel that is read, the
    /// front's and after them, on a surface drawn from both sides, the back's.
    fn points(
        &self,
        chart: &Chart,
        tile: &Tile,
        rect: &Rect,
        spacing: f32,
        mesh: Mesh<'_>,
    ) -> Vec<Option<Point>> {
        let (tile_side, wide) = (self.lattice.tile(), self.wide);
        let mut stack = Stack::new();
        let Mesh { faces, normals } = mesh;
        let axis = usize::from(chart.axis);
        let squares = (tile_side / spacing).round() as i32;
        let of = |triangle: u32| Seen {
            face: &faces[triangle as usize],
            normals: &normals[triangle as usize],
            axis,
        };
        let sides: &[bool] = match chart.sides {
            Sides::Front => &[false],
            Sides::Both => &[false, true],
        };
        let mut out = Vec::with_capacity(sides.len() * rect.texels.len());
        for (&back, v) in sides
            .iter()
            .flat_map(|back| (0..rect.size[1]).map(move |v| (back, v)))
        {
            let side = |point: Point| if back { point.turned() } else { point };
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
                        let nearest = tile
                            .triangles
                            .iter()
                            .map(|&triangle| of(triangle))
                            .min_by(|a, b| a.outside(place).total_cmp(&b.outside(place)));
                        nearest
                            .and_then(|seen| seen.points(place))
                            .map(|(plane, point)| {
                                let point = side(point);
                                // Where the triangle's plane continues: on a surface there (the next chart's), or not.
                                match wide.nearest(
                                    plane + point.face * CONTINUES,
                                    point.face * -1.0,
                                    2.0 * CONTINUES,
                                    &mut stack,
                                ) {
                                    Some(hit) if !hit.from_inside => Point {
                                        at: plane + point.face * (CONTINUES - hit.distance),
                                        ..point
                                    },
                                    _ => point,
                                }
                            })
                    }
                });
            }
        }
        out
    }

    /// The points beside the texels of a rectangle, on the side `lower` of [`LOWER`] of each along u and v, and one lot more
    /// at the end where the first or last texel's footprint goes past it; the front's and after them the back's: on the chart's triangle there, or where its nearest one's plane continues on
    /// a surface; none where there is no surface, and none beside no texel of `asked`.
    #[allow(clippy::too_many_arguments)]
    fn between(
        &self,
        chart: &Chart,
        tile: &Tile,
        rect: &Rect,
        spacing: f32,
        lower: [bool; 2],
        asked: &[bool],
        mesh: Mesh<'_>,
        stack: &mut Stack,
    ) -> Vec<Option<Point>> {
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
        let texels = rect.texels.len();
        let mut out = Vec::with_capacity(chart.sides.count() * under.len());
        for back in 0..chart.sides.count() {
            let asked = &asked[back * texels..][..texels];
            for (index, under) in under.iter().enumerate() {
                let at = [index % size[0], index / size[0]];
                let beside = beside(at, lower, rect.size).any(|(texel, _)| asked[texel]);
                let place = [0, 1].map(|k| (first[k] + at[k] as f32) * spacing);
                out.push(if beside {
                    self.on_surface(place, *under, &tile.triangles, back == 1, of, stack)
                } else {
                    None
                });
            }
        }
        out
    }

    /// The point of a chart over `place`: on the triangle `under`, or where the plane of the nearest of `triangles`
    /// continues on a surface.
    fn on_surface<'m>(
        &self,
        place: [f32; 2],
        under: Option<u32>,
        triangles: &[u32],
        back: bool,
        of: impl Fn(u32) -> Seen<'m>,
        stack: &mut Stack,
    ) -> Option<Point> {
        let side = |point: Point| if back { point.turned() } else { point };
        if let Some(triangle) = under {
            return of(triangle).points(place).map(|(_, point)| side(point));
        }
        let nearest = triangles
            .iter()
            .map(|&triangle| of(triangle))
            .min_by(|a, b| a.outside(place).total_cmp(&b.outside(place)))?;
        let (plane, point) = nearest.points(place)?;
        let point = side(point);
        let hit = self
            .wide
            .nearest(
                plane + point.face * CONTINUES,
                point.face * -1.0,
                2.0 * CONTINUES,
                stack,
            )
            .filter(|hit| !hit.from_inside)?;
        Some(Point {
            at: plane + point.face * (CONTINUES - hit.distance),
            ..point
        })
    }

    /// Whether a face lies within `within` of each point, over its own.
    fn near(
        &self,
        points: &[Option<Point>],
        width: u8,
        within: f32,
        skip: f32,
        stack: &mut Stack,
    ) -> Vec<bool> {
        let mut near = vec![false; points.len()];
        for run in runs(points, usize::from(width)) {
            let together: Vec<Point> = run
                .iter()
                .filter_map(|&index| points[index as usize])
                .collect();
            let origins: Vec<Vec3> = together
                .iter()
                .map(|point| point.at + point.face * LIFT)
                .collect();
            let beam = Beam::new(self.wide, &origins, within, plane(&together, &origins));
            if beam.is_clear() {
                continue;
            }
            eight_wide(
                #[inline(always)]
                || {
                    let frames: Vec<Frames> = together.chunks(WIDTH).map(Frames::new).collect();
                    let mut rays = [Rays::NONE; RAYS / WIDTH];
                    let rays = &mut rays[..frames.len()];
                    for &local in &self.fifths[OWN] {
                        for (frames, rays) in frames.iter().zip(rays.iter_mut()) {
                            *rays = frames.rays(local, within);
                        }
                        let asked: [Lanes; RAYS / WIDTH] = core::array::from_fn(|at| {
                            rays.get(at).map_or(Lanes::splat(false), |rays| rays.asked)
                        });
                        beam.walk::<true>(rays, skip, stack);
                        for (at, &index) in run.iter().enumerate() {
                            let (packet, lane) = (at / WIDTH, at % WIDTH);
                            near[index as usize] |=
                                asked[packet].test(lane) && !rays[packet].asked.test(lane);
                        }
                    }
                },
            );
        }
        near
    }

    /// How a rectangle's `points` are looked at for the eyes: by its footprint each texel by which a face lies near.
    fn footing(
        &self,
        (chart, tile, rect, mesh): (&Chart, &Tile, &Rect, Mesh<'_>),
        spacing: f32,
        points: &[Option<Point>],
        skip: f32,
        stack: &mut Stack,
    ) -> Footing {
        // A face farther than this changes little from one side of a footprint to the other.
        let near = self.near(points, rect.size[0], 2.0 * spacing, skip, stack);
        let any = near.contains(&true);
        let lots = core::array::from_fn(|lot| match LOWER.get(lot) {
            _ if !any => Vec::new(),
            Some(&lower) => self.between(chart, tile, rect, spacing, lower, &near, mesh, stack),
            None => (points.iter().zip(&near))
                .map(|(point, near)| point.filter(|_| *near))
                .collect(),
        });
        Footing { texels: near, lots }
    }

    /// What the texels of a footing stand for: the mean over the points of each one's footprint, each as much as a
    /// read there takes of the texel, times the part of its directions on which an eye sees it. No `near` in it:
    /// no eye sees any of them.
    fn footprints(
        &self,
        footing: &Footing,
        rect: &Rect,
        skip: f32,
        sky: Option<f32>,
        to: &mut Span,
        stack: &mut Stack,
    ) -> Vec<Mean> {
        let mut means = vec![Mean::default(); footing.texels.len()];
        for (at, (directions, lot)) in self.fifths.iter().zip(&footing.lots).enumerate() {
            self.look_for_eyes(
                lot,
                |_| true,
                lot_width(at, rect.size),
                directions,
                skip,
                sky,
                to,
                stack,
                |index, view, seen| {
                    let near = view.near.unwrap_or_default();
                    let mut add = |(texel, share): (usize, f32)| {
                        means[texel].add(share * seen as f32, near, view.sky);
                    };
                    match LOWER.get(at) {
                        Some(&lower) => {
                            in_footprints(index as usize, lower, rect.size).for_each(add);
                        }
                        None => add((index as usize, 1.0)),
                    }
                },
            );
        }
        means
    }

    /// What each point of a rectangle sees; `None` where there is no point. `sky`: as for [`views`].
    fn look(
        &self,
        points: &[Option<Point>],
        width: u8,
        own: Option<&Wide>,
        skip: f32,
        mut sky: Option<&mut Shut>,
        stack: &mut Stack,
    ) -> Vec<Option<View>> {
        let mut out = vec![None; points.len()];
        for run in runs(points, usize::from(width)) {
            let together: Vec<Point> = run
                .iter()
                .filter_map(|&index| points[index as usize])
                .collect();
            let seen = views(
                self.wide,
                own,
                &together,
                self.directions,
                self.settings,
                skip,
                sky.as_deref_mut(),
                stack,
            );
            for (index, view) in run.into_iter().zip(seen) {
                out[index as usize] = Some(view);
            }
        }
        out
    }

    /// Brings what a tile kept from the scene before to this one, none of whose differences is within reach of it:
    /// its sky alone can have changed.
    fn update(
        &self,
        kept: &mut Kept,
        changes: [&Wide; 2],
        coarse_points: &[Option<Point>],
        width: u8,
        skip: f32,
        stack: &mut Stack,
    ) {
        let mut from = 0;
        for run in runs(coarse_points, usize::from(width)) {
            let together: Vec<Point> = run
                .iter()
                .filter_map(|&index| coarse_points[index as usize])
                .collect();
            let len = self.directions.len() * run.len().div_ceil(WIDTH);
            let shut = &mut kept.shut[from..from + len];
            from += len;
            if let Some(sky) = sky_again(
                self.wide,
                changes,
                &together,
                self.directions,
                self.settings,
                skip,
                shut,
                stack,
            ) {
                for (index, sky) in run.into_iter().zip(sky) {
                    kept.sky[index as usize] = sky;
                }
            }
        }
    }

    /// Looks again, for the eyes that see them, at the points of a tile by which there is a face someone looks through.
    fn see(
        &self,
        chart: &Chart,
        tile: &Tile,
        mesh: Mesh<'_>,
        kept: &Kept,
        skip: f32,
        stack: &mut Stack,
    ) -> Looked {
        let mut looked = Looked::default();
        let axis = usize::from(chart.axis);
        let spacing = self.lattice.spacing_of(tile.level);
        let to = &mut looked.to;
        let fine = self.points(chart, tile, &tile.fine, spacing, mesh);
        self.see_rect(
            (chart, tile, &tile.fine, mesh),
            spacing,
            fine,
            |index| buried(kept.fine[index as usize]),
            skip,
            None,
            to,
            stack,
            |index, view| {
                looked
                    .fine
                    .push((index, view.near.map(|(open, _)| byte(open))));
            },
        );
        self.see_rect(
            (chart, tile, &tile.coarse, mesh),
            self.lattice.spacing_of(tile.level + COARSE),
            self.coarse_points(chart, tile, mesh),
            |index| buried(kept.open[index as usize]),
            skip,
            Some(self.settings.sky_reach),
            to,
            stack,
            |index, view| {
                let blocked = view.near.map(|(_, blocked)| {
                    let blocked = blocked.array();
                    [blocked[(axis + 1) % 3], blocked[(axis + 2) % 3]]
                });
                looked.coarse.push((index, blocked, view.sky));
            },
        );
        looked
    }

    /// [`Baker::see`] for one rectangle: tells `seen` what its points are for the eyes that see them, where that may not be
    /// the plain look's.
    #[allow(clippy::too_many_arguments)]
    fn see_rect(
        &self,
        at: (&Chart, &Tile, &Rect, Mesh<'_>),
        spacing: f32,
        mut points: Vec<Option<Point>>,
        buried: impl Fn(u32) -> bool,
        skip: f32,
        sky: Option<f32>,
        to: &mut Span,
        stack: &mut Stack,
        mut seen: impl FnMut(u32, View),
    ) {
        let (_, _, rect, _) = at;
        let footing = self.footing(at, spacing, &points, skip, stack);
        if footing.texels.contains(&true) {
            let means = self.footprints(&footing, rect, skip, sky, to, stack);
            let texels = rect.texels.len();
            for (side, means) in means.chunks(texels).enumerate() {
                let any = means.iter().any(|mean| mean.weight > 0.0);
                for (index, mean) in means.iter().enumerate() {
                    let index = side * texels + index;
                    // What no eye sees at all (past the places for eyes) is as its rays say.
                    if points[index].is_some()
                        && footing.texels[index]
                        && (any || buried(index as u32))
                    {
                        seen(index as u32, mean.view());
                    }
                }
            }
            for (point, by_footprint) in points.iter_mut().zip(&footing.texels) {
                *point = point.filter(|_| !by_footprint);
            }
        }
        self.look_for_eyes(
            &points,
            buried,
            rect.size[0],
            self.directions,
            skip,
            sky,
            to,
            stack,
            |index, view, _| seen(index, view),
        );
    }

    /// Whether what the look for the eyes found at a tile in the project before is what it would find in this one, whose
    /// differences are none within reach of the tile.
    fn stands(
        &self,
        (kept, looked): (&Kept, &Looked),
        changes: &Changes,
        [added, removed, cells]: [&Wide; 3],
        (chart, tile, mesh): (&Chart, &Tile, Mesh<'_>),
        skip: f32,
        stack: &mut Stack,
    ) -> bool {
        let Some(sights) = &changes.sights else {
            return false;
        };
        if sights.turned.is_empty() && changes.is_empty() && sights.cells.is_empty() {
            return true;
        }
        let (low, high) = around(chart, tile, mesh, self.lattice, self.settings.reach);
        let near = Span { low, high };
        let met = |tree: &Bvh, span: &Span| tree.touches(span.low, span.high);
        let apart = [&changes.added, &changes.removed];
        // The tile's box, with what is beside it, is wider than a block of cells: a ray that starts in a block is in a
        // tile that meets the block's sides.
        let (low, high) = around(chart, tile, mesh, self.lattice, 0.0);
        if met(&sights.turned, &near)
            || met(&sights.cells, &Span { low, high })
            || apart.iter().any(|tree| met(tree, &near))
        {
            return false;
        }
        // By a face someone looks through each point is looked at, and the eyes then look at what is near it.
        let open = self.views.touches(near.low, near.high);
        if open && apart.iter().any(|tree| met(tree, &near.with(&looked.to))) {
            return false;
        }
        let trees = [added, removed, cells];
        let spacing = self.lattice.spacing_of(tile.level);
        for (rect, spacing, mut points, shares) in [
            (
                &tile.fine,
                spacing,
                self.points(chart, tile, &tile.fine, spacing, mesh),
                &kept.fine,
            ),
            (
                &tile.coarse,
                self.lattice.spacing_of(tile.level + COARSE),
                self.coarse_points(chart, tile, mesh),
                &kept.open,
            ),
        ] {
            let footing = self.footing((chart, tile, rect, mesh), spacing, &points, skip, stack);
            for ((point, &share), by_footprint) in points.iter_mut().zip(shares).zip(footing.texels)
            {
                *point = point.filter(|_| !by_footprint && (open || buried(share)));
            }
            let mut same = |points: &[Option<Point>], width: u8, directions: &[Vec3]| {
                self.same_eyes(points, width, directions, skip, trees, stack)
            };
            if !same(&points, rect.size[0], self.directions)
                || !footing
                    .lots
                    .iter()
                    .zip(self.fifths)
                    .enumerate()
                    .all(|(at, (lot, directions))| same(lot, lot_width(at, rect.size), directions))
            {
                return false;
            }
        }
        if looked.coarse.is_empty() || changes.is_empty() {
            return true;
        }
        // Its sky: no ray of it, nor of the points of its footprints, meets a face that differs.
        let points = self.coarse_points(chart, tile, mesh);
        let mut asked = vec![false; points.len()];
        for &(index, ..) in &looked.coarse {
            asked[index as usize] = true;
        }
        let spacing = self.lattice.spacing_of(tile.level + COARSE);
        let own: Vec<_> = points
            .iter()
            .zip(&asked)
            .map(|(point, asked)| point.filter(|_| *asked))
            .collect();
        let lots = LOWER.map(|lower| {
            self.between(
                chart,
                tile,
                &tile.coarse,
                spacing,
                lower,
                &asked,
                mesh,
                stack,
            )
        });
        [(own.clone(), self.directions), (own, &self.fifths[OWN])]
            .into_iter()
            .chain(lots.into_iter().zip(self.fifths.iter().map(Vec::as_slice)))
            .all(|(points, directions)| {
                let points: Vec<Point> = points.into_iter().flatten().collect();
                points.chunks(RAYS).all(|points| {
                    eight_wide(
                        #[inline(always)]
                        || self.meets_none(points, directions, [added, removed], stack),
                    )
                })
            })
    }

    /// Whether the eyes of a rectangle's points are those they were before what is in `changed` changed.
    fn same_eyes(
        &self,
        points: &[Option<Point>],
        width: u8,
        directions: &[Vec3],
        skip: f32,
        changed: [&Wide; 3],
        stack: &mut Stack,
    ) -> bool {
        let looking = Looking {
            full: self.settings.full,
            reach: self.settings.reach,
            skip,
            sky: None,
        };
        runs(points, usize::from(width)).iter().all(|run| {
            let together: Vec<Point> = run
                .iter()
                .filter_map(|&index| points[index as usize])
                .collect();
            let origins: Vec<Vec3> = together
                .iter()
                .map(|point| point.at + point.face * LIFT)
                .collect();
            let frames: Vec<Frames> = together.chunks(WIDTH).map(Frames::new).collect();
            eight_wide(
                #[inline(always)]
                || {
                    self.views.stand(
                        &origins,
                        plane(&together, &origins),
                        directions.len(),
                        #[inline(always)]
                        |direction, packet: usize| {
                            frames[packet].rays(directions[direction], self.settings.reach)
                        },
                        changed,
                        &looking,
                        stack,
                    )
                },
            )
        })
    }

    /// Whether no ray of the points above the horizon meets a face of `trees`.
    #[inline(always)]
    fn meets_none(
        &self,
        points: &[Point],
        directions: &[Vec3],
        trees: [&Wide; 2],
        stack: &mut Stack,
    ) -> bool {
        let origins: Vec<Vec3> = points
            .iter()
            .map(|point| point.at + point.face * LIFT)
            .collect();
        let frames: Vec<Frames> = points.chunks(WIDTH).map(Frames::new).collect();
        let far = self.settings.reach + self.settings.sky_reach;
        let mut rays = [Rays::NONE; RAYS / WIDTH];
        let rays = &mut rays[..frames.len()];
        trees.into_iter().all(|tree| {
            let beam = Beam::new(tree, &origins, far, plane(points, &origins));
            beam.is_clear()
                || directions.iter().all(|&local| {
                    let mut asked = [Lanes::splat(false); RAYS / WIDTH];
                    for ((frames, rays), asked) in frames.iter().zip(&mut *rays).zip(&mut asked) {
                        *rays = frames.rays(local, far);
                        rays.asked &= rays.direction.y.simd_gt(f32x8::splat(0.0));
                        *asked = rays.asked;
                    }
                    beam.walk::<true>(rays, 0.0, stack);
                    rays.iter()
                        .zip(asked)
                        .all(|(rays, asked)| rays.asked == asked)
                })
        })
    }

    /// Tells `seen` what the points of a rectangle see for the eyes that see them, each with its index and on how many
    /// of `directions` one sees it, where that is not the plain look's.
    #[allow(clippy::too_many_arguments)]
    fn look_for_eyes(
        &self,
        points: &[Option<Point>],
        buried: impl Fn(u32) -> bool,
        width: u8,
        directions: &[Vec3],
        skip: f32,
        sky: Option<f32>,
        to: &mut Span,
        stack: &mut Stack,
        mut seen: impl FnMut(u32, View, u32),
    ) {
        let looking = Looking {
            full: self.settings.full,
            reach: self.settings.reach,
            skip,
            sky,
        };
        for run in runs(points, usize::from(width)) {
            let together: Vec<Point> = run
                .iter()
                .filter_map(|&index| points[index as usize])
                .collect();
            let wanted: Vec<bool> = run.iter().map(|&index| buried(index)).collect();
            let origins: Vec<Vec3> = together
                .iter()
                .map(|point| point.at + point.face * LIFT)
                .collect();
            let frames: Vec<Frames> = together.chunks(WIDTH).map(Frames::new).collect();
            let sights = self.views.look(
                &origins,
                &wanted,
                plane(&together, &origins),
                directions.len(),
                #[inline(always)]
                |direction, packet: usize| {
                    frames[packet].rays(directions[direction], self.settings.reach)
                },
                &looking,
                to,
                stack,
            );
            for (at, sight) in sights.into_iter().enumerate() {
                let Some(Sight {
                    towards,
                    seen: eyes,
                }) = sight
                else {
                    if wanted[at] {
                        let near = None;
                        seen(run[at], View { near, sky: 0.0 }, 0);
                    }
                    continue;
                };
                let scale = 1.0 / towards.len() as f32;
                let (mut open, mut blocked) = (0.0, Vec3::default());
                let (mut up, mut clear) = (0.0, 0.0);
                let own = directions
                    .iter()
                    .map(|&local| frames[at / WIDTH].rays(local, self.settings.reach))
                    .filter(|rays| rays.asked.test(at % WIDTH))
                    .map(|rays| rays.direction.get(at % WIDTH));
                for (direction, toward) in own.zip(&towards) {
                    open += toward.open;
                    blocked = blocked + direction * (1.0 - toward.open);
                    if direction.y > 0.0 {
                        up += 1.0;
                        clear += toward.sky;
                    }
                }
                let view = View {
                    near: Some((open * scale, blocked * scale)),
                    sky: if up == 0.0 { 1.0 } else { clear / up },
                };
                seen(run[at], view, eyes);
            }
        }
    }

    /// The points of a tile's coarse rectangle.
    fn coarse_points(&self, chart: &Chart, tile: &Tile, mesh: Mesh<'_>) -> Vec<Option<Point>> {
        self.points(
            chart,
            tile,
            &tile.coarse,
            self.lattice.spacing_of(tile.level + COARSE),
            mesh,
        )
    }

    /// One tile, all of it traced. `skip`: how far behind the detailed level's faces its mesh may lie.
    fn tile(
        &self,
        chart: &Chart,
        tile: &Tile,
        mesh: Mesh<'_>,
        own: Option<&Wide>,
        skip: f32,
        stack: &mut Stack,
    ) -> Kept {
        let axis = usize::from(chart.axis);
        let coarse_points = self.coarse_points(chart, tile, mesh);
        let mut shut = Shut::new();
        let looked = self.look(
            &coarse_points,
            tile.coarse.size[0],
            own,
            skip,
            Some(&mut shut),
            stack,
        );
        let spacing = self.lattice.spacing_of(tile.level);
        let fine_points = self.points(chart, tile, &tile.fine, spacing, mesh);
        let fine = self
            .look(&fine_points, tile.fine.size[0], own, skip, None, stack)
            .into_iter()
            .map(|view| view?.near.map(|(open, _)| byte(open)))
            .collect();
        Kept {
            fine,
            blocked: looked
                .iter()
                .map(|view| {
                    let (_, blocked) = (*view)?.near?;
                    let blocked = blocked.array();
                    Some([blocked[(axis + 1) % 3], blocked[(axis + 2) % 3]])
                })
                .collect(),
            open: looked
                .iter()
                .map(|view| (*view)?.near.map(|(open, _)| byte(open)))
                .collect(),
            sky: looked
                .iter()
                .map(|view| view.map_or(0.0, |view| view.sky))
                .collect(),
            shut,
        }
    }
}

impl Looked {
    /// Puts it over what the plain look found.
    fn over(&self, kept: &mut Kept) {
        for &(index, value) in &self.fine {
            kept.fine[index as usize] = value;
        }
        for &(index, blocked, sky) in &self.coarse {
            kept.blocked[index as usize] = blocked;
            kept.sky[index as usize] = sky;
        }
    }

    /// Writes it for another run: [`Looked::read`] reads it back.
    pub fn write(&self, file: &mut impl Write) -> std::io::Result<()> {
        for len in [self.fine.len(), self.coarse.len()] {
            file.write_all(&(len as u32).to_le_bytes())?;
        }
        for (index, value) in &self.fine {
            file.write_all(&index.to_le_bytes())?;
            file.write_all(&[u8::from(value.is_some()), value.unwrap_or(0)])?;
        }
        for (index, blocked, sky) in &self.coarse {
            file.write_all(&index.to_le_bytes())?;
            for value in blocked.unwrap_or([f32::NAN; 2]).iter().chain([sky]) {
                file.write_all(&value.to_le_bytes())?;
            }
        }
        for value in self.to.low.iter().chain(&self.to.high) {
            file.write_all(&value.to_le_bytes())?;
        }
        Ok(())
    }

    pub fn read(file: &mut impl Read) -> std::io::Result<Self> {
        fn four(file: &mut impl Read) -> std::io::Result<[u8; 4]> {
            let mut bytes = [0; 4];
            file.read_exact(&mut bytes).map(|()| bytes)
        }
        let [fine, coarse] = [four(file)?, four(file)?].map(u32::from_le_bytes);
        let fine = (0..fine)
            .map(|_| {
                let index = u32::from_le_bytes(four(file)?);
                let mut texel = [0; 2];
                file.read_exact(&mut texel)?;
                Ok((index, (texel[0] != 0).then_some(texel[1])))
            })
            .collect::<std::io::Result<_>>()?;
        let coarse = (0..coarse)
            .map(|_| {
                let index = u32::from_le_bytes(four(file)?);
                let [u, v, sky] = [four(file)?, four(file)?, four(file)?].map(f32::from_le_bytes);
                Ok((index, u.is_finite().then_some([u, v]), sky))
            })
            .collect::<std::io::Result<_>>()?;
        let mut to = Span::NONE;
        for value in to.low.iter_mut().chain(&mut to.high) {
            *value = f32::from_le_bytes(four(file)?);
        }
        Ok(Self { fine, coarse, to })
    }
}

impl Kept {
    /// Writes it for another run: [`Kept::read`] reads it back.
    pub fn write(&self, file: &mut impl Write) -> std::io::Result<()> {
        for len in [self.fine.len(), self.sky.len(), self.shut.len()] {
            file.write_all(&(len as u32).to_le_bytes())?;
        }
        // Whether each has a value, then the values.
        for value in &self.fine {
            file.write_all(&[u8::from(value.is_some()), value.unwrap_or(0)])?;
        }
        for (blocked, sky) in self.blocked.iter().zip(&self.sky) {
            // A point inside a solid has no parts: no number.
            for value in blocked.unwrap_or([f32::NAN; 2]).iter().chain([sky]) {
                file.write_all(&value.to_le_bytes())?;
            }
        }
        for value in &self.open {
            file.write_all(&[u8::from(value.is_some()), value.unwrap_or(0)])?;
        }
        file.write_all(&self.shut)
    }

    pub fn read(file: &mut impl Read) -> std::io::Result<Self> {
        let mut words = [[0u8; 4]; 3];
        for word in &mut words {
            file.read_exact(word)?;
        }
        let [fine, coarse, shut] = words.map(|word| u64::from(u32::from_le_bytes(word)));
        let mut bytes = |len: u64| {
            let mut bytes = Vec::new();
            if file.by_ref().take(len).read_to_end(&mut bytes)? as u64 != len {
                return Err(std::io::Error::from(std::io::ErrorKind::UnexpectedEof));
            }
            Ok(bytes)
        };
        let shares = |bytes: Vec<u8>| -> Vec<Option<u8>> {
            bytes
                .chunks_exact(2)
                .map(|texel| (texel[0] != 0).then_some(texel[1]))
                .collect()
        };
        let fine = shares(bytes(fine * 2)?);
        let points = bytes(coarse * 12)?;
        let open = shares(bytes(coarse * 2)?);
        let shut = bytes(shut)?;
        let (blocked, sky) = points
            .chunks_exact(12)
            .map(|point| {
                let part =
                    |at: usize| f32::from_le_bytes(point[at..at + 4].try_into().expect("four"));
                let blocked = [part(0), part(4)];
                (blocked[0].is_finite().then_some(blocked), part(8))
            })
            .unzip();
        Ok(Self {
            fine,
            blocked,
            open,
            sky,
            shut,
        })
    }

    /// The values the files hold, once what the eyes look through is taken out (`Baker::see`).
    fn values(&self, tile: &Tile) -> Values {
        let mut coarse: Vec<Option<[f32; 3]>> = self
            .blocked
            .iter()
            .zip(&self.sky)
            .map(|(blocked, &sky)| blocked.map(|[u, v]| [u, v, sky]))
            .collect();
        fill(&mut coarse, &tile.coarse, [0.0, 0.0, 0.0]);
        let mut fine: Vec<Option<[f32; 1]>> = self
            .fine
            .iter()
            .map(|value| value.map(|value| [f32::from(value)]))
            .collect();
        // A whole rectangle inside a solid is seen by no one; closed.
        fill(&mut fine, &tile.fine, [0.0]);
        Values {
            fine: fine
                .into_iter()
                .map(|value| value.map_or(0, |[open]| open.round() as u8))
                .collect(),
            coarse: coarse
                .into_iter()
                .map(|value| {
                    value.map_or([128, 128, 0], |[u, v, sky]| {
                        [signed(u), signed(v), byte(sky)]
                    })
                })
                .collect(),
        }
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

/// A digest of what a placed model's texels are but for the scene around it: the lattice, the rays, and its own
/// surfaces (their level, place, triangles and normals).
pub fn key(lattice: &Lattice, settings: &Settings, surfaces: &[(&Placed, Mesh<'_>)]) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    for value in [
        lattice.spacing,
        lattice.step,
        settings.full,
        settings.reach,
        settings.sky_reach,
    ] {
        hasher.update(value.to_le_bytes());
    }
    for corner in [lattice.near.min, lattice.near.max] {
        for value in corner.array() {
            hasher.update(value.to_le_bytes());
        }
    }
    for value in [settings.rays, settings.every] {
        hasher.update((value as u64).to_le_bytes());
    }
    for (placed, mesh) in surfaces {
        hasher.update([placed.lod, u8::from(placed.thin), u8::from(placed.occludes)]);
        hasher.update(placed.place.to_le_bytes());
        hasher.update((mesh.faces.len() as u64).to_le_bytes());
        hasher.update([mesh
            .faces
            .first()
            .map_or(0, |face| face.sides.count() as u8)]);
        for (face, normals) in mesh.faces.iter().zip(mesh.normals) {
            for vector in face.corners.iter().chain(normals) {
                for value in vector.array() {
                    hasher.update(value.to_le_bytes());
                }
            }
        }
    }
    hasher.finalize().into()
}

impl<'a> Meshes<'a> {
    /// A placed surface's triangles and normals.
    pub fn of(&self, placed: &Placed) -> Mesh<'a> {
        Mesh {
            faces: placed.of(self.faces, self.lesser),
            normals: placed.of(self.normals, self.lesser_normals),
        }
    }
}

/// What a tile's rays found, before it is made bytes: what the next project takes over where the scene around the tile
/// is the same.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kept {
    /// Each fine point's received share; `None`: a point inside a solid, or no point.
    fine: Vec<Option<u8>>,
    /// Each coarse point's blocked parts; `None`: a point inside a solid.
    blocked: Vec<Option<[f32; 2]>>,
    /// Each coarse point's received share, as the fine ones'.
    open: Vec<Option<u8>>,
    sky: Vec<f32>,
    shut: Shut,
}

/// What the look for the eyes found at a tile's points where that is not the plain look's, and what it depends on.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Looked {
    /// Fine points by their index in the rectangle, with their received share as in [`Kept`].
    fine: Vec<(u32, Option<u8>)>,
    /// Coarse points, with their blocked parts and sky.
    coarse: Vec<(u32, Option<[f32; 2]>, f32)>,
    /// The box of the eyes found.
    to: Span,
}

/// All a tile keeps for the next project.
pub type Held = (Kept, Looked);

/// What else than the faces themselves is not as in the project before, for the look for the eyes.
pub struct Sights {
    /// The faces both have that are looked through in one alone.
    pub turned: Bvh,
    /// Boxes around the cells where an eye can be in one alone.
    pub cells: Bvh,
}

/// The faces a project has and the one before it had not, and the other way round.
pub struct Changes {
    pub added: Bvh,
    pub removed: Bvh,
    /// `None`: nothing found for the eyes is taken over.
    pub sights: Option<Sights>,
}

impl Changes {
    /// Of a project after none, or after one of the same faces.
    pub fn none() -> Self {
        Self {
            added: Bvh::build(&[], Vec::new()),
            removed: Bvh::build(&[], Vec::new()),
            sights: Some(Sights {
                turned: Bvh::build(&[], Vec::new()),
                cells: Bvh::build(&[], Vec::new()),
            }),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.removed.is_empty()
    }

    /// Whether one is within reach of a tile.
    fn reach(
        &self,
        chart: &Chart,
        tile: &Tile,
        mesh: Mesh<'_>,
        lattice: &Lattice,
        reach: f32,
    ) -> bool {
        let (low, high) = around(chart, tile, mesh, lattice, reach);
        self.added.touches(low, high) || self.removed.touches(low, high)
    }
}

/// The box a tile's points' rays of length `reach` stay in: its lowest and highest corners.
fn around(
    chart: &Chart,
    tile: &Tile,
    mesh: Mesh<'_>,
    lattice: &Lattice,
    reach: f32,
) -> ([f32; 3], [f32; 3]) {
    let axis = usize::from(chart.axis);
    let (mut low, mut high) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
    for &triangle in &tile.triangles {
        for corner in mesh.faces[triangle as usize].corners {
            for (axis, value) in corner.array().into_iter().enumerate() {
                low[axis] = low[axis].min(value);
                high[axis] = high[axis].max(value);
            }
        }
    }
    // A tile's points are at most a coarse square outside it and its triangles.
    let beside = lattice.spacing_of(tile.level + COARSE);
    for k in 0..2 {
        let across = (axis + 1 + k) % 3;
        let from = tile.at[k] as f32 * lattice.tile();
        low[across] = low[across].max(from);
        high[across] = high[across].min(from + lattice.tile());
    }
    // Along the axis a point beside a triangle is as much farther as its plane rises: no more than the plane goes
    // across, twice, since the axis is the one the normal leans to most.
    let margin = reach + 3.0 * beside;
    (low.map(|v| v - margin), high.map(|v| v + margin))
}

/// How many fine texels of a project's tiles were traced, taken over with their sky looked for again, and taken over whole.
#[derive(Clone, Copy, Debug, Default)]
pub struct Shares {
    pub traced: u64,
    pub sky: u64,
    pub whole: u64,
    /// Those of any that were looked at again for the eyes.
    pub looked: u64,
}

impl Shares {
    fn with(&self, other: &Self) -> Self {
        Self {
            traced: self.traced + other.traced,
            sky: self.sky + other.sky,
            whole: self.whole + other.whole,
            looked: self.looked + other.looked,
        }
    }
}

/// Every chart's tiles' values, in the charts' and tiles' order; a tile that reads another's texels has none.
/// `kept[chart]`, when there is one, is what that chart's tiles kept from the project before, and `changes` what
/// differs between the two scenes: a tile with no difference within reach keeps its near values, and its sky but for the
/// rays that meet a difference. Also returns what each tile keeps for the next project.
#[allow(clippy::too_many_arguments)]
pub fn bake(
    charts: &[Chart],
    placed: &[Placed],
    lattice: &Lattice,
    meshes: Meshes<'_>,
    views: &Views<'_>,
    settings: &Settings,
    kept: Vec<Option<Vec<Held>>>,
    changes: &Changes,
    progress: impl Fn(Progress) + Sync,
) -> (Vec<Vec<Values>>, Vec<Vec<Held>>, Shares) {
    let directions = hemisphere(settings.rays);
    let fifths = core::array::from_fn(|turn| {
        let (sin, cos) = (turn as f32).sin_cos();
        hemisphere((settings.rays / LOTS).max(1))
            .into_iter()
            .map(|d| Vec3::new(d.x * cos - d.y * sin, d.x * sin + d.y * cos, d.z))
            .collect()
    });
    let bvh = views.bvh();
    let (added, removed) = (Wide::new(&changes.added), Wide::new(&changes.removed));
    let cells = changes.sights.as_ref().map(|sights| &sights.cells);
    let cells = cells.map_or_else(|| Wide::new(&Bvh::build(&[], Vec::new())), Wide::new);
    let baker = Baker {
        lattice,
        views,
        wide: views.wide(),
        directions: &directions,
        fifths: &fifths,
        settings,
    };
    // The models that are not among the scene's faces, by render visual.
    let mut apart: BTreeMap<u32, Vec<Face>> = BTreeMap::new();
    for one in placed.iter().filter(|one| one.lod == 0 && !one.occludes) {
        apart
            .entry(one.visual)
            .or_default()
            .extend_from_slice(one.of(meshes.faces, meshes.lesser));
    }
    let apart: BTreeMap<u32, Wide> = apart
        .into_iter()
        .map(|(visual, faces)| (visual, Wide::new(&Bvh::of_some(&faces, &bvh.maps))))
        .collect();
    let mut before = kept.into_iter();
    // A tile is a thread's turn: a chart can be a whole ground.
    let mut turns = Vec::new();
    for (index, chart) in charts.iter().enumerate() {
        let mut kept = before.next().flatten().map(Vec::into_iter);
        for (at, tile) in chart.tiles.iter().enumerate() {
            // A tile a sample left out kept nothing.
            let kept = kept
                .as_mut()
                .and_then(Iterator::next)
                .filter(|(kept, _)| !kept.fine.is_empty());
            if tile.from.is_none() && settings.picks(chart, tile) {
                turns.push(((index, at), kept));
            }
        }
    }
    let of = |(index, at): (usize, usize)| {
        let chart: &Chart = &charts[index];
        let tile = &chart.tiles[at];
        let surface = &placed[chart.surface as usize];
        // A less detailed mesh's points may lie under the detailed one's faces by what it leaves out.
        let skip = if surface.lod == 0 {
            0.0
        } else {
            2.0 * lattice.spacing_of(tile.level)
        };
        (surface, chart, tile, meshes.of(surface), skip)
    };
    let texels = |(index, at): (usize, usize)| {
        (charts[index].sides.count() * charts[index].tiles[at].fine.texels.len()) as u64
    };
    let trees = [&added, &removed];
    // The rays: every tile's plain look, traced or taken over.
    let (tiles, rays) = pass(
        turns,
        |turn| texels(turn.0),
        settings.threads,
        Pass::Rays,
        &progress,
        |(place, before), stack| {
            let (surface, chart, tile, mesh, skip) = of(place);
            let len = texels(place);
            let mut shares = Shares::default();
            let held = match before
                .filter(|_| surface.occludes || changes.is_empty())
                .filter(|_| !changes.reach(chart, tile, mesh, lattice, settings.reach))
            {
                Some((mut kept, looked)) => {
                    if changes.is_empty() {
                        shares.whole = len;
                    } else {
                        shares.sky = len;
                        let points = baker.coarse_points(chart, tile, mesh);
                        baker.update(&mut kept, trees, &points, tile.coarse.size[0], skip, stack);
                    }
                    (kept, Some(looked))
                }
                None => {
                    shares.traced = len;
                    let own = apart.get(&surface.visual);
                    (baker.tile(chart, tile, mesh, own, skip, stack), None)
                }
            };
            ((place, held), shares)
        },
    );
    // The look for the eyes, over it.
    let (tiles, eyes) = pass(
        tiles,
        |tile| texels(tile.0),
        settings.threads,
        Pass::Eyes,
        &progress,
        |(place, (kept, looked)), stack| {
            let (surface, chart, tile, mesh, skip) = of(place);
            let mut shares = Shares::default();
            // The eyes look through what the scene has undrawn; a fixture hangs in the open.
            let looked = if surface.occludes {
                looked
                    .filter(|looked| {
                        let trees = [&added, &removed, &cells];
                        baker.stands(
                            (&kept, looked),
                            changes,
                            trees,
                            (chart, tile, mesh),
                            skip,
                            stack,
                        )
                    })
                    .unwrap_or_else(|| {
                        shares.looked = texels(place);
                        baker.see(chart, tile, mesh, &kept, skip, stack)
                    })
            } else {
                Looked::default()
            };
            let mut seen = kept.clone();
            looked.over(&mut seen);
            ((place, seen.values(tile), (kept, looked)), shares)
        },
    );
    let mut values: Vec<Vec<Values>> = Vec::with_capacity(charts.len());
    let mut keeps: Vec<Vec<Held>> = Vec::with_capacity(charts.len());
    for chart in charts {
        values.push(vec![Values::default(); chart.tiles.len()]);
        keeps.push(vec![Held::default(); chart.tiles.len()]);
    }
    for ((index, at), value, held) in tiles {
        (values[index][at], keeps[index][at]) = (value, held);
    }
    (values, keeps, rays.with(&eyes))
}

/// Does `work` on each of `turns` on `threads` threads: what it makes, in their order, and its shares together. Says
/// now and then how far it is, each turn weighing as many texels as `texels` says; those taken over count as well.
#[allow(clippy::too_many_arguments)]
fn pass<T: Send, R: Send>(
    turns: Vec<T>,
    texels: impl Fn(&T) -> u64 + Sync,
    threads: usize,
    which: Pass,
    progress: &(impl Fn(Progress) + Sync),
    work: impl Fn(T, &mut Stack) -> (R, Shares) + Sync,
) -> (Vec<R>, Shares) {
    let total = turns.iter().map(&texels).sum();
    let turns: Vec<Mutex<Option<T>>> = turns
        .into_iter()
        .map(|turn| Mutex::new(Some(turn)))
        .collect();
    let out: Vec<Mutex<Option<R>>> = turns.iter().map(|_| Mutex::new(None)).collect();
    let (next, done) = (AtomicUsize::new(0), AtomicU64::new(0));
    let shares = Mutex::new(Shares::default());
    let started = Instant::now();
    let said = Mutex::new(started);
    std::thread::scope(|scope| {
        for _ in 0..threads.max(1) {
            scope.spawn(|| {
                let mut stack = Stack::new();
                let mut own = Shares::default();
                loop {
                    let at = next.fetch_add(1, Ordering::Relaxed);
                    let Some(turn) = turns.get(at) else {
                        break;
                    };
                    let turn = turn.lock().unwrap().take().expect("a turn is taken once");
                    let len = texels(&turn);
                    let (made, one) = work(turn, &mut stack);
                    *out[at].lock().unwrap() = Some(made);
                    own = own.with(&one);
                    let done = done.fetch_add(len, Ordering::Relaxed) + len;
                    if let Ok(mut said) = said.try_lock()
                        && said.elapsed() >= SAY
                    {
                        *said = Instant::now();
                        progress(Progress {
                            pass: which,
                            done,
                            total,
                            elapsed: started.elapsed(),
                        });
                    }
                }
                let mut all = shares.lock().unwrap();
                *all = all.with(&own);
            });
        }
    });
    let out = out
        .into_iter()
        .map(|made| made.into_inner().unwrap().expect("every turn was taken"))
        .collect();
    (out, shares.into_inner().unwrap())
}

/// How often a long bake says how far it is.
const SAY: Duration = Duration::from_secs(10);

/// What a bake goes over its tiles for.
#[derive(Clone, Copy, Debug)]
pub enum Pass {
    Rays,
    Eyes,
}

/// How far a pass is, in the fine texels of its tiles, taken over or not.
#[derive(Clone, Copy, Debug)]
pub struct Progress {
    pub pass: Pass,
    pub done: u64,
    pub total: u64,
    pub elapsed: Duration,
}

impl std::fmt::Display for Progress {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let share = self.done as f64 / self.total.max(1) as f64;
        let elapsed = self.elapsed.as_secs_f64();
        let pass = match self.pass {
            Pass::Rays => "rays",
            Pass::Eyes => "look for the eyes",
        };
        write!(f, "{pass}: {:.0} % in {elapsed:.0} s", 100.0 * share)?;
        if share > 0.01 {
            write!(f, ", about {:.0} s left", elapsed * (1.0 / share - 1.0))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bvh::Skin;
    use crate::charts;
    use crate::eyes::Eyes;
    use crate::volume::Box3;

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
        for normal in [
            Vec3::new(0.0, 0.0, 1.0),
            Vec3::new(0.0, 0.0, -1.0),
            Vec3::new(0.6, 0.0, 0.8),
            Vec3::new(0.0, 1.0, 0.0),
        ] {
            let (t, b) = frame(normal);
            assert!(
                t.dot(b).abs() < 1e-6
                    && t.dot(normal).abs() < 1e-6
                    && b.dot(normal).abs() < 1e-6
                    && (t.dot(t) - 1.0).abs() < 1e-6
            );
        }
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
        let bvh = Bvh::build(&faces, Vec::new());
        let settings = Settings {
            full: 1.0,
            reach: 2.0,
            rays: 256,
            sky_reach: 100.0,
            threads: 2,
            every: 1,
        };
        let meshes = Meshes {
            faces: &faces,
            normals: &normals,
            lesser: &[],
            lesser_normals: &[],
        };
        let nowhere = Eyes::nowhere();
        let bake = |bvh: &Bvh, kept, changes: &Changes| {
            let views = Views::new(&[], bvh, &nowhere, 1);
            bake(
                &charts,
                &placed,
                &lattice,
                meshes,
                &views,
                &settings,
                kept,
                changes,
                |_| (),
            )
        };
        let (values, kept, shares) = bake(&bvh, Vec::new(), &Changes::none());
        assert_eq!((shares.sky, shares.whole), (0, 0));
        // Baked again with everything kept: the same values, and no ray.
        let again = |kept: &Vec<Vec<Held>>| kept.iter().cloned().map(Some).collect::<Vec<_>>();
        let (same, _, shares) = bake(&bvh, again(&kept), &Changes::none());
        assert_eq!(same, values);
        assert_eq!((shares.traced, shares.sky), (0, 0));
        // A roof over a part of it, then without the roof: as baked from nothing, and most of it kept.
        let roof = quad(
            v(2.0, 6.0, -1.0),
            v(5.0, 6.0, -1.0),
            v(5.0, 6.0, 2.0),
            v(2.0, 6.0, 2.0),
        );
        let roofed: Vec<Face> = faces.iter().chain(&roof).copied().collect();
        let under = Bvh::build(&roofed, Vec::new());
        let (whole, whole_kept, _) = bake(&under, Vec::new(), &Changes::none());
        assert_ne!(whole, values);
        let changes = Changes {
            added: Bvh::build(&roof, Vec::new()),
            ..Changes::none()
        };
        let (added, added_kept, shares) = bake(&under, again(&kept), &changes);
        assert_eq!(added, whole);
        assert_eq!(added_kept, whole_kept);
        assert!(shares.sky > 0, "{shares:?}");
        let changes = Changes {
            removed: Bvh::build(&roof, Vec::new()),
            ..Changes::none()
        };
        let (removed, removed_kept, _) = bake(&bvh, again(&added_kept), &changes);
        assert_eq!(removed, values);
        assert_eq!(removed_kept, kept);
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
        // sky is cut by the wall; 5.5 m out nothing is blocked.
        let coarse = |z: u8, x: u8| {
            held.coarse[usize::from(x - tile.coarse.origin[1]) * usize::from(tile.coarse.size[0])
                + usize::from(z - tile.coarse.origin[0])]
        };
        let [along_z, along_x, sky] = coarse(2, 1);
        assert!(
            along_x < 110 && along_z.abs_diff(128) < 6 && sky < 235,
            "{along_z} {along_x} {sky}"
        );
        assert_eq!(coarse(2, 6)[..2], [128, 128]);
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
        let eyes = Eyes::of(&faces, &[], &[v(1.5, 0.0, 1.5)], &near);
        let lattice = Lattice {
            spacing: 0.05,
            near,
            step: 8.0,
        };
        let charts = charts::of_scene(&placed, &faces, &[], &lattice, 2);
        let bvh = Bvh::build(&faces, Vec::new());
        let views = Views::new(&faces, &bvh, &eyes, 2);
        let meshes = Meshes {
            faces: &faces,
            normals: &normals,
            lesser: &[],
            lesser_normals: &[],
        };
        let settings = Settings {
            full: 1.0,
            reach: 2.0,
            rays: 256,
            sky_reach: 100.0,
            threads: 2,
            every: 1,
        };
        let changes = Changes::none();
        let (values, kept, _) = bake(
            &charts,
            &placed,
            &lattice,
            meshes,
            &views,
            &settings,
            Vec::new(),
            &changes,
            |_| (),
        );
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
            (values[0][index].fine[texel], kept[0][index].0.fine[texel])
        };
        let (under, alone) = at(3.02, 3.02);
        assert!(
            alone.is_none_or(|alone| alone < 40) && under > 200,
            "{alone:?} {under}"
        );
        // What a wall closes stays.
        let (wall, alone) = at(3.02, 0.02);
        assert!(wall.abs_diff(alone.unwrap()) < 12, "{alone:?} {wall}");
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
        let eyes = Eyes::of(&faces, &[], &[v(1.5, 0.0, 1.5)], &near);
        let lattice = Lattice {
            spacing: 0.05,
            near,
            step: 8.0,
        };
        let charts = charts::of_scene(&placed, &faces, &[], &lattice, 2);
        let bvh = Bvh::build(&faces, Vec::new());
        let views = Views::new(&faces, &bvh, &eyes, 2);
        let meshes = Meshes {
            faces: &faces,
            normals: &normals,
            lesser: &[],
            lesser_normals: &[],
        };
        let settings = Settings {
            full: 1.0,
            reach: 2.0,
            rays: 256,
            sky_reach: 100.0,
            threads: 2,
            every: 1,
        };
        let changes = Changes::none();
        let (values, kept, _) = bake(
            &charts,
            &placed,
            &lattice,
            meshes,
            &views,
            &settings,
            Vec::new(),
            &changes,
            |_| (),
        );
        // Its side over the floor is half open, all along.
        assert_eq!(charts.len(), 2);
        for (chart, (values, kept)) in charts.iter().zip(values.iter().zip(&kept)) {
            let tile = chart.tiles.len() / 2;
            assert!(!kept[tile].1.fine.is_empty());
            let texels = &chart.tiles[tile].fine.texels;
            for (&value, _) in
                (values[tile].fine.iter().zip(texels)).filter(|(_, t)| **t != Texel::Unused)
            {
                assert!((90..150).contains(&value), "{:?}", values[tile].fine);
            }
        }
    }
}
