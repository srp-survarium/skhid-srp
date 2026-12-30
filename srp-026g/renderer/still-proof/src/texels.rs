// SPDX-License-Identifier: GPL-3.0-or-later
//! The texels of a map's textures, read from their files block by block.

use std::ops::RangeInclusive;

use anyhow::{Context, Result};
use game_files::texture::{Encoding, Format};
use game_files::{Files, Texture};
use scene::Map;
use scene::ids::{Column, TextureId};

pub struct Texels {
    format: Format,
    pub encoding: Encoding,
    pub mips: Vec<Mip>,
}

pub struct Mip {
    pub width: u32,
    pub height: u32,
    bytes: Box<[u8]>,
}

/// Red, green, blue and alpha as the file has them, each from 0 to 1.
pub type Texel = [f32; 4];

/// Between what each of the four lies.
#[derive(Clone, Copy, Debug)]
pub struct Range {
    pub least: Texel,
    pub most: Texel,
}

/// How far lavapipe may be off in a block's colours: so much, and this share of how far its two ends are apart.
/// Direct3D allows a card one step of 255 and the same share (11.3, 19.5.2). Lavapipe widens the ends to 8 bits, half a
/// step, and rounds down between them, one more (`lp_bld_format_s3tc.c`).
const OFF: f32 = 1.5 / 255.0;
const OFF_BETWEEN: f32 = 0.03;

/// What a filter finds past a texture's edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Past {
    /// The texture again.
    Again,
    /// More of the edge.
    Edge,
}

/// Past this many texels of a mip a [`Range`] says too little to be worth its time.
const MOST: u32 = 1 << 12;

pub fn read(map: &Map, files: &mut impl Files) -> Result<Column<TextureId, Texels>> {
    let mut file = Vec::new();
    map.names().textures.try_map(|_, path| {
        let texture = Texture::parse(path, files.read(path, &mut file)?)?;
        let mips = (0..texture.mips()).map(|number| {
            let mip = texture.mip(0, number).context("it has this mip")?;
            Ok(Mip {
                width: mip.width,
                height: mip.height,
                bytes: mip.texels.into(),
            })
        });
        Ok(Texels {
            format: texture.format(),
            encoding: texture.encoding(),
            mips: mips.collect::<Result<_>>()?,
        })
    })
}

impl Range {
    pub const NOTHING: Self = Self {
        least: [f32::INFINITY; 4],
        most: [f32::NEG_INFINITY; 4],
    };

    pub fn only(texel: Texel) -> Self {
        Self {
            least: texel,
            most: texel,
        }
    }

    fn join(&mut self, texel: &Texel) {
        for (i, x) in texel.iter().enumerate() {
            self.least[i] = self.least[i].min(*x);
            self.most[i] = self.most[i].max(*x);
        }
    }

    pub fn of(&self, channel: usize) -> [f64; 2] {
        [self.least[channel], self.most[channel]].map(f64::from)
    }
}

impl Texels {
    /// 4 x 4 texels in rows, and how far a card's may be off in each channel.
    pub fn block(&self, mip: u32, at: [u32; 2]) -> ([Texel; 16], Texel) {
        let mip = &self.mips[mip as usize];
        let texels = self.decoded(mip, at);
        let block =
            |size: usize| &mip.bytes[(at[1] * mip.width.div_ceil(4) + at[0]) as usize * size..];
        let between = |colours: &[u8], alphas: Option<&[u8]>| {
            let ([a, b], _) = ends(colours);
            let alpha = alphas.map_or(0.0, |ends| share(ends[0].abs_diff(ends[1])));
            [a[0] - b[0], a[1] - b[1], a[2] - b[2], alpha].map(|x| OFF + OFF_BETWEEN * x.abs())
        };
        let off = match self.format {
            Format::Bc1 => between(block(8), None),
            Format::Bc3 => between(&block(16)[8..], Some(block(16))),
            Format::Bgra8 | Format::R8 => [0.0; 4],
        };
        (texels, off)
    }

    /// Of all texels that a filter can take from `mips` for places from `least` to `most`, where the texture is 1 long.
    /// `None`: they are too many.
    pub fn range(
        &self,
        [least, most]: [[f64; 2]; 2],
        past: Past,
        mips: RangeInclusive<u32>,
    ) -> Option<Range> {
        let mut range = Range::NOTHING;
        for number in mips {
            let mip = &self.mips[number as usize];
            let sides = [mip.width, mip.height];
            let ends = [0, 1].map(|i| {
                let side = f64::from(sides[i]);
                let first = (least[i] * side - 0.5).floor();
                let last = (most[i] * side - 0.5).floor() + 1.0;
                match past {
                    // Once around is all of them.
                    Past::Again => [first, last.min(first + side - 1.0)],
                    Past::Edge => [first, last].map(|at| at.clamp(0.0, side - 1.0)),
                }
            });
            let count = ends.map(|[first, last]| (last - first + 1.0) as u32);
            if count[0].saturating_mul(count[1]) > MOST {
                return None;
            }
            let inside = |i: usize, step: u32| {
                (ends[i][0] + f64::from(step)).rem_euclid(f64::from(sides[i])) as u32
            };
            let mut known = None;
            for down in 0..count[1] {
                let y = inside(1, down);
                for right in 0..count[0] {
                    let x = inside(0, right);
                    let at = [x / 4, y / 4];
                    let block = match known {
                        Some((of, block)) if of == at => block,
                        _ => self.decoded(mip, at),
                    };
                    known = Some((at, block));
                    range.join(&block[(y % 4 * 4 + x % 4) as usize]);
                }
            }
        }
        Some(range)
    }

    fn decoded(&self, mip: &Mip, [x, y]: [u32; 2]) -> [Texel; 16] {
        let across = mip.width.div_ceil(4);
        let packed = |size: usize| &mip.bytes[(y * across + x) as usize * size..][..size];
        let one = |size: usize| {
            move |i: usize| {
                let (x, y) = (x * 4 + i as u32 % 4, y * 4 + i as u32 / 4);
                let inside = x < mip.width && y < mip.height;
                inside.then(|| &mip.bytes[(y * mip.width + x) as usize * size..][..size])
            }
        };
        match self.format {
            Format::Bc1 => colours(packed(8), true),
            Format::Bc3 => {
                let block = packed(16);
                let alphas = alphas(&block[..8]);
                let mut texels = colours(&block[8..], false);
                for (texel, alpha) in texels.iter_mut().zip(alphas) {
                    texel[3] = alpha;
                }
                texels
            }
            Format::Bgra8 => {
                let one = one(4);
                std::array::from_fn(|i| {
                    let texel = one(i).map_or([0; 4], |b| [b[2], b[1], b[0], b[3]]);
                    texel.map(share)
                })
            }
            Format::R8 => {
                let one = one(1);
                std::array::from_fn(|i| [one(i).map_or(0.0, |b| share(b[0])), 0.0, 0.0, 1.0])
            }
        }
    }
}

fn share(byte: u8) -> f32 {
    f32::from(byte) / 255.0
}

/// The two colours that a block's 8 bytes begin with, and whether the first is the greater number.
fn ends(block: &[u8]) -> ([[f32; 3]; 2], bool) {
    let ends = [0, 2].map(|at| u16::from_le_bytes([block[at], block[at + 1]]));
    let colours = ends.map(|end| {
        [
            f32::from(end >> 11) / 31.0,
            f32::from(end >> 5 & 63) / 63.0,
            f32::from(end & 31) / 31.0,
        ]
    });
    (colours, ends[0] > ends[1])
}

/// The 8 bytes of a block's colours. `holes`: the block may have texels that are nothing.
fn colours(block: &[u8], holes: bool) -> [Texel; 16] {
    let ([a, b], falls) = ends(block);
    let between = |share: f32| -> Texel {
        let [red, green, blue] = std::array::from_fn(|i| a[i] + (b[i] - a[i]) * share);
        [red, green, blue, 1.0]
    };
    let four = [
        between(0.0),
        between(1.0),
        between(1.0 / 3.0),
        between(2.0 / 3.0),
    ];
    let three = [between(0.0), between(1.0), between(0.5), [0.0; 4]];
    let of = if holes && !falls { three } else { four };
    let choices = u32::from_le_bytes([block[4], block[5], block[6], block[7]]);
    std::array::from_fn(|i| of[(choices >> (2 * i) & 3) as usize])
}

fn alphas(block: &[u8]) -> [f32; 16] {
    let [a, b] = [block[0], block[1]];
    let (from, to) = (share(a), share(b));
    let steps: f32 = if a > b { 7.0 } else { 5.0 };
    let of: [f32; 8] = std::array::from_fn(|i| match i {
        0 => from,
        1 => to,
        6 if a <= b => 0.0,
        7 if a <= b => 1.0,
        _ => from + (to - from) * (i as f32 - 1.0) / steps,
    });
    let choices = (block[2..8].iter().rev()).fold(0u64, |all, byte| all << 8 | u64::from(*byte));
    std::array::from_fn(|i| of[(choices >> (3 * i) & 7) as usize])
}
