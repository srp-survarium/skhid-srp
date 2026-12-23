// SPDX-License-Identifier: GPL-3.0-or-later
//! One surface of a model: `render/<surface>/export_properties` says what its vertices are, `render/<surface>/converted_model`
//! holds them and the triangles.

use crate::Path;
use crate::chunk::{Chunks, elements};
use crate::config::{Fields, parse};
use crate::fault::{Fault, ParseError, Parsed, Wrong};
use crate::space::{Corners, Own, Point};

/// `render/<surface>/export_properties`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeshProperties {
    pub layout: Layout,
    pub corners: Corners<Own>,
}

/// What a vertex is made of. The number is the file's `type`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Layout {
    /// 28 bytes: position 3 x `f32`; normal, tangent, binormal 4 x `u8` each; UV 2 x half.
    Still = 0,
    /// 32 bytes: the same and a colour, 4 x `u8`.
    StillColoured = 2,
    /// 36 bytes (0x1CD9D0): position; 4 bones `u8`; normal, tangent, binormal; UV 2 x `f32`.
    OneBone = 44,
    /// 40 bytes (0x1CD7E0 on): one weight `f32` more, after the bones. The last bone's weight is what is left of 1.
    TwoBones = 45,
    /// 44 bytes: two weights.
    ThreeBones = 46,
    /// 48 bytes (0x1CD400): three weights.
    FourBones = 47,
}

impl Layout {
    fn of(number: i32) -> Result<Self, Fault> {
        Ok(match number {
            0 => Self::Still,
            2 => Self::StillColoured,
            44 => Self::OneBone,
            45 => Self::TwoBones,
            46 => Self::ThreeBones,
            47 => Self::FourBones,
            number => {
                return Err(Fault::UnknownNumber {
                    what: "vertex layout",
                    number: number.into(),
                });
            }
        })
    }

    /// Bytes a vertex.
    pub fn stride(self) -> usize {
        match self {
            Self::Still => 28,
            Self::StillColoured => 32,
            Self::OneBone => 36,
            Self::TwoBones => 40,
            Self::ThreeBones => 44,
            Self::FourBones => 48,
        }
    }
}

pub(crate) fn corners(fields: &mut Fields<'_>) -> Parsed<Corners<Own>> {
    fields.table("bounding_box", |fields| {
        Ok(Corners {
            min: Point::new(fields.three("min")?),
            max: Point::new(fields.three("max")?),
        })
    })
}

impl MeshProperties {
    pub fn parse(path: &Path, bytes: &[u8]) -> Result<Self, ParseError> {
        parse(path, bytes, |fields| {
            // The exporter's figures. The executable does not have the names of the first two.
            fields.unused(&["bounding_sphere", "source", "version"]);
            Ok(Self {
                layout: Layout::of(fields.whole("type")?)
                    .map_err(|fault| Wrong::from(fault).under("type"))?,
                corners: corners(fields)?,
            })
        })
    }
}

/// A surface's triangles.
///
/// Every index is less than the number of vertices, and the number of indices is a multiple of three.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mesh<'bytes> {
    vertices: Vertices<'bytes>,
    /// Little endian.
    indices: &'bytes [[u8; 2]],
}

/// The vertices as the file has them, by their layout. A card takes the bytes as they are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Vertices<'bytes> {
    Still(&'bytes [[u8; 28]]),
    StillColoured(&'bytes [[u8; 32]]),
    OneBone(&'bytes [[u8; 36]]),
    TwoBones(&'bytes [[u8; 40]]),
    ThreeBones(&'bytes [[u8; 44]]),
    FourBones(&'bytes [[u8; 48]]),
}

/// What the game reads of a mesh file (0x16EA30).
const VERTICES: u32 = 3;
const INDICES: u32 = 4;
/// Figures of the exporters of the builds that maps and weapons were ported from. The game asks for none of them.
const OF_EXPORTERS: [u32; 5] = [0x6E, 0x6F, 0x70, 0x71, 0x72];

impl<'bytes> Mesh<'bytes> {
    pub fn parse(path: &Path, layout: Layout, bytes: &'bytes [u8]) -> Result<Self, ParseError> {
        Self::of(layout, bytes).map_err(|wrong| wrong.of(path))
    }

    fn of(layout: Layout, bytes: &'bytes [u8]) -> Parsed<Self> {
        let (mut vertices, mut indices) = (None, None);
        for chunk in Chunks::of(bytes) {
            let chunk = chunk.map_err(|fault| Wrong::from(fault).under("chunks"))?;
            let slot = match chunk.kind {
                VERTICES => &mut vertices,
                INDICES => &mut indices,
                kind if OF_EXPORTERS.contains(&kind) => continue,
                kind => {
                    let what = "chunk";
                    let number = kind.into();
                    return Err(Fault::UnknownNumber { what, number }.into());
                }
            };
            if slot.replace(chunk.body).is_some() {
                return Err(Fault::ChunkTwice(chunk.kind).into());
            }
        }
        let vertices = vertices.ok_or(Fault::NoChunk(VERTICES))?;
        let vertices =
            Vertices::of(layout, vertices).map_err(|fault| Wrong::from(fault).under("vertices"))?;
        let indices = indices.ok_or(Fault::NoChunk(INDICES))?;
        let indices = triangles(indices, vertices.count())
            .map_err(|fault| Wrong::from(fault).under("indices"))?;
        Ok(Self { vertices, indices })
    }

    pub fn vertices(&self) -> Vertices<'bytes> {
        self.vertices
    }

    pub fn triangles(&self) -> impl ExactSizeIterator<Item = [u16; 3]> + use<'bytes> {
        let (triangles, _) = self.indices.as_chunks::<3>();
        triangles
            .iter()
            .map(|triangle| triangle.map(u16::from_le_bytes))
    }

    /// The indices' bytes, for a card.
    pub fn index_bytes(&self) -> &'bytes [u8] {
        self.indices.as_flattened()
    }
}

/// The indices of a chunk, each less than `vertices`, in whole triangles.
fn triangles(body: &[u8], vertices: usize) -> Result<&[[u8; 2]], Fault> {
    let indices = elements::<2>(body, "indices")?;
    if indices.len() % 3 != 0 {
        return Err(Fault::Count {
            what: "indices",
            found: indices.len(),
            wanted: indices.len().next_multiple_of(3),
        });
    }
    match (indices.iter().map(|&index| u16::from_le_bytes(index)))
        .find(|&index| usize::from(index) >= vertices)
    {
        Some(index) => Err(Fault::IndexOutOfRange { index, vertices }),
        None => Ok(indices),
    }
}

/// A vertex of any layout, its numbers as the file has them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    pub position: Point<Own>,
    pub normal: Packed,
    pub tangent: Packed,
    pub binormal: Packed,
    pub uv: [f32; 2],
    pub extra: Extra,
}

/// What a vertex has besides, by its layout.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Extra {
    None,
    Colour([u8; 4]),
    /// Places in the model's bind pose and the share of each, as many as the layout has. The shares sum to 1, for the
    /// last is computed from the others; places past the layout's number are 0 and have the share 0.
    Bones {
        bones: [u8; 4],
        shares: [f32; 4],
    },
}

/// A direction as four bytes: z, y, x and one that is not used; each `byte / 255 * 2 - 1`. As authored: a tangent's
/// length need not be 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Packed(pub [u8; 4]);

impl Packed {
    pub fn xyz(self) -> [f32; 3] {
        let [z, y, x, _] = self.0.map(|byte| f32::from(byte) / 255.0 * 2.0 - 1.0);
        [x, y, z]
    }
}

impl<'bytes> Vertices<'bytes> {
    fn of(layout: Layout, body: &'bytes [u8]) -> Result<Self, Fault> {
        let what = "vertices";
        Ok(match layout {
            Layout::Still => Self::Still(elements(body, what)?),
            Layout::StillColoured => Self::StillColoured(elements(body, what)?),
            Layout::OneBone => Self::OneBone(elements(body, what)?),
            Layout::TwoBones => Self::TwoBones(elements(body, what)?),
            Layout::ThreeBones => Self::ThreeBones(elements(body, what)?),
            Layout::FourBones => Self::FourBones(elements(body, what)?),
        })
    }

    pub fn layout(&self) -> Layout {
        match self {
            Self::Still(_) => Layout::Still,
            Self::StillColoured(_) => Layout::StillColoured,
            Self::OneBone(_) => Layout::OneBone,
            Self::TwoBones(_) => Layout::TwoBones,
            Self::ThreeBones(_) => Layout::ThreeBones,
            Self::FourBones(_) => Layout::FourBones,
        }
    }

    pub fn count(&self) -> usize {
        match self {
            Self::Still(vertices) => vertices.len(),
            Self::StillColoured(vertices) => vertices.len(),
            Self::OneBone(vertices) => vertices.len(),
            Self::TwoBones(vertices) => vertices.len(),
            Self::ThreeBones(vertices) => vertices.len(),
            Self::FourBones(vertices) => vertices.len(),
        }
    }

    /// All vertices one after another, [`Layout::stride`] bytes each.
    pub fn bytes(&self) -> &'bytes [u8] {
        match self {
            Self::Still(vertices) => vertices.as_flattened(),
            Self::StillColoured(vertices) => vertices.as_flattened(),
            Self::OneBone(vertices) => vertices.as_flattened(),
            Self::TwoBones(vertices) => vertices.as_flattened(),
            Self::ThreeBones(vertices) => vertices.as_flattened(),
            Self::FourBones(vertices) => vertices.as_flattened(),
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = Vertex> + use<'bytes> {
        let layout = self.layout();
        self.bytes()
            .chunks_exact(layout.stride())
            .map(move |bytes| Vertex::read(layout, bytes))
    }
}

/// Reads a vertex from its front to its end.
struct Reader<'bytes>(&'bytes [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> [u8; N] {
        let (taken, rest) =
            (self.0.split_first_chunk()).expect("the fields of a layout are as long as its stride");
        self.0 = rest;
        *taken
    }

    fn float(&mut self) -> f32 {
        f32::from_le_bytes(self.take())
    }

    fn half(&mut self) -> f32 {
        half(u16::from_le_bytes(self.take()))
    }

    fn three(&mut self) -> [f32; 3] {
        std::array::from_fn(|_| self.float())
    }
}

impl Vertex {
    /// `bytes` is as long as the layout's stride.
    fn read(layout: Layout, bytes: &[u8]) -> Self {
        let mut from = Reader(bytes);
        let position = Point::new(from.three());
        let bones = match layout {
            Layout::Still | Layout::StillColoured => None,
            Layout::OneBone => Some(1),
            Layout::TwoBones => Some(2),
            Layout::ThreeBones => Some(3),
            Layout::FourBones => Some(4),
        }
        .map(|used| {
            let mut bones = from.take::<4>();
            bones[used..].fill(0);
            let mut shares = [0.0; 4];
            let mut left = 1.0;
            for share in &mut shares[..used - 1] {
                *share = from.float();
                left -= *share;
            }
            shares[used - 1] = left;
            Extra::Bones { bones, shares }
        });
        let normal = Packed(from.take());
        let tangent = Packed(from.take());
        let binormal = Packed(from.take());
        let uv = std::array::from_fn(|_| {
            if bones.is_some() {
                from.float()
            } else {
                from.half()
            }
        });
        let extra = match (bones, layout) {
            (Some(bones), _) => bones,
            (None, Layout::StillColoured) => Extra::Colour(from.take()),
            (None, _) => Extra::None,
        };
        Self {
            position,
            normal,
            tangent,
            binormal,
            uv,
            extra,
        }
    }
}

/// The 16-bit float `bits`, exactly.
fn half(bits: u16) -> f32 {
    let sign = u32::from(bits & 0x8000) << 16;
    let exponent = u32::from(bits >> 10 & 0x1F);
    let fraction = u32::from(bits & 0x3FF);
    match exponent {
        // 2^-24 steps; a product of two exact numbers of so few bits is exact.
        0 => {
            let size = fraction as f32 * f32::from_bits(0x3380_0000);
            f32::from_bits(size.to_bits() | sign)
        }
        31 => f32::from_bits(sign | 0x7F80_0000 | fraction << 13),
        _ => f32::from_bits(sign | (exponent + 112) << 23 | fraction << 13),
    }
}

#[cfg(test)]
mod tests {
    use super::{Extra, Layout, Mesh, half};
    use crate::Fault;
    use crate::build::path;

    #[test]
    fn a_half_is_the_number_that_its_fields_say() {
        for bits in 0..=u16::MAX {
            let (sign, exponent) = (
                if bits >> 15 == 0 { 1.0 } else { -1.0 },
                i32::from(bits >> 10 & 31),
            );
            let fraction = f64::from(bits & 1023) / 1024.0;
            let plain = match exponent {
                0 => sign * fraction * 2_f64.powi(-14),
                31 if fraction == 0.0 => sign * f64::INFINITY,
                31 => {
                    assert!(half(bits).is_nan(), "{bits:#x}");
                    continue;
                }
                _ => sign * (1.0 + fraction) * 2_f64.powi(exponent - 15),
            };
            assert_eq!(
                f64::from(half(bits)).to_bits(),
                plain.to_bits(),
                "{bits:#x}"
            );
        }
    }

    fn chunk(kind: u32, count: u32, elements: &[u8]) -> Vec<u8> {
        let size = elements.len() as u32 + 4;
        [
            &kind.to_le_bytes(),
            &size.to_le_bytes(),
            &count.to_le_bytes(),
            elements,
        ]
        .concat()
    }

    /// Position (1, 2, 3); the packed normal, tangent and binormal of bytes 1 to 12.
    const FRONT: [f32; 3] = [1.0, 2.0, 3.0];
    const PACKED: [u8; 12] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];

    fn floats(numbers: &[f32]) -> Vec<u8> {
        numbers
            .iter()
            .flat_map(|number| number.to_le_bytes())
            .collect()
    }

    #[test]
    fn a_coloured_vertex_and_a_skinned_one_have_their_fields_in_the_order_of_the_file() {
        // UV halves 0x3C00 = 1 and 0xB800 = -0.5, then the colour.
        let coloured = [
            &floats(&FRONT)[..],
            &PACKED,
            &[0, 0x3C, 0, 0xB8],
            &[9, 8, 7, 6],
        ]
        .concat();
        let file = [chunk(3, 1, &coloured), chunk(4, 3, &[0; 6])].concat();
        let mesh = Mesh::parse(&path(), Layout::StillColoured, &file).expect("a mesh");
        let vertex = mesh.vertices().iter().next().expect("a vertex");
        assert_eq!(
            (vertex.position.xyz, vertex.normal.0),
            (FRONT, [1, 2, 3, 4])
        );
        assert_eq!(
            (vertex.tangent.0, vertex.binormal.0),
            ([5, 6, 7, 8], [9, 10, 11, 12])
        );
        assert_eq!(
            (vertex.uv, vertex.extra),
            ([1.0, -0.5], Extra::Colour([9, 8, 7, 6]))
        );
        // z first.
        assert_eq!(
            vertex.normal.xyz(),
            [3.0, 2.0, 1.0].map(|byte| byte / 255.0 * 2.0 - 1.0)
        );

        // Three bones: the third's share is what the two weights leave, and the fourth byte is of no bone.
        let skinned = [
            &floats(&FRONT)[..],
            &[5, 6, 7, 99],
            &floats(&[0.5, 0.125]),
            &PACKED,
            &floats(&[0.25, 4.0]),
        ]
        .concat();
        let file = [chunk(3, 1, &skinned), chunk(4, 0, &[])].concat();
        let mesh = Mesh::parse(&path(), Layout::ThreeBones, &file).expect("a mesh");
        let vertex = mesh.vertices().iter().next().expect("a vertex");
        let (bones, shares) = ([5, 6, 7, 0], [0.5, 0.125, 0.375, 0.0]);
        assert_eq!(
            (vertex.uv, vertex.extra),
            ([0.25, 4.0], Extra::Bones { bones, shares })
        );
        assert_eq!(vertex.binormal.0, [9, 10, 11, 12]);
    }

    #[test]
    fn a_mesh_has_whole_triangles_of_its_own_vertices() {
        let fault = |indices: Vec<u8>, more: Vec<u8>| {
            let file = [chunk(3, 2, &[0; 56]), indices, more].concat();
            Mesh::parse(&path(), Layout::Still, &file)
                .map_err(|error| error.fault)
                .err()
        };
        assert_eq!(fault(chunk(4, 3, &[0, 0, 1, 0, 1, 0]), vec![]), None);
        let past = Fault::IndexOutOfRange {
            index: 2,
            vertices: 2,
        };
        assert_eq!(fault(chunk(4, 3, &[0, 0, 1, 0, 2, 0]), vec![]), Some(past));
        let what = "indices";
        assert_eq!(
            fault(chunk(4, 2, &[0; 4]), vec![]),
            Some(Fault::Count {
                what,
                found: 2,
                wanted: 3
            })
        );
        assert_eq!(
            fault(chunk(4, 4, &[0; 6]), vec![]),
            Some(Fault::Count {
                what,
                found: 3,
                wanted: 4
            })
        );
        assert_eq!(
            fault(chunk(4, 0, &[]), chunk(4, 0, &[])),
            Some(Fault::ChunkTwice(4))
        );
        assert_eq!(fault(vec![], vec![]), Some(Fault::NoChunk(4)));
    }
}
