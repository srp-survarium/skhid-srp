//! Patch 424. A shader file can offer another program on feature level 11.
//! Its normal DXBC is still the SM4 shader. Its last chunk can be private
//! data (PRIV) beginning with SRP5 and a complete SM5 DXBC. The builder
//! checks the pair, including reflection. One file, one asynchronous load
//! and one lifetime. The selected bytes reach sharing, creation and
//! reflection together.

#![forbid(unsafe_code)]

use core::ops::Range;

use crate::vostok::{shaders, Context, Flow, NoExit};

fn word(bytes: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(bytes.get(at..)?.get(..4)?.try_into().ok()?) as usize)
}

/// The two stages we build. Require the exact 4.0/5.0 pair of the same
/// stage. A private block from another tool or a different stage is inert.
#[derive(PartialEq, Eq)]
enum Stage {
    Pixel,
    Vertex,
}

struct Program<'a> {
    stage: Stage,
    private: Option<&'a [u8]>,
}

impl<'a> Program<'a> {
    // The builder emits a contiguous, word-aligned directory in file order.
    // The device still validates the instructions. This only locates a
    // complete program inside the file the cook holds.
    fn parse(dx: &'a [u8], code: &[u8; 4], version: usize) -> Option<Self> {
        if dx.get(..4)? != b"DXBC" || word(dx, 20)? != 1 || word(dx, 24)? != dx.len() || !dx.len().is_multiple_of(4) {
            return None;
        }
        let count = word(dx, 28)?;
        let mut next = 32usize.checked_add(count.checked_mul(4)?)?;
        let directory = dx.get(32..next)?;
        let mut stage = None;
        let mut private = None;
        for offset in directory.chunks_exact(4) {
            if word(offset, 0)? != next || private.is_some() {
                return None;
            }
            let chunk = dx.get(next..)?;
            let len = word(chunk, 4)?;
            let data = chunk.get(8..)?.get(..len)?;
            if !len.is_multiple_of(4) {
                return None;
            }
            match chunk.get(..4)? {
                b"PRIV" => private = Some(data),
                tag @ (b"SHDR" | b"SHEX") => {
                    if tag != code || stage.is_some() || word(data, 4)? != len / 4 {
                        return None;
                    }
                    // The high word identifies the stage, the low word
                    // holds the major and minor version nibbles.
                    let token = word(data, 0)?;
                    if token & 0xffff != version {
                        return None;
                    }
                    stage = Some(match token >> 16 {
                        0 => Stage::Pixel,
                        1 => Stage::Vertex,
                        _ => return None,
                    });
                }
                _ => {}
            }
            next += 8 + len; // bounded by the slice above
        }
        (next == dx.len()).then_some(Self { stage: stage?, private })
    }
}

fn model_five(dx: &[u8]) -> Option<Range<usize>> {
    let base = Program::parse(dx, b"SHDR", 0x40)?;
    let candidate = base.private?.strip_prefix(b"SRP5")?;
    let model = Program::parse(candidate, b"SHEX", 0x50)?;
    // PRIV is last. Only its payload is passed on, without our tag.
    (model.stage == base.stage && model.private.is_none()).then_some(dx.len() - candidate.len()..dx.len())
}

pub fn on_loaded(ctx: &mut Context<'_>) -> Flow<NoExit> {
    shaders::select_on_level_eleven(ctx, model_five);
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec::Vec;

    // Just the container fields the selector reads. The Unicorn test uses
    // fxc's real vertex and pixel binaries.
    fn program(version: u32, pair: Option<&[u8]>) -> Vec<u8> {
        let start = if pair.is_some() { 40u32 } else { 36 };
        let mut bytes = b"DXBC".to_vec();
        bytes.extend([0; 16]);
        for v in [1, 0, (start - 32) / 4, start] {
            bytes.extend(v.to_le_bytes());
        }
        if pair.is_some() {
            bytes.extend((start + 16).to_le_bytes());
        }
        bytes.extend(if version & 0xff == 0x50 { *b"SHEX" } else { *b"SHDR" });
        for v in [8, version, 2] {
            bytes.extend(v.to_le_bytes());
        }
        if let Some(other) = pair {
            bytes.extend(*b"PRIV");
            bytes.extend((4 + other.len() as u32).to_le_bytes());
            bytes.extend(*b"SRP5");
            bytes.extend(other);
        }
        let n = bytes.len() as u32;
        bytes[24..28].copy_from_slice(&n.to_le_bytes());
        bytes
    }

    #[test]
    fn only_a_complete_matching_pair() {
        for version in [0x40, (1 << 16) | 0x40] {
            let model = program(version + 16, None);
            let pair = program(version, Some(&model));
            assert_eq!(model_five(&program(version, None)), None);
            assert_eq!(model_five(&program(version ^ (1 << 16), Some(&model))), None);
            assert_eq!(model_five(&program(version, Some(&program(version, None)))), None);
            assert_eq!(model_five(&program((2 << 16) | 0x40, Some(&model))), None);
            assert_eq!(&pair[model_five(&pair).unwrap()], &model);
            for end in 0..pair.len() {
                assert_eq!(model_five(&pair[..end]), None);
            }
            for at in [20, 24, 28, 32, 36, 44, 48, 52, 60, 64, 68, 92, 96, 100, 108, 112, 116] {
                let mut bad = pair.clone();
                bad[at..at + 4].fill(0xff);
                assert_eq!(model_five(&bad), None, "corruption at {at}");
            }
        }
    }
}
