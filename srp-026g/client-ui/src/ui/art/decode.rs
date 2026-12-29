//! Decode into the allocation the painter will keep. The largest mounted
//! lossless sheet is 7280 × 2100. A second full RGBA copy alone would
//! take another 58 MiB of address space in the 32-bit process.
#![forbid(unsafe_code)]

use crate::{Error, Result, Viewport, movie::Encoded, render::pixels};
use flate2::{Decompress, FlushDecompress, Status};
use ruffle_render::{bitmap::BitmapHandle, utils};
use swf::{BitmapFormat, DefineBitsLossless};

fn reserve(len: usize) -> Result<Vec<u8>> {
    let mut buffer = Vec::new();
    buffer.try_reserve_exact(len).map_err(|_| Error::Memory)?;
    Ok(buffer)
}

fn inflate(input: &[u8], expected: usize) -> Result<Vec<u8>> {
    // All lengths come from a bounded surface. Leave one byte for the
    // inflater to consume the trailer or detect excess output.
    let mut out = reserve(expected + 1)?;
    let mut decoder = Decompress::new(true);
    let status = decoder.decompress_vec(input, &mut out, FlushDecompress::Finish);
    if !matches!(status, Ok(Status::StreamEnd))
        || decoder.total_in() != input.len() as u64
        || out.len() != expected
    {
        return Err(Error::Movie("invalid bitmap data or size"));
    }
    Ok(out)
}

fn lossless(size: Viewport, format: BitmapFormat, version: u8, input: &[u8]) -> Result<Vec<u8>> {
    let (width, height) = size.dimensions();
    let (width, height) = (width as usize, height as usize);
    let len = width * height * 4;
    match (format, version) {
        (BitmapFormat::Rgb32, 1 | 2) => {
            // The common case. Both RGB and premultiplied ARGB use
            // four bytes per pixel, with the reserved byte first.
            let mut out = inflate(input, len)?;
            for p in out.as_chunks_mut::<4>().0 {
                let a = if version == 2 { p[0] } else { 255 };
                p.copy_within(1.., 0);
                p[3] = a;
            }
            Ok(out)
        }
        (BitmapFormat::ColorMap8 { num_colors }, 1 | 2) => {
            let stride = width.next_multiple_of(4);
            let entry = if version == 2 { 4 } else { 3 };
            let colors = (usize::from(num_colors) + 1) * entry;
            let data = inflate(input, colors + stride * height)?;
            let (palette, rows) = data.split_at(colors);
            let mut out = reserve(len)?;
            for row in rows.chunks_exact(stride) {
                for &index in &row[..width] {
                    let start = usize::from(index) * entry;
                    let pixel = palette
                        .get(start..start + entry)
                        .ok_or(Error::Movie("invalid color table index"))?;
                    out.extend_from_slice(pixel);
                    if version == 1 {
                        out.push(255);
                    }
                }
            }
            Ok(out)
        }
        (BitmapFormat::Rgb15, 1) => {
            let stride = (width * 2).next_multiple_of(4);
            let data = inflate(input, stride * height)?;
            let mut out = reserve(len)?;
            for row in data.chunks_exact(stride) {
                for pair in row[..width * 2].as_chunks::<2>().0 {
                    let rgb = u16::from_be_bytes(*pair);
                    let channel = |shift: u32| (((rgb >> shift & 31) * 255 + 15) / 31) as u8;
                    out.extend_from_slice(&[channel(10), channel(5), channel(0), 255]);
                }
            }
            Ok(out)
        }
        _ => Err(Error::Movie("unsupported lossless image")),
    }
}

fn jpeg(size: Viewport, data: &[u8], alpha: Option<&[u8]>) -> Result<Vec<u8>> {
    use ruffle_render::bitmap::BitmapFormat as Format;
    let (w, h) = size.dimensions();
    let bitmap = utils::decode_define_bits_jpeg(data, None)?;
    if (bitmap.width(), bitmap.height()) != (w, h) {
        return Err(Error::Movie("image dimensions changed"));
    }
    let count = (w * h) as usize;
    let mut out = reserve(count * 4)?;
    match (bitmap.format(), alpha) {
        (Format::Rgb, Some(alpha)) => {
            // JPEG compression can put a channel above the separate
            // coverage value. Clamp it in premultiplied space.
            let cover = inflate(alpha, count)?;
            for (p, a) in bitmap.data().as_chunks::<3>().0.iter().zip(cover) {
                out.extend_from_slice(&[p[0].min(a), p[1].min(a), p[2].min(a), a]);
            }
        }
        (Format::Rgb, None) => {
            for p in bitmap.data().as_chunks::<3>().0 {
                out.extend_from_slice(&[p[0], p[1], p[2], 255]);
            }
        }
        (Format::Rgba, None) => out.extend_from_slice(bitmap.data()),
        _ => return Err(Error::Movie("invalid image format or coverage")),
    }
    Ok(out)
}

pub(super) fn image(size: Viewport, encoded: &Encoded) -> Result<BitmapHandle> {
    let rgba = match encoded {
        Encoded::Lossless(DefineBitsLossless {
            version,
            format,
            data,
            ..
        }) => lossless(size, *format, *version, data)?,
        Encoded::Jpeg(data, alpha) => jpeg(size, data, alpha.as_deref())?,
    };
    Ok(pixels::adopt(size, rgba)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{Compression, write::ZlibEncoder};
    use std::io::Write;

    fn compressed(bytes: &[u8]) -> Vec<u8> {
        let mut writer = ZlibEncoder::new(Vec::new(), Compression::fast());
        writer.write_all(bytes).unwrap();
        writer.finish().unwrap()
    }

    #[test]
    fn coverage_requires_exact_length_and_a_single_complete_stream() {
        let bytes = compressed(&[2, 3, 5, 7]);
        assert_eq!(inflate(&bytes, 4).unwrap(), [2, 3, 5, 7]);
        for len in [2, 3, 5] {
            assert!(inflate(&bytes, len).is_err());
        }
        assert!(inflate(&bytes[..bytes.len() - 1], 4).is_err());
        let mut trailing = bytes.clone();
        trailing.push(0);
        assert!(inflate(&trailing, 4).is_err());
        let mut damaged = bytes;
        *damaged.last_mut().unwrap() ^= 1;
        assert!(inflate(&damaged, 4).is_err());
    }

    #[test]
    fn lossless_pixels_respect_row_padding_and_the_two_alpha_rules() {
        let size = Viewport::new(1, 2).unwrap();
        let data = compressed(&[0x30, 9, 7, 5, 0x40, 6, 4, 2]);
        assert_eq!(
            lossless(size, BitmapFormat::Rgb32, 1, &data).unwrap(),
            [9, 7, 5, 255, 6, 4, 2, 255]
        );
        assert_eq!(
            lossless(size, BitmapFormat::Rgb32, 2, &data).unwrap(),
            [9, 7, 5, 0x30, 6, 4, 2, 0x40]
        );
        let data = compressed(&[0x7c, 0, 9, 9, 0, 0x1f, 9, 9]);
        assert_eq!(
            lossless(size, BitmapFormat::Rgb15, 1, &data).unwrap(),
            [255, 0, 0, 255, 0, 0, 255, 255]
        );
        let color = BitmapFormat::ColorMap8 { num_colors: 1 };
        let data = compressed(&[1, 2, 3, 4, 5, 6, 1, 7, 7, 7, 0, 8, 8, 8]);
        assert_eq!(
            lossless(size, color, 1, &data).unwrap(),
            [4, 5, 6, 255, 1, 2, 3, 255]
        );
        let data = compressed(&[1, 2, 3, 4, 4, 5, 6, 7, 1, 7, 7, 7, 0, 8, 8, 8]);
        assert_eq!(
            lossless(size, color, 2, &data).unwrap(),
            [4, 5, 6, 7, 1, 2, 3, 4]
        );
        let bad = compressed(&[1, 2, 3, 4, 4, 5, 6, 7, 2, 7, 7, 7, 0, 8, 8, 8]);
        assert!(lossless(size, color, 2, &bad).is_err());
    }
}
