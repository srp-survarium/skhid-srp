//! A bundle as it lies on the disk: its bytes ([`crate::surface`]) in pieces packed one by one, so that several are
//! unpacked at once and each in a few milliseconds.
//!
//! ```text
//! 0    "SRPAOBPK"
//! 8    u32 version (7)
//! 12   u32 the bundle's length, unpacked
//! 16   the pieces, each: u32 where it ends in the file; u32 the CRC-32 of its unpacked bytes
//!      the packed pieces, one after another to the file's end: each a raw LZMA2 stream of [`PIECE`] bytes of the bundle,
//!      the last of what is left; lc 0, lp 2, pb 3, a dictionary of [`PIECE`]
//! ```
//!
//! A file's name is the digest of its bytes as they lie here, and the length an index has of it is the file's. Where a
//! block starts, and what an index's changes are laid over, is counted in the unpacked bundle.
//!
//! LZMA2 finds a stream that does not decode, but not a wrong byte that does: that is what the CRC is for. No codec is
//! here: the tools pack and unpack with a crate, the game with the decoder it has for its match packets.

use crate::Error;
use crate::surface::BUNDLE_HEADER_LEN;

pub const MAGIC: [u8; 8] = *b"SRPAOBPK";
pub const VERSION: u32 = 7;
pub const HEADER_LEN: usize = 16;
pub const PIECE_ENTRY_LEN: usize = 8;
/// A piece's length unpacked.
pub const PIECE: usize = 512 << 10;
/// The most a piece takes packed: LZMA2 stores what does not get smaller, three bytes over each 64 KiB and one at the end.
pub const MOST_PACKED: usize = PIECE + 1024;
/// The literal's and the match's bits, as the encoder is told them: the bundles are mostly images of 8 and 16 bytes a block.
pub const LC: u32 = 0;
pub const LP: u32 = 2;
pub const PB: u32 = 3;
/// The dictionary's size in LZMA2's one byte: `2 << 18`, which is [`PIECE`].
pub const DICTIONARY: u8 = 14;

const _: () = assert!((2 | (DICTIONARY as usize & 1)) << (DICTIONARY / 2 + 11) == PIECE);

const fn table() -> [[u32; 256]; 4] {
    let mut table = [[0u32; 256]; 4];
    let mut byte = 0;
    while byte < 256 {
        let mut crc = byte as u32;
        let mut bit = 0;
        while bit < 8 {
            crc = crc >> 1 ^ 0xEDB8_8320 & (crc & 1).wrapping_neg();
            bit += 1;
        }
        table[0][byte] = crc;
        byte += 1;
    }
    let mut byte = 0;
    while byte < 256 {
        let mut step = 1;
        while step < 4 {
            let before = table[step - 1][byte];
            table[step][byte] = before >> 8 ^ table[0][(before & 255) as usize];
            step += 1;
        }
        byte += 1;
    }
    table
}

static TABLE: [[u32; 256]; 4] = table();

/// The CRC-32 of zlib and PNG, four bytes at a time.
pub fn crc32(bytes: &[u8]) -> u32 {
    let (words, rest) = bytes.as_chunks::<4>();
    let crc = words.iter().fold(u32::MAX, |crc, &word| {
        let [a, b, c, d] = (crc ^ u32::from_le_bytes(word)).to_le_bytes();
        TABLE[3][usize::from(a)]
            ^ TABLE[2][usize::from(b)]
            ^ TABLE[1][usize::from(c)]
            ^ TABLE[0][usize::from(d)]
    });
    !rest.iter().fold(crc, |crc, &byte| {
        crc >> 8 ^ TABLE[0][usize::from(crc as u8 ^ byte)]
    })
}

/// One of a file's pieces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Piece<'a> {
    pub packed: &'a [u8],
    /// Where its bytes start in the bundle, and how many they are.
    pub start: usize,
    pub len: usize,
    pub crc: u32,
}

/// A file, its table read: every piece it names lies in it, and it has no other bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Packed<'a> {
    file: &'a [u8],
    len: usize,
}

fn word(bytes: &[u8], at: usize) -> Option<u32> {
    let bytes = bytes.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes(bytes.try_into().ok()?))
}

impl<'a> Packed<'a> {
    pub fn parse(file: &'a [u8]) -> Result<Self, Error> {
        if file.get(..8).ok_or(Error::Short)? != MAGIC {
            return Err(Error::Magic);
        }
        match word(file, 8).ok_or(Error::Short)? {
            VERSION => {}
            other => return Err(Error::Version(other)),
        }
        let len = word(file, 12).ok_or(Error::Short)? as usize;
        let packed = Self { file, len };
        if len < BUNDLE_HEADER_LEN {
            return Err(Error::Layout);
        }
        let mut from = packed.first();
        for index in 0..packed.pieces() {
            let end = packed.end(index).ok_or(Error::Short)?;
            // An empty or a longer one is no piece; the check holds each buffer the pieces are unpacked by.
            if end <= from || end - from > MOST_PACKED {
                return Err(Error::Packing);
            }
            from = end;
        }
        match from.cmp(&file.len()) {
            core::cmp::Ordering::Greater => Err(Error::Short),
            core::cmp::Ordering::Less => Err(Error::Long),
            core::cmp::Ordering::Equal => Ok(packed),
        }
    }

    /// The bundle's length, unpacked.
    pub fn unpacked(&self) -> usize {
        self.len
    }

    pub fn pieces(&self) -> usize {
        self.len.div_ceil(PIECE)
    }

    /// Where the first packed piece starts.
    fn first(&self) -> usize {
        HEADER_LEN + self.pieces() * PIECE_ENTRY_LEN
    }

    fn end(&self, index: usize) -> Option<usize> {
        word(self.file, HEADER_LEN + index * PIECE_ENTRY_LEN).map(|end| end as usize)
    }

    /// Piece `index`; `None` past the last.
    pub fn piece(&self, index: usize) -> Option<Piece<'a>> {
        if index >= self.pieces() {
            return None;
        }
        let from = match index {
            0 => self.first(),
            index => self.end(index - 1)?,
        };
        let start = index * PIECE;
        Some(Piece {
            packed: self.file.get(from..self.end(index)?)?,
            start,
            len: (self.len - start).min(PIECE),
            crc: word(self.file, HEADER_LEN + index * PIECE_ENTRY_LEN + 4)?,
        })
    }
}

/// What stands before the packed pieces of a bundle of `len` bytes, for the tools to write: `pieces` are each one's packed
/// length and the CRC-32 of its unpacked bytes. `None` for lengths no file has.
pub fn head(
    len: usize,
    pieces: impl ExactSizeIterator<Item = (usize, u32)>,
) -> Option<impl Iterator<Item = u8>> {
    let mut end = HEADER_LEN + pieces.len() * PIECE_ENTRY_LEN;
    let whole = pieces.len() == len.div_ceil(PIECE);
    let header = [VERSION, u32::try_from(len).ok().filter(|_| whole)?];
    let table = pieces.flat_map(move |(packed, crc)| {
        end += packed;
        [end as u32, crc]
    });
    let words = header.into_iter().chain(table);
    Some(MAGIC.into_iter().chain(words.flat_map(u32::to_le_bytes)))
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::vec::Vec;

    /// A file of pieces of these packed lengths, for a bundle of `len` bytes.
    fn file(len: usize, packed: &[usize]) -> Vec<u8> {
        let mut file: Vec<u8> = head(len, packed.iter().map(|&len| (len, len as u32 ^ 7)))
            .unwrap()
            .collect();
        for (at, &len) in packed.iter().enumerate() {
            file.resize(file.len() + len, at as u8 + 1);
        }
        file
    }

    #[test]
    fn the_crc_is_zlibs() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
    }

    #[test]
    fn a_file_gives_back_its_pieces() {
        let bytes = file(2 * PIECE + 9, &[30, 40, 5]);
        let packed = Packed::parse(&bytes).unwrap();
        assert_eq!((packed.unpacked(), packed.pieces()), (2 * PIECE + 9, 3));
        let pieces: Vec<_> = (0..3).map(|at| packed.piece(at).unwrap()).collect();
        assert_eq!(pieces[0].packed, [1; 30]);
        assert_eq!((pieces[1].start, pieces[1].len), (PIECE, PIECE));
        assert_eq!((pieces[2].packed, pieces[2].len), (&[3; 5][..], 9));
        assert_eq!(pieces[2].crc, 5 ^ 7);
        assert_eq!(packed.piece(3), None);
    }

    #[test]
    fn a_cut_or_a_damaged_file_is_refused_at_every_length_and_bit() {
        let whole = file(PIECE + 100, &[60, 20]);
        for len in 0..whole.len() {
            assert!(Packed::parse(&whole[..len]).is_err(), "cut to {len}");
        }
        let longer = [&whole[..], &[0]].concat();
        assert_eq!(Packed::parse(&longer), Err(Error::Long));
        // Whatever a bit of the head is turned to, what still parses lies inside the file.
        for bit in 0..8 * (HEADER_LEN + 2 * PIECE_ENTRY_LEN) {
            let mut other = whole.clone();
            other[bit / 8] ^= 1 << (bit % 8);
            let Ok(packed) = Packed::parse(&other) else {
                continue;
            };
            for at in 0..packed.pieces() {
                let piece = packed.piece(at).unwrap();
                assert!(piece.packed.len() <= MOST_PACKED && piece.len <= PIECE);
                assert!(piece.start + piece.len <= packed.unpacked());
            }
        }
        // The plain bundle of before is none.
        let plain = crate::surface::bundle_header(1);
        assert_eq!(Packed::parse(&plain), Err(Error::Magic));
    }
}
