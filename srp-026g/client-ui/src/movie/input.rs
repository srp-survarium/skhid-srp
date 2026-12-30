//! Bound the working set of the 32-bit game while opening a view. Keep
//! one tag at a time, even in a compressed movie. Executable data passes
//! through a small discard buffer and never enters the artwork index.
#![forbid(unsafe_code)]

use super::{MAX_BYTES, Tag};
use crate::{Error, Result};
use flate2::{Decompress, FlushDecompress, Status};
use swf::{TagCode, read::Reader};

enum Input<'a> {
    Plain(&'a [u8]),
    Compressed { tail: &'a [u8], zlib: Decompress },
    End,
}

struct ReaderState<'a> {
    source: Input<'a>,
    left: usize,
}

impl<'a> ReaderState<'a> {
    fn new(bytes: &'a [u8]) -> Result<(Self, u8)> {
        let (header, data) = bytes
            .split_at_checked(8)
            .ok_or(Error::Movie("short header"))?;
        let size = u32::from_le_bytes(header[4..].try_into().unwrap()) as usize;
        if !(14..=MAX_BYTES).contains(&size) || bytes.len() > MAX_BYTES {
            return Err(Error::Movie("size outside UI limits"));
        }
        let source = match &header[..3] {
            b"FWS" if size == bytes.len() => Input::Plain(data),
            b"CWS" => Input::Compressed {
                tail: data,
                zlib: Decompress::new(true),
            },
            _ => return Err(Error::Movie("unsupported signature or size")),
        };
        Ok((
            Self {
                source,
                left: size - 8,
            },
            header[3],
        ))
    }

    fn take(&mut self, mut out: &mut [u8]) -> Result<()> {
        self.left = self
            .left
            .checked_sub(out.len())
            .ok_or(Error::Movie("short movie"))?;
        while !out.is_empty() {
            match &mut self.source {
                Input::Plain(tail) => {
                    let (data, rest) = tail
                        .split_at_checked(out.len())
                        .ok_or(Error::Movie("truncated data"))?;
                    out.copy_from_slice(data);
                    *tail = rest;
                    break;
                }
                Input::Compressed { tail, zlib } => {
                    let before = (zlib.total_in(), zlib.total_out());
                    let status = zlib
                        .decompress(tail, out, FlushDecompress::None)
                        .map_err(|_| Error::Movie("invalid compressed data"))?;
                    let consumed = (zlib.total_in() - before.0) as usize;
                    let produced = (zlib.total_out() - before.1) as usize;
                    if consumed == 0 && produced == 0 {
                        return Err(Error::Movie("truncated compressed data"));
                    }
                    *tail = &tail[consumed..];
                    out = &mut out[produced..];
                    if status == Status::StreamEnd {
                        if !tail.is_empty() {
                            return Err(Error::Movie("trailing compressed data"));
                        }
                        self.source = Input::End;
                    }
                }
                Input::End => return Err(Error::Movie("short compressed stream")),
            }
        }
        Ok(())
    }

    fn finish(self) -> Result<()> {
        if self.left != 0 {
            return Err(Error::Movie("trailing data after End"));
        }
        if let Input::Compressed { tail, mut zlib } = self.source {
            // The declared output may have ended just before the zlib
            // trailer. Consume and validate it, permitting no further byte
            // of output and no second stream.
            let before = (zlib.total_in(), zlib.total_out());
            let status = zlib.decompress(tail, &mut [0], FlushDecompress::Finish);
            if !matches!(status, Ok(Status::StreamEnd))
                || zlib.total_in() - before.0 != tail.len() as u64
                || zlib.total_out() != before.1
            {
                return Err(Error::Movie("invalid compressed data or size"));
            }
        }
        Ok(())
    }

    fn stage(&mut self, version: u8) -> Result<f64> {
        // RECT starts with five bits giving the width of its four
        // coordinates. Its last byte is padded before the frame rate.
        let mut fields = [0; 21];
        self.take(&mut fields[..1])?;
        let size = (5 + usize::from(fields[0] >> 3) * 4).div_ceil(8);
        self.take(&mut fields[1..size + 4])?;
        let mut reader = Reader::new(&fields[..size + 4], version);
        reader.read_rectangle()?;
        let rate = u16::from_le_bytes([fields[size], fields[size + 1]]);
        if rate == 0 {
            return Err(Error::Movie("invalid frame rate"));
        }
        Ok(f64::from(rate) / 256.)
    }
}

pub(super) fn read(
    bytes: &[u8],
    mut visit: impl FnMut(Tag<'_>, u8) -> Result<()>,
) -> Result<(u8, f64)> {
    let (mut input, version) = ReaderState::new(bytes)?;
    let rate = input.stage(version)?;
    let mut buffer = vec![0u8; 16 * 1024];
    loop {
        input.take(&mut buffer[..2])?;
        let header = if buffer[0] & 63 == 63 {
            input.take(&mut buffer[2..6])?;
            6
        } else {
            2
        };
        let (code, size) = Reader::new(&buffer[..header], version).read_tag_code_and_length()?;
        if size > input.left {
            return Err(Error::Movie("truncated tag"));
        }
        let kind = TagCode::from_u16(code);
        if super::is_script(kind) {
            let mut left = size;
            while left != 0 {
                let step = left.min(buffer.len());
                input.take(&mut buffer[..step])?;
                left -= step;
            }
            continue;
        }
        let total = header + size;
        if total > buffer.len() {
            buffer
                .try_reserve_exact(total - buffer.len())
                .map_err(|_| Error::Memory)?;
            buffer.resize(total, 0);
        }
        input.take(&mut buffer[header..total])?;
        let raw = &buffer[..total];
        visit(
            Tag {
                kind,
                raw,
                body: &raw[header..],
            },
            version,
        )?;
        if kind == Some(TagCode::End) {
            if size != 0 {
                return Err(Error::Movie("nonempty End tag"));
            }
            input.finish()?;
            return Ok((version, rate));
        }
    }
}
