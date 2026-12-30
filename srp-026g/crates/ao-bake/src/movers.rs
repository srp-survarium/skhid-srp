//! What a thing that is not in the bake closes of a surface point's half sphere, in closed form
//! (docs/notes/baked-ao.md, 7): the same arithmetic as `shaders/sm_4_0/baked_ao_shapes.h`, for `mover-check` to hold
//! against counted rays, and the boxes `mover-shapes` fits to a model's mesh.
//!
//! The solid angle a convex shape fills is bounded by arcs: a box's by great circles, a capsule's by two great
//! circles (the planes through the point that touch both spheres) and an arc of each sphere's own circle. The
//! integral of the directions over it is a sum over those arcs (Lambert), a vector `f`; for a shape wholly over the
//! horizon `f . n / pi` is the cosine-weighted share it closes. One the horizon cuts is taken for the round cap of
//! the same `f`, which has a closed form for that ([`share`]).

use std::f32::consts::PI;

use ao_grid::movers::{Box3, MOST_BOXES};

use crate::bvh::{Bvh, Face, Holes, Ray, Sides, Skin};
use crate::math::Vec3;

pub fn length(v: Vec3) -> f32 {
    v.dot(v).sqrt()
}

pub fn unit(v: Vec3) -> Vec3 {
    v * (1.0 / length(v).max(1e-9))
}

pub fn smoothstep(low: f32, high: f32, value: f32) -> f32 {
    let t = ((value - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Two spheres and what lies between them.
#[derive(Clone, Copy, Debug)]
pub struct Capsule {
    pub a: Vec3,
    pub a_radius: f32,
    pub b: Vec3,
    pub b_radius: f32,
}

impl Capsule {
    /// How far `point` is from its surface, negative inside.
    pub fn distance(&self, point: Vec3) -> f32 {
        let along = self.b - self.a;
        let long = length(along);
        let axis = along * (1.0 / long);
        let from = point - self.a;
        let up = from.dot(axis);
        let out = length(from - axis * up);
        let lean = (self.a_radius - self.b_radius) / long;
        let at = (up + out * lean / (1.0 - lean * lean).sqrt()).clamp(0.0, long);
        length(from - axis * at) - (self.a_radius + (self.b_radius - self.a_radius) * at / long)
    }

    /// The integral of the directions from `point` it fills. A point inside sees the capsule shrunk until it is on
    /// its surface: a mesh lies a little inside or outside the capsule fitted to it, and closes nothing of itself.
    pub fn directions(&self, point: Vec3) -> Vec3 {
        let shrink = (1e-4 - self.distance(point)).max(0.0);
        let (a, b) = (self.a - point, self.b - point);
        let (aa, bb, ab) = (a.dot(a), b.dot(b), a.dot(b));
        let ra = (self.a_radius - shrink).clamp(1e-3, 0.9999 * aa.sqrt());
        let rb = (self.b_radius - shrink).clamp(1e-3, 0.9999 * bb.sqrt());
        let across = a.cross(b);
        let area = across.dot(across);
        let (sin2_a, sin2_b) = (ra * ra / aa, rb * rb / bb);
        // One sphere is seen inside the other.
        let larger = || {
            if sin2_a > sin2_b {
                unit(a) * (PI * sin2_a)
            } else {
                unit(b) * (PI * sin2_b)
            }
        };
        if area <= 1e-6 * aa * bb {
            return larger();
        }
        // The part in the plane of the two centres of the unit normals of the two planes that touch both spheres.
        let g = (a * (rb * ab - ra * bb) + b * (ra * ab - rb * aa)) * (1.0 / area);
        let gg = g.dot(g);
        if gg >= 1.0 {
            return larger();
        }
        let touching = g + across * ((1.0 - gg) / area).sqrt();
        let (ta, tb) = (a + touching * ra, b + touching * rb);
        let (ka, kb) = (aa - ra * ra, bb - rb * rb);
        let mut sum = g * -(ta.dot(tb) / (ka * kb).sqrt()).clamp(-1.0, 1.0).acos();
        for (centre, square, sin2, tangent, k, other) in
            [(a, aa, sin2_a, ta, ka, b), (b, bb, sin2_b, tb, kb, a)]
        {
            let axis = centre * (1.0 / square.sqrt());
            let (sine, cosine) = (sin2.sqrt(), (k / square).sqrt());
            let outward = unit(other - axis * other.dot(axis)) * -1.0;
            let c = (tangent.dot(outward) / (k.sqrt() * sine)).clamp(-1.0, 1.0);
            sum = sum + axis * (c.acos() * sin2) - outward * (sine * cosine * (1.0 - c * c).sqrt());
        }
        sum
    }
}

/// A box turned any way: its half sides along its axes.
#[derive(Clone, Copy, Debug)]
pub struct Turned {
    pub centre: Vec3,
    pub axes: [Vec3; 3],
    pub half: [f32; 3],
}

impl Turned {
    fn local(&self, point: Vec3) -> [f32; 3] {
        let from = point - self.centre;
        self.axes.map(|axis| from.dot(axis))
    }

    pub fn distance(&self, point: Vec3) -> f32 {
        let local = self.local(point);
        let past = |axis: usize| (local[axis].abs() - self.half[axis]).max(0.0);
        length(Vec3::new(past(0), past(1), past(2)))
    }

    /// As [`Capsule::directions`], for a point outside.
    pub fn directions(&self, point: Vec3) -> Vec3 {
        let local = self.local(point);
        let to = self.centre - point;
        let faces = |axis: usize, side: f32| side * local[axis] > self.half[axis];
        let mut sum = Vec3::default();
        for axis in 0..3 {
            let (u, w) = ((axis + 1) % 3, (axis + 2) % 3);
            for (su, sw) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
                // An edge is on the outline when one of its two faces is seen.
                if faces(u, su) == faces(w, sw) {
                    continue;
                }
                let middle =
                    to + self.axes[u] * (su * self.half[u]) + self.axes[w] * (sw * self.half[w]);
                let (from, till) = (
                    middle - self.axes[axis] * self.half[axis],
                    middle + self.axes[axis] * self.half[axis],
                );
                let normal = from.cross(till);
                let sine = length(normal).max(1e-9);
                let arc = normal * (0.5 * sine.atan2(from.dot(till)) / sine);
                sum = if arc.dot(to) < 0.0 {
                    sum - arc
                } else {
                    sum + arc
                };
            }
        }
        sum
    }
}

/// The cosine-weighted share of the half sphere over `normal` a shape of directions `f` closes: `f . n / pi`, and for
/// one the horizon cuts, the round cap's of the same `f` (Quilez, "sphere ambient occlusion").
pub fn share(f: Vec3, normal: Vec3) -> f32 {
    let size = length(f);
    if size < 1e-9 {
        return 0.0;
    }
    let sin2 = (size / PI).min(1.0);
    let up = f.dot(normal) / size;
    let sine = sin2.sqrt();
    if up >= sine {
        return sin2 * up;
    }
    if up <= -sine {
        return 0.0;
    }
    let cot = ((1.0 - sin2) / sin2).max(0.0).sqrt();
    let k = (1.0 - up * up / sin2).max(0.0).sqrt();
    let level = (1.0 - up * up).sqrt().max(1e-6);
    let whole = up * (-up * cot / level).clamp(-1.0, 1.0).acos() - cot * k;
    ((whole * sin2 + (k / cot.max(1e-6)).atan()) / PI).clamp(0.0, 1.0)
}

/// A point of a mesh's surface and the bone that moves it.
#[derive(Clone, Copy, Debug)]
struct Sample {
    at: Vec3,
    bone: u8,
}

/// Points over a triangle no farther apart than `step`.
fn sample(corners: [Vec3; 3], bone: u8, step: f32, into: &mut Vec<Sample>) {
    let [a, b, c] = corners;
    let longest = length(b - a).max(length(c - a)).max(length(c - b));
    let parts = ((longest / step).ceil() as usize).clamp(1, 256);
    for i in 0..=parts {
        for j in 0..=parts - i {
            let at = a + (b - a) * (i as f32 / parts as f32) + (c - a) * (j as f32 / parts as f32);
            into.push(Sample { at, bone });
        }
    }
}

fn bounds(samples: &[Sample]) -> (Vec3, Vec3) {
    let first = samples[0].at;
    samples.iter().fold((first, first), |(low, high), sample| {
        (low.min(sample.at), high.max(sample.at))
    })
}

/// A box's volume, its thinnest side at least [`THIN`]'s: what the fit keeps small, so that the boxes hold little air.
fn volume((low, high): (Vec3, Vec3)) -> f32 {
    let d = high - low;
    d.x.max(2.0 * THIN) * d.y.max(2.0 * THIN) * d.z.max(2.0 * THIN)
}

/// Splits past this share of the whole's volume stop: they are not worth a box.
const WORTH: f32 = 0.04;
/// Half a box's least side, metres.
const THIN: f32 = 0.002;

/// Rays through a box for its `solid`.
const CHORDS: usize = 1024;

/// A model's boxes, each with the share of the rays through it, of every direction, that its mesh stops there.
pub fn boxes(triangles: &[([Vec3; 3], u8)]) -> Vec<Box3> {
    let corners = || {
        triangles
            .iter()
            .flat_map(|(corners, _)| corners.iter().copied())
    };
    let Some(first) = corners().next() else {
        return Vec::new();
    };
    let (low, high) = corners().fold((first, first), |(low, high), c| (low.min(c), high.max(c)));
    let longest = (high - low).array().into_iter().fold(0.0, f32::max);
    let mut samples = Vec::new();
    for &(corners, bone) in triangles {
        sample(corners, bone, (longest / 96.0).max(1e-3), &mut samples);
    }
    let faces: Vec<Face> = triangles
        .iter()
        .map(|&(corners, _)| Face {
            corners,
            skin: Skin::Solid,
            sides: Sides::Front,
        })
        .collect();
    let mesh = Bvh::build(&faces, Holes::default());
    let mut boxes = fit(samples);
    for shape in &mut boxes {
        shape.solid = solid(&mesh, shape);
    }
    boxes
}

/// Of the lines through a box, as many through each piece of its silhouette whatever the direction, the share that
/// meets the mesh between the box's two sides.
fn solid(mesh: &Bvh, shape: &Box3) -> f32 {
    let (centre, half) = (Vec3::from_array(shape.centre), shape.half);
    let radius = length(Vec3::from_array(half));
    let (mut through, mut stopped) = (0usize, 0usize);
    let mut at = 0u32;
    while through < CHORDS && at < 64 * CHORDS as u32 {
        at += 1;
        // A direction over the sphere and a place over the disc across it, by four low-discrepancy sequences.
        let part = |step: f64| (0.5 + step * f64::from(at)).fract() as f32;
        let up = 2.0 * part(0.856_674_883_854_502_9) - 1.0;
        let (sine, cosine) = (2.0 * PI * part(0.733_891_856_627_126)).sin_cos();
        let flat = (1.0 - up * up).max(0.0).sqrt();
        let way = Vec3::new(flat * cosine, up, flat * sine);
        let aside = unit(
            if up.abs() < 0.9 {
                Vec3::new(0.0, 1.0, 0.0)
            } else {
                Vec3::new(1.0, 0.0, 0.0)
            }
            .cross(way),
        );
        let (sine, cosine) = (2.0 * PI * part(0.628_706_721_036_156_9)).sin_cos();
        let off = radius * part(0.538_597_257_279_309_9).sqrt();
        let from = (aside * cosine + way.cross(aside) * sine) * off - way * (2.0 * radius);
        let (mut enter, mut leave) = (0.0f32, f32::INFINITY);
        for axis in 0..3 {
            let (o, d) = (from.array()[axis], way.array()[axis]);
            let d = if d.abs() < 1e-9 { 1e-9 } else { d };
            let (a, b) = ((-half[axis] - o) / d, (half[axis] - o) / d);
            enter = enter.max(a.min(b));
            leave = leave.min(a.max(b));
        }
        if enter >= leave {
            continue;
        }
        through += 1;
        let start = centre + from + way * (enter - 1e-4);
        stopped += usize::from(mesh.any(start, way, leave - enter + 2e-4, Ray::Eye));
    }
    stopped as f32 / through.max(1) as f32
}

/// Boxes that together hold every sample, made by splitting the bounds where it takes the most air out of them.
fn fit(samples: Vec<Sample>) -> Vec<Box3> {
    if samples.is_empty() {
        return Vec::new();
    }
    let whole = volume(bounds(&samples));
    let mut parts = vec![samples];
    while parts.len() < MOST_BOXES {
        let best = parts
            .iter()
            .enumerate()
            .flat_map(|(at, part)| split(part).map(|(gain, axis, line)| (gain, at, axis, line)))
            .max_by(|a, b| a.0.total_cmp(&b.0));
        let Some((_, at, axis, line)) = best.filter(|best| best.0 > WORTH * whole) else {
            break;
        };
        let part = parts.swap_remove(at);
        let (low, high) = part
            .into_iter()
            .partition(|sample| sample.at.array()[axis] < line);
        parts.extend([low, high]);
    }
    parts
        .iter()
        .map(|part| {
            let (low, high) = bounds(part);
            let mut count = [0usize; 256];
            for sample in part {
                count[usize::from(sample.bone)] += 1;
            }
            let bone = (0..256).max_by_key(|&bone| (count[bone], 256 - bone));
            Box3 {
                bone: bone.unwrap_or(0) as u32,
                centre: ((low + high) * 0.5).array(),
                half: ((high - low) * 0.5).array().map(|half| half.max(THIN)),
                solid: 1.0,
            }
        })
        .collect()
}

/// The place to cut a part that takes the most air out of its box: what it takes, the axis, the line.
fn split(part: &[Sample]) -> Option<(f32, usize, f32)> {
    const BINS: usize = 32;
    let all = bounds(part);
    let (low, side) = (all.0.array(), (all.1 - all.0).array());
    let mut best: Option<(f32, usize, f32)> = None;
    for axis in 0..3 {
        if side[axis] < 4.0 * THIN {
            continue;
        }
        let mut bins: [Option<(Vec3, Vec3)>; BINS] = [None; BINS];
        for sample in part {
            let along = (sample.at.array()[axis] - low[axis]) / side[axis];
            let bin = &mut bins[((along * BINS as f32) as usize).min(BINS - 1)];
            *bin = Some(join(*bin, (sample.at, sample.at)));
        }
        let mut after = [None; BINS + 1];
        for at in (0..BINS).rev() {
            after[at] = match (bins[at], after[at + 1]) {
                (Some(bin), rest) => Some(join(rest, bin)),
                (None, rest) => rest,
            };
        }
        let mut before = None;
        for at in 1..BINS {
            if let Some(bin) = bins[at - 1] {
                before = Some(join(before, bin));
            }
            let (Some(one), Some(other)) = (before, after[at]) else {
                continue;
            };
            let gain = volume(all) - volume(one) - volume(other);
            if best.is_none_or(|best| gain > best.0) {
                best = Some((gain, axis, low[axis] + side[axis] * at as f32 / BINS as f32));
            }
        }
    }
    best
}

fn join(one: Option<(Vec3, Vec3)>, other: (Vec3, Vec3)) -> (Vec3, Vec3) {
    one.map_or(other, |one| (one.0.min(other.0), one.1.max(other.1)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ball_over_the_floor_closes_the_sine_squared_and_half_of_it_none_under_the_floor() {
        let ball = |height: f32| Capsule {
            a: Vec3::new(0.0, height, 0.0),
            a_radius: 0.5,
            b: Vec3::new(0.0, height, 1e-3),
            b_radius: 0.5,
        };
        let up = Vec3::new(0.0, 1.0, 0.0);
        let from = Vec3::default();
        assert!((share(ball(1.0).directions(from), up) - 0.25).abs() < 1e-3);
        assert!(share(ball(-1.0).directions(from), up) < 1e-3);
        // A floor point the horizon cuts a ball in two for: half its cap, cosine-weighted.
        let beside = Capsule {
            a: Vec3::new(1.0, 0.0, 0.0),
            a_radius: 0.5,
            b: Vec3::new(1.0, 0.0, 1e-3),
            b_radius: 0.5,
        };
        let half = share(beside.directions(from), up);
        let alpha = 0.5f32.asin();
        assert!(
            (half - (alpha - alpha.sin() * alpha.cos()) / PI).abs() < 1e-3,
            "{half}"
        );
    }

    #[test]
    fn a_wide_box_closes_the_half_sphere_it_stands_in() {
        let axes = [
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
            Vec3::new(0.0, 0.0, 1.0),
        ];
        let wall = Turned {
            centre: Vec3::new(500.001, 0.0, 0.0),
            axes,
            half: [500.0, 500.0, 500.0],
        };
        let closed = share(wall.directions(Vec3::default()), axes[1]);
        assert!((closed - 0.5).abs() < 0.01, "{closed}");
    }
}
