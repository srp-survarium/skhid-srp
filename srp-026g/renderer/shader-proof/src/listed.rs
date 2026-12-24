// SPDX-License-Identifier: GPL-3.0-or-later
//! The differences that may lie over a limit (shaders.md, 6.4), and how far. Each has its cause, and a bound that is
//! counted from the two programs' own steps: every step rounds its result to 24 bits, and what is computed then makes
//! that larger. No bound is taken from a result.

use std::f64::consts::LN_2;

use game_files::material::{Layers, Surface, TiledMask, Weight};
use game_files::space::Authored;
use shaders::surface::Slot;

use crate::pixels::{SLOTS, degrees_between, packed, unpacked};
use crate::shipped;

/// The most that one rounding moves a number, as a share of it.
pub const ROUNDING: f64 = 1.0 / (1 << 24) as f64;

/// Where a uv lies on a tiled mask.
///
/// Cause: a place is a sum of products as large as the uv times the mask's scale, and the limit does not grow with it.
/// The game takes 1/2 from the uv, turns, adds 1/2 and scales; ours has all but the uv in four numbers, each rounded
/// once.
pub struct MaskPlace {
    /// What the author's numbers name, in 64 bits.
    pub exact: [f64; 2],
    pub bound: [f64; 2],
}

pub fn mask_place(mask: &TiledMask<'_>, uv: [f32; 2]) -> MaskPlace {
    let scale = f64::from(mask.scale);
    let angle = f64::from(mask.turn.0).to_radians();
    let (sine, cosine) = angle.sin_cos();
    let from_middle = uv.map(|x| f64::from(x) - 0.5);
    // Of `a u + b v`, with a and b the sine and the cosine in one or the other order.
    let bound = |a: f64, b: f64| {
        let [u, v] = uv.map(|x| f64::from(x).abs());
        let (a, b) = (a.abs(), b.abs());
        // Four on the products: the number, the product, both sums. Two on the offset, at most (1 + a + b) / 2: the
        // number, the last sum.
        let ours = 4.0 * (a * u + b * v) + (1.0 + a + b);
        // Six on the products: the sine, 1/2 from the uv, the product, both sums, the scale. Two on the 1/2: the last
        // sum, the scale. Four on the angle, which moves the sine by the cosine and the cosine by the sine.
        let (u, v) = (u + 0.5, v + 0.5);
        let shipped = 6.0 * (a * u + b * v) + 1.0 + 4.0 * angle.abs() * (b * u + a * v);
        ROUNDING * scale.abs() * (ours + shipped)
    };
    let [u, v] = from_middle;
    MaskPlace {
        exact: [
            (0.5 + cosine * u - sine * v) * scale,
            (0.5 + sine * u + cosine * v) * scale,
        ],
        bound: [bound(cosine, sine), bound(sine, cosine)],
    }
}

/// Degrees between the direction that the shipped target gives back and the one it would give back for our normal.
///
/// Cause: `gbuffer_pack_normal` divides by `sqrt(8 - 8 z)`. Straight away from the eye z is 1, and a step of z there
/// is as large as what is left of `1 - z`.
pub fn away_normal(view: [f64; 3], mixed: bool) -> f64 {
    // In each program three for a sum of three products, and 4.5 for the length 1: half of the three in the square, the
    // root, its inverse, the product. One more is the division and the 1/2 after it, which the shipped has alone.
    let one = 2.0 * (3.0 + 4.5) + 1.0;
    // A mix of two adds in each the difference and its product, both at most 2 large, and the sum.
    let steps = if mixed { one + 2.0 * 5.0 } else { one };
    let off = steps * ROUNDING;
    let back = unpacked(packed(view));
    (0..8)
        .map(|corner| {
            let moved =
                std::array::from_fn(|i| view[i] + if corner >> i & 1 == 0 { off } else { -off });
            degrees_between(unpacked(packed(moved)), back)
        })
        .fold(0.0, f64::max)
}

/// The encoded colour of two layers, by its three shares.
///
/// Cause: `b + w (a - b)`. Where a dark layer covers a bright one almost whole, the two terms nearly cancel and the
/// roundings of the bright one are left, and near black the encoding makes a step of light 27 times as large.
pub fn mixed_colour(
    surface: &Surface<'_>,
    texels: &[[f32; 4]; SLOTS],
    vertex_alpha: f32,
) -> Option<[f64; 3]> {
    let Layers::Two(second) = &surface.layers else {
        return None;
    };
    let texel = |slot: Slot| texels[slot as usize].map(f64::from);
    let mask = match second.weight.mask {
        Some(_) => texel(Slot::Mask)[0],
        None => texel(Slot::Base)[3],
    };
    let (weight, weight_apart) = weight(&second.weight, mask, f64::from(vertex_alpha));
    let Authored(colour) = surface.base.colour;
    let shipped = shipped::light(surface.base.colour);
    Some(std::array::from_fn(|i| {
        let exact = f64::from(colour[i]).powf(2.2);
        let (first, second) = (exact * texel(Slot::Base)[i], texel(Slot::SecondBase)[i]);
        let linear = second + weight * (first - second);
        // The game's 2.2 is no exact one, and its colour is known. Ours is rounded once, and each product with the texel.
        let of_first =
            (f64::from(shipped[i]) - exact).abs() * texel(Slot::Base)[i] + 3.0 * ROUNDING * first;
        // In each program the difference, its product, the last sum.
        let apart = weight * of_first
            + 4.0 * ROUNDING * weight * (first - second).abs()
            + 2.0 * ROUNDING * linear
            + weight_apart * (first - second).abs();
        let raised = |light: f64| light.max(1e-30).powf(1.0 / 2.4) * 1.055;
        // The curve is steeper towards black. In each program the product with 1.055 and the difference are rounded.
        raised(linear) - raised(linear - apart)
            + raised(linear) * (power_apart(linear.max(1e-30), 1.0 / 2.4) + 4.0 * ROUNDING)
    }))
}

/// `saturate(pow(vertex, (1 - mask)² falloff) strength)`, and how far the two programs may lie apart in it.
fn weight(weight: &Weight<'_>, mask: f64, vertex: f64) -> (f64, f64) {
    let vertex = vertex.abs();
    if vertex == 0.0 {
        return (0.0, 0.0);
    }
    let power = (1.0 - mask) * (1.0 - mask) * f64::from(weight.falloff);
    let whole = vertex.powf(power) * f64::from(weight.strength);
    // The product with the strength in each.
    let apart = whole.abs() * (power_apart(vertex, power) + 2.0 * ROUNDING);
    if whole - apart >= 1.0 {
        return (1.0, 0.0);
    }
    (whole.clamp(0.0, 1.0), apart)
}

/// How far ours and the shipped `x` to the `power` may lie apart, as a share of it.
///
/// WGSL allows `log2` to be off by 2^-21 for an x from 0.5 to 2 and by three steps of 2^-23 elsewhere, and `exp2` by
/// `3 + 2 |its argument|` such steps. The shipped `log` and `exp` are rounded once.
fn power_apart(x: f64, power: f64) -> f64 {
    const STEP: f64 = 2.0 * ROUNDING;
    let log = x.log2().abs();
    let log_apart = if (0.5..=2.0).contains(&x) {
        4.0 * STEP
    } else {
        3.0 * STEP * log
    };
    let argument = power * log;
    // On the argument: at most five for the power and its product in each, and the shipped logarithm's.
    let argument_apart = power * log_apart + 11.0 * ROUNDING * argument;
    LN_2 * argument_apart + (3.0 + 2.0 * argument) * STEP + ROUNDING
}
