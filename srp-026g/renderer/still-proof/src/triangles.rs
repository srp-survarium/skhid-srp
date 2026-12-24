// SPDX-License-Identifier: GPL-3.0-or-later
//! Every triangle of the placed models, in the world.

use scene::Map;
use scene::draws::Level;
use scene::ids::{Column, Id, MaterialId, StillId};
use shaders::surface::Sides;

use crate::vector::{Vector, cross, dot, minus};

pub struct Triangle {
    pub corners: [Vector; 3],
    /// Across it, on the side of its front. Of no certain length.
    pub front: Vector,
    pub still: StillId,
    pub material: MaterialId,
    pub sides: Sides,
    /// In the map's geometry.
    pub vertices: [u32; 3],
}

/// Those of the models that have a level.
pub fn of(map: &Map, levels: &[Option<Level>]) -> Vec<Triangle> {
    let (geometry, draws) = (map.geometry(), map.draws());
    let mut triangles = Vec::new();
    for group in draws.groups() {
        let mesh = &geometry.meshes[group.mesh];
        let indices = &geometry.indices[mesh.first_index as usize..][..mesh.index_count as usize];
        let sides = map.materials().keys[group.material].sides;
        for &still in draws.rows_of(group) {
            if !levels[still.row()].is_some_and(|level| group.levels.has(level)) {
                continue;
            }
            let rows = map.stills().world[still]
                .rows()
                .map(|row| row.map(f64::from));
            let axis = |axis: usize| -> Vector { std::array::from_fn(|row| rows[row][axis]) };
            let mirrored = dot(axis(0), cross(axis(1), axis(2))) < 0.0;
            let place = |vertex: u32| -> Vector {
                let [x, y, z] = geometry.positions[vertex as usize].map(f64::from);
                rows.map(|[of_x, of_y, of_z, at]| of_x * x + of_y * y + of_z * z + at)
            };
            for &corners in indices.as_chunks::<3>().0 {
                let vertices = corners.map(|index| mesh.first_vertex + u32::from(index));
                let corners = vertices.map(place);
                let [a, b, c] = corners;
                // With x right, y up and z ahead this points to who sees a, b and c run clockwise, which is the front
                // of what the author made. A mirrored model shows the same front.
                let across = cross(minus(b, a), minus(c, a));
                triangles.push(Triangle {
                    corners,
                    front: if mirrored { across.map(|x| -x) } else { across },
                    still,
                    material: group.material,
                    sides,
                    vertices,
                });
            }
        }
    }
    triangles
}

/// How many of the triangles have their front where the author's normals point, and how many not.
pub fn fronts(map: &Map, triangles: &[Triangle]) -> [usize; 2] {
    let normals = Normals::new(map);
    let mut counts = [0; 2];
    for triangle in triangles {
        let along: f64 = (triangle.vertices.iter())
            .map(|&vertex| dot(normals.of(triangle.still, vertex, 0), triangle.front))
            .sum();
        counts[usize::from(along < 0.0)] += 1;
    }
    counts
}

/// The author's directions, in the world.
pub struct Normals<'map> {
    map: &'map Map,
    /// Of each model's matrix the inverse of its transpose.
    inverse: Column<StillId, [Vector; 3]>,
}

impl<'map> Normals<'map> {
    pub fn new(map: &'map Map) -> Self {
        let inverse = map.stills().world.map(|_, world| {
            let rows = world.rows().map(|[x, y, z, _]| [x, y, z].map(f64::from));
            let [a, b, c] = rows;
            let whole = dot(a, cross(b, c));
            [cross(b, c), cross(c, a), cross(a, b)].map(|row| row.map(|x| x / whole))
        });
        Self { map, inverse }
    }

    /// `which`: 0 the normal, 1 the tangent, 2 the binormal. Of no certain length.
    pub fn of(&self, still: StillId, vertex: u32, which: usize) -> Vector {
        let bytes = &self.map.geometry().rest[vertex as usize][which * 4..];
        // z, y, x.
        let own = [bytes[2], bytes[1], bytes[0]].map(|byte| f64::from(byte) / 255.0 * 2.0 - 1.0);
        self.inverse[still].map(|row| dot(row, own))
    }
}
