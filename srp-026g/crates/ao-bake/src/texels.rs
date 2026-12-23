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
//! at the same point), and else the nearest point of the chart's triangles. A point inside a solid (most of its
//! directions end on the back of a face within `full`) has no value of its own and takes its neighbours'.

use std::collections::HashMap;
use std::simd::cmp::SimdPartialOrd;
use std::simd::num::SimdFloat;
use std::simd::{Select, f32x8};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::beam::{Beam, Eight, Lanes, RAYS, Rays, Stack, WIDTH, Wide, eight_wide};
use crate::bvh::{Bvh, Face, Skin};
use crate::charts::{COARSE, Chart, Lattice, Rect, Texel, Tile};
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

/// What is asked of points.
#[derive(Clone, Copy, PartialEq)]
enum Ask {
    Near,
    Sky,
    Both,
}

/// What each of `points` (at most [`RAYS`], beside each other) sees. `skip`: the backs of faces nearer than this are
/// passed through by what looks within reach (a less detailed mesh lies a little inside the detailed one that
/// occludes).
fn views(
    wide: &Wide<'_>,
    points: &[Point],
    directions: &[Vec3],
    settings: &Settings,
    skip: f32,
    ask: Ask,
    stack: &mut Stack,
) -> [View; RAYS] {
    eight_wide(
        #[inline(always)]
        || views_inlined(wide, points, directions, settings, skip, ask, stack),
    )
}

/// A packet's points: the frame its directions stand in, and what has been counted.
#[derive(Clone, Copy)]
struct Packet {
    used: Lanes,
    tangent: Eight,
    bitangent: Eight,
    normal: Eight,
    face: Eight,
    open: f32x8,
    blocked: Eight,
    counted: f32x8,
    inside: f32x8,
    up: f32x8,
    clear: f32x8,
}

#[inline(always)]
fn views_inlined(
    wide: &Wide<'_>,
    points: &[Point],
    directions: &[Vec3],
    settings: &Settings,
    skip: f32,
    ask: Ask,
    stack: &mut Stack,
) -> [View; RAYS] {
    let origins: Vec<Vec3> = points.iter().map(|point| point.at + point.face * LIFT).collect();
    // The points of one face lie in a plane that none of their rays go under.
    let face = points[0].face;
    let over = points
        .iter()
        .all(|point| point.face == face)
        .then(|| (face, origins.iter().map(|at| face.dot(*at)).fold(f32::INFINITY, f32::min)));
    let near = (ask != Ask::Sky).then(|| Beam::new(wide, &origins, settings.reach, over));
    let far = (ask != Ask::Near).then(|| Beam::new(wide, &origins, settings.sky_reach, over));
    let mut packets: Vec<Packet> = points
        .chunks(WIDTH)
        .map(|chunk| {
            let of = |pick: fn(&Point) -> Vec3| {
                Eight::of((0..WIDTH).map(|lane| pick(chunk.get(lane).unwrap_or(&chunk[0]))))
            };
            Packet {
                used: Lanes::from_array(core::array::from_fn(|lane| lane < chunk.len())),
                tangent: of(|point| frame(point.normal).0),
                bitangent: of(|point| frame(point.normal).1),
                normal: of(|point| point.normal),
                face: of(|point| point.face),
                open: f32x8::splat(0.0),
                blocked: Eight::default(),
                counted: f32x8::splat(0.0),
                inside: f32x8::splat(0.0),
                up: f32x8::splat(0.0),
                clear: f32x8::splat(0.0),
            }
        })
        .collect();
    let mut rays = [Rays::NONE; RAYS / WIDTH];
    let rays = &mut rays[..packets.len()];
    let (zero, one) = (f32x8::splat(0.0), f32x8::splat(1.0));
    let (full, reach) = (f32x8::splat(settings.full), f32x8::splat(settings.reach));
    for local in directions {
        let [x, y, z] = local.array().map(f32x8::splat);
        for (packet, rays) in packets.iter().zip(rays.iter_mut()) {
            let (t, b, n) = (&packet.tangent, &packet.bitangent, &packet.normal);
            let direction = Eight {
                x: t.x * x + b.x * y + n.x * z,
                y: t.y * x + b.y * y + n.y * z,
                z: t.z * x + b.z * y + n.z * z,
            };
            *rays = Rays {
                direction,
                // Under the face's own plane the surface itself is in the way: not a direction of this point.
                asked: packet.used & direction.dot(&packet.face).simd_gt(f32x8::splat(0.02)),
                distance: reach,
                inside: Lanes::splat(false),
            };
        }
        if let Some(near) = &near {
            if !near.is_clear() {
                near.walk::<false>(rays, skip, stack);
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
        }
        if let Some(far) = &far {
            let mut any = false;
            for (packet, rays) in packets.iter_mut().zip(rays.iter_mut()) {
                let up = rays.asked & rays.direction.y.simd_gt(zero);
                packet.up += up.select(one, zero);
                // What met a face within reach does not see the sky.
                rays.asked = up & rays.distance.simd_ge(reach);
                rays.distance = f32x8::splat(settings.sky_reach);
                any |= rays.asked.any();
            }
            if any && !far.is_clear() {
                far.walk::<true>(rays, 0.0, stack);
            }
            for (packet, rays) in packets.iter_mut().zip(rays.iter()) {
                packet.clear += rays.asked.select(one, zero);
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
                let (x, y) = (left + packet % 2 * 4 + lane % 4, top + packet / 2 * 2 + lane / 4);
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
    /// itself nearest to it (the weights brought inside).
    fn points(&self, p: [f32; 2]) -> Option<(Vec3, Point)> {
        let weights = self.weights(p)?;
        let [a, b, c] = self.face.corners;
        let plane = a * weights[0] + b * weights[1] + c * weights[2];
        // Bring the weights inside: clamp each a little over 0 and share what is left (near enough the nearest
        // point for a point a texel beside the triangle). Not at 0: a point on the triangle's very edge is on the
        // plane of whatever meets it there (a floor's edge on its wall), and its rays would start inside that face.
        let held = weights.map(|w| w.max(1e-3));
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

    /// How far `(u, v)` is outside the triangle, 0 inside (by the most negative corner weight times its height).
    fn outside(&self, p: [f32; 2]) -> f32 {
        self.weights(p).map_or(f32::INFINITY, |weights| {
            weights.iter().fold(0.0f32, |worst, &w| worst.max(-w))
        })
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
    bvh: &'a Bvh,
    wide: &'a Wide<'a>,
    directions: &'a [Vec3],
    settings: &'a Settings,
}

impl Baker<'_> {
    /// The surface points of a rectangle of spacing `spacing` in tile `tile`: one for each texel that is read.
    fn points(
        &self,
        chart: &Chart,
        tile: &Tile,
        rect: &Rect,
        spacing: f32,
        mesh: Mesh<'_>,
    ) -> Vec<Option<Point>> {
        let (tile_side, bvh) = (self.lattice.tile(), self.bvh);
        let Mesh { faces, normals } = mesh;
        let axis = usize::from(chart.axis);
        let squares = (tile_side / spacing).round() as i32;
        let of = |triangle: u32| Seen {
            face: &faces[triangle as usize],
            normals: &normals[triangle as usize],
            axis,
        };
        let mut out = Vec::with_capacity(rect.texels.len());
        for v in 0..rect.size[1] {
            for u in 0..rect.size[0] {
                let texel =
                    rect.texels[usize::from(v) * usize::from(rect.size[0]) + usize::from(u)];
                let place = [0, 1].map(|k| {
                    let local = i32::from(rect.origin[k]) + i32::from([u, v][k]);
                    ((tile.at[k] * squares - 1 + local) as f32 + 0.5) * spacing
                });
                out.push(match texel {
                    Texel::Unused => None,
                    Texel::Covered(triangle) => of(triangle).points(place).map(|(_, point)| point),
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
                                // Where the triangle's plane continues: on a surface there (the next chart's), or not.
                                match bvh.nearest(
                                    plane + point.face * CONTINUES,
                                    point.face * -1.0,
                                    2.0 * CONTINUES,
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

    /// What each point of a rectangle sees; `None` where there is no point.
    fn look(
        &self,
        points: &[Option<Point>],
        width: u8,
        skip: f32,
        ask: Ask,
        stack: &mut Stack,
    ) -> Vec<Option<View>> {
        let mut out = vec![None; points.len()];
        let mut together = Vec::with_capacity(RAYS);
        for run in runs(points, usize::from(width)) {
            together.clear();
            together.extend(run.iter().filter_map(|&index| points[index as usize]));
            let seen = views(
                self.wide,
                &together,
                self.directions,
                self.settings,
                skip,
                ask,
                stack,
            );
            for (index, view) in run.into_iter().zip(seen) {
                out[index as usize] = Some(view);
            }
        }
        out
    }

    /// One tile's values. `skip`: how far behind the detailed level's faces its mesh may lie.
    fn tile(
        &self,
        chart: &Chart,
        tile: &Tile,
        mesh: Mesh<'_>,
        skip: f32,
        known: Option<&Kept>,
        stack: &mut Stack,
    ) -> (Values, Kept) {
        let lattice = self.lattice;
        let axis = usize::from(chart.axis);
        let coarse_points = self.points(
            chart,
            tile,
            &tile.coarse,
            lattice.spacing_of(tile.level + COARSE),
            mesh,
        );
        let ask = if known.is_some() {
            Ask::Sky
        } else {
            Ask::Both
        };
        let looked = self.look(&coarse_points, tile.coarse.size[0], skip, ask, stack);
        // What the faces within reach give: baked, or kept from a project that had the model among the same faces.
        let kept = match known {
            Some(kept) => kept.clone(),
            None => {
                let fine_points = self.points(
                    chart,
                    tile,
                    &tile.fine,
                    lattice.spacing_of(tile.level),
                    mesh,
                );
                let mut fine: Vec<Option<[f32; 1]>> = self
                    .look(&fine_points, tile.fine.size[0], skip, Ask::Near, stack)
                    .into_iter()
                    .map(|view| view?.near.map(|(open, _)| [open]))
                    .collect();
                // A whole rectangle inside a solid is seen by no one; closed.
                fill(
                    &mut fine,
                    tile.fine.size,
                    |index| tile.fine.texels[index] != Texel::Unused,
                    [0.0],
                );
                let blocked = looked
                    .iter()
                    .map(|view| {
                        let (_, blocked) = (*view)?.near?;
                        let blocked = blocked.array();
                        Some([blocked[(axis + 1) % 3], blocked[(axis + 2) % 3]])
                    })
                    .collect();
                Kept {
                    fine: fine
                        .into_iter()
                        .map(|value| value.map_or(0, |[open]| byte(open)))
                        .collect(),
                    blocked,
                }
            }
        };
        // The sky is the whole scene's: every project's own.
        let mut coarse: Vec<Option<[f32; 3]>> = looked
            .iter()
            .zip(&kept.blocked)
            .map(|(view, blocked)| {
                let (view, [u, v]) = ((*view)?, (*blocked)?);
                Some([u, v, view.sky])
            })
            .collect();
        fill(
            &mut coarse,
            tile.coarse.size,
            |index| tile.coarse.texels[index] != Texel::Unused,
            [0.0, 0.0, 0.0],
        );
        let values = Values {
            fine: kept.fine.clone(),
            coarse: coarse
                .into_iter()
                .map(|value| {
                    value.map_or([128, 128, 0], |[u, v, sky]| {
                        [signed(u), signed(v), byte(sky)]
                    })
                })
                .collect(),
        };
        (values, kept)
    }
}

/// Gives each texel of a rectangle that has no value (`None`: inside a solid) the mean of its neighbours' (of its
/// eight) that have, those beside a value first; one that never gets any (the whole rectangle is inside) is
/// `fallback`.
fn fill<const N: usize>(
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

/// The scene's occluding faces by where they are, to name the ones near a placed model.
pub struct Near {
    /// A digest of each face: its corners and how it stops a ray.
    digests: Vec<u64>,
    boxes: Vec<[Vec3; 2]>,
    /// The faces whose box touches each cell of [`Near::CELL`] metres.
    cells: HashMap<[i32; 3], Vec<u32>>,
}

impl Near {
    const CELL: f32 = 8.0;

    fn cell(point: Vec3) -> [i32; 3] {
        point
            .array()
            .map(|coordinate| (coordinate / Self::CELL).floor() as i32)
    }

    /// Over `faces`, whose cut-out skins name `maps`.
    pub fn new(faces: &[Face], maps: &[crate::bvh::AlphaMap]) -> Self {
        use std::hash::{Hash, Hasher};
        let of_map: Vec<u64> = maps
            .iter()
            .map(|map| {
                let mut hasher = std::hash::DefaultHasher::new();
                (map.width(), map.texels()).hash(&mut hasher);
                hasher.finish()
            })
            .collect();
        let (mut digests, mut boxes) = (
            Vec::with_capacity(faces.len()),
            Vec::with_capacity(faces.len()),
        );
        let mut cells: HashMap<[i32; 3], Vec<u32>> = HashMap::new();
        for (index, face) in faces.iter().enumerate() {
            let mut hasher = std::hash::DefaultHasher::new();
            for corner in face.corners {
                corner.array().map(f32::to_bits).hash(&mut hasher);
            }
            if let Skin::Cutout { uv, map, reference } = face.skin {
                (
                    uv.map(|pair| pair.map(f32::to_bits)),
                    of_map[map as usize],
                    reference,
                )
                    .hash(&mut hasher);
            }
            digests.push(hasher.finish());
            let [a, b, c] = face.corners;
            let (low, high) = (a.min(b).min(c), a.max(b).max(c));
            boxes.push([low, high]);
            let (from, to) = (Self::cell(low), Self::cell(high));
            for x in from[0]..=to[0] {
                for y in from[1]..=to[1] {
                    for z in from[2]..=to[2] {
                        cells.entry([x, y, z]).or_default().push(index as u32);
                    }
                }
            }
        }
        Self {
            digests,
            boxes,
            cells,
        }
    }

    /// The digests of the faces whose box is within `reach` of the box from `low` to `high`, sorted.
    pub fn of(&self, low: Vec3, high: Vec3, reach: f32) -> Vec<u64> {
        let margin = Vec3::new(reach, reach, reach);
        let (low, high) = (low - margin, high + margin);
        let (from, to) = (Self::cell(low), Self::cell(high));
        let mut found = Vec::new();
        for x in from[0]..=to[0] {
            for y in from[1]..=to[1] {
                for z in from[2]..=to[2] {
                    found.extend(self.cells.get(&[x, y, z]).into_iter().flatten().copied());
                }
            }
        }
        found.sort_unstable();
        found.dedup();
        let apart = |face: &u32| {
            let [face_low, face_high] = self.boxes[*face as usize];
            let (a, b, c, d) = (
                face_low.array(),
                face_high.array(),
                low.array(),
                high.array(),
            );
            (0..3).any(|axis| b[axis] < c[axis] || a[axis] > d[axis])
        };
        let mut digests: Vec<u64> = found
            .iter()
            .filter(|face| !apart(face))
            .map(|&face| self.digests[face as usize])
            .collect();
        digests.sort_unstable();
        digests
    }
}

/// What a placed model's kept values depend on, as a digest: the lattice, the rays, its own surfaces (their level,
/// place, triangles and normals) and every occluding face of the scene within the rays' reach of it.
pub fn key(
    lattice: &Lattice,
    settings: &Settings,
    surfaces: &[(&Placed, Mesh<'_>)],
    near: &Near,
) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    for value in [lattice.spacing, lattice.step, settings.full, settings.reach] {
        hasher.update(value.to_le_bytes());
    }
    for corner in [lattice.near.min, lattice.near.max] {
        for value in corner.array() {
            hasher.update(value.to_le_bytes());
        }
    }
    hasher.update((settings.rays as u64).to_le_bytes());
    let mut low = Vec3::new(f32::INFINITY, f32::INFINITY, f32::INFINITY);
    let mut high = Vec3::new(f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
    for (placed, mesh) in surfaces {
        hasher.update([placed.lod]);
        hasher.update(placed.place.to_le_bytes());
        hasher.update((mesh.faces.len() as u64).to_le_bytes());
        for (face, normals) in mesh.faces.iter().zip(mesh.normals) {
            for corner in face.corners {
                low = low.min(corner);
                high = high.max(corner);
            }
            for vector in face.corners.iter().chain(normals) {
                for value in vector.array() {
                    hasher.update(value.to_le_bytes());
                }
            }
        }
    }
    for digest in near.of(low, high, settings.reach) {
        hasher.update(digest.to_le_bytes());
    }
    hasher.finalize().into()
}

impl<'a> Meshes<'a> {
    /// A placed surface's triangles and normals.
    pub fn of(&self, placed: &Placed) -> Mesh<'a> {
        let (faces, normals) = if placed.lod == 0 {
            (self.faces, self.normals)
        } else {
            (self.lesser, self.lesser_normals)
        };
        let range = placed.first..placed.first + placed.count;
        Mesh {
            faces: &faces[range.clone()],
            normals: &normals[range],
        }
    }
}

/// What a tile bakes to from the faces within reach of it alone: its fine values, and its coarse points' blocked
/// parts (`None`: a point inside a solid). The same for the same model among the same faces, whatever else the
/// project has; the sky's share is not in it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kept {
    fine: Vec<u8>,
    blocked: Vec<Option<[f32; 2]>>,
}

/// Every chart's tiles' values, in the charts' and tiles' order; a tile that reads another's texels has none.
/// `known[chart]`, when there is one, is what that chart's tiles kept from an earlier bake of the same model
/// among the same faces: only the sky is looked for again. Also returns what each tile keeps.
pub fn bake(
    charts: &[Chart],
    placed: &[Placed],
    lattice: &Lattice,
    meshes: Meshes<'_>,
    bvh: &Bvh,
    settings: &Settings,
    known: &[Option<&[Kept]>],
) -> (Vec<Vec<Values>>, Vec<Vec<Kept>>) {
    let Meshes {
        faces,
        normals,
        lesser,
        lesser_normals,
    } = meshes;
    let directions = hemisphere(settings.rays);
    let wide = Wide::new(bvh);
    let baker = Baker {
        lattice,
        bvh,
        wide: &wide,
        directions: &directions,
        settings,
    };
    let mut out: Vec<(Vec<Values>, Vec<Kept>)> = charts
        .iter()
        .map(|chart| {
            (
                vec![Values::default(); chart.tiles.len()],
                vec![Kept::default(); chart.tiles.len()],
            )
        })
        .collect();
    let next = AtomicUsize::new(0);
    {
        // A chart's lock is taken once, by the thread that drew its number.
        let slots: Vec<Mutex<&mut (Vec<Values>, Vec<Kept>)>> =
            out.iter_mut().map(Mutex::new).collect();
        std::thread::scope(|scope| {
            for _ in 0..settings.threads.max(1) {
                scope.spawn(|| {
                    let mut stack = Stack::new();
                    loop {
                        let index = next.fetch_add(1, Ordering::Relaxed);
                        let (Some(chart), Some(slot)) = (charts.get(index), slots.get(index))
                        else {
                            break;
                        };
                        let surface = &placed[chart.surface as usize];
                        let (from, from_normals) = if surface.lod == 0 {
                            (faces, normals)
                        } else {
                            (lesser, lesser_normals)
                        };
                        let range = surface.first..surface.first + surface.count;
                        let mesh = Mesh {
                            faces: &from[range.clone()],
                            normals: &from_normals[range],
                        };
                        let mut slot = slot.lock().unwrap();
                        for (at, one) in chart.tiles.iter().enumerate() {
                            if one.from.is_some() || !(index + at).is_multiple_of(settings.every) {
                                continue;
                            }
                            // A less detailed mesh's points may lie under the detailed one's faces by what it leaves out.
                            let skip = if surface.lod == 0 {
                                0.0
                            } else {
                                2.0 * lattice.spacing_of(one.level)
                            };
                            let known = known
                                .get(index)
                                .copied()
                                .flatten()
                                .and_then(|tiles| tiles.get(at));
                            let (values, kept) = baker.tile(chart, one, mesh, skip, known, &mut stack);
                            slot.0[at] = values;
                            slot.1[at] = kept;
                        }
                    }
                });
            }
        });
    }
    out.into_iter().unzip()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bvh::Skin;
    use crate::charts;
    use crate::volume::Box3;

    fn quad(a: Vec3, b: Vec3, c: Vec3, d: Vec3) -> [Face; 2] {
        [
            Face {
                corners: [a, b, c],
                skin: Skin::Solid,
            },
            Face {
                corners: [a, c, d],
                skin: Skin::Solid,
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
        }];
        let lattice = Lattice {
            spacing: 0.25,
            near: Box3 {
                min: v(-10.0, -10.0, -10.0),
                max: v(10.0, 10.0, 10.0),
            },
            step: 8.0,
        };
        let charts = charts::of_scene(&placed, &faces, &[], &lattice);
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
        let (values, kept) = bake(&charts, &placed, &lattice, meshes, &bvh, &settings, &[]);
        // Baked again with everything but the sky kept: the same values.
        let known: Vec<Option<&[Kept]>> = kept.iter().map(|tiles| Some(tiles.as_slice())).collect();
        assert_eq!(
            bake(&charts, &placed, &lattice, meshes, &bvh, &settings, &known).0,
            values
        );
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
}
