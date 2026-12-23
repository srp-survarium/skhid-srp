//! DDS textures: one channel (the alpha, or a mask's red) at the mip level whose longer side is at most [`SIDE`] texels,
//! what the game's alpha test reads, coarse enough for rays that ask how open a quarter-metre cell is; and the colours at
//! a smaller one ([`COLOURS`]), for a face's brightness.

use crate::bvh::AlphaMap;
use crate::paint::{Curve, Picture};
use crate::probes::{bc1, bc3};

pub const SIDE: u32 = 256;
pub const COLOURS: u32 = 64;
/// The level a cut-out's colours are averaged from.
const FINE: u32 = 1024;

/// What a texture says about alpha.
pub enum Alpha {
    /// A format with no alpha: opaque everywhere.
    Opaque,
    Map(AlphaMap),
    /// A format this does not decode, or a file cut short: named for the bake's report.
    Unread(String),
}

/// The channel to read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Channel {
    Alpha,
    Red,
}

/// The texels a picture's colours are of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Texels {
    All,
    /// Of a cut-out, by their opacity: the texture's own small levels mix in the colour of what is cut away.
    Drawn,
}

#[derive(Clone, Copy)]
enum Format {
    /// BC1: four colours a block, the fourth clear when the first colour is not over the second.
    Dxt1,
    /// BC2: four bits a texel.
    Dxt3,
    /// BC3: two alphas a block and three bits a texel between them.
    Dxt5,
    /// Four bytes a texel, the alpha at this byte.
    Bytes {
        alpha: usize,
    },
    NoAlpha,
}

fn word(data: &[u8], at: usize) -> Option<u32> {
    data.get(at..at + 4)
        .map(|bytes| u32::from_le_bytes(bytes.try_into().unwrap()))
}

fn format(data: &[u8]) -> Result<(Format, usize), String> {
    let flags = word(data, 80).ok_or("a header cut short")?;
    let four = &data[84..88];
    if flags & 4 != 0 {
        return match four {
            b"DXT1" => Ok((Format::Dxt1, 128)),
            b"DXT2" | b"DXT3" => Ok((Format::Dxt3, 128)),
            b"DXT4" | b"DXT5" => Ok((Format::Dxt5, 128)),
            b"ATI1" | b"ATI2" | b"BC4U" | b"BC5U" => Ok((Format::NoAlpha, 128)),
            b"DX10" => match word(data, 128).ok_or("a DX10 header cut short")? {
                70..=72 => Ok((Format::Dxt1, 148)),
                73..=75 => Ok((Format::Dxt3, 148)),
                76..=78 => Ok((Format::Dxt5, 148)),
                79..=84 => Ok((Format::NoAlpha, 148)),
                27..=29 | 87 | 91 => Ok((Format::Bytes { alpha: 3 }, 148)),
                other => Err(format!("DXGI format {other}")),
            },
            other => Err(format!("format {}", String::from_utf8_lossy(other))),
        };
    }
    let (bits, mask) = (
        word(data, 88).ok_or("a header cut short")?,
        word(data, 104).ok_or("a header cut short")?,
    );
    match (flags & 1 != 0, bits, mask) {
        (false, _, _) | (true, _, 0) => Ok((Format::NoAlpha, 128)),
        (true, 32, 0xFF00_0000) => Ok((Format::Bytes { alpha: 3 }, 128)),
        (true, bits, mask) => Err(format!("{bits} bits a texel with the alpha mask {mask:#x}")),
    }
}

fn level_bytes(format: Format, width: u32, height: u32) -> usize {
    let blocks = width.div_ceil(4) as usize * height.div_ceil(4) as usize;
    match format {
        Format::Dxt1 => blocks * 8,
        Format::Dxt3 | Format::Dxt5 => blocks * 16,
        Format::Bytes { .. } => width as usize * height as usize * 4,
        Format::NoAlpha => 0,
    }
}

/// The sixteen alphas of a block, rows from the top.
fn block_alpha(format: Format, block: &[u8]) -> [u8; 16] {
    match format {
        Format::Dxt1 => {
            let (first, second) = (
                u16::from_le_bytes([block[0], block[1]]),
                u16::from_le_bytes([block[2], block[3]]),
            );
            let picks = u32::from_le_bytes([block[4], block[5], block[6], block[7]]);
            core::array::from_fn(|texel| {
                if first <= second && (picks >> (2 * texel)) & 3 == 3 {
                    0
                } else {
                    255
                }
            })
        }
        Format::Dxt3 => {
            core::array::from_fn(|texel| ((block[texel / 2] >> (4 * (texel % 2))) & 15) * 17)
        }
        Format::Dxt5 => {
            let (a0, a1) = (u32::from(block[0]), u32::from(block[1]));
            let picks = u64::from_le_bytes([
                block[2], block[3], block[4], block[5], block[6], block[7], 0, 0,
            ]);
            core::array::from_fn(|texel| {
                let pick = ((picks >> (3 * texel)) & 7) as u32;
                let alpha = match pick {
                    0 => a0,
                    1 => a1,
                    _ if a0 > a1 => ((8 - pick) * a0 + (pick - 1) * a1) / 7,
                    6 => 0,
                    7 => 255,
                    _ => ((6 - pick) * a0 + (pick - 1) * a1) / 5,
                };
                alpha as u8
            })
        }
        Format::Bytes { .. } | Format::NoAlpha => [255; 16],
    }
}

/// The sixteen colours of a block, rows from the top: of its colour half, two colours of 5, 6 and 5 bits, and two bits a
/// texel.
fn block_colours(format: Format, block: &[u8]) -> [[u8; 3]; 16] {
    let (three_colours, colours) = match format {
        Format::Dxt1 => (true, &block[..8]),
        _ => (false, &block[8..16]),
    };
    let ends = [0, 2].map(|at| u16::from_le_bytes([colours[at], colours[at + 1]]));
    let [first, second] = ends.map(|end| {
        let end = u32::from(end);
        [
            (end >> 11) * 255 / 31,
            (end >> 5 & 63) * 255 / 63,
            (end & 31) * 255 / 31,
        ]
    });
    let picks = u32::from_le_bytes([colours[4], colours[5], colours[6], colours[7]]);
    core::array::from_fn(|texel| {
        core::array::from_fn(|channel| {
            let (first, second) = (first[channel], second[channel]);
            let value = match (picks >> (2 * texel)) & 3 {
                0 => first,
                1 => second,
                pick if three_colours && ends[0] <= ends[1] => {
                    if pick == 2 {
                        (first + second) / 2
                    } else {
                        0
                    }
                }
                2 => (2 * first + second) / 3,
                _ => (first + 2 * second) / 3,
            };
            value as u8
        })
    })
}

/// A mip level of a texture.
struct Level<'a> {
    format: Format,
    width: u32,
    height: u32,
    bytes: &'a [u8],
}

/// The first level whose longer side is at most `side`, or the last.
fn level(data: &[u8], side: u32) -> Result<Level<'_>, String> {
    if data.len() < 128 || &data[..4] != b"DDS " {
        return Err("not a DDS file".into());
    }
    let (format, mut at) = format(data)?;
    let (mut height, mut width) = (word(data, 12).unwrap_or(0), word(data, 16).unwrap_or(0));
    let levels = word(data, 28).unwrap_or(1).max(1);
    if width == 0 || height == 0 || width > 16384 || height > 16384 {
        return Err(format!("{width} x {height} texels"));
    }
    for _ in 1..levels {
        if width.max(height) <= side {
            break;
        }
        at += level_bytes(format, width, height);
        (width, height) = ((width / 2).max(1), (height / 2).max(1));
    }
    let bytes = data.get(at..at + level_bytes(format, width, height));
    Ok(Level {
        format,
        width,
        height,
        bytes: bytes.ok_or("a mip level past the file's end")?,
    })
}

impl Level<'_> {
    /// Its texels, rows from the top, from `block` for the formats in blocks.
    fn unpacked<T: Copy + Default>(&self, block: impl Fn(&[u8]) -> [T; 16]) -> Vec<T> {
        let (width, height) = (self.width as usize, self.height as usize);
        let mut texels = vec![T::default(); width * height];
        let size = level_bytes(self.format, 4, 4).max(1);
        for (index, bytes) in self.bytes.chunks_exact(size).enumerate() {
            let across = width.div_ceil(4);
            let (left, top) = (index % across * 4, index / across * 4);
            for (texel, value) in block(bytes).into_iter().enumerate() {
                let (x, y) = (left + texel % 4, top + texel / 4);
                if x < width && y < height {
                    texels[y * width + x] = value;
                }
            }
        }
        texels
    }
}

fn curve(data: &[u8]) -> Curve {
    if data.last() == Some(&1) {
        Curve::Srgb
    } else {
        Curve::Plain
    }
}

/// Where red, green, blue and alpha are in a texel of four bytes: red is the lowest or, in the older order, the third.
fn byte_order(data: &[u8]) -> [usize; 4] {
    let old = word(data, 92) == Some(0x00FF_0000) || matches!(word(data, 128), Some(87 | 91));
    if old { [2, 1, 0, 3] } else { [0, 1, 2, 3] }
}

/// The width and the texels of a texture's level `halved` times smaller than the largest, linear from 0 to 1.
pub(crate) fn linear(data: &[u8], halved: u32) -> Result<(usize, Vec<[f32; 4]>), String> {
    let longer = word(data, 12).max(word(data, 16)).unwrap_or(0);
    let level = level(data, longer >> halved)?;
    let mut texels = match level.format {
        Format::Dxt1 => level.unpacked(bc1),
        Format::Dxt5 => level.unpacked(bc3),
        Format::Bytes { .. } => {
            let order = byte_order(data);
            let texels = level.bytes.chunks_exact(4);
            texels
                .map(|bytes| order.map(|at| f32::from(bytes[at]) / 255.0))
                .collect()
        }
        Format::Dxt3 | Format::NoAlpha => return Err("a format this does not read".into()),
    };
    if curve(data) == Curve::Srgb {
        for value in texels.iter_mut().flat_map(|texel| &mut texel[..3]) {
            *value = if *value <= 0.04045 {
                *value / 12.92
            } else {
                ((*value + 0.055) / 1.055).powf(2.4)
            };
        }
    }
    Ok((level.width as usize, texels))
}

/// A texture's colours, or why they are not read.
pub fn picture(data: &[u8], of: Texels) -> Result<Picture, String> {
    let side = match of {
        Texels::All => COLOURS,
        Texels::Drawn => FINE,
    };
    let level = level(data, side)?;
    let texels = match level.format {
        Format::NoAlpha => return Err("colours in a format this does not read".into()),
        Format::Bytes { .. } => {
            let order = byte_order(data);
            let texels = level.bytes.chunks_exact(4);
            texels.map(|bytes| order.map(|at| bytes[at])).collect()
        }
        format => level.unpacked(|block| {
            let (colours, alphas) = (block_colours(format, block), block_alpha(format, block));
            core::array::from_fn(|texel| {
                let [r, g, b] = colours[texel];
                [r, g, b, alphas[texel]]
            })
        }),
    };
    let picture = Picture::new(level.width as usize, texels, curve(data)).ok_or("no texels")?;
    Ok(match of {
        Texels::All => picture,
        Texels::Drawn => picture.by_opacity(COLOURS as usize),
    })
}

pub fn read(data: &[u8], channel: Channel) -> Alpha {
    match (format_of(data), channel) {
        (Some(Format::NoAlpha), Channel::Alpha) => return Alpha::Opaque,
        (Some(Format::NoAlpha | Format::Bytes { .. }), Channel::Red) => {
            return Alpha::Unread("a mask in a format whose red this does not read".into());
        }
        _ => {}
    }
    let level = match level(data, SIDE) {
        Ok(level) => level,
        Err(why) => return Alpha::Unread(why),
    };
    let texels = match level.format {
        Format::Bytes { alpha } => {
            let texels = level.bytes.chunks_exact(4);
            texels.map(|bytes| bytes[alpha]).collect()
        }
        format => level.unpacked(|block| match channel {
            Channel::Alpha => block_alpha(format, block),
            Channel::Red => block_colours(format, block)
                .map(|[red, ..]| (curve(data).sampled(red) * 255.0).round() as u8),
        }),
    };
    AlphaMap::new(level.width, level.height, texels)
        .map_or_else(|| Alpha::Unread("no texels".into()), Alpha::Map)
}

fn format_of(data: &[u8]) -> Option<Format> {
    let whole = data.len() >= 128 && &data[..4] == b"DDS ";
    whole
        .then(|| format(data).ok())
        .flatten()
        .map(|(format, _)| format)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(four: &[u8; 4], width: u32, height: u32, body: &[u8]) -> Vec<u8> {
        let mut data = vec![0u8; 128];
        data[..4].copy_from_slice(b"DDS ");
        data[12..16].copy_from_slice(&height.to_le_bytes());
        data[16..20].copy_from_slice(&width.to_le_bytes());
        data[28..32].copy_from_slice(&1u32.to_le_bytes());
        data[80..84].copy_from_slice(&4u32.to_le_bytes());
        data[84..88].copy_from_slice(four);
        data.extend_from_slice(body);
        data
    }

    #[test]
    fn a_dxt5_block_gives_its_interpolated_alphas() {
        // a0 = 255, a1 = 0; picks: texel 0 -> 0 (255), texel 1 -> 1 (0), texel 2 -> 2 ((6*255 + 0) / 7 = 218), the rest 0.
        let picks: u64 = 1 << 3 | 2 << 6;
        let mut block = vec![255, 0];
        block.extend_from_slice(&picks.to_le_bytes()[..6]);
        block.extend_from_slice(&[0; 8]);
        let Alpha::Map(map) = read(&file(b"DXT5", 4, 4, &block), Channel::Alpha) else {
            panic!("no map")
        };
        assert_eq!(&map.texels()[..4], [255, 0, 218, 255]);
        assert_eq!(map.lowest(), 0);
    }

    #[test]
    fn plain_bytes_are_linear_by_the_games_mark() {
        let mut data = file(&[0; 4], 2, 1, &[51, 102, 255, 128, 255, 0, 51, 0]);
        data[80] = 0x41;
        data[88] = 32;
        data[92..96].copy_from_slice(&0x00FF_0000u32.to_le_bytes());
        data[104..108].copy_from_slice(&0xFF00_0000u32.to_le_bytes());
        data.push(0);
        let near = |texels: &[[f32; 4]], expected: [[f32; 4]; 2]| {
            for (value, of) in texels.as_flattened().iter().zip(expected.as_flattened()) {
                assert!((value - of).abs() < 1e-4, "{texels:?}");
            }
        };
        let (width, plain) = linear(&data, 0).unwrap();
        assert_eq!(width, 2);
        near(&plain, [[1.0, 0.4, 0.2, 0.501_96], [0.2, 0.0, 1.0, 0.0]]);
        *data.last_mut().unwrap() = 1;
        let (_, curved) = linear(&data, 0).unwrap();
        near(
            &curved,
            [[1.0, 0.132_87, 0.033_1, 0.501_96], [0.033_1, 0.0, 1.0, 0.0]],
        );
    }

    #[test]
    fn a_masks_red_is_its_blocks_colours() {
        // Red 31 of 31 over red 0: texel 0 is the first, 1 the second, 2 and 3 a third of the way from each.
        let block = [0, 0xF8, 0, 0, 0b1110_0100, 0, 0, 0];
        let Alpha::Map(map) = read(&file(b"DXT1", 4, 4, &block), Channel::Red) else {
            panic!("no map")
        };
        assert_eq!(&map.texels()[..4], [255, 0, 170, 85]);
        // Marked as sRGB: what the program gets is linear.
        let marked = [file(b"DXT1", 4, 4, &block), vec![1]].concat();
        let Alpha::Map(map) = read(&marked, Channel::Red) else {
            panic!("no map")
        };
        assert_eq!([0, 1, 3].map(|at| map.texels()[at]), [255, 0, 23]);
        assert!(matches!(
            read(&file(b"ATI1", 4, 4, &[0; 8]), Channel::Red),
            Alpha::Unread(_)
        ));
    }

    #[test]
    fn a_dxt1_block_is_clear_only_at_its_fourth_colour_in_three_colour_mode() {
        // first <= second: three colours and clear. Texel 0 picks 3 (clear), texel 1 picks 2.
        let block = [0, 0, 1, 0, 0b1011, 0, 0, 0];
        let Alpha::Map(map) = read(&file(b"DXT1", 4, 4, &block), Channel::Alpha) else {
            panic!("no map")
        };
        assert_eq!(&map.texels()[..3], [0, 255, 255]);
        // first > second: four colours, none clear.
        let block = [1, 0, 0, 0, 0b1011, 0, 0, 0];
        let Alpha::Map(map) = read(&file(b"DXT1", 4, 4, &block), Channel::Alpha) else {
            panic!("no map")
        };
        assert_eq!(map.lowest(), 255);
    }

    #[test]
    fn a_format_with_no_alpha_is_opaque_and_an_unknown_one_is_named() {
        assert!(matches!(
            read(&file(b"ATI2", 4, 4, &[0; 16]), Channel::Alpha),
            Alpha::Opaque
        ));
        assert!(
            matches!(read(&file(b"XXXX", 4, 4, &[0; 16]), Channel::Alpha), Alpha::Unread(why) if why == "format XXXX")
        );
        assert!(matches!(
            read(&file(b"DXT5", 8, 8, &[0; 16]), Channel::Alpha),
            Alpha::Unread(_)
        ));
    }
}
