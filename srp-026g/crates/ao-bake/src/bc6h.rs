//! BC6H, unsigned: blocks of 4 x 4 texels of three half floats, 16 bytes each. A block is one line through its colours, with
//! 16 steps: the four modes of one region, which differ in how exact the line's ends are and how far apart they can be.
//!
//! All of it is reckoned in the format's own scale, a half float's bits times 64/31, which is close to a logarithm.

/// A mode of one region: its number, the bits of its first end, and those of the second's difference from it; none: the
/// second end is held whole, with as many bits.
struct Mode {
    number: u32,
    bits: u32,
    difference: Option<u32>,
}

const MODES: [Mode; 4] = [
    Mode {
        number: 15,
        bits: 16,
        difference: Some(4),
    },
    Mode {
        number: 11,
        bits: 12,
        difference: Some(8),
    },
    Mode {
        number: 7,
        bits: 11,
        difference: Some(9),
    },
    Mode {
        number: 3,
        bits: 10,
        difference: None,
    },
];

/// The second end's share of each step, of 64.
const WEIGHTS: [i32; 16] = [0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64];

type Colour = [i32; 3];

/// A half float of a value: 0 for a negative one, the largest for one over it.
pub fn half(value: f32) -> u16 {
    let value = value.clamp(0.0, 65504.0);
    // 2^-112: a single float's exponent becomes a half's, and its small ones the half's.
    (((value * f32::from_bits((127 - 112) << 23)).to_bits() + 0x1000) >> 13) as u16
}

pub fn value(half: u16) -> f32 {
    f32::from_bits(u32::from(half) << 13) * f32::from_bits((127 + 112) << 23)
}

/// The least of the format's values that reads as `half`.
fn scaled(half: u16) -> i32 {
    (i32::from(half) * 64 + 30) / 31
}

fn read(value: i32) -> u16 {
    ((value * 31) >> 6) as u16
}

impl Mode {
    /// The end of so many bits whose value is nearest to `value`.
    fn end(&self, value: i32) -> i32 {
        value >> (16 - self.bits)
    }

    fn value(&self, end: i32) -> i32 {
        match end {
            _ if self.bits == 16 => end,
            0 => 0,
            end if end == (1 << self.bits) - 1 => 0xFFFF,
            end => ((end << 16) + 0x8000) >> self.bits,
        }
    }

    /// The block with these ends and steps, if the mode holds the ends.
    fn block(&self, [first, second]: [Colour; 2], steps: [usize; 16]) -> Option<[u8; 16]> {
        let mut out = Bits::default();
        out.put(self.number, 5);
        for end in first {
            out.put(end as u32 & 1023, 10);
        }
        for lane in 0..3 {
            match self.difference {
                None => out.put(second[lane] as u32, 10),
                Some(bits) => {
                    let difference = second[lane] - first[lane];
                    if !(-(1 << (bits - 1))..1 << (bits - 1)).contains(&difference) {
                        return None;
                    }
                    out.put(difference as u32 & ((1 << bits) - 1), bits);
                    // The first end's bits over the tenth, the highest first.
                    for bit in (10..self.bits).rev() {
                        out.put(first[lane] as u32 >> bit & 1, 1);
                    }
                }
            }
        }
        // The first texel's step is under 8: its highest bit is not held.
        out.put(steps[0] as u32, 3);
        for step in &steps[1..] {
            out.put(*step as u32, 4);
        }
        Some(out.bits.to_le_bytes())
    }
}

#[derive(Default)]
struct Bits {
    bits: u128,
    at: u32,
}

impl Bits {
    fn put(&mut self, value: u32, bits: u32) {
        self.bits |= u128::from(value) << self.at;
        self.at += bits;
    }
}

fn between(first: i32, second: i32, step: usize) -> i32 {
    (first * (64 - WEIGHTS[step]) + second * WEIGHTS[step] + 32) >> 6
}

fn apart(a: Colour, b: Colour) -> i64 {
    (0..3).map(|lane| i64::from(a[lane] - b[lane]).pow(2)).sum()
}

/// Each texel's nearest step of the line between two colours, and what that leaves wrong.
fn steps(texels: &[Colour; 16], [first, second]: [Colour; 2]) -> ([usize; 16], i64) {
    let line: [Colour; 16] = core::array::from_fn(|step| {
        core::array::from_fn(|lane| between(first[lane], second[lane], step))
    });
    let mut wrong = 0;
    let steps = texels.map(|texel| {
        let off = |step: &usize| apart(texel, line[*step]);
        let step = (0..16).min_by_key(off).unwrap_or(0);
        wrong += off(&step);
        step
    });
    (steps, wrong)
}

/// The ends of a line through the colours: the box around them, each channel up or down as the widest one goes, and then
/// what is least wrong for the steps that gives.
fn ends(texels: &[Colour; 16]) -> [Colour; 2] {
    let low: Colour =
        core::array::from_fn(|lane| texels.iter().map(|t| t[lane]).min().unwrap_or(0));
    let high: Colour =
        core::array::from_fn(|lane| texels.iter().map(|t| t[lane]).max().unwrap_or(0));
    if low == high {
        return [low, high];
    }
    let widest = (0..3)
        .max_by_key(|&lane| high[lane] - low[lane])
        .unwrap_or(0);
    let mean = |lane: usize| texels.iter().map(|t| i64::from(t[lane])).sum::<i64>() / 16;
    let along = |lane: usize| -> i64 {
        let off = |t: &Colour, lane: usize| i64::from(t[lane]) - mean(lane);
        texels.iter().map(|t| off(t, lane) * off(t, widest)).sum()
    };
    let up: [bool; 3] = core::array::from_fn(|lane| along(lane) >= 0);
    let first = core::array::from_fn(|lane| if up[lane] { low[lane] } else { high[lane] });
    let second = core::array::from_fn(|lane| if up[lane] { high[lane] } else { low[lane] });
    let boxed = [first, second];
    let (steps, wrong) = steps(texels, boxed);
    let weights = steps.map(|step| WEIGHTS[step] as f32 / 64.0);
    let sum = |of: &dyn Fn(usize) -> f32| (0..16).map(of).sum::<f32>();
    let (aa, ab, bb) = (
        sum(&|at| (1.0 - weights[at]).powi(2)),
        sum(&|at| (1.0 - weights[at]) * weights[at]),
        sum(&|at| weights[at].powi(2)),
    );
    let whole = aa * bb - ab * ab;
    if whole < 1e-4 {
        return boxed;
    }
    let mut fitted = boxed;
    for lane in 0..3 {
        // From the low value: the sums are then of the size of what differs.
        let off = |at: usize| (texels[at][lane] - low[lane]) as f32;
        let a = sum(&|at| (1.0 - weights[at]) * off(at));
        let b = sum(&|at| weights[at] * off(at));
        let end = |value: f32| (low[lane] + (value / whole).round() as i32).clamp(0, 0xFFFF);
        fitted[0][lane] = end(a * bb - b * ab);
        fitted[1][lane] = end(b * aa - a * ab);
    }
    if self::steps(texels, fitted).1 < wrong {
        fitted
    } else {
        boxed
    }
}

fn block(texels: [[u16; 3]; 16]) -> [u8; 16] {
    let texels = texels.map(|texel| texel.map(scaled));
    let ends = ends(&texels);
    let mut best: Option<([u8; 16], i64)> = None;
    for mode in &MODES {
        let mut held = ends.map(|end| end.map(|value| mode.end(value)));
        let (mut steps, wrong) = steps(&texels, held.map(|end| end.map(|end| mode.value(end))));
        if steps[0] >= 8 {
            held.swap(0, 1);
            steps = steps.map(|step| 15 - step);
        }
        if best.as_ref().is_none_or(|(_, least)| wrong < *least)
            && let Some(block) = mode.block(held, steps)
        {
            best = Some((block, wrong));
        }
    }
    best.expect("the last mode holds any two ends").0
}

/// A `width` x `height` image (multiples of 4) of three half floats a texel.
pub fn bc6h(image: &[[u16; 3]], width: usize, height: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(width / 4 * (height / 4) * 16);
    for by in (0..height).step_by(4) {
        for bx in (0..width).step_by(4) {
            let texels = core::array::from_fn(|at| image[(by + at / 4) * width + bx + at % 4]);
            out.extend_from_slice(&block(texels));
        }
    }
    out
}

/// What a block of one of [`MODES`] reads as; `None` for one of another.
pub fn decode(block: [u8; 16]) -> Option<[[u16; 3]; 16]> {
    let bits = u128::from_le_bytes(block);
    let mut at = 0;
    let mut take = |count: u32| {
        let part = (bits >> at) as u32 & ((1 << count) - 1);
        at += count;
        part as i32
    };
    let number = take(5) as u32;
    let mode = MODES.iter().find(|mode| mode.number == number)?;
    let mut first: Colour = [0; 3].map(|_: i32| take(10));
    let mut second = [0; 3];
    for lane in 0..3 {
        second[lane] = match mode.difference {
            None => take(10),
            Some(bits) => {
                let difference = take(bits) << (32 - bits) >> (32 - bits);
                for bit in (10..mode.bits).rev() {
                    first[lane] |= take(1) << bit;
                }
                first[lane] + difference
            }
        };
    }
    let [first, second] = [first, second].map(|end| end.map(|end| mode.value(end)));
    Some(core::array::from_fn(|texel| {
        let step = take(if texel == 0 { 3 } else { 4 }) as usize;
        core::array::from_fn(|lane| read(between(first[lane], second[lane], step)))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_floats() {
        for (single, bits) in [
            (0.0, 0),
            (1.0, 0x3C00),
            (0.5, 0x3800),
            (65504.0, 0x7BFF),
            (-1.0, 0),
            (1e9, 0x7BFF),
        ] {
            assert_eq!(half(single), bits, "{single}");
        }
        for bits in 0..0x7C00 {
            assert_eq!(half(value(bits)), bits);
            assert_eq!(read(scaled(bits)), bits);
        }
    }

    /// The largest part a channel of `texels` is off by after packing.
    fn off(texels: [[f32; 3]; 16]) -> f32 {
        let read = decode(block(texels.map(|texel| texel.map(half)))).unwrap();
        let off = |at: usize| {
            (0..3)
                .map(|lane| (value(read[at][lane]) / texels[at][lane] - 1.0).abs())
                .fold(0.0, f32::max)
        };
        (0..16).map(off).fold(0.0, f32::max)
    }

    #[test]
    fn a_block_keeps_its_colours() {
        assert!(off([[1.0; 3]; 16]) < 0.001);
        // A tint that turns red from one corner to the other, and one with the channels against each other.
        let across = |at: usize| (at % 4 + at / 4) as f32 / 6.0;
        let slight =
            core::array::from_fn(|at| [1.0 + 0.1 * across(at), 1.0, 0.95 - 0.1 * across(at)]);
        assert!(off(slight) < 0.006, "{}", off(slight));
        // From light to dark, as beside a lamp's edge.
        let steep = core::array::from_fn(|at| {
            [8.0, 4.0, 1.0].map(|part: f32| part * 0.1f32.powf(across(at)))
        });
        assert!(off(steep) < 0.08, "{}", off(steep));
    }
}
