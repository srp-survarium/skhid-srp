// SPDX-License-Identifier: GPL-3.0-or-later
//! The triangles of a map's surfaces, as a card takes them.

use game_files::Path;
use game_files::mesh::{self, Vertices};

use crate::ids::{Column, MeshId};
use crate::space::OwnBox;
use crate::{MapError, TooMany};

/// A vertex without its place, as the file has it: normal, tangent and binormal (4 x `u8` each, in the order z, y, x,
/// unused), UV (2 x half). All three directions are the author's; the game computes none from the others.
pub type Rest = [u8; 16];

/// All meshes of a map, one after another.
///
/// - `positions` and `rest` are of the same vertices.
/// - The vertices of coloured meshes come before all others and `colours` has theirs, so vertex `i` has a colour
///   exactly where `i < colours.len()`.
/// - Every mesh's ranges are in `indices` and `positions`, and each of its indices, which count from its first vertex,
///   is less than its number of vertices.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Geometry {
    pub meshes: Column<MeshId, Mesh>,
    /// In the model's own frame, in metres. Apart from the rest, for the passes that need nothing else.
    pub positions: Vec<[f32; 3]>,
    pub rest: Vec<Rest>,
    pub colours: Vec<[u8; 4]>,
    pub indices: Vec<u16>,
}

/// Where a mesh lies in its [`Geometry`]: what an indexed draw is called with, and how many vertices it has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mesh {
    pub first_index: u32,
    pub index_count: u32,
    pub first_vertex: u32,
    pub vertex_count: u32,
}

const _: () = assert!(size_of::<Mesh>() == 16);

/// Whether the author gave the vertices a colour.
///
/// One without is drawn as if it were white. The game does so too, but for the weight of a second layer, which it takes
/// from the UV's x then (0x1DE124), and for wind, which sways the whole model instead of bending its leaves
/// (`static_mesh_vertex_input.h`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Colours {
    None,
    Authored,
}

impl Geometry {
    pub fn colours_of(&self, mesh: MeshId) -> Colours {
        if (self.meshes[mesh].first_vertex as usize) < self.colours.len() {
            Colours::Authored
        } else {
            Colours::None
        }
    }
}

/// A [`Geometry`] in the making. The two kinds of vertices are apart until it is known how many have a colour.
#[derive(Default)]
pub(crate) struct Meshes {
    /// `first_vertex` counts within the mesh's own kind.
    meshes: Column<MeshId, (Colours, Mesh)>,
    plain: Pool,
    coloured: Pool,
    colours: Vec<[u8; 4]>,
    indices: Vec<u16>,
}

#[derive(Default)]
struct Pool {
    positions: Vec<[f32; 3]>,
    rest: Vec<Rest>,
}

impl Pool {
    /// Takes vertices without their colours in, 12 bytes of a place and then [`Rest`]. Returns which is the first.
    fn extend<'bytes>(&mut self, vertices: impl Iterator<Item = &'bytes [u8; 28]>) -> usize {
        let first = self.positions.len();
        for vertex in vertices {
            let (place, _) = vertex.as_chunks::<4>();
            self.positions
                .push(std::array::from_fn(|axis| f32::from_le_bytes(place[axis])));
            self.rest
                .push(*vertex.last_chunk().expect("28 are more than 16"));
        }
        first
    }
}

/// What [`Meshes::push`] took in.
#[derive(Clone, Copy)]
pub(crate) struct Taken {
    pub mesh: MeshId,
    /// `None` without vertices.
    pub filled: Option<OwnBox>,
}

impl Meshes {
    /// Takes the mesh of the file `path` in.
    pub fn push(&mut self, path: &Path, mesh: &mesh::Mesh<'_>) -> Result<Taken, MapError> {
        let (colours, first_vertex, pool) = match mesh.vertices() {
            Vertices::Still(vertices) => {
                let first = self.plain.extend(vertices.iter());
                (Colours::None, first, &self.plain)
            }
            Vertices::StillColoured(vertices) => {
                let bare =
                    (vertices.iter()).map(|vertex| vertex.first_chunk().expect("32 are over 28"));
                let first = self.coloured.extend(bare);
                let colours =
                    (vertices.iter()).map(|vertex| *vertex.last_chunk().expect("32 are over 4"));
                self.colours.extend(colours);
                (Colours::Authored, first, &self.coloured)
            }
            Vertices::OneBone(_)
            | Vertices::TwoBones(_)
            | Vertices::ThreeBones(_)
            | Vertices::FourBones(_) => return Err(MapError::Skinned { mesh: path.clone() }),
        };
        let positions = &pool.positions[first_vertex..];
        let mut filled = None::<OwnBox>;
        for (vertex, &place) in positions.iter().enumerate() {
            if !place.iter().all(|number| number.is_finite()) {
                let mesh = path.clone();
                return Err(MapError::NoPlace { mesh, vertex });
            }
            let here = OwnBox {
                least: place,
                most: place,
            };
            filled.get_or_insert(here).join(&here);
        }
        let row = Mesh {
            first_index: count(self.indices.len(), "indices")?,
            index_count: count(mesh.triangles().len() * 3, "indices")?,
            first_vertex: count(first_vertex, "vertices")?,
            vertex_count: count(positions.len(), "vertices")?,
        };
        self.indices.extend(mesh.triangles().flatten());
        Ok(Taken {
            mesh: self.meshes.push((colours, row))?,
            filled,
        })
    }

    pub fn finish(self) -> Result<Geometry, TooMany> {
        let mut together = self.coloured;
        let before_plain = count(together.positions.len(), "vertices")?;
        together.positions.extend(self.plain.positions);
        together.rest.extend(self.plain.rest);
        // A mesh's first vertex is at most their number, so it fits where that does.
        count(together.positions.len(), "vertices")?;
        let mut meshes = Column::default();
        for (_, (colours, mesh)) in self.meshes.iter() {
            let mut mesh = *mesh;
            if *colours == Colours::None {
                mesh.first_vertex += before_plain;
            }
            meshes.push(mesh)?;
        }
        Ok(Geometry {
            meshes,
            positions: together.positions,
            rest: together.rest,
            colours: self.colours,
            indices: self.indices,
        })
    }
}

/// `number` as a draw takes it.
fn count(number: usize, what: &'static str) -> Result<u32, TooMany> {
    u32::try_from(number).map_err(|_| TooMany {
        what,
        most: u32::MAX as usize,
    })
}
