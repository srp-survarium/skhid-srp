//! One channel (the alpha, or a mask's red) of a DDS texture, at the mip level whose longer side is at most [`SIDE`] texels: what the game's
//! alpha test reads, coarse enough for rays that ask how open a quarter-metre cell is.

use crate::bvh::AlphaMap;

pub const SIDE: u32 = 256;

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

/// The sixteen reds of a block, rows from the top: of its colour half, two 5-bit reds and two bits a texel.
fn block_red(format: Format, block: &[u8]) -> [u8; 16] {
    let (three_colours, colours) = match format {
        Format::Dxt1 => (true, &block[..8]),
        _ => (false, &block[8..16]),
    };
    let ends = [0, 2].map(|at| u16::from_le_bytes([colours[at], colours[at + 1]]));
    let [first, second] = ends.map(|end| u32::from(end >> 11) * 255 / 31);
    let picks = u32::from_le_bytes([colours[4], colours[5], colours[6], colours[7]]);
    core::array::from_fn(|texel| {
        let red = match (picks >> (2 * texel)) & 3 {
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
        red as u8
    })
}

pub fn read(data: &[u8], channel: Channel) -> Alpha {
    if data.len() < 128 || &data[..4] != b"DDS " {
        return Alpha::Unread("not a DDS file".into());
    }
    let (format, mut at) = match format(data) {
        Ok((Format::NoAlpha, _)) if channel == Channel::Alpha => return Alpha::Opaque,
        Ok((Format::NoAlpha | Format::Bytes { .. }, _)) if channel == Channel::Red => {
            return Alpha::Unread("a mask in a format whose red this does not read".into());
        }
        Ok(found) => found,
        Err(why) => return Alpha::Unread(why),
    };
    let (mut height, mut width) = (word(data, 12).unwrap_or(0), word(data, 16).unwrap_or(0));
    let levels = word(data, 28).unwrap_or(1).max(1);
    if width == 0 || height == 0 || width > 16384 || height > 16384 {
        return Alpha::Unread(format!("{width} x {height} texels"));
    }
    for _ in 1..levels {
        if width.max(height) <= SIDE {
            break;
        }
        at += level_bytes(format, width, height);
        (width, height) = ((width / 2).max(1), (height / 2).max(1));
    }
    let Some(level) = data.get(at..at + level_bytes(format, width, height)) else {
        return Alpha::Unread("a mip level past the file's end".into());
    };
    let mut texels = vec![255u8; width as usize * height as usize];
    match format {
        Format::Bytes { alpha } => {
            for (texel, bytes) in texels.iter_mut().zip(level.chunks_exact(4)) {
                *texel = bytes[alpha];
            }
        }
        _ => {
            let size = if matches!(format, Format::Dxt1) {
                8
            } else {
                16
            };
            let across = width.div_ceil(4) as usize;
            for (index, block) in level.chunks_exact(size).enumerate() {
                let alphas = match channel {
                    Channel::Alpha => block_alpha(format, block),
                    Channel::Red => block_red(format, block),
                };
                let (left, top) = (index % across * 4, index / across * 4);
                for (texel, alpha) in alphas.into_iter().enumerate() {
                    let (x, y) = (left + texel % 4, top + texel / 4);
                    if x < width as usize && y < height as usize {
                        texels[y * width as usize + x] = alpha;
                    }
                }
            }
        }
    }
    AlphaMap::new(width, height, texels)
        .map_or_else(|| Alpha::Unread("no texels".into()), Alpha::Map)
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
    fn a_masks_red_is_its_blocks_colours() {
        // Red 31 of 31 over red 0: texel 0 is the first, 1 the second, 2 and 3 a third of the way from each.
        let block = [0, 0xF8, 0, 0, 0b1110_0100, 0, 0, 0];
        let Alpha::Map(map) = read(&file(b"DXT1", 4, 4, &block), Channel::Red) else {
            panic!("no map")
        };
        assert_eq!(&map.texels()[..4], [255, 0, 170, 85]);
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
