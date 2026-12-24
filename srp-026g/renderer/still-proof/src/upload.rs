// SPDX-License-Identifier: GPL-3.0-or-later
//! Holds what a program finds in the materials' textures to the files.

use std::collections::BTreeSet;

use anyhow::Result;
use game_files::texture::Encoding;
use gpu::{Renderer, Texels as OnTheCard};
use scene::Map;
use scene::ids::{Column, MaterialId, TextureId};
use shaders::slots::Neutral;
use shaders::surface::Slot;
use shaders::texels::{SIDE, Square};

use crate::footprint::linear_from_srgb;
use crate::texels::Texels;

/// Of the way there and back in 32 bits.
const ROUNDED: f64 = 1e-4;

/// Returns how many squares are wrong.
///
/// Every texture is asked for all of its mips once, in one of the materials that have it, and every other slot of every
/// material for its smallest mip of 4 x 4 or more, which tells the textures apart. Of a mip longer than a square it
/// sees the first and the last.
pub fn check(
    map: &Map,
    renderer: &Renderer<'_>,
    textures: &Column<TextureId, Texels>,
) -> Result<usize> {
    let card = OnTheCard::new(renderer);
    let mut whole = BTreeSet::new();
    let (mut squares, mut most, mut wrong) = (0, 0.0_f64, Vec::new());
    for (material, slots) in map.materials().textures.iter() {
        for (slot, texture) in slots.iter() {
            let Some(texture) = *texture else {
                let off = neutral(&card, material, slot)?;
                squares += 1;
                if off > 0.0 {
                    wrong.push(format!("{slot:?} without a texture is off by {off}"));
                }
                continue;
            };
            let known = &textures[texture];
            let mips = known.mips.len() as u32;
            let small = (known.mips.iter()).rposition(|mip| mip.width.min(mip.height) >= 4);
            let asked = if whole.insert(texture) {
                0..mips
            } else {
                let small = small.unwrap_or(0) as u32;
                small..small + 1
            };
            for mip in asked {
                let size = [
                    known.mips[mip as usize].width,
                    known.mips[mip as usize].height,
                ];
                let last = size.map(|side| (side - 1) / SIDE);
                for at in BTreeSet::from([[0, 0], last]) {
                    let off = square(&card, material, slot, known, Square { mip, at })?;
                    squares += 1;
                    most = most.max(off);
                    if off > 1.0 {
                        let name = &map.names().textures[texture];
                        wrong.push(format!("{slot:?} {name}, mip {mip} from {at:?}: {off:.1}"));
                    }
                }
            }
        }
    }
    println!(
        "textures: {} in {} materials, {squares} squares, {} wrong; a texel is off by {most:.2} of its bound at the most",
        whole.len(),
        map.materials().keys.rows().len(),
        wrong.len()
    );
    for wrong in wrong.iter().take(6) {
        println!("    {wrong}");
    }
    Ok(wrong.len())
}

/// How far the worst texel is off, as a share of what is allowed.
fn square(
    card: &OnTheCard<'_>,
    material: MaterialId,
    slot: Slot,
    known: &Texels,
    square: Square,
) -> Result<f64> {
    let mip = &known.mips[square.mip as usize];
    let read = card.read(material, slot, square)?;
    let first = square.at.map(|at| at * SIDE);
    let ends = [mip.width - first[0], mip.height - first[1]].map(|side| side.min(SIDE));
    let mut most = 0.0_f64;
    for y in (0..ends[1]).step_by(4) {
        for x in (0..ends[0]).step_by(4) {
            let block = [(first[0] + x) / 4, (first[1] + y) / 4];
            let (right, bound) = known.block(square.mip, block);
            for (i, right) in (0..).zip(right) {
                let (x, y) = (x + i % 4, y + i / 4);
                if x >= ends[0] || y >= ends[1] {
                    continue;
                }
                let drawn = read[(y * SIDE + x) as usize];
                for channel in 0..4 {
                    let mut drawn = f64::from(drawn[channel]);
                    if known.encoding == Encoding::Srgb && channel < 3 {
                        drawn = srgb_from_linear(drawn);
                    }
                    let off = (drawn - f64::from(right[channel])).abs();
                    most = most.max(off / (f64::from(bound[channel]) + ROUNDED));
                }
            }
        }
    }
    Ok(most)
}

fn srgb_from_linear(x: f64) -> f64 {
    let encoded = if x <= 0.0031308 {
        x * 12.92
    } else {
        1.055 * x.powf(1.0 / 2.4) - 0.055
    };
    debug_assert!((linear_from_srgb(encoded) - x).abs() < 1e-9);
    encoded
}

/// How far the slot is from the number that changes nothing.
fn neutral(card: &OnTheCard<'_>, material: MaterialId, slot: Slot) -> Result<f64> {
    let right = match slot.neutral() {
        Neutral::Black => 0.0,
        // x and y of a normal map are 0 there.
        Neutral::Half => 0.5,
        Neutral::White => 1.0,
    };
    let read = card.read(material, slot, Square { mip: 0, at: [0; 2] })?;
    Ok(read[0]
        .map(|x| f64::from((x - right).abs()))
        .into_iter()
        .fold(0.0, f64::max))
}
