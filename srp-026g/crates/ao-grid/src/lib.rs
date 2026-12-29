//! A map's baked ambient occlusion on 3D grids over its static geometry
//! (docs/notes/baked-ao.md): at each cell how much of the sphere of
//! directions light comes from, its mean direction, and how much of the sphere
//! the faces leave open. `ao-bake` writes the file from the map's render models, the game
//! (client patch 446) reads it into 3D textures; both through this crate, so
//! the file has one definition.
//!
//! ```text
//! 0   "SRPAOGRD"
//! 8   u32 version (4)
//! 12  [u8; 16] the digest of the geometry it was baked from
//! 28  u32 0
//! 32  the near grid, then the far grid, each:
//!     f32 reach: how far the bake looked for occluders, metres
//!     the open volume (one value a cell), then the directed volume (four), each:
//!         u32 x, y, z cells       each 1..=2048 (a 3D texture's side in Direct3D 11)
//!         f32 x, y, z of the volume's lowest corner, map frame, metres
//!         f32 cell side, metres
//!         u32 length of its layers
//!         the layers, z = 0 first; a layer is its values' planes in turn, each packed on its own
//! ```
//!
//! A file holds a map whole or not at all: the near grid over where players are, and the far grid over every
//! face the map has, so that every place of the map has a cell of one of them. Nothing is read from outside a
//! grid.
//!
//! The open volume's value is the mean light over the sphere of directions around the cell's centre: 255 as in the
//! open, 0 none. A direction with no face within the bake's reach gives its whole share, a closed one what the face
//! gives back. The directed volume has its own, coarser cells; its values are the mean of the directions, each as much
//! as light comes by it, one byte an axis (x, y, z of the map frame; `128 + 508 * v`, the mean being at most a quarter
//! long: half a sphere open), and the share of the sphere the faces alone leave open (255 all of it).
//!
//! A plane is a layer's `x * y` cells of one value, x fastest. Packed, it is a
//! run of records, each a byte `c` and what it heads: `c < 128`, the `c + 1`
//! cells that follow as they are; else the next byte, `c - 126` times (2 to
//! 129). Most of a map is open air, so most of a file is such runs, and the
//! game unpacks one layer at a time into the texture: it never holds a whole
//! volume in its own memory.
//!
//! A cell's centre is at `corner + (index + 0.5) * cell`, a texel's centre of
//! the texture, so the texture coordinate of a point is
//! `(point - corner) / (cells * cell)`.
//!
//! Pure Rust and no allocation: the game links it as it is.
#![no_std]
#![forbid(unsafe_code)]

pub mod casting;
pub mod movers;
pub mod packed;
pub mod surface;

pub const MAGIC: [u8; 8] = *b"SRPAOGRD";
pub const VERSION: u32 = 4;
/// The file's own header, before its two grids.
pub const HEADER_LEN: usize = 32;
/// A grid's header, before its two volumes.
pub const GRID_HEADER_LEN: usize = 4;
/// A volume's header, before its layers.
pub const VOLUME_HEADER_LEN: usize = 32;
/// `D3D11_REQ_TEXTURE3D_U_V_OR_W_DIMENSION`.
pub const MAX_SIDE: u32 = 2048;

/// Where the grid lies in the map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    cells: [u32; 3],
    corner: [f32; 3],
    cell: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// Shorter than its headers, or than the lengths they name.
    Short,
    Magic,
    Version(u32),
    /// A side of 0 or over [`MAX_SIDE`], or a cell side or corner that is no finite positive length.
    Layout,
    /// Bytes past its second grid.
    Long,
    /// The packed layers are not the grid's cells: a record past a layer's end or the file's, or layers missing.
    Packing,
}

impl core::fmt::Display for Error {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Short => f.write_str("shorter than its header says"),
            Self::Magic => f.write_str("not a baked occlusion grid"),
            Self::Version(version) => write!(f, "version {version}, this build reads {VERSION}"),
            Self::Layout => f.write_str("a grid no 3D texture holds"),
            Self::Long => f.write_str("longer than its header says"),
            Self::Packing => f.write_str("its packed layers are not its cells"),
        }
    }
}

impl Layout {
    /// A grid of `cells` cells of side `cell` from `corner`; `None` for one no texture holds.
    pub fn new(cells: [u32; 3], corner: [f32; 3], cell: f32) -> Option<Self> {
        let sides = cells.iter().all(|&side| (1..=MAX_SIDE).contains(&side));
        let finite = corner.iter().all(|value| value.is_finite()) && cell.is_finite() && cell > 0.0;
        (sides && finite).then_some(Self {
            cells,
            corner,
            cell,
        })
    }

    pub fn cells(&self) -> [u32; 3] {
        self.cells
    }

    pub fn corner(&self) -> [f32; 3] {
        self.corner
    }

    pub fn cell(&self) -> f32 {
        self.cell
    }

    /// A layer's cells, a plane's bytes: at most 2048².
    pub fn layer_len(&self) -> usize {
        self.cells[0] as usize * self.cells[1] as usize
    }

    /// How many cells: at most 2048³, which a `u64` holds on the game's 32 bits too.
    pub fn len(&self) -> u64 {
        self.cells.iter().map(|&side| u64::from(side)).product()
    }

    pub fn is_empty(&self) -> bool {
        false
    }

    /// The grid's size in metres.
    pub fn size(&self) -> [f32; 3] {
        self.cells.map(|side| side as f32 * self.cell)
    }

    /// The centre of the cell at `index`.
    pub fn centre(&self, index: [u32; 3]) -> [f32; 3] {
        core::array::from_fn(|axis| self.corner[axis] + (index[axis] as f32 + 0.5) * self.cell)
    }
}

/// Packs one layer's cells, handing the packed bytes to `out` piece by piece.
pub fn pack(layer: &[u8], mut out: impl FnMut(&[u8])) {
    let mut at = 0;
    while at < layer.len() {
        let value = layer[at];
        let run = layer[at..]
            .iter()
            .take(129)
            .take_while(|&&cell| cell == value)
            .count();
        if run >= 2 {
            out(&[(run + 126) as u8, value]);
            at += run;
            continue;
        }
        // Cells as they are, up to the next run of three (a run of two costs what it saves) or 128 of them.
        let mut end = at + 1;
        while end < layer.len() && end - at < 128 {
            if end + 2 < layer.len() && layer[end] == layer[end + 1] && layer[end] == layer[end + 2]
            {
                break;
            }
            end += 1;
        }
        out(&[(end - at - 1) as u8]);
        out(&layer[at..end]);
        at = end;
    }
}

enum Cells<'a> {
    Plain(&'a [u8]),
    Run(u8, usize),
}

/// Unpacks records from the front of `packed` until `layer_len` cells went to `cells` (each call: where they start
/// in the layer, and the cells); the bytes left, or `None` when the records do not end at the layer's end or run
/// past `packed`.
fn unpack(
    mut packed: &[u8],
    layer_len: usize,
    mut cells: impl FnMut(usize, Cells<'_>),
) -> Option<&[u8]> {
    let mut at = 0;
    while at < layer_len {
        let (&head, rest) = packed.split_first()?;
        if head < 128 {
            let count = usize::from(head) + 1;
            if count > layer_len - at || count > rest.len() {
                return None;
            }
            cells(at, Cells::Plain(&rest[..count]));
            packed = &rest[count..];
            at += count;
        } else {
            let count = usize::from(head) - 126;
            let (&value, rest) = rest.split_first()?;
            if count > layer_len - at {
                return None;
            }
            cells(at, Cells::Run(value, count));
            packed = rest;
            at += count;
        }
    }
    Some(packed)
}

/// How many values a cell of a volume has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Values {
    /// The light that comes.
    Open = 1,
    /// The light's mean direction's three axes and the open share by the faces alone.
    Directed = 4,
}

/// One volume of a parsed file: every layer is known to unpack to the layout's cells.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Volume<'a> {
    pub layout: Layout,
    values: Values,
    packed: &'a [u8],
}

/// One grid of a parsed file.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid<'a> {
    /// How far the bake looked for occluders, metres.
    pub reach: f32,
    pub open: Volume<'a>,
    pub directed: Volume<'a>,
}

/// A map's file, parsed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Map<'a> {
    /// The digest of the geometry it was baked from.
    pub geometry: [u8; 16],
    /// Over where players are, fine cells.
    pub near: Grid<'a>,
    /// Over every face of the map, coarse cells.
    pub far: Grid<'a>,
}

fn word(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

fn float(bytes: &[u8], at: usize) -> f32 {
    f32::from_bits(word(bytes, at))
}

/// A file's first [`HEADER_LEN`] bytes.
pub fn header(geometry: [u8; 16]) -> [u8; HEADER_LEN] {
    let mut header = [0; HEADER_LEN];
    header[..8].copy_from_slice(&MAGIC);
    header[8..12].copy_from_slice(&VERSION.to_le_bytes());
    header[12..28].copy_from_slice(&geometry);
    header
}

/// A grid's [`GRID_HEADER_LEN`] bytes, before its two volumes.
pub fn grid_header(reach: f32) -> [u8; GRID_HEADER_LEN] {
    reach.to_le_bytes()
}

/// A volume's [`VOLUME_HEADER_LEN`] bytes, for `packed` bytes of layers after them.
pub fn volume_header(layout: &Layout, packed: u32) -> [u8; VOLUME_HEADER_LEN] {
    let mut header = [0; VOLUME_HEADER_LEN];
    for axis in 0..3 {
        header[4 * axis..4 + 4 * axis].copy_from_slice(&layout.cells[axis].to_le_bytes());
        header[12 + 4 * axis..16 + 4 * axis].copy_from_slice(&layout.corner[axis].to_le_bytes());
    }
    header[24..28].copy_from_slice(&layout.cell.to_le_bytes());
    header[28..32].copy_from_slice(&packed.to_le_bytes());
    header
}

impl<'a> Volume<'a> {
    /// The volume of `values` at the front of `bytes`, and the bytes after it.
    fn parse(bytes: &'a [u8], values: Values) -> Result<(Self, &'a [u8]), Error> {
        let header = bytes.get(..VOLUME_HEADER_LEN).ok_or(Error::Short)?;
        let layout = Layout::new(
            [word(header, 0), word(header, 4), word(header, 8)],
            [float(header, 12), float(header, 16), float(header, 20)],
            float(header, 24),
        )
        .ok_or(Error::Layout)?;
        let rest = &bytes[VOLUME_HEADER_LEN..];
        let length = usize::try_from(word(header, 28)).map_err(|_| Error::Short)?;
        let packed = rest.get(..length).ok_or(Error::Short)?;
        // Walk every plane once: after this, unpacking cannot fail.
        let mut left = packed;
        for _ in 0..layout.cells[2] as usize * values as usize {
            left = unpack(left, layout.layer_len(), |_, _| ()).ok_or(Error::Packing)?;
        }
        if !left.is_empty() {
            return Err(Error::Packing);
        }
        Ok((
            Self {
                layout,
                values,
                packed,
            },
            &rest[length..],
        ))
    }

    pub fn values(&self) -> Values {
        self.values
    }

    /// A layer's bytes as a texture takes it: its cells, each cell's values together.
    pub fn layer_bytes(&self) -> usize {
        self.layout.layer_len() * self.values as usize
    }

    /// The layers in z order, to unpack one at a time.
    pub fn layers(&self) -> Layers<'a> {
        Layers {
            packed: self.packed,
            layer_len: self.layout.layer_len(),
            values: self.values,
            left: self.layout.cells[2],
        }
    }
}

impl<'a> Grid<'a> {
    /// The grid at the front of `bytes`, and the bytes after it.
    fn parse(bytes: &'a [u8]) -> Result<(Self, &'a [u8]), Error> {
        let header = bytes.get(..GRID_HEADER_LEN).ok_or(Error::Short)?;
        let (open, rest) = Volume::parse(&bytes[GRID_HEADER_LEN..], Values::Open)?;
        let (directed, rest) = Volume::parse(rest, Values::Directed)?;
        Ok((
            Self {
                reach: float(header, 0),
                open,
                directed,
            },
            rest,
        ))
    }
}

impl<'a> Map<'a> {
    pub fn parse(bytes: &'a [u8]) -> Result<Self, Error> {
        let header = bytes.get(..HEADER_LEN).ok_or(Error::Short)?;
        if header[..8] != MAGIC {
            return Err(Error::Magic);
        }
        match word(header, 8) {
            VERSION => {}
            other => return Err(Error::Version(other)),
        }
        let mut geometry = [0; 16];
        geometry.copy_from_slice(&header[12..28]);
        let (near, rest) = Grid::parse(&bytes[HEADER_LEN..])?;
        let (far, rest) = Grid::parse(rest)?;
        if !rest.is_empty() {
            return Err(Error::Long);
        }
        Ok(Self {
            geometry,
            near,
            far,
        })
    }
}

/// The layers of a parsed volume not yet unpacked.
#[derive(Clone, Copy, Debug)]
pub struct Layers<'a> {
    packed: &'a [u8],
    layer_len: usize,
    values: Values,
    left: u32,
}

impl Layers<'_> {
    /// How many layers are left.
    pub fn left(&self) -> u32 {
        self.left
    }

    /// Unpacks the next layer into the front of `layer`, each cell's values together, and returns `true`; `false`
    /// once none is left, or when `layer` is shorter than [`Volume::layer_bytes`].
    pub fn next_into(&mut self, layer: &mut [u8]) -> bool {
        let values = self.values as usize;
        if self.left == 0 || layer.len() < self.layer_len * values {
            return false;
        }
        for value in 0..values {
            let rest = unpack(self.packed, self.layer_len, |at, cells| {
                let into = layer[at * values + value..].iter_mut().step_by(values);
                match cells {
                    Cells::Plain(plain) => into.zip(plain).for_each(|(cell, &plain)| *cell = plain),
                    Cells::Run(run, count) => into.take(count).for_each(|cell| *cell = run),
                }
            });
            // `Volume::parse` walked these records.
            let Some(rest) = rest else { return false };
            self.packed = rest;
        }
        self.left -= 1;
        true
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::vec;
    use std::vec::Vec;

    fn packed(layer: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        pack(layer, |piece| out.extend_from_slice(piece));
        out
    }

    fn unpacked(bytes: &[u8], len: usize) -> Option<Vec<u8>> {
        let mut back = vec![0u8; len];
        let rest = unpack(bytes, len, |at, cells| match cells {
            Cells::Plain(plain) => back[at..at + plain.len()].copy_from_slice(plain),
            Cells::Run(value, count) => back[at..at + count].fill(value),
        })?;
        rest.is_empty().then_some(back)
    }

    /// A file of a [3, 2, 4] near grid of the cells 0..24 and a [2, 1, 2] far grid of the cells 100..104, each with
    /// a directed volume of [2, 1, 2] cells whose value `v` of cell `c` is `first + 10 * v + c`.
    fn file() -> Vec<u8> {
        let mut bytes = header([7; 16]).to_vec();
        for (cells, first, corner) in [
            ([3u32, 2, 4], 0u8, [-1.0, 2.0, 3.5]),
            ([2, 1, 2], 100, [-9.0, 0.0, -9.0]),
        ] {
            bytes.extend_from_slice(&grid_header(2.0));
            let layout = Layout::new(cells, corner, 0.25).unwrap();
            let all: Vec<u8> = (first..first + layout.len() as u8).collect();
            let layers: Vec<u8> = all.chunks(layout.layer_len()).flat_map(packed).collect();
            bytes.extend_from_slice(&volume_header(&layout, layers.len() as u32));
            bytes.extend_from_slice(&layers);
            let layout = Layout::new([2, 1, 2], corner, 0.5).unwrap();
            let layers: Vec<u8> = (0..2u8)
                .flat_map(|z| {
                    (0..4u8).flat_map(move |v| {
                        packed(&[first + 10 * v + 2 * z, first + 10 * v + 2 * z + 1])
                    })
                })
                .collect();
            bytes.extend_from_slice(&volume_header(&layout, layers.len() as u32));
            bytes.extend_from_slice(&layers);
        }
        bytes
    }

    #[test]
    fn a_written_map_reads_back() {
        let bytes = file();
        let map = Map::parse(&bytes).unwrap();
        assert_eq!(map.geometry, [7; 16]);
        assert_eq!(map.near.open.layout.cells(), [3, 2, 4]);
        assert_eq!(
            map.near.open.layout.centre([0, 1, 3]),
            [-0.875, 2.375, 4.375]
        );
        assert_eq!(
            (map.near.reach, map.far.open.layout.cells()),
            (2.0, [2, 1, 2])
        );
        assert_eq!(
            (map.near.open.layer_bytes(), map.near.directed.layer_bytes()),
            (6, 8)
        );
        let mut layers = map.near.open.layers();
        let mut layer = [0; 6];
        for z in 0..4u8 {
            assert!(layers.next_into(&mut layer));
            assert_eq!(layer, core::array::from_fn(|at| z * 6 + at as u8));
        }
        assert!(!layers.next_into(&mut layer));
        let mut layers = map.far.open.layers();
        assert!(layers.next_into(&mut layer));
        assert_eq!(layer[..2], [100, 101]);
        // A directed layer comes out with each cell's four values together.
        let mut layers = map.far.directed.layers();
        let mut layer = [0; 8];
        assert!(!layers.next_into(&mut layer[..7]));
        assert!(layers.next_into(&mut layer));
        assert_eq!(layer, [100, 110, 120, 130, 101, 111, 121, 131]);
        assert!(layers.next_into(&mut layer));
        assert_eq!(layer, [102, 112, 122, 132, 103, 113, 123, 133]);
        assert!(!layers.next_into(&mut layer));
    }

    #[test]
    fn layers_pack_to_runs_and_back() {
        let mut layer = vec![255u8; 1000];
        layer[300..310].copy_from_slice(&[9, 8, 7, 7, 6, 5, 5, 5, 4, 3]);
        layer[999] = 1;
        let bytes = packed(&layer);
        // 300 open cells are three runs (129 + 129 + 42), the last 689 six (5 x 129 + 44).
        assert!(bytes.len() < 40, "{}", bytes.len());
        assert_eq!(unpacked(&bytes, 1000).unwrap(), layer);
        for layer in [&[][..], &[1], &[1, 1], &[1, 2], &[1, 1, 2, 2, 3], &[4; 300]] {
            assert_eq!(
                unpacked(&packed(layer), layer.len()).as_deref(),
                Some(layer)
            );
        }
    }

    #[test]
    fn a_file_of_another_length_or_packing_is_refused() {
        let bytes = file();
        assert_eq!(Map::parse(&bytes[..bytes.len() - 1]), Err(Error::Short));
        assert_eq!(Map::parse(&bytes[..20]), Err(Error::Short));
        let mut long = bytes.clone();
        long.push(0);
        assert_eq!(Map::parse(&long), Err(Error::Long));
        // A record that runs past its layer: the near grid's first "six cells follow" made a run of 129.
        let mut over = bytes.clone();
        over[HEADER_LEN + GRID_HEADER_LEN + VOLUME_HEADER_LEN] = 255;
        assert_eq!(Map::parse(&over), Err(Error::Packing));
        // A map with its near grid's directed volume and its far grid cut off: not a whole map.
        let open = HEADER_LEN
            + GRID_HEADER_LEN
            + VOLUME_HEADER_LEN
            + word(&bytes, HEADER_LEN + GRID_HEADER_LEN + 28) as usize;
        assert_eq!(Map::parse(&bytes[..open]), Err(Error::Short));
    }

    #[test]
    fn a_grid_no_texture_holds_is_refused() {
        let mut bytes = file();
        let volume = HEADER_LEN + GRID_HEADER_LEN;
        bytes[volume..volume + 4].copy_from_slice(&2049u32.to_le_bytes());
        assert_eq!(Map::parse(&bytes), Err(Error::Layout));
        let mut bytes = file();
        bytes[volume + 24..volume + 28].copy_from_slice(&f32::NAN.to_le_bytes());
        assert_eq!(Map::parse(&bytes), Err(Error::Layout));
        bytes[..8].copy_from_slice(b"SRPMAPD\0");
        assert_eq!(Map::parse(&bytes), Err(Error::Magic));
        let mut bytes = file();
        bytes[8] = 2;
        assert_eq!(Map::parse(&bytes), Err(Error::Version(2)));
    }
}
