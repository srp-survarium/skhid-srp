// SPDX-License-Identifier: GPL-3.0-or-later
//! A texture: `textures/<name>.dds`, a DDS file and one byte more, which says whether its colours are sRGB (0x3BD25F).

use std::num::NonZeroU32;

use crate::Path;
use crate::fault::{Fault, ParseError, Parsed, Wrong};

/// The texels are exactly those of `mips` mips of `format` in `shape`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Texture<'bytes> {
    format: Format,
    shape: Shape,
    width: NonZeroU32,
    height: NonZeroU32,
    encoding: Encoding,
    mips: NonZeroU32,
    /// The mips of a face from the largest, face after face. A volume's mips each have its whole depth.
    texels: &'bytes [u8],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Format {
    /// Blocks of 4 x 4 in 8 bytes: DXT1.
    Bc1,
    /// Blocks of 4 x 4 in 16 bytes: DXT5.
    Bc3,
    /// 4 bytes a texel: blue, green, red, alpha.
    Bgra8,
    /// 1 byte a texel.
    R8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Shape {
    Flat,
    /// Six square faces: +x, -x, +y, -y, +z, -z.
    Cube,
    Volume {
        depth: NonZeroU32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Encoding {
    Linear,
    /// A program that reads the texture gets its colours made linear.
    Srgb,
}

/// One mip of one face. A volume's has all its slices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mip<'bytes> {
    pub width: u32,
    pub height: u32,
    pub texels: &'bytes [u8],
}

const HEADER: usize = 128;
/// The longest sides that the game's Direct3D (feature level 11) takes.
const LONGEST: u32 = 16384;
const DEEPEST: u32 = 2048;

impl Format {
    /// Bytes of `width` x `height` texels. Not a `usize`: what a header asks for can be more than 32 bits hold.
    fn bytes(self, width: u32, height: u32) -> u64 {
        let blocks = || u64::from(width.div_ceil(4)) * u64::from(height.div_ceil(4));
        match self {
            Self::Bc1 => blocks() * 8,
            Self::Bc3 => blocks() * 16,
            Self::Bgra8 => u64::from(width) * u64::from(height) * 4,
            Self::R8 => u64::from(width) * u64::from(height),
        }
    }

    /// From the header's 32 bytes about it.
    fn of(words: [u32; 8]) -> Result<Self, Fault> {
        const DXT1: u32 = u32::from_le_bytes(*b"DXT1");
        const DXT5: u32 = u32::from_le_bytes(*b"DXT5");
        let [_, flags, code, bits, red, green, blue, alpha] = words;
        match (flags, code, bits, [red, green, blue, alpha]) {
            (0x4, DXT1, ..) => Ok(Self::Bc1),
            (0x4, DXT5, ..) => Ok(Self::Bc3),
            (0x41, _, 32, [0xFF_0000, 0xFF00, 0xFF, 0xFF00_0000]) => Ok(Self::Bgra8),
            (0x2_0000, _, 8, [0xFF, ..]) => Ok(Self::R8),
            _ => Err(Fault::PixelFormat(format!(
                "flags {flags:#x}, code {code:#x}, {bits} bits, masks {red:#x} {green:#x} {blue:#x} {alpha:#x}"
            ))),
        }
    }
}

impl Shape {
    pub fn faces(self) -> u32 {
        match self {
            Self::Flat | Self::Volume { .. } => 1,
            Self::Cube => 6,
        }
    }

    fn depth(self) -> u32 {
        match self {
            Self::Flat | Self::Cube => 1,
            Self::Volume { depth } => depth.get(),
        }
    }
}

impl<'bytes> Texture<'bytes> {
    pub fn parse(path: &Path, bytes: &'bytes [u8]) -> Result<Self, ParseError> {
        Self::of(bytes).map_err(|wrong| wrong.of(path))
    }

    fn of(bytes: &'bytes [u8]) -> Parsed<Self> {
        let in_header = |fault: Fault| Wrong::from(fault).under("header");
        let Some((header, rest)) = bytes.split_first_chunk::<HEADER>() else {
            return Err(in_header(Fault::PastEnd {
                offset: 0,
                length: HEADER,
            }));
        };
        let (words, _) = header.as_chunks::<4>();
        let word = |at: usize| u32::from_le_bytes(words[at / 4]);
        if words[0] != *b"DDS " || word(4) != 124 {
            return Err(in_header(Fault::NotDds));
        }
        let (height, width, depth, mips) = (word(12), word(16), word(24), word(28));
        let size = || {
            in_header(Fault::Size {
                width,
                height,
                depth,
                mips,
            })
        };
        let format = Format::of(std::array::from_fn(|i| word(76 + 4 * i))).map_err(in_header)?;
        let side = |length: u32, most: u32| {
            NonZeroU32::new(length)
                .filter(|length| length.get() <= most)
                .ok_or_else(size)
        };
        let shape = match word(112) {
            0 => Shape::Flat,
            0xFE00 if width == height => Shape::Cube,
            0xFE00 => return Err(size()),
            0x20_0000 => Shape::Volume {
                depth: side(depth, DEEPEST)?,
            },
            caps => return Err(in_header(Fault::Shape(caps))),
        };
        let texture = Self {
            format,
            shape,
            width: side(width, LONGEST)?,
            height: side(height, LONGEST)?,
            encoding: Encoding::Linear,
            // The last mip is 1 x 1.
            mips: side(mips, u32::BITS - width.max(height).leading_zeros())?,
            texels: &[],
        };
        let length = texture.face_bytes(texture.mips()) * u64::from(shape.faces());
        let length = usize::try_from(length).unwrap_or(usize::MAX);
        let Some((texels, rest)) = rest.split_at_checked(length) else {
            let offset = HEADER as u64;
            return Err(Wrong::from(Fault::PastEnd { offset, length }).under("texels"));
        };
        let encoding = match rest {
            [0] => Encoding::Linear,
            [1] => Encoding::Srgb,
            [] => return Err(Fault::NoSrgbByte.into()),
            [number] => {
                let what = "sRGB switch";
                let number = i64::from(*number);
                return Err(Fault::UnknownNumber { what, number }.into());
            }
            rest => {
                return Err(Fault::Count {
                    what: "bytes after the last mip",
                    found: rest.len(),
                    wanted: 1,
                }
                .into());
            }
        };
        Ok(Self {
            encoding,
            texels,
            ..texture
        })
    }

    pub fn format(&self) -> Format {
        self.format
    }

    pub fn shape(&self) -> Shape {
        self.shape
    }

    pub fn encoding(&self) -> Encoding {
        self.encoding
    }

    /// Of the largest mip.
    pub fn width(&self) -> u32 {
        self.width.get()
    }

    /// Of the largest mip.
    pub fn height(&self) -> u32 {
        self.height.get()
    }

    pub fn mips(&self) -> u32 {
        self.mips.get()
    }

    /// Mip `mip` of face `face`; 0 is the largest, and the only face of what is no cube.
    pub fn mip(&self, face: u32, mip: u32) -> Option<Mip<'bytes>> {
        if face >= self.shape.faces() || mip >= self.mips() {
            return None;
        }
        let (width, height) = self.size(mip);
        let start = u64::from(face) * self.face_bytes(self.mips()) + self.face_bytes(mip);
        // The whole of them is in `texels`, so a part's place and length are a `usize`.
        let (start, length) = (start as usize, self.mip_bytes(mip) as usize);
        Some(Mip {
            width,
            height,
            texels: &self.texels[start..][..length],
        })
    }

    fn size(&self, mip: u32) -> (u32, u32) {
        let halved = |side: NonZeroU32| (side.get() >> mip).max(1);
        (halved(self.width), halved(self.height))
    }

    /// Of one face. A volume keeps its depth from mip to mip: every volume of the game is as long as that makes it.
    fn mip_bytes(&self, mip: u32) -> u64 {
        let (width, height) = self.size(mip);
        self.format.bytes(width, height) * u64::from(self.shape.depth())
    }

    /// Of a face's first `mips` mips.
    fn face_bytes(&self, mips: u32) -> u64 {
        (0..mips).map(|mip| self.mip_bytes(mip)).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::{Encoding, Texture};
    use crate::Fault;
    use crate::build::path;

    const DXT5: [(usize, u32); 2] = [(80, 4), (84, u32::from_le_bytes(*b"DXT5"))];
    const BGRA: [(usize, u32); 6] = [
        (80, 0x41),
        (88, 32),
        (92, 0xFF_0000),
        (96, 0xFF00),
        (100, 0xFF),
        (104, 0xFF00_0000),
    ];

    /// A header and `texels` bytes, byte `i` of them `i % 251`, and the switch.
    fn dds(size: [u32; 4], caps: u32, format: &[(usize, u32)], texels: usize) -> Vec<u8> {
        let [width, height, depth, mips] = size;
        let mut file = vec![0; 128];
        let of_all = [
            (4, 124),
            (12, height),
            (16, width),
            (24, depth),
            (28, mips),
            (112, caps),
        ];
        for (at, value) in of_all.iter().chain(format) {
            file[*at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        file[..4].copy_from_slice(b"DDS ");
        file.extend((0..texels).map(|i| (i % 251) as u8));
        file.push(1);
        file
    }

    /// Where a mip starts among the texels, and how long it is.
    fn place(texture: &Texture<'_>, face: u32, mip: u32) -> (usize, usize) {
        let mip = texture.mip(face, mip).expect("the mip is there");
        (
            mip.texels.as_ptr() as usize - texture.texels.as_ptr() as usize,
            mip.texels.len(),
        )
    }

    #[test]
    fn the_mips_of_a_face_come_before_the_next_face() {
        // 8 x 8 in blocks of 16 bytes: 4 blocks, then 1 for 4 x 4, 2 x 2 and 1 x 1 each. A face has 112 bytes.
        let file = dds([8, 8, 0, 4], 0xFE00, &DXT5, 6 * 112);
        let cube = Texture::parse(&path(), &file).expect("a cube");
        assert_eq!(
            (place(&cube, 0, 0), place(&cube, 0, 1)),
            ((0, 64), (64, 16))
        );
        assert_eq!(
            (place(&cube, 2, 0), place(&cube, 5, 3)),
            ((224, 64), (656, 16))
        );
        assert_eq!((cube.mip(6, 0), cube.mip(0, 4)), (None, None));
        assert_eq!(cube.encoding, Encoding::Srgb);
    }

    #[test]
    fn a_volume_keeps_its_depth_at_every_mip() {
        // 4 x 2 x 3 texels of 4 bytes, then 2 x 1 x 3, then 1 x 1 x 3.
        let file = dds([4, 2, 3, 3], 0x20_0000, &BGRA, 96 + 24 + 12);
        let volume = Texture::parse(&path(), &file).expect("a volume");
        let mips = [0, 1, 2].map(|mip| place(&volume, 0, mip));
        assert_eq!(mips, [(0, 96), (96, 24), (120, 12)]);
    }

    #[test]
    fn a_texture_without_its_switch_or_with_more_mips_than_it_can_have_is_an_error() {
        let fault = |file: &[u8]| {
            Texture::parse(&path(), file)
                .map_err(|error| error.fault)
                .err()
        };
        let whole = dds([4, 4, 0, 3], 0, &DXT5, 48);
        assert_eq!(fault(&whole), None);
        assert_eq!(fault(&whole[..176]), Some(Fault::NoSrgbByte));
        assert_eq!(
            fault(&whole[..175]),
            Some(Fault::PastEnd {
                offset: 128,
                length: 48
            })
        );
        let (width, height, depth, mips) = (4, 4, 0, 4);
        let size = Fault::Size {
            width,
            height,
            depth,
            mips,
        };
        assert_eq!(fault(&dds([4, 4, 0, 4], 0, &DXT5, 64)), Some(size));
    }
}
