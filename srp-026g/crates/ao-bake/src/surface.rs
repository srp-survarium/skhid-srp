//! How much surface a scene has inside a box, as area and as samples of a given spacing: what a carrier of
//! contact-scale shade would have to hold.

use std::collections::HashSet;

use crate::bvh::Face;
use crate::math::Vec3;
use crate::volume::Box3;

#[derive(Clone, Copy, Debug, Default)]
pub struct Surface {
    /// Square metres of faces whose centre is inside the box.
    pub area: f64,
    /// Distinct (cell, facing) pairs the faces cover: a cell of the spacing, and which of the six axis directions
    /// the face there mostly faces.
    pub samples: usize,
    /// Distinct cells with any sample.
    pub cells: usize,
    /// Distinct blocks of 4 x 4 x 4 cells with any sample.
    pub blocks: usize,
}

/// The surface of `faces` inside `volume`, sampled every `spacing` metres.
pub fn measure(faces: &[Face], volume: &Box3, spacing: f32, solid_only: bool) -> Surface {
    let mut out = Surface::default();
    let mut samples: HashSet<u64> = HashSet::new();
    let inside = |p: Vec3| {
        p.x >= volume.min.x
            && p.x <= volume.max.x
            && p.y >= volume.min.y
            && p.y <= volume.max.y
            && p.z >= volume.min.z
            && p.z <= volume.max.z
    };
    for face in faces {
        if solid_only && face.skin != crate::bvh::Skin::Solid {
            continue;
        }
        let [a, b, c] = face.corners;
        let normal = (b - a).cross(c - a);
        let double = normal.dot(normal).sqrt();
        if double <= 0.0 || !inside((a + b + c) * (1.0 / 3.0)) {
            continue;
        }
        out.area += f64::from(double) * 0.5;
        let n = normal.array();
        let axis = (0..3)
            .max_by(|&i, &j| n[i].abs().total_cmp(&n[j].abs()))
            .unwrap();
        let facing = (axis * 2 + usize::from(n[axis] < 0.0)) as u64;
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        let p = [a.array(), b.array(), c.array()];
        let low = |k: usize| p.iter().map(|q| q[k]).fold(f32::INFINITY, f32::min);
        let high = |k: usize| p.iter().map(|q| q[k]).fold(f32::NEG_INFINITY, f32::max);
        let (u0, u1) = (
            (low(u) / spacing).floor() as i64,
            (high(u) / spacing).floor() as i64,
        );
        let (v0, v1) = (
            (low(v) / spacing).floor() as i64,
            (high(v) / spacing).floor() as i64,
        );
        // The plane's third coordinate over (u, v): n · (x - a) = 0.
        for iu in u0..=u1 {
            for iv in v0..=v1 {
                let (cu, cv) = ((iu as f32 + 0.5) * spacing, (iv as f32 + 0.5) * spacing);
                // Inside the triangle's projection, or within half a cell of it (a thin face still gets its cells).
                let edge = |q: [f32; 3], r: [f32; 3]| {
                    (r[u] - q[u]) * (cv - q[v]) - (r[v] - q[v]) * (cu - q[u])
                };
                let (e0, e1, e2) = (edge(p[0], p[1]), edge(p[1], p[2]), edge(p[2], p[0]));
                let slack = spacing * (double / n[axis].abs()).sqrt().max(spacing);
                let within = (e0 >= -slack && e1 >= -slack && e2 >= -slack)
                    || (e0 <= slack && e1 <= slack && e2 <= slack);
                if !within {
                    continue;
                }
                let w = p[0][axis] - (n[u] * (cu - p[0][u]) + n[v] * (cv - p[0][v])) / n[axis];
                let w = w.clamp(low(axis), high(axis));
                let mut index = [0i64; 3];
                index[axis] = (w / spacing).floor() as i64;
                index[u] = iu;
                index[v] = iv;
                let key = ((index[0] + (1 << 19)) as u64) << 43
                    | ((index[1] + (1 << 19)) as u64) << 23
                    | ((index[2] + (1 << 19)) as u64) << 3
                    | facing;
                samples.insert(key);
            }
        }
    }
    out.samples = samples.len();
    let cells: HashSet<u64> = samples.iter().map(|key| key >> 3).collect();
    out.cells = cells.len();
    let blocks: HashSet<u64> = cells
        .iter()
        .map(|cell| {
            let (x, y, z) = (cell >> 40, (cell >> 20) & 0xFFFFF, cell & 0xFFFFF);
            (x >> 2) << 40 | (y >> 2) << 20 | (z >> 2)
        })
        .collect();
    out.blocks = blocks.len();
    out
}
