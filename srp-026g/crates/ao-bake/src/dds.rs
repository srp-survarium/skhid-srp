//! DDS textures: a mip level's texels as a pixel program gets them, for the sky's clouds. What surfaces look like is in the
//! surface data (`scene.rs`).

use crate::probes::{bc1, bc3};

#[derive(Clone, Copy)]
enum Format {
    /// BC1.
    Dxt1,
    Dxt3,
    /// BC3.
    Dxt5,
    /// Four bytes a texel.
    Bytes,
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
                27..=29 | 87 | 91 => Ok((Format::Bytes, 148)),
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
        (true, 32, 0xFF00_0000) => Ok((Format::Bytes, 128)),
        (true, bits, mask) => Err(format!("{bits} bits a texel with the alpha mask {mask:#x}")),
    }
}

fn level_bytes(format: Format, width: u32, height: u32) -> usize {
    let blocks = width.div_ceil(4) as usize * height.div_ceil(4) as usize;
    match format {
        Format::Dxt1 => blocks * 8,
        Format::Dxt3 | Format::Dxt5 => blocks * 16,
        Format::Bytes => width as usize * height as usize * 4,
        Format::NoAlpha => 0,
    }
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
        Format::Bytes => {
            let order = byte_order(data);
            let texels = level.bytes.chunks_exact(4);
            texels
                .map(|bytes| order.map(|at| f32::from(bytes[at]) / 255.0))
                .collect()
        }
        Format::Dxt3 | Format::NoAlpha => return Err("a format this does not read".into()),
    };
    // How the file keeps its colours: the byte after its picture (0x3BD25F).
    if data.last() == Some(&1) {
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
}
