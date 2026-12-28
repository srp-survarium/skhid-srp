//! The file of the room field demo (`demo_field/<level>`, docs/notes/room-field.md): a field that spreads through a
//! map's rooms from one source, worked out by `room-field` and read by the game (client patch 900).
//!
//! ```text
//! 0   "SRPFIELD"
//! 8   u32 version (1)
//! 12  f32 x, y, z of the source's middle, map frame, and its radius, metres
//! 28  f32 x, y, z of the lowest corner of the box that shuts the one door that has two states, then of the highest
//! 52  the field with that door open, then with it shut: two [`Volume`]s of four values and one layout
//! ```
//!
//! A cell's values are the square root of the field's strength in its middle (255: the source's own), and for each
//! axis where the way from its middle to the next cell's meets a wall (0 at its own middle, 254 at the other's; 255:
//! there is none). A reader mixes two cells' strengths only where the way between them is open, and takes the one on
//! its side of the wall elsewhere: that is what keeps a field from showing through a wall thinner than a cell.

use crate::{Error, Values, Volume, float, word};

pub const MAGIC: [u8; 8] = *b"SRPFIELD";
pub const VERSION: u32 = 1;
pub const HEADER_LEN: usize = 52;
/// A cut that is none: the way to the next cell is open.
pub const OPEN: u8 = 255;

/// The source of a field: a ball.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Source {
    pub middle: [f32; 3],
    pub radius: f32,
}

/// The box that shuts the door.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Door {
    pub low: [f32; 3],
    pub high: [f32; 3],
}

/// A field's file, parsed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Field<'a> {
    pub source: Source,
    pub door: Door,
    /// The strengths and the walls with the door open, and with it shut.
    pub open: Volume<'a>,
    pub shut: Volume<'a>,
}

/// A file's first [`HEADER_LEN`] bytes.
pub fn header(source: &Source, door: &Door) -> [u8; HEADER_LEN] {
    let mut header = [0; HEADER_LEN];
    header[..8].copy_from_slice(&MAGIC);
    header[8..12].copy_from_slice(&VERSION.to_le_bytes());
    let numbers = [source.middle.as_slice(), &[source.radius], &door.low, &door.high];
    for (into, number) in header[12..].chunks_exact_mut(4).zip(numbers.into_iter().flatten()) {
        into.copy_from_slice(&number.to_le_bytes());
    }
    header
}

impl<'a> Field<'a> {
    pub fn parse(bytes: &'a [u8]) -> Result<Self, Error> {
        let header = bytes.get(..HEADER_LEN).ok_or(Error::Short)?;
        if header[..8] != MAGIC {
            return Err(Error::Magic);
        }
        match word(header, 8) {
            VERSION => {}
            other => return Err(Error::Version(other)),
        }
        let point = |at: usize| core::array::from_fn(|axis| float(header, at + 4 * axis));
        let source = Source { middle: point(12), radius: float(header, 24) };
        let door = Door { low: point(28), high: point(40) };
        let finite = (12..HEADER_LEN).step_by(4).all(|at| float(header, at).is_finite());
        let (open, rest) = Volume::parse(&bytes[HEADER_LEN..], Values::Directed)?;
        let (shut, rest) = Volume::parse(rest, Values::Directed)?;
        if !rest.is_empty() {
            return Err(Error::Long);
        }
        if !finite || open.layout != shut.layout {
            return Err(Error::Layout);
        }
        Ok(Self { source, door, open, shut })
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use crate::{Layout, pack, volume_header};
    use std::vec::Vec;

    #[test]
    fn a_written_field_reads_back() {
        let source = Source { middle: [1.0, 2.0, 3.0], radius: 0.5 };
        let door = Door { low: [0.0; 3], high: [1.0, 2.0, 0.25] };
        let mut bytes = header(&source, &door).to_vec();
        for (first, side) in [(0u8, 0.25), (100, 0.25)] {
            let layout = Layout::new([3, 1, 2], [-1.0, 0.0, 4.0], side).unwrap();
            let mut layers = Vec::new();
            for plane in 0..8u8 {
                pack(&[first + plane; 3], |piece| layers.extend_from_slice(piece));
            }
            bytes.extend_from_slice(&volume_header(&layout, layers.len() as u32));
            bytes.extend_from_slice(&layers);
        }
        let field = Field::parse(&bytes).unwrap();
        assert_eq!((field.source, field.door), (source, door));
        let mut layer = [0; 12];
        assert!(field.shut.layers().next_into(&mut layer));
        assert_eq!(layer, [100, 101, 102, 103, 100, 101, 102, 103, 100, 101, 102, 103]);
        assert_eq!(Field::parse(&bytes[..bytes.len() - 1]), Err(Error::Short));
        // Two states of one door lie on one grid.
        let second = HEADER_LEN + (bytes.len() - HEADER_LEN) / 2;
        bytes[second + 24..second + 28].copy_from_slice(&0.5f32.to_le_bytes());
        assert_eq!(Field::parse(&bytes), Err(Error::Layout));
    }
}
