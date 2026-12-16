//! Build the selectable marks from curves, in the original atlas's units.
//! pack.py supplies each tile's new centre and remaps the model UVs.

use std::{env, fs, io};

const SIDE: usize = 2048;
const SCALE: f64 = 4.0;

// A smooth shoulder across both edges. Black outside it, including on the
// transparent pixels of a block. There is no glow baked into the mask.
fn coverage(distance: f64) -> f64 {
    let t = (0.5 - distance / 1.4).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn line(x: f64, y: f64, start: f64, end: f64) -> f64 {
    coverage((x - x.clamp(start, end)).hypot(y) - 1.0) * 0.64
}

fn dot(radius: f64) -> f64 {
    0.88 * (1.0 - (radius / 5.5).powi(2)).max(0.0).powi(2)
}

// Keep the XR308's small asymmetric labels in their original positions.
fn label(x: f64, y: f64, text: &[u8]) -> f64 {
    let x = x + 3.0 * text.len() as f64;
    if !(0.0..6.0 * text.len() as f64).contains(&x) || y.abs() >= 4.5 {
        return 0.0;
    }
    let letter = text[(x / 6.0) as usize];
    let x = x % 6.0 - 3.0;
    let (x, y) = if letter == b'9' { (-x, -y) } else { (x, y) };
    let stroke = match letter {
        b'6' | b'9' => (x.hypot(y - 1.5) - 1.9)
            .abs()
            .min(((x - 1.9).min(0.0).hypot(y.min(0.0)) - 3.8).abs()),
        b'1' => x.abs().min((y + 3.2 + x.min(0.0)).abs() + x.max(0.0)),
        b'2' => (x.hypot((y + 1.8).min(0.0)) - 1.8)
            .abs()
            .max(y + 1.8)
            .min((x + y * 0.8 - 0.4).abs().max(-y - 1.8))
            .min((y - 3.0).abs()),
        b'k' => (x + 1.8)
            .abs()
            .min((x - (y - 1.0).abs() + 1.2).abs().max(-y - 1.5)),
        _ => unreachable!(),
    };
    0.76 * coverage(stroke.max(y.abs() - 3.0).max(x.abs() - 1.9) - 0.67)
}

fn mark(name: &str, x: f64, y: f64) -> f64 {
    let u = x.abs();
    let v = y.abs();
    let radius = x.hypot(y);
    let ring = |r: f64| 0.78 * coverage((radius - r).abs() - 1.02);
    let arms = |start, end| line(u.max(v), u.min(v), start, end);
    match name {
        "dot" => dot(radius),
        "ncstar_bullseye" => dot(radius).max(ring(55.0)).max(arms(55.0, 119.0)),
        "ncstar_starburst" => dot(radius).max(ring(55.0)),
        "ncstar_cross" => dot(radius).max(arms(56.0, 119.0)),
        "eotech_ring" => dot(radius).max(ring(37.0)).max(arms(37.0, 54.0)),
        "eotech_xr308" => {
            let r = x.hypot(y - 32.0 * (y / 32.0).round().clamp(0.0, 3.0));
            let spot = 0.53 * (1.0 - (r / 4.2).powi(2)).max(0.0).powi(2);
            spot.max(line(u, y, 26.0, 40.0))
                .max(line(-y, x, 26.0, 40.0))
                .max(label(x - 32.0, y - 32.0, b"6"))
                .max(label(x + 32.0, y - 64.0, b"9"))
                .max(label(x - 32.0, y - 96.0, b"12k"))
        }
        "cobra_cross" => line(u, y, 14.0, 43.0).max(line(y, x, 21.0, 36.0)),
        "cobra_tick" => {
            let t = ((u + y) * 0.5).clamp(0.0, 15.0);
            coverage((u - t).hypot(y - t) - 1.46)
        }
        "dppro_triangle" => coverage((u * 0.8660254 - y * 0.5).max(y - 11.8)),
        _ => panic!("unknown tile {name}"),
    }
}

// BC3 interpolates two endpoints to eight alpha and four RGB levels.
// The material uses the mask for both emission and transparency. Match
// their product when selecting alpha, without adding dither to the edges.
fn block(values: [u8; 16]) -> [u8; 16] {
    let hi = *values.iter().max().unwrap();
    if hi == 0 {
        return [0; 16];
    }
    let lo = *values.iter().min().unwrap();
    let grey = |v: u8| {
        let c = (u16::from(v) * 31 + 127) / 255;
        (c << 11) | ((c * 2 + c / 16) << 5) | c
    };
    let rgb = |v| (grey(v) & 31) as u32 * 255 / 31;
    let (a, b) = (rgb(hi), rgb(lo));
    let colours = [a, b, (2 * a + b) / 3, (a + 2 * b) / 3];
    let mut alpha = u64::from(hi) | (u64::from(lo) << 8);
    let mut colour = u64::from(grey(hi)) | (u64::from(grey(lo)) << 16);
    for (i, value) in values.into_iter().enumerate() {
        let v = u32::from(value);
        let c = (0..4).min_by_key(|&j| colours[j].abs_diff(v)).unwrap();
        let k = if v == u32::from(lo) {
            1
        } else if colours[c] == 0 {
            0
        } else {
            let target = (v * v / colours[c]).clamp(lo.into(), hi.into());
            let span = u32::from(hi - lo);
            match ((u32::from(hi) - target) * 7 + span / 2) / span {
                0 => 0,
                7 => 1,
                n => n + 1,
            }
        };
        alpha |= u64::from(k) << (16 + i * 3);
        colour |= (c as u64) << (32 + i * 2);
    }
    (u128::from(alpha) | (u128::from(colour) << 64)).to_le_bytes()
}

fn main() {
    let mut args = env::args_os().skip(1);
    let src = fs::read(args.next().unwrap()).unwrap();
    assert_eq!(&src[..4], b"DDS ");
    assert_eq!(&src[84..88], b"DXT5");
    let mut dds = src[..128].to_vec();
    let mut mask = vec![0.0; SIDE * SIDE];
    for line in io::stdin().lines() {
        let line = line.unwrap();
        let mut fields = line.split_whitespace();
        let name = fields.next().unwrap();
        let mut coord = || fields.next().unwrap().parse::<f64>().unwrap();
        let (cx, cy, half_width, half_height) = (coord(), coord(), coord(), coord());
        let scale = coord();
        let range = |c: f64, r: f64| ((c - r) * SCALE) as usize..((c + r) * SCALE) as usize;
        let local = |p: usize, c: f64| (p as f64 + 0.5) / SCALE - c;
        for y in range(cy, half_height) {
            for x in range(cx, half_width) {
                let v = mark(name, local(x, cx) / scale, local(y, cy) / scale);
                if v > 0.0 {
                    let pixel = &mut mask[y * SIDE + x];
                    assert_eq!(*pixel, 0.0, "overlap at {x},{y}");
                    *pixel = v;
                }
            }
        }
    }

    // Stop at one 4×4 block like the shipped texture. Average the light
    // (mask squared) so a thin line survives reduction without sparkling.
    let mut side = SIDE;
    while side >= 4 {
        for y in (0..side).step_by(4) {
            for x in (0..side).step_by(4) {
                let pixels = std::array::from_fn(|i| {
                    (mask[(y + i / 4) * side + x + i % 4] * 255.0).round() as u8
                });
                dds.extend_from_slice(&block(pixels));
            }
        }
        for y in 0..side / 2 {
            for x in 0..side / 2 {
                let at = 2 * (y * side + x);
                let sum: f64 = [at, at + 1, at + side, at + side + 1]
                    .map(|p| mask[p].powi(2))
                    .iter()
                    .sum();
                mask[y * (side / 2) + x] = (sum * 0.25).sqrt();
            }
        }
        side /= 2;
    }
    dds.push(*src.last().unwrap());
    let bytes = (dds.len() - 128) as u32;
    for (offset, value) in [
        (12, SIDE as u32),
        (16, SIDE as u32),
        (20, bytes),
        (28, SIDE.ilog2() - 1),
    ] {
        dds[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    fs::write(args.next().unwrap(), dds).unwrap();
}
