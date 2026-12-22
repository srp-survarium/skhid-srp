//! A map's baked ambient occlusion: how open each cell of a 3D grid over the
//! map's static geometry is (docs/notes/baked-ao.md). `ao-bake` writes the
//! file from the map's render models, the game (client patch 446) reads it
//! into a 3D texture; both through this crate, so the file has one definition.
//!
//! ```text
//! 0   "SRPAOGRD"
//! 8   u32 version (1)
//! 12  u32 x, y, z cells           each 1..=2048 (a 3D texture's side in Direct3D 11)
//! 24  f32 x, y, z of the grid's lowest corner, map frame, metres
//! 36  f32 cell side, metres
//! 40  f32 reach: how far the bake looked for occluders, metres
//! 44  [u8; 16] the digest of the geometry it was baked from
//! 60  u32 length of what follows
//! 64  the layers, z = 0 first, each packed on its own
//! ```
//!
//! A layer is its `x * y` cells, x fastest, one byte each: 255 open, 0
//! closed. Packed, it is a run of records, each a byte `c` and what it
//! heads: `c < 128`, the `c + 1` cells that follow as they are; else the
//! next byte, `c - 126` times (2 to 129). Most of a map is open air, so most
//! of a file is such runs of 255, and the game unpacks one layer at a time
//! into the texture: it never holds the whole grid in its own memory.
//!
//! A cell's centre is at `corner + (index + 0.5) * cell`, a texel's centre of
//! the texture, so the texture coordinate of a point is
//! `(point - corner) / (cells * cell)`.
//!
//! Pure Rust and no allocation: the game links it as it is.
#![no_std]
#![forbid(unsafe_code)]

pub const MAGIC: [u8; 8] = *b"SRPAOGRD";
pub const VERSION: u32 = 1;
pub const HEADER_LEN: usize = 64;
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
    /// Shorter than its header, or than the length the header names.
    Short,
    Magic,
    Version(u32),
    /// A side of 0 or over [`MAX_SIDE`], or a cell side or corner that is no finite positive length.
    Layout,
    /// Bytes past the length the header names.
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
        (sides && finite).then_some(Self { cells, corner, cell })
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

    /// A layer's cells, which is its bytes: at most 2048².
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
        let run = layer[at..].iter().take(129).take_while(|&&cell| cell == value).count();
        if run >= 2 {
            out(&[(run + 126) as u8, value]);
            at += run;
            continue;
        }
        // Cells as they are, up to the next run of three (a run of two costs what it saves) or 128 of them.
        let mut end = at + 1;
        while end < layer.len() && end - at < 128 {
            if end + 2 < layer.len() && layer[end] == layer[end + 1] && layer[end] == layer[end + 2] {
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
fn unpack<'a>(mut packed: &'a [u8], layer_len: usize, mut cells: impl FnMut(usize, Cells<'_>)) -> Option<&'a [u8]> {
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

/// A grid's file, parsed: every layer is known to unpack to the layout's cells.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid<'a> {
    pub layout: Layout,
    /// How far the bake looked for occluders, metres.
    pub reach: f32,
    /// The digest of the geometry it was baked from.
    pub geometry: [u8; 16],
    packed: &'a [u8],
}

fn word(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

fn float(bytes: &[u8], at: usize) -> f32 {
    f32::from_bits(word(bytes, at))
}

/// A file's first [`HEADER_LEN`] bytes, for `packed` bytes of layers after them.
pub fn header(layout: &Layout, reach: f32, geometry: [u8; 16], packed: u32) -> [u8; HEADER_LEN] {
    let mut header = [0; HEADER_LEN];
    header[..8].copy_from_slice(&MAGIC);
    header[8..12].copy_from_slice(&VERSION.to_le_bytes());
    for axis in 0..3 {
        header[12 + 4 * axis..16 + 4 * axis].copy_from_slice(&layout.cells[axis].to_le_bytes());
        header[24 + 4 * axis..28 + 4 * axis].copy_from_slice(&layout.corner[axis].to_le_bytes());
    }
    header[36..40].copy_from_slice(&layout.cell.to_le_bytes());
    header[40..44].copy_from_slice(&reach.to_le_bytes());
    header[44..60].copy_from_slice(&geometry);
    header[60..64].copy_from_slice(&packed.to_le_bytes());
    header
}

impl<'a> Grid<'a> {
    pub fn parse(bytes: &'a [u8]) -> Result<Self, Error> {
        let header = bytes.get(..HEADER_LEN).ok_or(Error::Short)?;
        if header[..8] != MAGIC {
            return Err(Error::Magic);
        }
        match word(header, 8) {
            VERSION => {}
            other => return Err(Error::Version(other)),
        }
        let layout = Layout::new(
            [word(header, 12), word(header, 16), word(header, 20)],
            [float(header, 24), float(header, 28), float(header, 32)],
            float(header, 36),
        )
        .ok_or(Error::Layout)?;
        let mut geometry = [0; 16];
        geometry.copy_from_slice(&header[44..60]);
        let packed = &bytes[HEADER_LEN..];
        match (packed.len() as u64).cmp(&u64::from(word(header, 60))) {
            core::cmp::Ordering::Less => return Err(Error::Short),
            core::cmp::Ordering::Greater => return Err(Error::Long),
            core::cmp::Ordering::Equal => {}
        }
        // Walk every layer once: after this, unpacking cannot fail.
        let mut rest = packed;
        for _ in 0..layout.cells[2] {
            rest = unpack(rest, layout.layer_len(), |_, _| ()).ok_or(Error::Packing)?;
        }
        if !rest.is_empty() {
            return Err(Error::Packing);
        }
        Ok(Self { layout, reach: float(header, 40), geometry, packed })
    }

    /// The layers in z order, to unpack one at a time.
    pub fn layers(&self) -> Layers<'a> {
        Layers { packed: self.packed, layer_len: self.layout.layer_len(), left: self.layout.cells[2] }
    }

    /// The bytes of the layers as the file holds them.
    pub fn packed(&self) -> &'a [u8] {
        self.packed
    }
}

/// The layers of a parsed grid not yet unpacked.
#[derive(Clone, Copy, Debug)]
pub struct Layers<'a> {
    packed: &'a [u8],
    layer_len: usize,
    left: u32,
}

impl Layers<'_> {
    /// How many layers are left.
    pub fn left(&self) -> u32 {
        self.left
    }

    /// Unpacks the next layer into the front of `layer` and returns `true`; `false` once none is left, or when `layer`
    /// is shorter than [`Layout::layer_len`].
    pub fn next_into(&mut self, layer: &mut [u8]) -> bool {
        if self.left == 0 || layer.len() < self.layer_len {
            return false;
        }
        let rest = unpack(self.packed, self.layer_len, |at, cells| match cells {
            Cells::Plain(plain) => layer[at..at + plain.len()].copy_from_slice(plain),
            Cells::Run(value, count) => layer[at..at + count].fill(value),
        });
        // `Grid::parse` walked these records.
        let Some(rest) = rest else { return false };
        self.packed = rest;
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

    /// A [3, 2, 4] grid's file of the cells 0..24, a layer a z.
    fn file() -> Vec<u8> {
        let layout = Layout::new([3, 2, 4], [-1.0, 2.0, 3.5], 0.25).unwrap();
        let cells: Vec<u8> = (0..24).collect();
        let layers: Vec<u8> = cells.chunks(6).flat_map(packed).collect();
        let mut bytes = header(&layout, 2.0, [7; 16], layers.len() as u32).to_vec();
        bytes.extend_from_slice(&layers);
        bytes
    }

    #[test]
    fn a_written_grid_reads_back() {
        let bytes = file();
        let grid = Grid::parse(&bytes).unwrap();
        assert_eq!(grid.layout.cells(), [3, 2, 4]);
        assert_eq!(grid.layout.centre([0, 1, 3]), [-0.875, 2.375, 4.375]);
        assert_eq!((grid.reach, grid.geometry), (2.0, [7; 16]));
        let mut layers = grid.layers();
        let mut layer = [0; 6];
        for z in 0..4u8 {
            assert!(layers.next_into(&mut layer));
            assert_eq!(layer, core::array::from_fn(|at| z * 6 + at as u8));
        }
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
            assert_eq!(unpacked(&packed(layer), layer.len()).as_deref(), Some(layer));
        }
    }

    #[test]
    fn a_file_of_another_length_or_packing_is_refused() {
        let bytes = file();
        assert_eq!(Grid::parse(&bytes[..bytes.len() - 1]), Err(Error::Short));
        assert_eq!(Grid::parse(&bytes[..40]), Err(Error::Short));
        let mut long = bytes.clone();
        long.push(0);
        assert_eq!(Grid::parse(&long), Err(Error::Long));
        // A layer short of its cells: the header's length follows, the records do not fill the grid.
        let mut short = bytes.clone();
        short.truncate(bytes.len() - 7);
        let length = (short.len() - HEADER_LEN) as u32;
        short[60..64].copy_from_slice(&length.to_le_bytes());
        assert_eq!(Grid::parse(&short), Err(Error::Packing));
        // A record that runs past its layer: the first layer's "six cells follow" made a run of 129.
        let mut over = bytes.clone();
        over[HEADER_LEN] = 255;
        assert_eq!(Grid::parse(&over), Err(Error::Packing));
        // Records left after the last layer.
        let mut more = bytes.clone();
        more.extend_from_slice(&[0, 1]);
        let length = (more.len() - HEADER_LEN) as u32;
        more[60..64].copy_from_slice(&length.to_le_bytes());
        assert_eq!(Grid::parse(&more), Err(Error::Packing));
    }

    #[test]
    fn a_grid_no_texture_holds_is_refused() {
        let mut bytes = file();
        bytes[12..16].copy_from_slice(&2049u32.to_le_bytes());
        assert_eq!(Grid::parse(&bytes), Err(Error::Layout));
        bytes[12..16].copy_from_slice(&0u32.to_le_bytes());
        assert_eq!(Grid::parse(&bytes), Err(Error::Layout));
        let mut bytes = file();
        bytes[36..40].copy_from_slice(&f32::NAN.to_le_bytes());
        assert_eq!(Grid::parse(&bytes), Err(Error::Layout));
        bytes[..8].copy_from_slice(b"SRPMAPD\0");
        assert_eq!(Grid::parse(&bytes), Err(Error::Magic));
        let mut bytes = file();
        bytes[8] = 2;
        assert_eq!(Grid::parse(&bytes), Err(Error::Version(2)));
    }
}
